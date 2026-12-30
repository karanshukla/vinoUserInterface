//! What the desktop asks for: light or dark, less motion, bigger text, and
//! KDE's header colours. Read from the Settings portal and Plasma's config
//! files; whatever doesn't parse is ignored.

use egui::{Color32, Theme};

use super::system::{TEXT, readable};
use super::{Header, Scheme, SystemColours};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
/// A portal that is still starting would otherwise hold the frame for
/// busctl's and gdbus's default 25 s.
const PORTAL_TIMEOUT: &str = "--timeout=1";

/// One value from the portal's Settings, as busctl prints it ("v u 1").
/// Through gdbus where there is no busctl, as in a Flatpak's runtime.
fn read_setting(namespace: &str, key: &str) -> Option<String> {
    let reply = match read_with_busctl(namespace, key) {
        Some(reply) => reply,
        None => from_gdbus(&read_with_gdbus(namespace, key)?),
    };
    (!reply.trim().is_empty()).then_some(reply)
}

fn read_with_busctl(namespace: &str, key: &str) -> Option<String> {
    run(
        "busctl",
        &[
            "--user",
            PORTAL_TIMEOUT,
            "call",
            PORTAL,
            PORTAL_PATH,
            "org.freedesktop.portal.Settings",
            "ReadOne",
            "ss",
            namespace,
            key,
        ],
    )
}

fn read_with_gdbus(namespace: &str, key: &str) -> Option<String> {
    run(
        "gdbus",
        &[
            "call",
            "--session",
            PORTAL_TIMEOUT,
            "--dest",
            PORTAL,
            "--object-path",
            PORTAL_PATH,
            "--method",
            "org.freedesktop.portal.Settings.ReadOne",
            namespace,
            key,
        ],
    )
}

/// `program`'s stdout, or empty when it refused; None when it isn't there.
fn run(program: &str, args: &[&str]) -> Option<String> {
    let output = std::process::Command::new(program)
        .args(args)
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    Some(if output.status.success() {
        String::from_utf8_lossy(&output.stdout).into_owned()
    } else {
        String::new()
    })
}

/// gdbus's "(<uint32 1>,)" with the brackets off, so its value is the last
/// word as in busctl's "v u 1" (pinned by `tests::gdbus_answers_read_as_busctls_do`).
fn from_gdbus(reply: &str) -> String {
    reply
        .trim()
        .trim_start_matches("(<")
        .trim_end_matches(">,)")
        .to_owned()
}

/// Light or dark. winit on Wayland only knows the theme of decorations it
/// draws itself, so egui would fall back to dark on a light desktop: ask the
/// portal instead. `VINO_UI_THEME=light|dark` overrides it, for screenshots
/// on a desktop without a portal.
pub fn desktop_preference() -> Option<Theme> {
    forced_theme().or_else(|| {
        parse_color_scheme(&read_setting("org.freedesktop.appearance", "color-scheme")?)
    })
}

pub(crate) fn forced_theme() -> Option<Theme> {
    match std::env::var("VINO_UI_THEME").as_deref() {
        Ok("light") => Some(Theme::Light),
        Ok("dark") => Some(Theme::Dark),
        _ => None,
    }
}

/// The portal's `color-scheme` for "prefer dark". Anything else is light: 2
/// is "prefer light" and 0 is no preference, which desktops answer for their
/// light default (pinned by `tests::prefer_dark_picks_dark`,
/// `tests::prefer_light_and_no_preference_pick_light`).
const PREFERS_DARK: u32 = 1;

fn parse_color_scheme(reply: &str) -> Option<Theme> {
    let scheme = reply.split_whitespace().last()?.parse::<u32>().ok()?;
    Some(theme_of_scheme(scheme))
}

pub(crate) fn theme_of_scheme(scheme: u32) -> Theme {
    match scheme {
        PREFERS_DARK => Theme::Dark,
        _ => Theme::Light,
    }
}

/// Whether the desktop asks for less motion: GNOME's "Reduce animation", or
/// Plasma's animation speed slid to instant.
pub fn reduced_motion() -> bool {
    read_setting("org.gnome.desktop.interface", "enable-animations")
        .as_deref()
        .is_some_and(animations_off)
        || read_setting("org.kde.kdeglobals.KDE", "AnimationDurationFactor")
            .as_deref()
            .is_some_and(animations_off)
}

