//! "Is there a newer release?" and "install it", for the About page's
//! update row and for the trays. No egui, and no HTTP stack: one anonymous
//! GET to GitHub's releases API through `curl`, which every app's installer
//! already needs. Nothing goes online until the user asks, by a click
//! ([`Updater::check`]) or by turning on reminders, which are off by default
//! ([`Updater::remind`] in a window, [`Daily::look`] in a tray).
//!
//! The app says how it installs a release with [`Updater::with_command`]: a
//! program and its arguments, run with `VINO_UPDATE_TAG` set to the tag. An
//! app without one still finds out about the release, and the row offers
//! its release page instead.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::family::App;

/// What the update row says and offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// Not checked yet.
    Idle,
    /// Asking GitHub for the newest release.
    Checking,
    /// The running version is the newest release, or newer.
    UpToDate,
    /// The running version isn't a release (`dev`, a checkout past a tag);
    /// the newest release, by its tag. Never offered as an update.
    Development(String),
    /// A newer release, by its tag.
    Available(String),
    /// The app's update command is running for this tag.
    Installing(String),
    /// The command finished for this tag; the app needs a restart to run it.
    Installed(String),
    /// What failed, in a sentence for the row's help.
    Failed(String),
}

/// The update state of one app. Keep one for the life of the window and
/// call [`Updater::poll`] each frame; [`crate::about::page_with_updates`]
/// does both the polling and the drawing.
pub struct Updater {
    app: App,
    current: String,
    command: Option<Vec<String>>,
    /// The command asks for a password, so only a click may run it.
    asks: bool,
    status: Status,
    /// The tag `Failed` came from: retrying installs it again rather than
    /// checking from scratch.
    retry_tag: Option<String>,
    pending: Option<Receiver<Status>>,
    daily: Daily,
    /// Reminders have had their look since they were last turned on.
    reminded: bool,
    /// The check under way is a reminder's: it fails without a word.
    quiet: bool,
}

impl Updater {
    /// `current` is the running version, usually `env!("CARGO_PKG_VERSION")`.
    pub fn new(app: App, current: impl Into<String>) -> Self {
        Updater {
            app,
            current: current.into(),
            command: None,
            asks: false,
            status: Status::Idle,
            retry_tag: None,
            pending: None,
            daily: Daily::new(app),
            reminded: false,
            quiet: false,
        }
    }

    /// Keep the daily check's record in `daily`, for tests.
    pub fn with_daily(mut self, daily: Daily) -> Self {
        self.daily = daily;
        self
    }

    /// How this app installs a release: a program and its arguments, run
    /// with `VINO_UPDATE_TAG` set to the tag, stdin closed. Exit 0 means
    /// installed; otherwise the last line it wrote to stderr is shown.
    pub fn with_command<I, S>(mut self, command: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let command: Vec<String> = command.into_iter().map(Into::into).collect();
        self.command = (!command.is_empty()).then_some(command);
        self
    }

    /// The command needs an administrator's password: it runs only when the
    /// user clicks, and installing automatically is not offered.
    pub fn asking_for_password(mut self) -> Self {
        self.asks = true;
        self
    }

    /// Whether the running version is a release. A build from source is not,
    /// whatever its version number says: the app passes `dev` for it, and it
    /// is never reminded or updated, which would replace it with a release.
    pub fn is_release(&self) -> bool {
        version_parts(&self.current).is_some()
    }

    /// Whether this app can install a release by itself, with nobody there.
    pub fn can_install_unasked(&self) -> bool {
        self.is_release() && self.can_install() && !self.asks
    }

    /// The last release heard of and what changed in it, for the changelog.
    pub fn changes(&self) -> Option<(String, Vec<crate::notes::Line>)> {
        self.daily.changes()
    }

    /// Start at `status` rather than `Idle`: for galleries and tests, which
    /// can't wait on GitHub.
    pub fn showing(mut self, status: Status) -> Self {
        self.status = status;
        self
    }

    pub fn app(&self) -> App {
        self.app
    }

    pub fn current(&self) -> &str {
        &self.current
    }

    pub fn status(&self) -> &Status {
        &self.status
    }

    /// Whether this app can install a release itself, rather than only
    /// point at it.
    pub fn can_install(&self) -> bool {
        self.command.is_some()
    }

