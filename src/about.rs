//! The About page every app's window ends with: which app and version this
//! is, a link to vinopilot.ca, and the other vinoPilot apps, each with a
//! link to its part of the site. One copy, so the family reads the same
//! from every window and a new app shows up in all of them at once. With
//! [`page_with_updates`], also a row that checks for a newer release and
//! installs it with the app's own command.

use egui::Ui;

use crate::a11y;
use crate::family::{self, App};
use crate::notes::Line;
use crate::update::{Status, Updater};
use crate::widgets::{self, Button, ChipKind, Row, Tone};

/// The page's title, for the app's page list.
pub const TITLE: &str = "About";

/// The About page's body, under the page title the app draws. `version` is
/// the app's own, usually `env!("CARGO_PKG_VERSION")`.
pub fn page(ui: &mut Ui, this: App, version: &str) {
    body(ui, this, version, None);
}

/// [`page`], plus an Updates row under the version: "Check for updates",
/// then "Update to vN" when a newer release is out. This goes online only
/// when it's clicked; [`Updater::remind`] is the daily check. Keep the `Updater` for the window's life; this polls
/// it and keeps repainting while it works.
pub fn page_with_updates(ui: &mut Ui, updater: &mut Updater) {
    let (this, version) = (updater.app(), updater.current().to_owned());
    body(ui, this, &version, Some(updater));
}

fn body(ui: &mut Ui, this: App, version: &str, mut updater: Option<&mut Updater>) {
    let heading = format!("{} {version}", this.name());
    widgets::group(ui, |ui| {
        Row::new(&heading).help(this.blurb()).show(ui, |ui, _| {
            link(ui, family::SITE_LABEL, family::SITE);
        });
        if let Some(updater) = updater.as_deref_mut() {
            update_row(ui, updater);
        }
    });
    if let Some(updater) = updater {
        changelog(ui, updater);
    }
    widgets::group_label(ui, "Other vinoPilot apps");
    widgets::group(ui, |ui| {
        for app in this.others() {
            Row::new(app.name()).help(app.blurb()).show(ui, |ui, _| {
                let learn = link(ui, "Learn more", app.page());
                a11y::for_what(learn, app.name());
            });
        }
    });
}

fn update_row(ui: &mut Ui, updater: &mut Updater) {
    updater.poll();
    if updater.busy() {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(200));
    }
    let name = updater.app().name();
    let status = updater.status().clone();
    let (help, tone) = match &status {
        Status::Idle => (String::new(), Tone::Neutral),
        Status::Checking => ("Checking for updates…".to_owned(), Tone::Neutral),
        Status::UpToDate => ("Up to date.".to_owned(), Tone::Neutral),
        Status::Development(tag) => (
            format!("Development build. Latest release: {tag}."),
            Tone::Neutral,
        ),
        Status::Available(_) if updater.can_install() => (String::new(), Tone::Neutral),
        Status::Available(tag) => (format!("{tag} is available."), Tone::Neutral),
        Status::Installing(tag) => (format!("Installing {tag}…"), Tone::Neutral),
        Status::Installed(tag) => (format!("Restart {name} to use {tag}."), Tone::Neutral),
        Status::Failed(why) => (why.clone(), Tone::Error),
    };
    Row::new("Updates")
        .help(&help)
        .tone(tone)
        .live_help(true)
        .show(ui, |ui, _| match &status {
            Status::Idle => {
                if ui
                    .add(Button::secondary("Check for updates").small())
                    .clicked()
                {
                    updater.check();
                }
            }
            Status::UpToDate | Status::Development(_) => {
                if ui.add(Button::secondary("Check again").small()).clicked() {
                    updater.check();
                }
            }
            Status::Checking | Status::Installing(_) => {
                widgets::spinner(ui);
            }
            Status::Available(tag) if updater.can_install() => {
                if ui
                    .add(Button::primary(format!("Update to {tag}")).small())
                    .clicked()
                {
                    updater.install();
                }
            }
            Status::Available(tag) => {
                link(
                    ui,
                    "Open release page",
                    &format!("{}/tag/{tag}", updater.releases_url()),
                );
            }
            Status::Installed(_) => {
                let chip = widgets::chip(ui, ChipKind::Ok, "Updated");
                a11y::live(&chip);
            }
            Status::Failed(_) => {
                if ui.add(Button::secondary("Try again").small()).clicked() {
                    updater.retry();
                }
            }
        });
}

/// [`Updater::remind`] for a window, each frame and on every page: takes the
/// answer and repaints for it too, so a newer release shows on the About nav
/// item without a visit to the page.
pub fn remind(ctx: &egui::Context, updater: &mut Updater, reminders: bool, install: bool) {
    updater.remind(reminders, install);
    if updater.poll() {
        ctx.request_repaint();
    }
    if updater.busy() {
        ctx.request_repaint_after(std::time::Duration::from_millis(200));
    }
}

const REMIND_LABEL: &str = "Remind me about updates";
const INSTALL_LABEL: &str = "Install updates automatically";

/// The settings page's Updates group: `reminders`, off by default, and under
/// it `install`, where `updater` can install a release with nobody there.
/// True when either was flipped, for the app to save them; then pass both to
/// [`Updater::remind`]. A source build has no updates to offer, and says so.
pub fn updates_group(
    ui: &mut Ui,
    updater: &Updater,
    reminders: &mut bool,
    install: &mut bool,
) -> bool {
    let mut changed = false;
    widgets::group_label(ui, "Updates");
    widgets::group(ui, |ui| {
        if !updater.is_release() {
            Row::new(REMIND_LABEL)
                .help("Not available in a build from source.")
                .show(ui, |ui, _| {
                    ui.add_enabled_ui(false, |ui| {
                        widgets::switch(ui, &mut false, REMIND_LABEL);
                    });
                });
            return;
        }
        Row::new(REMIND_LABEL)
            .help("Checks GitHub once a day.")
            .show(ui, |ui, _| {
                changed |= widgets::switch(ui, reminders, REMIND_LABEL).changed();
            });
        if *reminders && updater.can_install_unasked() {
            Row::new(INSTALL_LABEL)
                .help("Installs a new version when it finds one.")
                .show(ui, |ui, _| {
                    changed |= widgets::switch(ui, install, INSTALL_LABEL).changed();
                });
        }
    });
    changed
}

/// What changed in the last release heard of, folded shut.
fn changelog(ui: &mut Ui, updater: &Updater) {
    let Some((tag, lines)) = updater.changes() else {
        return;
    };
    widgets::disclosure(ui, "changelog", &format!("What's new in {tag}"), |ui| {
        for line in &lines {
            match line {
                Line::Heading(text) => widgets::group_label(ui, text),
                Line::Text(text) => ui.add(egui::Label::new(text).wrap()),
            };
        }
        ui.add_space(4.0);
        let url = format!("{}/tag/{tag}", updater.releases_url());
        link(ui, "Open release page", &url);
    });
}

/// A small secondary button that opens `url` in the browser.
fn link(ui: &mut Ui, text: &str, url: &str) -> egui::Response {
    let response = ui.add(Button::secondary(text).small()).on_hover_text(url);
    if response.clicked()
        && let Err(err) = family::open(url)
    {
        eprintln!("[vino-ui] couldn't open {url}: {err}");
    }
    response
}