/// GNOME's "v b false", or Plasma's duration factor "v d 0" (pinned by
/// `tests::reduced_motion_reads_both_desktops`).
fn animations_off(reply: &str) -> bool {
    match reply.split_whitespace().last() {
        Some("false") => true,
        Some(n) => n.parse::<f64>().is_ok_and(|f| f == 0.0),
        None => false,
    }
}

/// Whether the window follows the desktop's light/dark preference or forces
/// one of its own.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    /// All choices, in UI display order.
    pub const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    /// The lowercase config string (`"system"`, `"light"`, or `"dark"`).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    /// Parses a saved config string; unknown values fall back to [`Self::System`].
    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::System,
        }
    }

    /// The short label shown in a segmented control.
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }

    pub(crate) fn forced(self) -> Option<Theme> {
        match self {
            Self::System => None,
            Self::Light => Some(Theme::Light),
            Self::Dark => Some(Theme::Dark),
        }
    }
}

impl std::fmt::Display for ThemeMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for ThemeMode {
    type Err = std::convert::Infallible;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self::parse(s))
    }
}

fn mode_id() -> egui::Id {
    egui::Id::unique("vino-theme-mode")
}

/// The window's saved light/dark/system mode (default [`ThemeMode::System`]).
pub fn mode(ctx: &egui::Context) -> ThemeMode {
    ctx.data(|data| data.get_temp(mode_id()))
        .unwrap_or_default()
}

/// Sets whether the window follows the desktop's light/dark preference or
/// forces light or dark. Call after [`super::install`], and before
/// [`follow_desktop`] when the setting may have changed in another window.
/// Only a change does anything.
pub fn use_mode(ctx: &egui::Context, next: ThemeMode) {
    if mode(ctx) != next {
        ctx.data_mut(|data| data.insert_temp(mode_id(), next));
        follow_desktop(ctx);
    }
}

/// The effective forced theme: `VINO_UI_THEME` wins over the app setting so
/// screenshots and tests stay deterministic.
pub(crate) fn effective_forced_theme(ctx: &egui::Context) -> Option<Theme> {
    forced_theme().or_else(|| mode(ctx).forced())
}

/// The desktop's theme and motion preference, applied, and its colours when
/// [`super::use_system_colours`] is on. Call again when the window regains
/// focus: all of them may have changed in the background.
pub fn follow_desktop(ctx: &egui::Context) {
    if let Some(theme) = effective_forced_theme(ctx).or_else(desktop_preference) {
        ctx.set_theme(theme);
    }
    super::system::follow_colours(ctx);
    let animation_time = if reduced_motion() {
        0.0
    } else {
        egui::Style::default().animation_time
    };
    ctx.all_styles_mut(|style| style.animation_time = animation_time);
}

/// The range a desktop's text scale is kept to. An app applies it as egui
/// zoom, as Ctrl + does (DESIGN.md, "Text size counts as width").
pub const TEXT_SCALE: std::ops::RangeInclusive<f32> = 1.0..=3.0;

/// The desktop's text scaling, clamped to `TEXT_SCALE`; None when it doesn't
/// say. Plasma has two knobs, a forced font DPI (kcmfontsrc) and the general
/// font's point size (kdeglobals); GNOME answers through the portal, or
/// gsettings when no portal runs.
pub fn desktop_text_scale() -> Option<f32> {
    let factor = if on_kde() {
        let read = |name: &str| read_kde_config(name).unwrap_or_default();
        kde_text_scale(&read("kcmfontsrc"), &read("kdeglobals"))
    } else {
        gnome_text_scale()
    }?;
    Some(factor.clamp(*TEXT_SCALE.start(), *TEXT_SCALE.end()))
}

/// `desktop_text_scale`, or 1 when the desktop doesn't say.
pub fn text_scale() -> f32 {
    desktop_text_scale().unwrap_or(1.0)
}