    /// Something is running in the background: keep repainting.
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    /// The settings' two switches, each frame: with `reminders` on, find out
    /// about a newer release once per window, online at most once a day, and
    /// with `install` on too, install it, once per release: after a failure the
    /// user decides. A dev build never looks. Call
    /// [`Updater::poll`] as well, and repaint while [`Updater::busy`].
    pub fn remind(&mut self, reminders: bool, install: bool) {
        if !reminders {
            self.reminded = false;
            return;
        }
        if !self.is_release() {
            return;
        }
        if !self.reminded && self.status == Status::Idle {
            self.reminded = true;
            match self.daily.known(&self.current) {
                Some(tag) => self.status = Status::Available(tag),
                None if self.daily.due() && self.daily.record(None) => {
                    self.check();
                    self.quiet = true;
                }
                None => {}
            }
        }
        if let Status::Available(tag) = &self.status
            && install
            && self.can_install_unasked()
            && self.daily.first_try(tag)
        {
            self.run(true);
        }
    }

    /// The newer release waiting for the user, for a mark on the way to the
    /// About page. `None` once it is being installed.
    pub fn available(&self) -> Option<&str> {
        match &self.status {
            Status::Available(tag) => Some(tag),
            _ => None,
        }
    }

    /// Ask GitHub for the newest release, in the background.
    pub fn check(&mut self) {
        if self.busy() {
            return;
        }
        self.quiet = false;
        let daily = self.daily.clone();
        let (tx, rx) = mpsc::channel();
        let app = self.app;
        let current = self.current.clone();
        std::thread::spawn(move || {
            let release = fetch_release(app);
            daily.record(release.as_ref().ok());
            let status = match release.map(|release| release.tag) {
                Ok(latest) if is_newer(&current, &latest) => Status::Available(latest),
                Ok(latest) if version_parts(&current).is_none() => Status::Development(latest),
                Ok(_) => Status::UpToDate,
                Err(e) => Status::Failed(e),
            };
            let _ = tx.send(status);
        });
        self.status = Status::Checking;
        self.pending = Some(rx);
    }

    /// Run the app's update command for the release `check` found.
    pub fn install(&mut self) {
        self.run(false);
    }

    fn run(&mut self, unasked: bool) {
        let Status::Available(tag) = &self.status else {
            return;
        };
        let Some(command) = self.command.clone() else {
            return;
        };
        if self.busy() {
            return;
        }
        let tag = tag.clone();
        let daily = self.daily.clone();
        let (tx, rx) = mpsc::channel();
        let for_thread = tag.clone();
        std::thread::spawn(move || {
            let _ = tx.send(match daily.run(&command, &for_thread, unasked) {
                Ok(()) => Status::Installed(for_thread),
                Err(why) => Status::Failed(why),
            });
        });
        self.retry_tag = Some(tag.clone());
        self.status = Status::Installing(tag);
        self.pending = Some(rx);
    }

    /// After a failure: install the same release again if that was what
    /// failed, otherwise check again.
    pub fn retry(&mut self) {
        match self.retry_tag.take() {
            Some(tag) if self.command.is_some() => {
                self.status = Status::Available(tag);
                self.install();
            }
            _ => self.check(),
        }
    }

    /// Take the background result if it has arrived. True when the status
    /// changed.
    pub fn poll(&mut self) -> bool {
        let Some(rx) = &self.pending else {
            return false;
        };
        let status = match rx.try_recv() {
            Ok(status) => status,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {
                Status::Failed("Update stopped unexpectedly.".into())
            }
        };
        self.pending = None;
        if !matches!(status, Status::Failed(_)) {
            self.retry_tag = None;
        }
        let unasked = std::mem::take(&mut self.quiet);
        self.status = match status {
            Status::Failed(_) if unasked => Status::Idle,
            status => status,
        };
        true
    }

    /// The release page, for an app with no update command, or for the notes.
    pub fn releases_url(&self) -> String {
        format!("https://github.com/{}/releases", self.app.repo())
    }
}

/// How long after a check the next reminder may go online.
const CHECK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);

/// When this app last asked GitHub, what it heard, and which release the user
/// has been told about and it has tried to install: one small file in the state directory, shared by the
/// app's window and tray so that together they ask once a day and notify once
/// per release. An unreadable file reads as never checked.
#[derive(Debug, Clone)]
pub struct Daily {
    path: Option<PathBuf>,
}

