//! Every control the crate draws, audited the way a screen reader and a
//! keyboard meet it: through the AccessKit tree egui hands the platform.

use egui::accesskit::{Action, Role};
use egui::{Theme, Ui};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use vino_user_interface::update::{Status, Updater};
use vino_user_interface::widgets::{self, NARROW};
use vino_user_interface::{
    App, Button, ButtonKind, ChipKind, Icon, Row, Slider, TextField, Tile, Tone, a11y, about, theme,
};

#[derive(Clone, Copy, PartialEq)]
enum Device {
    Npu,
    Gpu,
    Cpu,
}

struct State {
    styled: bool,
    theme: Theme,
    on: bool,
    minutes: u32,
    threshold: f32,
    device: Device,
    images: bool,
    folder: String,
    query: String,
    model: &'static str,
    page: usize,
    keep: bool,
    picked: usize,
    note: String,
    muted: bool,
    updater: Updater,
    reminders: bool,
    auto_update: bool,
}

fn gallery(ui: &mut Ui, state: &mut State) {
    if !state.styled {
        theme::apply(ui.ctx());
        ui.ctx().set_theme(state.theme);
        state.styled = true;
        ui.ctx().request_repaint();
        return;
    }
    let header = theme::header(ui.ctx(), None, true);
    ui.horizontal(|ui| {
        a11y::tab_list(ui, "Pages");
        for (i, name) in ["General", "Models"].into_iter().enumerate() {
            if widgets::tab(ui, name, state.page == i, true, header).clicked() {
                state.page = i;
            }
        }
    });
    widgets::page_scroll(ui, "Settings", widgets::CONTENT_MAX, |ui| {
        let title = widgets::title(ui, "Settings");
        a11y::heading(&title, "Settings", 1);
        widgets::search_field(ui, &mut state.query, "Search files", "Search", 300.0);
        widgets::group_label(ui, "What to index");
        widgets::group(ui, |ui| {
            Row::new("Images")
                .help("By what's in them.")
                .show(ui, |ui, _| {
                    widgets::switch(ui, &mut state.on, "Index images");
                });
            Row::new("Unload after").show(ui, |ui, named| {
                named(ui.add(egui::DragValue::new(&mut state.minutes)));
            });
            Row::new("Threshold").show(ui, |ui, named| {
                widgets::slider(ui, named, &mut state.threshold, 0.0..=100.0, " %");
            });
            Row::new("Device").show(ui, |ui, _| {
                widgets::segmented(
                    ui,
                    "Device",
                    &mut state.device,
                    &[
                        (Device::Npu, "NPU"),
                        (Device::Gpu, "GPU"),
                        (Device::Cpu, "CPU"),
                    ],
                );
            });
            Row::new("Folder").show(ui, |ui, named| {
                named(ui.add(widgets::field(&mut state.folder, "~/Pictures", 180.0)));
            });
            Row::new("Model").show(ui, |ui, named| {
                let picked =
                    widgets::combo(ui, "model", state.model.to_owned(), 160.0).show_ui(ui, |ui| {
                        for model in ["Small", "Large"] {
                            ui.selectable_value(&mut state.model, model, model);
                        }
                    });
                named(picked.response);
            });
            Row::new("Download").show(ui, |ui, _| {
                ui.add(Button::secondary("Verify"));
                widgets::chip(ui, ChipKind::Ok, "Downloaded, 1.7 GB");
            });
        });
        ui.horizontal_wrapped(|ui| {
            widgets::toggle_chip(ui, &mut state.images, "Images", Some(8));
            ui.add(Button::primary("Save"));
            ui.add(Button::tonal("Update"));
            widgets::split_button(
                ui,
                Button::tonal("Install").small(),
                "Install options",
                |ui| {
                    let _ = ui.button("Install from source");
                },
            );
            ui.add(Button::ghost("Cancel").small());
            ui.add(Button::destructive("Delete index").icon(Icon::Cleanup));
            widgets::copy_button(ui, "vinosearch --status", "Copy command");
            let remove = widgets::icon_button(ui, ButtonKind::Ghost, Icon::Excluded, "Remove");
            a11y::for_what(remove, "~/Downloads");
        });
        widgets::button_group(
            ui,
            "Filter",
            &mut state.page,
            &[(0, "All"), (1, "Installed")],
        );
        widgets::checkbox(ui, &mut state.keep, "Keep the original");
        widgets::radio_group(
            ui,
            "History",
            &mut state.page,
            &[(0, "Everything"), (1, "The last week")],
        );
        TextField::new(&mut state.note)
            .name("Notes")
            .rows(3)
            .error(Some("Notes can't be empty."))
            .show(ui);
        ui.horizontal_wrapped(|ui| {
            for (i, name) in ["Dawn", "Dusk"].into_iter().enumerate() {
                let tile = Tile::new(egui::vec2(72.0, 44.0), name).selected(state.picked == i);
                if tile.show(ui, |_, _, _| {}).clicked() {
                    state.picked = i;
                }
            }
            widgets::swatch(ui, egui::Color32::RED, false, "Red");
            let muted = &mut state.muted;
            widgets::toggle_button(ui, muted, ButtonKind::Ghost, Icon::Excluded, "Mute");
            let volume = Slider::new(&mut state.threshold, 0.0..=100.0);
            ui.add(volume.name("Volume").number(false).width(120.0));
            widgets::expander(ui, false, "Blur");
        });
        widgets::card(ui, |ui| ui.add(Button::primary("Open").large()));
        widgets::loader(ui, 40.0);
        widgets::disclosure(ui, "advanced", "Advanced", |ui| {
            widgets::small(ui, "Secondary options.");
        });
        widgets::banner(
            ui,
            Tone::Warn,
            "The vision model isn't downloaded yet.",
            |ui| {
                ui.add(Button::primary("Download").small());
            },
        );
        widgets::notice(ui, Tone::Error, "Indexing stopped.");
        widgets::nav_item(
            ui,
            Icon::Cleanup,
            "Cleanup",
            "Cleanup (beta)",
            false,
            Some("Beta"),
        );
        about::updates_group(
            ui,
            &state.updater,
            &mut state.reminders,
            &mut state.auto_update,
        );
        about::page_with_updates(ui, &mut state.updater);
    });
}