fn gnome_text_scale() -> Option<f32> {
    if let Some(reply) = read_setting("org.gnome.desktop.interface", "text-scaling-factor") {
        return parse_scale(&reply);
    }
    let output = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "text-scaling-factor"])
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_scale(&String::from_utf8_lossy(&output.stdout))
}

/// The portal's "v d 1.25", or gsettings' "1.25" (pinned by
/// `tests::the_text_scale_reads_the_portal_and_gsettings`).
fn parse_scale(reply: &str) -> Option<f32> {
    let factor = reply.split_whitespace().last()?.parse::<f32>().ok()?;
    (factor.is_finite() && factor > 0.0).then_some(factor)
}

/// The font DPI that is 1x in Qt.
const QT_BASE_DPI: f32 = 96.0;
/// Breeze's default general font, in points: 1x.
const BREEZE_FONT_POINTS: f32 = 10.0;

/// A forced DPI wins over the font's size, as it does in Qt (pinned by
/// `tests::a_forced_dpi_wins_over_the_font_size`,
/// `tests::a_zero_forced_dpi_falls_back_to_the_font_size`).
fn kde_text_scale(kcmfontsrc: &str, kdeglobals: &str) -> Option<f32> {
    let dpi = ini_value(kcmfontsrc, "[General]", "forceFontDPI")
        .and_then(|dpi| dpi.parse::<f32>().ok())
        .filter(|dpi| *dpi > 0.0);
    if let Some(dpi) = dpi {
        return Some(dpi / QT_BASE_DPI);
    }
    kde_font_scale(&ini_value(kdeglobals, "[General]", "font")?)
}

/// The point size from a Qt font string, "Noto Sans,12,-1,5,50,0,0,0,0,0",
/// over Breeze's (pinned by `tests::the_font_scale_is_the_qt_font_strings_point_size`).
fn kde_font_scale(font: &str) -> Option<f32> {
    let points = font
        .trim_matches('"')
        .split(',')
        .nth(1)?
        .trim()
        .parse::<f32>()
        .ok()?;
    (points > 0.0).then_some(points / BREEZE_FONT_POINTS)
}

/// The `key = value` lines of one `[group]` of a KDE config file, trimmed.
fn ini_entries<'a>(file: &'a str, group: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> {
    let mut inside = false;
    file.lines().map(str::trim).filter_map(move |line| {
        if line.starts_with('[') {
            inside = line == group;
            return None;
        }
        if !inside {
            return None;
        }
        let (key, value) = line.split_once('=')?;
        Some((key.trim(), value.trim()))
    })
}

fn ini_value(file: &str, group: &str, key: &str) -> Option<String> {
    ini_entries(file, group)
        .find(|(name, _)| *name == key)
        .map(|(_, value)| value.to_owned())
}

fn on_kde() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .split(':')
        .any(|name| name.eq_ignore_ascii_case("KDE"))
}

/// Plasma's `name` (`kdeglobals`, `kcmfontsrc`), from the first folder
/// that has it.
fn read_kde_config(name: &str) -> Option<String> {
    let sandboxed = std::path::Path::new("/.flatpak-info").exists();
    config_dirs(
        sandboxed,
        std::env::var_os("XDG_CONFIG_HOME"),
        std::env::var_os("HOME"),
    )
    .iter()
    .find_map(|dir| std::fs::read_to_string(dir.join(name)).ok())
}