impl Daily {
    /// `$XDG_STATE_HOME/vinopilot/<app>-update.json`, by default under
    /// `~/.local/state`.
    pub fn new(app: App) -> Self {
        let state = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .filter(|dir| dir.is_absolute())
            .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/state")));
        let file = format!("vinopilot/{}-update.json", app.name().to_lowercase());
        Daily {
            path: state.map(|dir| dir.join(file)),
        }
    }

    /// Kept at `path` instead, for tests.
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Daily {
            path: Some(path.into()),
        }
    }

    /// For a tray's timer, off its event loop: asks GitHub if a day has
    /// passed, and returns the newer release if there is one. Blocks for as
    /// long as `curl` does. Call it only while reminders are on; an hourly
    /// timer catches a laptop that slept through the day.
    pub fn look(&self, app: App, current: &str) -> Option<String> {
        self.look_with(current, || fetch_release(app))
    }

    /// [`Daily::look`] with the app's own way to ask, for a tray whose
    /// sandbox keeps `curl` out.
    pub fn look_with(
        &self,
        current: &str,
        fetch: impl FnOnce() -> Result<Release, String>,
    ) -> Option<String> {
        version_parts(current)?;
        if self.due() && self.record(None) {
            self.record(fetch().ok().as_ref());
        }
        self.known(current)
    }

    /// Whether a day has passed since the last check, or the clock has gone
    /// back past it.
    pub fn due(&self) -> bool {
        let checked = self.read()["checked"].as_u64();
        let since = checked.and_then(|checked| now().checked_sub(checked));
        since.is_none_or(|since| since >= CHECK_EVERY.as_secs())
    }

    /// The last release heard of, if it is newer than `current`.
    pub fn known(&self, current: &str) -> Option<String> {
        let state = self.read();
        let latest = state["latest"].as_str().filter(|tag| plausible_tag(tag))?;
        is_newer(current, latest).then(|| latest.to_owned())
    }

    /// True the first time it's asked about `tag`: show the notification.
    /// False if that can't be remembered, rather than notifying every time.
    pub fn first_notice(&self, tag: &str) -> bool {
        self.first("notified", tag)
    }

    /// True the first time it's asked about `tag`: install it by itself.
    /// After that the user decides, so a release that won't install isn't
    /// downloaded again every day.
    pub fn first_try(&self, tag: &str) -> bool {
        self.first("tried", tag)
    }

    fn first(&self, key: &str, tag: &str) -> bool {
        let mut state = self.read();
        if state[key].as_str() == Some(tag) {
            return false;
        }
        state[key] = tag.into();
        self.write(&state)
    }

    /// The last release heard of and what changed in it. `None` before the
    /// first check, or for a release with no notes.
    pub fn changes(&self) -> Option<(String, Vec<crate::notes::Line>)> {
        let state = self.read();
        let tag = state["latest"].as_str().filter(|tag| plausible_tag(tag))?;
        let lines = crate::notes::changes(state["notes"].as_str()?);
        (!lines.is_empty()).then(|| (tag.to_owned(), lines))
    }

    /// For a tray, once [`Daily::first_try`] says so: run the app's update
    /// command for `tag` with nobody there, and wait for it. The window and
    /// the tray never run it at the same time: the second is refused.
    pub fn install_unasked(&self, command: &[String], tag: &str) -> Result<(), String> {
        self.run(command, tag, true)
    }

    fn run(&self, command: &[String], tag: &str, unasked: bool) -> Result<(), String> {
        // Held until this returns. No state directory, no lock.
        let _lock = match self.path.as_deref().map(lock_beside) {
            Some(Ok(Some(lock))) => Some(lock),
            Some(Ok(None)) => return Err("An update is already being installed.".into()),
            Some(Err(_)) | None => None,
        };
        run_update(command, tag, unasked)
    }

    /// A check ended now. A failed one (`None`) keeps the last answer and
    /// still waits a day. False if it can't be remembered: record `None` before
    /// going online, or a read-only home would be asked every time.
    pub fn record(&self, latest: Option<&Release>) -> bool {
        let mut state = self.read();
        state["checked"] = now().into();
        if let Some(latest) = latest {
            state["latest"] = latest.tag.as_str().into();
            state["notes"] = latest.notes.as_str().into();
        }
        self.write(&state)
    }

    /// Always an object, so that a key can be set on it.
    fn read(&self) -> serde_json::Value {
        self.path
            .as_deref()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|text| serde_json::from_str(&text).ok())
            .filter(serde_json::Value::is_object)
            .unwrap_or_else(|| serde_json::json!({}))
    }

    fn write(&self, state: &serde_json::Value) -> bool {
        self.path
            .as_deref()
            .is_some_and(|path| replace(path, &state.to_string()).is_ok())
    }
}