fn harness(theme: Theme, width: f32) -> Harness<'static, State> {
    Harness::builder()
        .with_size((width, 1200.0))
        .build_ui_state(
            gallery,
            State {
                styled: false,
                theme,
                on: false,
                minutes: 15,
                threshold: 50.0,
                device: Device::Npu,
                images: true,
                folder: String::new(),
                query: String::new(),
                model: "Small",
                page: 0,
                keep: false,
                picked: 0,
                note: String::new(),
                muted: false,
                updater: Updater::new(App::Search, "1.0.0")
                    .with_command(["true"])
                    .showing(Status::Available("v2".into())),
                reminders: true,
                auto_update: false,
            },
        )
}

/// Each theme at a wide and a narrow width, where rows stack.
fn each_case(check: impl Fn(&mut Harness<'static, State>, &str)) {
    for theme in [Theme::Dark, Theme::Light] {
        for width in [820.0, NARROW - 60.0] {
            let mut h = harness(theme, width);
            h.run();
            check(&mut h, &format!("{theme:?} at {width}"));
        }
    }
}

/// What a focusable node is, in a form a failure can print. The gallery
/// names no two controls of a role alike, so role and name pick one out.
struct Stop {
    role: Role,
    name: String,
    rect: egui::Rect,
}

fn focus_stops(h: &Harness<'static, State>) -> Vec<Stop> {
    h.root()
        .children_recursive()
        .filter(|n| {
            let node = n.accesskit_node();
            node.data().supports_action(Action::Focus) && !node.is_hidden()
        })
        .map(|n| {
            let node = n.accesskit_node();
            Stop {
                role: node.role(),
                name: node.label().unwrap_or_default(),
                rect: n.rect(),
            }
        })
        .collect()
}

/// WCAG 4.1.2: a control says what it is and what it is called.
#[test]
fn every_control_has_a_role_and_a_name() {
    each_case(|h, case| {
        let stops = focus_stops(h);
        assert!(stops.len() >= 15, "{case}: the gallery lost its controls");
        for stop in stops {
            assert!(
                !matches!(stop.role, Role::Unknown | Role::GenericContainer),
                "{case}: {:?} {:?} has no role",
                stop.name,
                stop.role
            );
            assert!(
                !stop.name.trim().is_empty(),
                "{case}: a {:?} has no name",
                stop.role
            );
        }
    });
}

/// WCAG 2.5.8: a target is at least 24 by 24, or a 24 px circle on its
/// centre touches no other target.
#[test]
fn every_control_is_big_enough_to_hit() {
    each_case(|h, case| {
        let stops = focus_stops(h);
        let mut small = Vec::new();
        for stop in &stops {
            // The scroll bar is 10 wide by design and has the wheel and keys besides.
            if stop.role == Role::ScrollBar || stop.rect.width().min(stop.rect.height()) >= 24.0 {
                continue;
            }
            let centre = stop.rect.center();
            let crowded = stops
                .iter()
                .filter(|other| !std::ptr::eq(*other, stop))
                .find(|other| other.rect.distance_to_pos(centre) < 12.0);
            if let Some(other) = crowded {
                small.push(format!(
                    "{:?} {:?} is {} x {} and {:?} {:?} is within 12 px of its centre",
                    stop.role,
                    stop.name,
                    stop.rect.width(),
                    stop.rect.height(),
                    other.role,
                    other.name
                ));
            }
        }
        assert!(small.is_empty(), "{case}:\n{}", small.join("\n"));
    });
}

/// WCAG 2.1.1 and 2.1.2: Tab reaches every control, and gets out of each one.
#[test]
fn tab_reaches_every_control() {
    each_case(|h, case| {
        let stops = focus_stops(h);
        let mut reached = Vec::new();
        for _ in 0..stops.len() * 2 {
            h.key_press(egui::Key::Tab);
            h.run();
            let focused = h
                .root()
                .children_recursive()
                .find(|n| n.accesskit_node().is_focused())
                .map(|n| {
                    let node = n.accesskit_node();
                    (node.role(), node.label().unwrap_or_default())
                });
            if let Some(focused) = focused
                && !reached.contains(&focused)
            {
                reached.push(focused);
            }
        }
        for stop in &stops {
            assert!(
                reached.contains(&(stop.role, stop.name.clone())),
                "{case}: Tab never reaches {:?} {:?}",
                stop.role,
                stop.name
            );
        }
    });
}

/// Names a screen reader lists by: headings, tabs and the live notice.
#[test]
fn structure_is_announced() {
    each_case(|h, case| {
        h.get_by_role_and_label(Role::Heading, "Settings");
        h.get_by_role_and_label(Role::Heading, "What to index");
        let tabs = h.get_by_role_and_label(Role::TabList, "Pages");
        assert_eq!(tabs.children().count(), 2, "{case}: two tabs in the list");
        let general = h.get_by_role_and_label(Role::Tab, "General");
        assert_eq!(general.accesskit_node().is_selected(), Some(true), "{case}");
        h.get_by_role_and_label(Role::Button, "Remove ~/Downloads");
        let notice = h.get_by_label("Indexing stopped.");
        assert_eq!(
            notice.accesskit_node().data().live(),
            Some(egui::accesskit::Live::Assertive),
            "{case}: the notice is read out at once"
        );
    });
}

/// Each state of the About page's update row offers its one control, named.
#[test]
fn the_update_row_offers_the_next_step() {
    let cases: [(Status, bool, Option<&str>); 9] = [
        (Status::Development("v2".into()), true, Some("Check again")),
        (Status::Idle, true, Some("Check for updates")),
        (Status::Checking, true, None),
        (Status::UpToDate, true, Some("Check again")),
        (Status::Available("v2".into()), true, Some("Update to v2")),
        (
            Status::Available("v2".into()),
            false,
            Some("Open release page"),
        ),
        (Status::Installing("v2".into()), true, None),
        (Status::Installed("v2".into()), true, None),
        (
            Status::Failed("Couldn't reach GitHub to check.".into()),
            true,
            Some("Try again"),
        ),
    ];
    for (status, installs, button) in cases {
        let mut updater = Updater::new(App::Search, "1.0.0").showing(status.clone());
        if installs {
            updater = updater.with_command(["true"]);
        }
        let mut h = Harness::builder().with_size((820.0, 600.0)).build_ui_state(
            |ui, u: &mut (bool, Updater)| {
                if !u.0 {
                    theme::apply(ui.ctx());
                    u.0 = true;
                    ui.ctx().request_repaint();
                    return;
                }
                about::page_with_updates(ui, &mut u.1);
            },
            (false, updater),
        );
        h.run_steps(3);
        let buttons: Vec<String> = h
            .root()
            .children_recursive()
            .filter(|n| n.accesskit_node().role() == Role::Button)
            .filter_map(|n| n.accesskit_node().label())
            .collect();
        if let Some(button) = button {
            assert!(
                buttons.iter().any(|b| b == button),
                "{status:?}: {buttons:?}"
            );
        }
        for unwanted in ["Check for updates", "Check again", "Try again"] {
            if Some(unwanted) != button {
                assert!(
                    !buttons.iter().any(|b| b == unwanted),
                    "{status:?} offers {unwanted}: {buttons:?}"
                );
            }
        }
    }
}

/// Installing by itself is offered only with reminders on, where it needs
/// nobody there; a source build is offered neither.
#[test]
fn automatic_updates_are_offered_only_where_they_can_run() {
    let release = || Updater::new(App::Search, "1.0.0").with_command(["true"]);
    let cases: [(&str, Updater, bool, &[bool]); 5] = [
        ("off", release(), false, &[true]),
        ("on", release(), true, &[true, true]),
        (
            "no command",
            Updater::new(App::Search, "1.0.0"),
            true,
            &[true],
        ),
        ("password", release().asking_for_password(), true, &[true]),
        (
            "source build",
            Updater::new(App::Search, "dev").with_command(["true"]),
            true,
            &[false],
        ),
    ];
    for (case, updater, reminders, enabled) in cases {
        let mut h = Harness::builder().with_size((820.0, 400.0)).build_ui_state(
            |ui, s: &mut (bool, bool, bool)| {
                if !s.0 {
                    theme::apply(ui.ctx());
                    s.0 = true;
                    ui.ctx().request_repaint();
                    return;
                }
                about::updates_group(ui, &updater, &mut s.1, &mut s.2);
            },
            (false, reminders, false),
        );
        h.run_steps(3);
        let found: Vec<bool> = h
            .root()
            .children_recursive()
            .filter(|n| n.accesskit_node().role() == Role::Switch)
            .map(|n| !n.accesskit_node().is_disabled())
            .collect();
        assert_eq!(found, enabled, "{case}");
    }
}