/// XDG_CONFIG_HOME, else the home's `.config`. In a Flatpak the home's
/// first: XDG_CONFIG_HOME there is the app's own folder, which Plasma never
/// writes to. The sandbox sees the home's only when it is let
/// (`--filesystem=xdg-config/kdeglobals:ro`, or the home) (pinned by
/// `tests::plasmas_config_is_the_homes_first_in_a_flatpak`).
fn config_dirs(
    sandboxed: bool,
    xdg_config: Option<std::ffi::OsString>,
    home: Option<std::ffi::OsString>,
) -> Vec<std::path::PathBuf> {
    let xdg = xdg_config
        .filter(|dir| !dir.is_empty())
        .map(std::path::PathBuf::from);
    let home = home.map(|home| std::path::Path::new(&home).join(".config"));
    match (sandboxed, xdg, home) {
        (true, xdg, home) => home.into_iter().chain(xdg).collect(),
        (false, Some(xdg), _) => vec![xdg],
        (false, None, home) => home.into_iter().collect(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KdeHeader {
    pub active: Header,
    pub inactive: Header,
}

/// Breeze paints the title bar in the colour scheme's Header colours, so a
/// header painted in them runs into it, as Dolphin's toolbar does. KDE only:
/// elsewhere the file means nothing.
pub fn kde_header() -> Option<KdeHeader> {
    if !on_kde() {
        return None;
    }
    parse_kde_header(&read_kde_config("kdeglobals")?)
}

fn parse_kde_header(kdeglobals: &str) -> Option<KdeHeader> {
    let active = header_colours(kdeglobals, "[Colors:Header]")?;
    let inactive = header_colours(kdeglobals, "[Colors:Header][Inactive]").unwrap_or(active);
    Some(KdeHeader { active, inactive })
}

/// Breeze Light's own muted text is 3.2:1 on its title bar, so both texts are
/// darkened or lightened as far as contrast needs (pinned by
/// `tests::a_headers_text_is_made_readable`).
fn header_colours(kdeglobals: &str, group: &str) -> Option<Header> {
    let (mut bg, mut text, mut muted) = (None, None, None);
    for (key, value) in ini_entries(kdeglobals, group) {
        let slot = match key {
            "BackgroundNormal" => &mut bg,
            "ForegroundNormal" => &mut text,
            "ForegroundInactive" => &mut muted,
            _ => continue,
        };
        *slot = parse_rgb(value);
    }
    let bg = bg?;
    Some(Header {
        bg,
        text: readable(text?, &[bg], TEXT),
        muted: readable(muted?, &[bg], TEXT),
    })
}

/// What the desktop says about its colours: Plasma's scheme, else the accent
/// the portal gives, as GNOME's does.
pub(super) fn desktop_colours() -> Option<SystemColours> {
    let scheme = || {
        let read = |name: &str| read_kde_config(name).unwrap_or_default();
        kde_scheme(
            &[read("kdeglobals"), read("kdedefaults/kdeglobals")],
            read_scheme_file,
        )
    };
    let accent = || parse_accent(&read_setting("org.freedesktop.appearance", "accent-color")?);
    on_kde()
        .then(scheme)
        .flatten()
        .map(SystemColours::Scheme)
        .or_else(|| accent().map(SystemColours::Accent))
}

/// The scheme from the first of `configs` that has one, the user's file
/// before the global theme's defaults. Each holds the colours themselves, or
/// only the scheme's name for `named` to find. The user's own accent goes
/// over the scheme's (pinned by
/// `tests::the_scheme_is_the_users_then_the_named_one_then_the_defaults`,
/// `tests::the_users_accent_goes_over_the_schemes`).
fn kde_scheme(configs: &[String], named: impl Fn(&str) -> Option<String>) -> Option<Scheme> {
    let mut scheme = configs.iter().find_map(|config| {
        parse_scheme(config).or_else(|| {
            let name = ini_value(config, "[General]", "ColorScheme")?;
            parse_scheme(&named(&name)?)
        })
    })?;
    if let Some(accent) = configs
        .iter()
        .find_map(|config| ini_colour(config, "[General]", "AccentColor"))
    {
        scheme.accent = accent;
    }
    Some(scheme)
}

/// A whole scheme from `[Colors:…]` groups, as kdeglobals and `.colors` files
/// both have them; None when any of it is missing.
fn parse_scheme(file: &str) -> Option<Scheme> {
    let window = |key| ini_colour(file, "[Colors:Window]", key);
    let background = |group| ini_colour(file, group, "BackgroundNormal");
    Some(Scheme {
        window: window("BackgroundNormal")?,
        view: background("[Colors:View]")?,
        button: background("[Colors:Button]")?,
        text: window("ForegroundNormal")?,
        muted: window("ForegroundInactive")?,
        accent: background("[Colors:Selection]")?,
    })
}

fn ini_colour(file: &str, group: &str, key: &str) -> Option<Color32> {
    parse_rgb(&ini_value(file, group, key)?)
}

/// `name`'s `.colors` file, from the first data folder that has it.
fn read_scheme_file(name: &str) -> Option<String> {
    if name.contains('/') {
        return None;
    }
    let set = |key: &str| std::env::var_os(key).filter(|value| !value.is_empty());
    let home = set("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| Some(std::path::Path::new(&set("HOME")?).join(".local/share")));
    let shared = set("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    home.into_iter()
        .chain(std::env::split_paths(&shared))
        .find_map(|dir| {
            std::fs::read_to_string(dir.join("color-schemes").join(format!("{name}.colors"))).ok()
        })
}

/// The portal's accent, three parts from 0 to 1: busctl's
/// "v (ddd) 0.2 0.5 0.9" or gdbus's "(0.2, 0.5, 0.9)". A part outside that
/// means none is set (pinned by `tests::the_accent_reads_the_portal`).
fn parse_accent(reply: &str) -> Option<Color32> {
    let parts: Vec<f32> = reply
        .split(|c: char| c.is_whitespace() || "(),".contains(c))
        .filter_map(|part| part.parse().ok())
        .collect();
    let [r, g, b] = parts[..] else {
        return None;
    };
    let byte = |part: f32| (part * 255.0).round() as u8;
    [r, g, b]
        .iter()
        .all(|part| (0.0..=1.0).contains(part))
        .then(|| Color32::from_rgb(byte(r), byte(g), byte(b)))
}

fn parse_rgb(value: &str) -> Option<Color32> {
    let mut parts = value.split(',').map(|part| part.trim().parse::<u8>().ok());
    let color = Color32::from_rgb(parts.next()??, parts.next()??, parts.next()??);
    Some(color)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{DARK, header};

    #[test]
    fn prefer_dark_picks_dark() {
        assert_eq!(parse_color_scheme("v u 1\n"), Some(Theme::Dark));
    }

    #[test]
    fn prefer_light_and_no_preference_pick_light() {
        assert_eq!(parse_color_scheme("v u 2\n"), Some(Theme::Light));
        assert_eq!(parse_color_scheme("v u 0\n"), Some(Theme::Light));
    }

    #[test]
    fn no_answer_picks_no_theme() {
        assert_eq!(parse_color_scheme(""), None);
        assert_eq!(parse_color_scheme("garbage"), None);
    }

    #[test]
    fn gdbus_answers_read_as_busctls_do() {
        assert_eq!(
            parse_color_scheme(&from_gdbus("(<uint32 1>,)\n")),
            Some(Theme::Dark)
        );
        assert_eq!(
            parse_color_scheme(&from_gdbus("(<uint32 2>,)\n")),
            Some(Theme::Light)
        );
        assert_eq!(parse_scale(&from_gdbus("(<1.25>,)\n")), Some(1.25));
        assert!(animations_off(&from_gdbus("(<false>,)\n")));
        assert!(!animations_off(&from_gdbus("(<true>,)\n")));
        assert!(animations_off(&from_gdbus("(<0.0>,)\n")));
        assert_eq!(from_gdbus(""), "");
    }

    #[test]
    fn plasmas_config_is_the_homes_first_in_a_flatpak() {
        let dirs = |sandboxed, xdg: Option<&str>| {
            config_dirs(sandboxed, xdg.map(Into::into), Some("/home/u".into()))
        };
        let path = std::path::PathBuf::from;
        assert_eq!(dirs(false, Some("/c")), [path("/c")]);
        assert_eq!(dirs(false, None), [path("/home/u/.config")]);
        assert_eq!(dirs(false, Some("")), [path("/home/u/.config")]);
        let own = "/home/u/.var/app/a.b/config";
        assert_eq!(dirs(true, Some(own)), [path("/home/u/.config"), path(own)]);
    }

    #[test]
    fn the_text_scale_reads_the_portal_and_gsettings() {
        assert_eq!(parse_scale("v d 1.25\n"), Some(1.25));
        assert_eq!(parse_scale("1.5\n"), Some(1.5));
        assert_eq!(parse_scale("v d nan\n"), None);
        assert_eq!(parse_scale(""), None);
    }

    fn kdeglobals_font(points: &str) -> String {
        format!("[General]\nfont=Noto Sans,{points},-1,5,50,0,0,0,0,0\n")
    }

    #[test]
    fn the_font_scale_is_the_qt_font_strings_point_size() {
        assert_eq!(kde_text_scale("", &kdeglobals_font("10")), Some(1.0));
        assert_eq!(kde_text_scale("", &kdeglobals_font("15")), Some(1.5));
        assert_eq!(kde_text_scale("", &kdeglobals_font("0")), None);
        assert_eq!(kde_text_scale("", "[General]\nfont=Noto Sans\n"), None);
    }

    #[test]
    fn a_forced_dpi_wins_over_the_font_size() {
        assert_eq!(
            kde_text_scale("[General]\nforceFontDPI=144\n", &kdeglobals_font("10")),
            Some(1.5)
        );
    }

    #[test]
    fn a_zero_forced_dpi_falls_back_to_the_font_size() {
        assert_eq!(
            kde_text_scale("[General]\nforceFontDPI=0\n", &kdeglobals_font("12")),
            Some(1.2)
        );
    }

    #[test]
    fn reduced_motion_reads_both_desktops() {
        assert!(animations_off("v b false\n"));
        assert!(!animations_off("v b true\n"));
        assert!(animations_off("v d 0\n"));
        assert!(!animations_off("v d 1\n"));
        assert!(!animations_off(""));
    }

    #[test]
    fn a_key_is_read_from_its_own_group_only() {
        let file = "[Other]\nfont=1\n\n[General]\nother=x\n font = 2 \n[Later]\nfont=3\n";
        assert_eq!(ini_value(file, "[General]", "font"), Some("2".into()));
        assert_eq!(ini_value(file, "[Missing]", "font"), None);
        assert_eq!(ini_value(file, "[General]", "missing"), None);
    }

    #[test]
    fn a_group_is_its_whole_name_as_written() {
        let file = "[General][Sub]\nfont=1\n[general]\nfont=2\n[General]\nfont=3\n";
        assert_eq!(ini_value(file, "[General]", "font"), Some("3".into()));
        assert_eq!(ini_value(file, "[General][Sub]", "font"), Some("1".into()));
        assert_eq!(ini_value(file, "[General]", "Font"), None, "keys too");
        assert_eq!(
            ini_value("font=1\n[General]\n", "[General]", "font"),
            None,
            "a key before any group is in none"
        );
        assert_eq!(
            ini_value(
                "[General]\nfont=1\n[Other]\n[General]\ndpi=2\n",
                "[General]",
                "dpi"
            ),
            Some("2".into()),
            "a group written twice is one group"
        );
    }

    #[test]
    fn a_value_is_everything_after_the_first_equals() {
        let file = "[General]\nfont=Noto Sans;10 #x\nmenu = a=b:c \nempty=\nx:y=1\n";
        assert_eq!(
            ini_value(file, "[General]", "font"),
            Some("Noto Sans;10 #x".into()),
            "; and # are part of a value"
        );
        assert_eq!(ini_value(file, "[General]", "menu"), Some("a=b:c".into()));
        assert_eq!(ini_value(file, "[General]", "empty"), Some(String::new()));
        assert_eq!(ini_value(file, "[General]", "x:y"), Some("1".into()));
        assert_eq!(ini_value(file, "[General]", "x"), None);
    }

    #[test]
    fn a_line_that_is_no_entry_is_skipped_and_the_rest_is_read() {
        let file = "[General]\nno entry\n=5\n# note\nfont=1\n[unclosed\nfont=2\n[General]\ndpi=3\n";
        assert_eq!(ini_value(file, "[General]", "font"), Some("1".into()));
        assert_eq!(ini_value(file, "[General]", "dpi"), Some("3".into()));
        assert_eq!(ini_value(file, "[General]", "no entry"), None);
    }

    const KDEGLOBALS: &str = "\
[Colors:Button]
BackgroundNormal=1,1,1

[Colors:Header]
BackgroundNormal=222,224,226
ForegroundInactive=112,125,138
ForegroundNormal=35,38,41

[Colors:Header][Inactive]
BackgroundNormal=239,240,241
ForegroundInactive=112,125,138
ForegroundNormal=35,38,41
";

    #[test]
    fn the_header_colours_come_from_their_own_group() {
        let kde = parse_kde_header(KDEGLOBALS).unwrap();
        assert_eq!(kde.active.bg, Color32::from_rgb(222, 224, 226));
        assert_eq!(kde.active.text, Color32::from_rgb(35, 38, 41));
        assert_eq!(kde.inactive.bg, Color32::from_rgb(239, 240, 241));
    }

    #[test]
    fn a_headers_text_is_made_readable() {
        let kde = parse_kde_header(KDEGLOBALS).unwrap();
        for header in [kde.active, kde.inactive] {
            for text in [header.text, header.muted] {
                assert!(crate::theme::contrast(text, header.bg) >= 4.5, "{header:?}");
            }
        }
    }

    #[test]
    fn a_scheme_without_inactive_colours_reuses_the_active_ones() {
        let only_active = KDEGLOBALS
            .split("[Colors:Header][Inactive]")
            .next()
            .unwrap();
        let kde = parse_kde_header(only_active).unwrap();
        assert_eq!(kde.inactive, kde.active);
    }

    #[test]
    fn no_header_group_means_the_surface_colours() {
        assert_eq!(
            parse_kde_header("[Colors:Button]\nBackgroundNormal=1,1,1\n"),
            None
        );
        assert_eq!(
            parse_kde_header("[Colors:Header]\nBackgroundNormal=oops\n"),
            None
        );
        let ctx = egui::Context::default();
        ctx.set_theme(Theme::Dark);
        assert_eq!(header(&ctx, None, true).bg, DARK.surface);
    }
    fn scheme_file(window: &str) -> String {
        format!(
            "[Colors:Button]\nBackgroundNormal=41,44,48\n\
             [Colors:Selection]\nBackgroundNormal=61,174,233\n\
             [Colors:View]\nBackgroundNormal=20,22,24\n\
             [Colors:Window]\nBackgroundNormal={window}\n\
             ForegroundInactive=161,169,177\nForegroundNormal=252,252,252\n"
        )
    }

    #[test]
    fn a_scheme_is_read_whole_or_not_at_all() {
        assert_eq!(
            parse_scheme(&scheme_file("32,35,38")),
            Some(crate::theme::system_tests::BREEZE_DARK)
        );
        assert_eq!(parse_scheme(&scheme_file("oops")), None);
        assert_eq!(parse_scheme(KDEGLOBALS), None);
    }

    #[test]
    fn the_scheme_is_the_users_then_the_named_one_then_the_defaults() {
        let named = |name: &str| (name == "Mine").then(|| scheme_file("2,2,2"));
        let window = |user: &str, defaults: &str| {
            kde_scheme(&[user.to_owned(), defaults.to_owned()], named).map(|s| s.window.r())
        };
        let (whole, name) = (scheme_file("1,1,1"), "[General]\nColorScheme=Mine\n");
        let defaults = scheme_file("3,3,3");
        assert_eq!(window(&whole, &defaults), Some(1));
        assert_eq!(window(name, &defaults), Some(2));
        assert_eq!(window("", &defaults), Some(3));
        assert_eq!(window("", name), Some(2));
        assert_eq!(window("[General]\nColorScheme=Gone\n", ""), None);
        assert_eq!(window("", ""), None);
    }

    #[test]
    fn the_users_accent_goes_over_the_schemes() {
        let user = "[General]\nAccentColor=233,61,88\n".to_owned();
        let scheme = kde_scheme(&[user, scheme_file("1,1,1")], |_| None).unwrap();
        assert_eq!(scheme.accent, Color32::from_rgb(233, 61, 88));
    }

    #[test]
    fn the_accent_reads_the_portal() {
        let blue = Some(Color32::from_rgb(51, 128, 230));
        assert_eq!(parse_accent("v (ddd) 0.2 0.5 0.9\n"), blue);
        assert_eq!(parse_accent(&from_gdbus("(<(0.2, 0.5, 0.9)>,)\n")), blue);
        assert_eq!(parse_accent("v (ddd) -1 -1 -1\n"), None, "none set");
        assert_eq!(parse_accent("v (ddd) 0.2 0.5\n"), None);
        assert_eq!(parse_accent(""), None);
    }
}