/// The lock file next to `state`, or `None` while another process holds it.
fn lock_beside(state: &Path) -> std::io::Result<Option<File>> {
    if let Some(dir) = state.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let file = File::create(state.with_extension("lock"))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(e)) => Err(e),
    }
}

/// Through a rename, so that the window and the tray never read half a file.
fn replace(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let new = path.with_extension(format!("{}.new", std::process::id()));
    std::fs::write(&new, text)?;
    std::fs::rename(&new, path)
}

/// Seconds since 1970.
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// Set for an install nobody clicked for: the installer then leaves alone
/// what a restart would interrupt.
const UNATTENDED: &str = "VINO_UPDATE_UNATTENDED";

fn run_update(command: &[String], tag: &str, unasked: bool) -> Result<(), String> {
    let mut update = Command::new(&command[0]);
    if unasked {
        update.env(UNATTENDED, "1");
    }
    let output = update
        .args(&command[1..])
        .env("VINO_UPDATE_TAG", tag)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output();
    match output {
        Ok(out) if out.status.success() => Ok(()),
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr);
            Err(failure_line(&stderr).unwrap_or_else(|| format!("Update to {tag} failed.")))
        }
        Err(e) => Err(format!("Couldn't run {}: {e}.", command[0])),
    }
}

/// The marks the vino installers start a terminal line with: `✗` a failure.
const TERMINAL_MARKS: [char; 3] = ['✗', '!', '·'];
/// The longest failure line shown, in characters, before an ellipsis.
const FAILURE_LINE_MAX: usize = 160;

/// Why a failed command stopped, as one line of help: the last line the vino
/// installers mark as the failure (`✗ ...`), else its last line, without
/// its mark (pinned by `tests::a_failure_shows_the_commands_last_words`).
fn failure_line(stderr: &str) -> Option<String> {
    let mut lines = stderr
        .lines()
        .rev()
        .map(str::trim)
        .filter(|l| !l.is_empty());
    let last = lines.clone().next()?;
    let line = lines.find(|l| l.starts_with('✗')).unwrap_or(last);
    Some(cut_to_one_line(
        line.trim_start_matches(TERMINAL_MARKS).trim(),
    ))
}

/// At most `FAILURE_LINE_MAX` characters, then `…` (pinned by
/// `tests::a_failure_line_of_the_limit_is_kept_whole`,
/// `tests::a_longer_failure_line_is_cut_with_an_ellipsis`).
fn cut_to_one_line(line: &str) -> String {
    let mut out: String = line.chars().take(FAILURE_LINE_MAX).collect();
    if line.chars().count() > FAILURE_LINE_MAX {
        out.push('…');
    }
    out
}

/// A version or tag as numbers: `v6` is `[6]`, `1.2.0` and `v1.2.0` are
/// `[1, 2, 0]`. Anything else (a `dev` build, a pre-release suffix) is `None`,
/// and is never offered an update (pinned by
/// `tests::a_dev_build_or_a_tag_that_is_no_version_is_never_told_to_update`).
pub fn version_parts(version: &str) -> Option<Vec<u64>> {
    let rest = version.strip_prefix('v').unwrap_or(version);
    rest.split('.').map(|part| part.parse().ok()).collect()
}

/// Whether `latest` is a newer release than `current`. Missing parts count
/// as 0, so the tag `v6` is the version 6.0.0.
pub fn is_newer(current: &str, latest: &str) -> bool {
    let (Some(mut current), Some(mut latest)) = (version_parts(current), version_parts(latest))
    else {
        return false;
    };
    let len = current.len().max(latest.len());
    current.resize(len, 0);
    latest.resize(len, 0);
    latest > current
}

/// The `"tag_name"` of a releases API response, if it looks like a tag. It
/// ends up in the window and in the update command's environment, so
/// anything but `v`, digits, letters, dots and dashes is refused (pinned by
/// `tests::only_a_plausible_tag_is_taken`).
pub fn latest_tag(json: &str) -> Option<String> {
    Release::parse(json).map(|release| release.tag)
}

/// A release on GitHub: its tag, held to [`latest_tag`]'s characters, and its
/// notes, Markdown as written there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub tag: String,
    pub notes: String,
}

/// The most of a release's notes kept, in characters.
const NOTES_MAX: usize = 20_000;

impl Release {
    /// From a releases API response. `None` without a plausible tag.
    pub fn parse(json: &str) -> Option<Release> {
        let release: serde_json::Value = serde_json::from_str(json).ok()?;
        let tag = release.get("tag_name")?.as_str()?;
        let notes = release.get("body").and_then(|body| body.as_str());
        plausible_tag(tag).then(|| Release {
            tag: tag.to_owned(),
            notes: notes.unwrap_or_default().chars().take(NOTES_MAX).collect(),
        })
    }
}

const TAG_MAX_LEN: usize = 32;

fn plausible_tag(tag: &str) -> bool {
    !tag.is_empty()
        && tag.len() <= TAG_MAX_LEN
        && tag.starts_with(|c: char| c == 'v' || c.is_ascii_digit())
        && tag
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
}

/// curl's limits on the check: GitHub's answer is a few KB.
const CHECK_TIMEOUT_SECS: &str = "10";
const CHECK_MAX_BYTES: &str = "1048576";

/// The newest full release's tag (GitHub's "latest": not a draft, not a
/// pre-release). The error is a sentence for the row's help.
pub fn fetch_latest(app: App) -> Result<String, String> {
    fetch_release(app).map(|release| release.tag)
}

/// [`fetch_latest`] with the release's notes.
pub fn fetch_release(app: App) -> Result<Release, String> {
    let url = format!(
        "https://api.github.com/repos/{}/releases/latest",
        app.repo()
    );
    let out = Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            CHECK_TIMEOUT_SECS,
            "--max-filesize",
            CHECK_MAX_BYTES,
            "-H",
            "Accept: application/vnd.github+json",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--tlsv1.2",
            "--",
            &url,
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|_| "Couldn't check for updates: curl isn't installed.".to_string())?;
    if !out.status.success() {
        return Err("Couldn't reach GitHub. Check your internet connection.".into());
    }
    Release::parse(&String::from_utf8_lossy(&out.stdout))
        .ok_or_else(|| "Couldn't read the latest release from GitHub.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_and_tags_compare_as_numbers() {
        assert_eq!(version_parts("v6"), Some(vec![6]));
        assert_eq!(version_parts("1.2.0"), Some(vec![1, 2, 0]));
        assert_eq!(version_parts("dev"), None);
        assert_eq!(version_parts("v1.2.0-rc1"), None);
        assert!(is_newer("6.0.0", "v7"));
        assert!(!is_newer("6.0.0", "v6"));
        assert!(is_newer("1.2.0", "v1.10.0"));
        assert!(!is_newer("1.10.0", "v1.9.9"));
        assert!(is_newer("0.4.2", "v0.4.3"));
    }

    #[test]
    fn a_dev_build_or_a_tag_that_is_no_version_is_never_told_to_update() {
        assert!(!is_newer("dev", "v9"));
        assert!(!is_newer("1.0.0", "nightly"));
    }

    #[test]
    fn only_a_plausible_tag_is_taken() {
        assert_eq!(
            latest_tag(r#"{"url":"x","tag_name": "v1.3.0","name":"v1.3.0"}"#),
            Some("v1.3.0".into())
        );
        assert_eq!(latest_tag(r#"{"tag_name":"v6"}"#), Some("v6".into()));
        assert_eq!(latest_tag(r#"{"tag_name":"v1; rm -rf ~"}"#), None);
        assert_eq!(latest_tag(r#"{"tag_name":""}"#), None);
        assert_eq!(latest_tag(r#"{"message":"Not Found"}"#), None);
    }

    #[test]
    fn the_tag_is_read_from_githubs_answer() {
        let body = r#"{
  "url": "https://api.github.com/repos/o/r/releases/1",
  "id": 1,
  "author": {"login": "o", "id": 2},
  "tag_name": "v1.3.0",
  "name": "v1.3.0",
  "draft": false,
  "assets": [{"name": "x.tar.gz", "size": 3}],
  "body": "notes"
}"#;
        assert_eq!(latest_tag(body), Some("v1.3.0".into()));
        assert_eq!(latest_tag("{\"tag_name\"\n:\t\"v2\"}"), Some("v2".into()));
    }

    #[test]
    fn quotes_escaped_in_other_strings_do_not_end_them() {
        assert_eq!(
            latest_tag(r#"{"name":"the \"big\" one","tag_name":"v4","body":"say \"hi\""}"#),
            Some("v4".into())
        );
        assert_eq!(latest_tag(r#"{"tag_name":"v1\"x"}"#), None);
    }

    #[test]
    fn a_tag_name_inside_another_string_is_not_the_tag() {
        assert_eq!(
            latest_tag(r#"{"body":"set \"tag_name\": \"v9\" to release","tag_name":"v2"}"#),
            Some("v2".into())
        );
        assert_eq!(
            latest_tag(r#"{"body":"\"tag_name\": \"v9\""}"#),
            None,
            "and it is not taken when there is no tag"
        );
        assert_eq!(
            latest_tag(r#"{"body":"tag_name: v9","tag_name":"v2"}"#),
            Some("v2".into())
        );
    }

    #[test]
    fn only_the_releases_own_tag_name_counts() {
        assert_eq!(
            latest_tag(r#"{"author":{"tag_name":"v9"},"tag_name":"v2"}"#),
            Some("v2".into())
        );
        assert_eq!(latest_tag(r#"{"author":{"tag_name":"v9"}}"#), None);
        assert_eq!(latest_tag(r#"{"tag_name":"v2","na"#), None, "cut short");
    }

    #[test]
    fn a_tag_that_is_not_a_string_is_no_tag() {
        assert_eq!(latest_tag(r#"{"tag_name":null}"#), None);
        assert_eq!(latest_tag(r#"{"tag_name":6}"#), None);
        assert_eq!(latest_tag(""), None);
        assert_eq!(latest_tag("<html>rate limited</html>"), None);
    }

    #[test]
    fn a_failure_shows_the_commands_last_words() {
        assert_eq!(
            failure_line(
                "downloading\n✗ Checksum verification failed for x.tar.gz\n  Nothing was installed.\n\n"
            ),
            Some("Checksum verification failed for x.tar.gz".into())
        );
        assert_eq!(
            failure_line("✗ Download failed\n"),
            Some("Download failed".into())
        );
        assert_eq!(failure_line("one\nthe end\n"), Some("the end".into()));
        assert_eq!(failure_line("\n \n"), None);
    }

    #[test]
    fn a_failure_line_of_the_limit_is_kept_whole() {
        let line = "x".repeat(FAILURE_LINE_MAX);
        assert_eq!(failure_line(&line), Some(line));
    }

    #[test]
    fn a_longer_failure_line_is_cut_with_an_ellipsis() {
        let line = "é".repeat(FAILURE_LINE_MAX + 1);
        let shown = failure_line(&line).unwrap();
        assert_eq!(shown.chars().count(), FAILURE_LINE_MAX + 1);
        assert!(shown.ends_with("é…"), "{shown}");
    }

    fn available(command: &[&str]) -> Updater {
        let mut updater = Updater::new(App::Search, "6.0.0")
            .with_command(command.iter().copied())
            .with_daily(Daily { path: None });
        updater.status = Status::Available("v7".into());
        updater
    }

    fn settle(updater: &mut Updater) {
        for _ in 0..500 {
            if updater.poll() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("no result");
    }

    #[test]
    fn install_runs_the_command_with_the_tag() {
        let mut updater = available(&["sh", "-c", "test \"$VINO_UPDATE_TAG\" = v7"]);
        updater.install();
        assert_eq!(updater.status(), &Status::Installing("v7".into()));
        settle(&mut updater);
        assert_eq!(updater.status(), &Status::Installed("v7".into()));
    }

    #[test]
    fn a_failed_install_says_why_and_retries_the_same_release() {
        let mut updater = available(&["sh", "-c", "echo '✗ No space left' >&2; exit 1"]);
        updater.install();
        settle(&mut updater);
        assert_eq!(updater.status(), &Status::Failed("No space left".into()));
        updater.command = Some(vec!["true".into()]);
        updater.retry();
        assert_eq!(updater.status(), &Status::Installing("v7".into()));
        settle(&mut updater);
        assert_eq!(updater.status(), &Status::Installed("v7".into()));
    }

    #[test]
    fn a_dev_build_is_told_what_the_release_is_but_never_offered_it() {
        let mut updater = Updater::new(App::AuthFace, "dev").with_command(["true"]);
        updater.status = Status::Development("v7".into());
        updater.install();
        assert_eq!(updater.status(), &Status::Development("v7".into()));
    }

    #[test]
    fn without_a_command_nothing_installs() {
        let mut updater = Updater::new(App::Pop, "1.3.0");
        updater.status = Status::Available("v1.4.0".into());
        assert!(!updater.can_install());
        updater.install();
        assert_eq!(updater.status(), &Status::Available("v1.4.0".into()));
        assert_eq!(
            updater.releases_url(),
            "https://github.com/karanshukla/vinoPop/releases"
        );
    }

    /// A record of its own per test, removed with it.
    struct Record(PathBuf);

    impl Record {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("vino-ui-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            Record(dir)
        }

        fn daily(&self) -> Daily {
            Daily::at(self.0.join("state/update.json"))
        }
    }

    impl Drop for Record {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn release(tag: &str) -> Release {
        Release {
            tag: tag.into(),
            notes: "- a fix".into(),
        }
    }

    fn never() -> Result<Release, String> {
        panic!("went online")
    }

    #[test]
    fn a_tray_asks_once_a_day_and_remembers_the_answer() {
        let record = Record::new("once");
        let daily = record.daily();
        assert!(daily.due());
        assert_eq!(
            daily.look_with("1.0.0", || Ok(release("v2"))),
            Some("v2".into())
        );
        assert!(!daily.due());
        assert_eq!(daily.look_with("1.0.0", never), Some("v2".into()));
        assert_eq!(daily.look_with("2.0.0", never), None, "once it's installed");
    }

    #[test]
    fn a_day_later_or_after_the_clock_went_back_it_is_due_again() {
        let record = Record::new("day");
        let daily = record.daily();
        let day = CHECK_EVERY.as_secs();
        for (checked, due) in [
            (now() - day - 1, true),
            (now() - day + 60, false),
            (now() + 600, true),
        ] {
            assert!(daily.write(&serde_json::json!({ "checked": checked })));
            assert_eq!(daily.due(), due, "{checked}");
        }
    }

    #[test]
    fn a_failed_check_waits_a_day_and_keeps_the_last_answer() {
        let record = Record::new("failed");
        let daily = record.daily();
        daily.write(&serde_json::json!({ "latest": "v2" }));
        assert_eq!(
            daily.look_with("1.0.0", || Err("offline".into())),
            Some("v2".into())
        );
        assert!(!daily.due());
    }

    #[test]
    fn nothing_goes_online_when_the_check_cant_be_remembered() {
        for daily in [Daily { path: None }, Daily::at("/proc/vino/update.json")] {
            assert_eq!(daily.look_with("1.0.0", never), None);
        }
    }

    #[test]
    fn a_release_is_announced_once() {
        let record = Record::new("notice");
        let daily = record.daily();
        assert!(daily.first_notice("v2"));
        assert!(!daily.first_notice("v2"));
        daily.record(Some(&release("v3")));
        assert!(
            !daily.first_notice("v2"),
            "a check keeps what was announced"
        );
        assert!(daily.first_notice("v3"));
        assert!(!Daily { path: None }.first_notice("v3"));
    }

    #[test]
    fn a_broken_or_tampered_record_is_never_checked_and_offers_nothing() {
        let record = Record::new("broken");
        let daily = record.daily();
        for text in ["", "[]", "{\"checked\":\"x\",\"latest\":\"v9; rm\"}"] {
            replace(daily.path.as_deref().unwrap(), text).unwrap();
            assert!(daily.due(), "{text}");
            assert_eq!(daily.known("1.0.0"), None, "{text}");
            assert!(daily.first_notice("v2"), "{text}");
        }
    }

    #[test]
    fn a_dev_build_never_goes_online_by_itself() {
        let record = Record::new("dev");
        assert_eq!(record.daily().look_with("dev", never), None);
        let mut updater = Updater::new(App::Search, "dev").with_daily(record.daily());
        updater.remind(true, true);
        assert_eq!(updater.status(), &Status::Idle);
    }

    /// An updater whose last check, just now, heard of v7.
    fn told(record: &Record) -> Updater {
        record.daily().record(Some(&release("v7")));
        Updater::new(App::Search, "6.0.0")
            .with_command(["true"])
            .with_daily(record.daily())
    }

    #[test]
    fn with_reminders_off_nothing_is_offered_or_installed() {
        let record = Record::new("off");
        let mut updater = told(&record);
        updater.remind(false, true);
        assert_eq!(updater.status(), &Status::Idle);
    }

    #[test]
    fn a_reminder_offers_the_release_and_leaves_the_install_to_the_user() {
        let record = Record::new("remind");
        let mut updater = told(&record);
        updater.remind(true, false);
        assert_eq!(updater.available(), Some("v7"));
        updater.remind(true, false);
        assert!(!updater.busy());
    }

    #[test]
    fn automatic_updates_install_the_release_once() {
        let record = Record::new("auto");
        let mut updater = told(&record);
        updater.remind(true, true);
        assert_eq!(updater.status(), &Status::Installing("v7".into()));
        settle(&mut updater);
        updater.remind(true, true);
        assert_eq!(updater.status(), &Status::Installed("v7".into()));
    }

    #[test]
    fn a_failed_automatic_install_is_shown_and_not_repeated() {
        let record = Record::new("autofail");
        let mut updater = told(&record).with_command(["false"]);
        updater.remind(true, true);
        settle(&mut updater);
        assert!(matches!(updater.status(), Status::Failed(_)));
        updater.remind(true, true);
        assert!(!updater.busy());
    }

    #[test]
    fn a_failed_reminder_says_nothing_but_a_failed_click_does() {
        for (quiet, shown) in [
            (true, Status::Idle),
            (false, Status::Failed("offline".into())),
        ] {
            let mut updater = Updater::new(App::Search, "6.0.0");
            let (tx, rx) = mpsc::channel();
            tx.send(Status::Failed("offline".into())).unwrap();
            updater.pending = Some(rx);
            updater.quiet = quiet;
            assert!(updater.poll());
            assert_eq!(updater.status(), &shown);
        }
    }

    #[test]
    fn a_command_that_asks_for_a_password_waits_for_a_click() {
        let record = Record::new("password");
        let mut updater = told(&record).asking_for_password();
        assert!(!updater.can_install_unasked());
        updater.remind(true, true);
        assert_eq!(updater.available(), Some("v7"));
        updater.install();
        assert!(updater.busy());
        settle(&mut updater);
    }

    #[test]
    fn a_source_build_with_a_releases_upgrade_command_is_left_alone() {
        let record = Record::new("source");
        record.daily().record(Some(&release("v7")));
        let mut updater = Updater::new(App::Search, "dev")
            .with_command(["true"])
            .with_daily(record.daily());
        assert!(!updater.can_install_unasked());
        updater.remind(true, true);
        assert_eq!(updater.status(), &Status::Idle);
    }

    #[test]
    fn a_release_that_would_not_install_is_not_tried_again_by_itself() {
        let record = Record::new("tried");
        told(&record).with_command(["false"]).remind(true, true);
        let mut reopened = told(&record);
        reopened.remind(true, true);
        assert_eq!(reopened.available(), Some("v7"));
    }

    #[test]
    fn the_installer_is_told_when_nobody_clicked() {
        let test = |unasked| {
            let command = ["sh", "-c", "test -n \"$VINO_UPDATE_UNATTENDED\""];
            run_update(&command.map(str::to_owned), "v7", unasked).is_ok()
        };
        assert!(test(true));
        assert!(!test(false));
    }

    #[test]
    fn only_one_install_runs_at_a_time() {
        let record = Record::new("lock");
        let daily = record.daily();
        let held = lock_beside(daily.path.as_deref().unwrap()).unwrap();
        assert!(held.is_some());
        let command = ["true".to_owned()];
        assert!(daily.install_unasked(&command, "v7").is_err());
        drop(held);
        assert_eq!(daily.install_unasked(&command, "v7"), Ok(()));
    }

    #[test]
    fn a_checks_notes_are_kept_for_the_changelog() {
        let record = Record::new("notes");
        let daily = record.daily();
        assert_eq!(daily.changes(), None);
        let found = Release::parse(r#"{"tag_name":"v7","body":"- a fix"}"#).unwrap();
        daily.record(Some(&found));
        let line = crate::notes::Line::Text("a fix".into());
        assert_eq!(daily.changes(), Some(("v7".into(), vec![line])));
        assert_eq!(
            Release::parse(r#"{"tag_name":"v7","body":null}"#)
                .unwrap()
                .notes,
            ""
        );
    }
}
