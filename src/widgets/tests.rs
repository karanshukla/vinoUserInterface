use super::*;
use crate::Icon;
use egui::accesskit::Toggled;
use egui::{Role, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

/// What kittest puts round the app on each side.
const KITTEST_MARGIN: f32 = 8.0;

/// A field too wide to share a row narrower than `NARROW` with its label.
const FITS_ONLY_A_NARROW_ROW: f32 = 300.0;

/// A harness `width` wide inside kittest's margin.
fn outer(width: f32) -> f32 {
    width + 2.0 * KITTEST_MARGIN
}

/// Installs the theme on the first frame, which then draws nothing else:
/// true when the caller should return.
fn styling_first_frame(ui: &Ui, styled: &mut bool) -> bool {
    if *styled {
        return false;
    }
    theme::apply(ui.ctx());
    *styled = true;
    ui.ctx().request_repaint();
    true
}

/// A row's width, padding to padding, from its label's and control's rects.
fn row_width(label: egui::Rect, control: egui::Rect) -> f32 {
    control.max.x - label.min.x + 2.0 * ROW_PADDING.x
}

#[derive(Clone, Copy, PartialEq)]
enum Device {
    Npu,
    Gpu,
    Cpu,
}

struct State {
    styled: bool,
    on: bool,
    minutes: u32,
    device: Device,
    images: bool,
    clicks: u32,
}

fn harness(width: f32) -> Harness<'static, State> {
    Harness::builder().with_size((width, 600.0)).build_ui_state(
        |ui, state: &mut State| {
            if styling_first_frame(ui, &mut state.styled) {
                return;
            }
            group_label(ui, "What to index");
            group(ui, |ui| {
                Row::new("Images")
                    .help("By what's in them.")
                    .show(ui, |ui, _| {
                        switch(ui, &mut state.on, "Index images");
                    });
                Row::new("Unload after")
                    .help("0 keeps it loaded.")
                    .show(ui, |ui, named| {
                        named(ui.add(egui::DragValue::new(&mut state.minutes)));
                    });
                Row::new("Device").show(ui, |ui, _| {
                    segmented(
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
                Row::new("Download")
                    .help("Checked against pinned sha256s.")
                    .show(ui, |ui, _| {
                        if ui.add(Button::secondary("Verify")).clicked() {
                            state.clicks += 1;
                        }
                        chip(ui, ChipKind::Ok, "Downloaded, 1.7 GB");
                    });
            });
            toggle_chip(ui, &mut state.images, "Images", Some(8));
            banner(
                ui,
                Tone::Warn,
                "The vision model isn't downloaded yet.",
                |ui| {
                    ui.add(Button::primary("Download").small());
                },
            );
            nav_item(
                ui,
                Icon::Cleanup,
                "Cleanup",
                "Cleanup (beta)",
                false,
                Some("Beta"),
            );
        },
        State {
            styled: false,
            on: false,
            minutes: 15,
            device: Device::Npu,
            images: true,
            clicks: 0,
        },
    )
}

/// A status is still: a busy chip asks for no frames of its own, so
/// `run` settles. It read as its text before and still does.
#[test]
#[allow(deprecated)]
fn a_busy_status_is_words_that_stand_still() {
    let mut h = Harness::builder().with_size((400.0, 100.0)).build_ui_state(
        |ui, styled: &mut bool| {
            if styling_first_frame(ui, styled) {
                return;
            }
            chip_busy(ui, ChipKind::Neutral, "Checking…");
        },
        false,
    );
    h.run();
    h.get_by_role_and_label(Role::Label, "Checking…");
}

#[test]
fn a_switch_is_a_named_switch_that_flips_from_the_keyboard() {
    let mut h = harness(820.0);
    h.run();
    let switch = h.get_by_role_and_label(Role::Switch, "Index images");
    assert_eq!(switch.accesskit_node().toggled(), Some(Toggled::False));
    switch.focus();
    h.run();
    h.key_press(egui::Key::Space);
    h.run();
    assert!(h.state().on);
    let switch = h.get_by_role_and_label(Role::Switch, "Index images");
    assert_eq!(switch.accesskit_node().toggled(), Some(Toggled::True));
    switch.click();
    h.run();
    assert!(!h.state().on);
}

#[test]
fn a_segmented_control_is_a_radio_group_that_arrows_move() {
    let mut h = harness(820.0);
    h.run();
    h.get_by_role_and_label(Role::RadioGroup, "Device");
    let gpu = h.get_by_role_and_label(Role::RadioButton, "GPU");
    assert_eq!(gpu.accesskit_node().toggled(), Some(Toggled::False));
    gpu.click();
    h.run();
    assert!(h.state().device == Device::Gpu);
    h.get_by_role_and_label(Role::RadioButton, "GPU").focus();
    h.run();
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert!(h.state().device == Device::Cpu);
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert!(
        h.state().device == Device::Npu,
        "a second press wraps round"
    );
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert!(
        h.state().device == Device::Gpu,
        "and a third moves on from there"
    );
    h.key_press(egui::Key::ArrowLeft);
    h.run();
    assert!(h.state().device == Device::Npu, "Left goes back");
}

#[test]
fn a_control_passed_through_named_takes_the_rows_title() {
    let mut h = harness(820.0);
    h.run();
    h.get_by_role_and_label(Role::SpinButton, "Unload after");
}

#[test]
fn buttons_chips_tags_and_banners_read_as_their_text() {
    let mut h = harness(820.0);
    h.run();
    h.get_by_role_and_label(Role::Button, "Verify").click();
    h.run();
    assert_eq!(h.state().clicks, 1);
    h.get_by_label("Downloaded, 1.7 GB");
    h.get_by_label("The vision model isn't downloaded yet.");
    h.get_by_role_and_label(Role::Button, "Download");
    h.get_by_role_and_label(Role::Heading, "What to index");
    let chip = h.get_by_role_and_label(Role::CheckBox, "Images (8)");
    assert_eq!(chip.accesskit_node().toggled(), Some(Toggled::True));
    chip.click();
    h.run();
    assert!(!h.state().images);
    let tab = h.get_by_role_and_label(Role::Tab, "Cleanup (beta)");
    assert_eq!(tab.accesskit_node().is_selected(), Some(false));
}

/// Stacked under its label, a row's controls stay in the order they
/// have beside it: the first added is the rightmost either way.
#[test]
fn a_stacked_row_keeps_the_order_it_has_beside_the_label() {
    for width in [820.0, 380.0] {
        let mut h = harness(width);
        h.run_steps(4);
        let verify = h.get_by_role_and_label(Role::Button, "Verify").rect();
        let chip = h.get_by_label("Downloaded, 1.7 GB").rect();
        assert!(
            chip.max.x <= verify.min.x,
            "{width}: the status sits left of the button it was added after"
        );
        let title = h.get_by_role_and_label(Role::Label, "Download").rect();
        if width < NARROW {
            assert!(verify.min.y >= title.max.y, "{width}: stacked");
            assert!(
                (chip.min.x - title.min.x).abs() < 1.0,
                "{width}: the leftmost control starts on the label's column"
            );
        }
    }
}

/// An icon-only button is a square the height of a button.
#[test]
fn an_icon_only_button_is_square() {
    let mut h = Harness::builder().with_size((200.0, 100.0)).build_ui_state(
        |ui, styled: &mut bool| {
            if styling_first_frame(ui, styled) {
                return;
            }
            icon_button(ui, ButtonKind::Secondary, Icon::Refresh, "Refresh");
            ui.add(Button::secondary("Refresh all").icon(Icon::Refresh));
        },
        false,
    );
    h.run();
    let square = h.get_by_role_and_label(Role::Button, "Refresh").rect();
    assert_eq!(square.size(), vec2(CONTROL_HEIGHT, CONTROL_HEIGHT));
}

/// `SIDEBAR_FROM` is the narrowest window where a sidebar, the page inset
/// and the page scroll leave a row `NARROW` wide: a control too wide to
/// share a narrower row with its label still sits beside it there.
#[test]
fn the_sidebar_breakpoint_leaves_a_row_exactly_narrow() {
    let mut h = Harness::builder()
        .with_size((outer(SIDEBAR_FROM), 400.0))
        .build_ui_state(
            |ui, (styled, text): &mut (bool, String)| {
                if styling_first_frame(ui, styled) {
                    return;
                }
                let p = palette(ui);
                egui::Panel::left("pages")
                    .resizable(false)
                    .show_separator_line(false)
                    .exact_size(SIDEBAR_WIDTH)
                    .frame(sidebar_frame(p))
                    .show(ui, |ui| {
                        nav_item(ui, Icon::Settings, "General", "General", true, None);
                    });
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE.inner_margin(egui::Margin {
                        left: PAGE_INSET as i8,
                        right: 0,
                        top: 0,
                        bottom: 0,
                    }))
                    .show(ui, |ui| {
                        page_scroll(ui, "General", CONTENT_MAX, |ui| {
                            group(ui, |ui| {
                                Row::new("Folder").show(ui, |ui, named| {
                                    named(ui.add(field(text, "", FITS_ONLY_A_NARROW_ROW)));
                                });
                            });
                        });
                    });
            },
            (false, String::new()),
        );
    h.run_steps(4);
    let label = h.get_by_role_and_label(Role::Label, "Folder").rect();
    let field = h.get_by_role_and_label(Role::TextInput, "Folder").rect();
    assert!(
        (field.center().y - label.center().y).abs() < 1.0,
        "the field sits beside its label at SIDEBAR_FROM"
    );
    assert_eq!(row_width(label, field), NARROW);
}

#[test]
fn rows_name_their_controls_at_both_widths() {
    for width in [820.0, 380.0] {
        let mut h = harness(width);
        h.run();
        let switch = h.get_by_role_and_label(Role::Switch, "Index images");
        assert!(
            switch.rect().max.x <= width + 0.5,
            "{width}: the switch is inside the window"
        );
        let verify = h.get_by_role_and_label(Role::Button, "Verify");
        let title = h.get_by_role_and_label(Role::Label, "Download");
        if width >= NARROW {
            assert!(
                (verify.rect().center().y - title.rect().center().y).abs() < 14.0,
                "{width}: the control sits beside its label"
            );
        } else {
            assert!(
                verify.rect().min.y >= title.rect().max.y,
                "{width}: the control sits under its label"
            );
        }
    }
}

/// The rule `a_narrow_row_keeps_a_control_that_leaves_the_label_its_minimum`
/// keeps, for the smallest control there is.
#[test]
fn a_switch_stays_beside_its_label_at_any_width() {
    for width in [820.0, 380.0] {
        let mut h = harness(width);
        h.run();
        let switch = h.get_by_role_and_label(Role::Switch, "Index images");
        let images = h.get_by_role_and_label(Role::Label, "Images");
        assert!(
            (switch.rect().center().y - images.rect().bottom()).abs() < 24.0
                && switch.rect().min.x > images.rect().max.x,
            "{width}: the switch sits beside its label"
        );
    }
}

/// The sidebar and the page inset grow with the window, but never so
/// fast that the page itself gets narrower as the window widens.
#[test]
fn the_sidebar_and_inset_grow_without_shrinking_the_page() {
    assert_eq!(sidebar_width(SIDEBAR_FROM), SIDEBAR_WIDTH);
    assert_eq!(page_inset(SIDEBAR_FROM), PAGE_INSET);
    assert_eq!(sidebar_width(FLUID_TO), SIDEBAR_MAX);
    assert_eq!(page_inset(FLUID_TO), PAGE_INSET_MAX);
    assert_eq!(sidebar_width(4000.0), SIDEBAR_MAX);
    let page = |w: f32| w - sidebar_width(w) - page_inset(w);
    let mut last = page(SIDEBAR_FROM);
    let mut w = SIDEBAR_FROM;
    while w < 2400.0 {
        w += 1.0;
        assert!(page(w) >= last, "{w}: the page doesn't shrink");
        last = page(w);
    }
}

fn two_groups(width: f32, zoom: f32) -> Harness<'static, (bool, String, String)> {
    Harness::builder()
        .with_size((outer(width), 600.0))
        .build_ui_state(
            move |ui, (styled, a, b): &mut (bool, String, String)| {
                if styling_first_frame(ui, styled) {
                    ui.ctx().set_zoom_factor(zoom);
                    return;
                }
                columns(ui, |ui, column| {
                    let (label, text) = match column {
                        Column::Left => ("Folder", &mut *a),
                        Column::Right => ("Cache", &mut *b),
                    };
                    group(ui, |ui| {
                        Row::new(label).show(ui, |ui, named| {
                            named(ui.add(field(text, "", FITS_ONLY_A_NARROW_ROW)));
                        });
                    });
                });
            },
            (false, String::new(), String::new()),
        )
}

/// From `TWO_COLUMNS_FROM` the columns sit side by side and each row is
/// still `NARROW` wide; below it, and at 2x text, they stack.
#[test]
fn columns_split_only_where_both_keep_wide_rows() {
    let mut h = two_groups(TWO_COLUMNS_FROM, 1.0);
    h.run_steps(4);
    let folder = h.get_by_role_and_label(Role::TextInput, "Folder").rect();
    let cache = h.get_by_role_and_label(Role::TextInput, "Cache").rect();
    let label = h.get_by_role_and_label(Role::Label, "Folder").rect();
    assert!(
        (folder.center().y - cache.center().y).abs() < 1.0,
        "side by side"
    );
    assert!(
        cache.min.x > folder.max.x + COLUMN_GAP,
        "the right column is right"
    );
    assert!(
        (folder.center().y - label.center().y).abs() < 1.0,
        "the field sits beside its label"
    );
    assert_eq!(row_width(label, folder), NARROW);

    for (width, zoom) in [(TWO_COLUMNS_FROM - 1.0, 1.0), (1.5 * TWO_COLUMNS_FROM, 2.0)] {
        let mut h = two_groups(width, zoom);
        h.run_steps(4);
        let folder = h.get_by_role_and_label(Role::TextInput, "Folder").rect();
        let cache = h.get_by_role_and_label(Role::TextInput, "Cache").rect();
        assert!(cache.min.y > folder.max.y, "{width} at {zoom}x: stacked");
        assert!(
            folder.max.x <= CONTENT_MAX + 8.0,
            "{width} at {zoom}x: a stacked column stops at CONTENT_MAX"
        );
    }
}

fn scrolled_field(width: f32, max_width: f32) -> Harness<'static, String> {
    Harness::builder()
        .with_size((outer(width), 300.0))
        .build_ui_state(
            move |ui, text: &mut String| {
                page_scroll(ui, "Results", max_width, |ui| {
                    let w = ui.available_width();
                    search_field(ui, text, "Search", "Search", w);
                });
            },
            String::new(),
        )
}

/// Only a `WIDE_MAX` page falls back to `CONTENT_MAX` when it is too
/// narrow to split; full-width content keeps the whole page.
#[test]
fn only_a_wide_max_page_is_capped_when_narrow() {
    let width = TWO_COLUMNS_FROM - 100.0;
    let field_w = |max_width| {
        let mut h = scrolled_field(width, max_width);
        h.run_steps(2);
        h.get_by_role(Role::TextInput).rect().width()
    };
    assert!(field_w(WIDE_MAX) <= CONTENT_MAX);
    assert!(field_w(f32::INFINITY) > CONTENT_MAX + 100.0);
}

/// A focused search field's ring is 2 px where the resting one is 1, and the
/// text inside doesn't move for it.
#[test]
fn a_search_field_stays_put_when_its_ring_thickens() {
    let mut h = Harness::builder().with_size((400.0, 100.0)).build_ui_state(
        |ui, (styled, text): &mut (bool, String)| {
            if styling_first_frame(ui, styled) {
                return;
            }
            search_field(ui, text, "Search", "Search", 300.0);
        },
        (false, String::new()),
    );
    h.run();
    let resting = h.get_by_role(Role::TextInput).rect();
    h.get_by_role(Role::TextInput).focus();
    h.run();
    let focused = h.get_by_role(Role::TextInput);
    assert!(focused.is_focused());
    assert_eq!(focused.rect(), resting);
}

#[test]
fn a_search_field_clears_from_its_inline_button_and_escape() {
    let mut h = Harness::builder().with_size((400.0, 100.0)).build_ui_state(
        |ui, (styled, text): &mut (bool, String)| {
            if styling_first_frame(ui, styled) {
                return;
            }
            search_field(ui, text, "Search", "Search", 300.0);
        },
        (false, "invoice".to_owned()),
    );
    h.run();
    h.get_by_role_and_label(Role::Button, "Clear search")
        .click();
    h.run();
    assert!(h.state().1.is_empty());
    assert!(
        h.query_by_role_and_label(Role::Button, "Clear search")
            .is_none()
    );

    h.state_mut().1 = "receipt".to_owned();
    h.run();
    h.get_by_role(Role::TextInput).focus();
    h.run();
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(h.state().1.is_empty());
}

#[test]
fn a_non_empty_search_field_keeps_arrow_keys() {
    let mut h = Harness::builder().with_size((400.0, 140.0)).build_ui_state(
        |ui, (styled, text): &mut (bool, String)| {
            if styling_first_frame(ui, styled) {
                return;
            }
            search_field(ui, text, "Search", "Search", 300.0);
            let _ = ui.add(Button::secondary("Below"));
        },
        (false, "camping".to_owned()),
    );
    h.run();
    h.get_by_role(Role::TextInput).focus();
    h.run();
    assert!(h.get_by_role(Role::TextInput).is_focused());
    h.key_press(egui::Key::ArrowDown);
    h.run();
    assert!(h.get_by_role(Role::TextInput).is_focused());
    h.key_press(egui::Key::ArrowLeft);
    h.run();
    assert!(h.get_by_role(Role::TextInput).is_focused());
}

#[test]
fn a_copy_button_confirms_and_resets() {
    let mut h = Harness::builder().with_size((300.0, 100.0)).build_ui_state(
        |ui, styled: &mut bool| {
            if styling_first_frame(ui, styled) {
                return;
            }
            copy_button(ui, "vinosearch --status", "Copy command");
        },
        false,
    );
    h.run();
    h.get_by_role_and_label(Role::Button, "Copy command")
        .click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, "Copied");
}

#[test]
fn a_disclosure_toggles_its_body_open_and_closed() {
    let mut h = Harness::builder().with_size((400.0, 200.0)).build_ui_state(
        |ui, styled: &mut bool| {
            if styling_first_frame(ui, styled) {
                return;
            }
            disclosure(ui, "advanced", "Advanced", |ui| {
                small(ui, "Hidden until expanded.");
            });
        },
        false,
    );
    h.run();
    assert!(h.query_by_label("Hidden until expanded.").is_none());
    h.get_by_role_and_label(Role::Button, "Advanced").click();
    h.run();
    h.get_by_label("Hidden until expanded.");
    h.get_by_role_and_label(Role::Button, "Advanced").click();
    h.run();
    assert!(h.query_by_label("Hidden until expanded.").is_none());
}

#[test]
fn a_split_button_runs_its_action_and_opens_its_menu() {
    let mut h = Harness::builder().with_size((360.0, 200.0)).build_ui_state(
        |ui, (styled, clicks, picked): &mut (bool, u32, Option<&'static str>)| {
            if styling_first_frame(ui, styled) {
                return;
            }
            let split = split_button(
                ui,
                Button::tonal("Install").small(),
                "Install options",
                |ui| {
                    if ui.button("Install from source").clicked() {
                        *picked = Some("source");
                        ui.close();
                    }
                },
            );
            if split.primary.clicked() {
                *clicks += 1;
            }
        },
        (false, 0, None),
    );
    h.run();
    h.get_by_role_and_label(Role::Button, "Install").click();
    h.run();
    assert_eq!(h.state().1, 1);
    assert!(h.query_by_label("Install from source").is_none());

    h.get_by_role_and_label(Role::Button, "Install options")
        .click();
    h.run();
    h.get_by_role_and_label(Role::Button, "Install from source")
        .click();
    h.run();
    assert_eq!(h.state().2, Some("source"));
}

#[test]
fn a_button_group_is_a_radio_group_that_arrows_move() {
    let mut h = Harness::builder().with_size((400.0, 120.0)).build_ui_state(
        |ui, (styled, device): &mut (bool, Device)| {
            if styling_first_frame(ui, styled) {
                return;
            }
            button_group(
                ui,
                "Device",
                device,
                &[
                    (Device::Npu, "NPU"),
                    (Device::Gpu, "GPU"),
                    (Device::Cpu, "CPU"),
                ],
            );
        },
        (false, Device::Npu),
    );
    h.run();
    h.get_by_role_and_label(Role::RadioGroup, "Device");
    let gpu = h.get_by_role_and_label(Role::RadioButton, "GPU");
    assert_eq!(gpu.accesskit_node().toggled(), Some(Toggled::False));
    gpu.click();
    h.run();
    assert!(h.state().1 == Device::Gpu);
    h.get_by_role_and_label(Role::RadioButton, "GPU").focus();
    h.run();
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert!(h.state().1 == Device::Cpu);
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert!(h.state().1 == Device::Npu);
    h.key_press(egui::Key::ArrowLeft);
    h.run();
    assert!(h.state().1 == Device::Cpu);
}

#[test]
fn content_inset_scales_smoothly_without_shrinking_the_page() {
    assert_eq!(content_inset(340.0), PAGE_INSET_MIN);
    assert_eq!(content_inset(SIDEBAR_FROM), PAGE_INSET);
    assert_eq!(content_inset(FLUID_TO), PAGE_INSET_MAX);
    assert_eq!(content_inset(4000.0), PAGE_INSET_MAX);
    let page = |w: f32| w - content_inset(w);
    let mut last = page(340.0);
    let mut w = 340.0;
    while w < 2400.0 {
        w += 1.0;
        assert!(page(w) >= last, "{w}: the page doesn't shrink");
        last = page(w);
    }
}

#[test]
fn size_class_matches_window_breakpoints() {
    assert_eq!(SizeClass::of(340.0), SizeClass::Compact);
    assert_eq!(SizeClass::of(COMPACT_MAX - 1.0), SizeClass::Compact);
    assert!(SizeClass::of(420.0).is_compact());
    assert_eq!(SizeClass::of(COMPACT_MAX), SizeClass::Medium);
    assert_eq!(SizeClass::of(MEDIUM_MAX - 1.0), SizeClass::Medium);
    assert_eq!(SizeClass::of(MEDIUM_MAX), SizeClass::Expanded);
    assert_eq!(SizeClass::of(1440.0), SizeClass::Expanded);
}

#[test]
fn grid_columns_adapts_from_one_to_max() {
    let min_w = 268.0;
    let gap = 14.0;
    assert_eq!(grid_columns(200.0, min_w, gap, 4), 1);
    assert_eq!(grid_columns(2.0 * min_w + gap - 1.0, min_w, gap, 4), 1);
    assert_eq!(grid_columns(2.0 * min_w + gap, min_w, gap, 4), 2);
    assert_eq!(grid_columns(3.0 * min_w + 2.0 * gap, min_w, gap, 4), 3);
    assert_eq!(grid_columns(4.0 * min_w + 3.0 * gap, min_w, gap, 4), 4);
    assert_eq!(grid_columns(2400.0, min_w, gap, 4), 4);
    assert_eq!(grid_columns(2400.0, min_w, gap, 3), 3);
}

#[test]
fn a_responsive_bar_stacks_below_its_breakpoint() {
    for (width, expect_stacked) in [(640.0, false), (420.0, true)] {
        let mut h = Harness::builder()
            .with_size((outer(width), 160.0))
            .build_ui_state(
                |ui, styled: &mut bool| {
                    if styling_first_frame(ui, styled) {
                        return;
                    }
                    responsive_bar(
                        ui,
                        500.0,
                        |ui| {
                            title(ui, "Catalog");
                        },
                        |ui| {
                            ui.add(Button::secondary("Check").small());
                        },
                    );
                },
                false,
            );
        h.run_steps(4);
        let heading = h.get_by_role_and_label(Role::Heading, "Catalog").rect();
        let button = h.get_by_role_and_label(Role::Button, "Check").rect();
        if expect_stacked {
            assert!(button.min.y >= heading.max.y - 1.0, "{width}: stacked");
        } else {
            assert!(
                button.min.x > heading.max.x
                    && (button.center().y - heading.center().y).abs() < 10.0,
                "{width}: side by side"
            );
        }
    }
}

#[test]
fn a_responsive_bar_keeps_wide_leading_content_clear_of_trailing_actions() {
    let long = "2026-11-27 21:28 · 44 s · system audio · A very long podcast episode title in a browser window";
    let mut h = Harness::builder()
        .with_size((outer(640.0), 160.0))
        .build_ui_state(
            |ui, styled: &mut bool| {
                if styling_first_frame(ui, styled) {
                    return;
                }
                responsive_bar(
                    ui,
                    500.0,
                    |ui| {
                        ui.add(egui::Label::new(long).truncate());
                    },
                    |ui| {
                        ui.add(Button::secondary("Show in folder"));
                        ui.add(Button::secondary("Export…"));
                        ui.add(Button::secondary("Open in word processor"));
                    },
                );
            },
            false,
        );
    h.run_steps(4);
    let label = h.get_by_label(long).rect();
    let leftmost_action = h
        .get_by_role_and_label(Role::Button, "Open in word processor")
        .rect();
    assert!(
        label.max.x <= leftmost_action.min.x + 1.0,
        "leading {label:?} overlapped trailing {leftmost_action:?}"
    );
}

#[test]
fn a_button_group_wraps_when_narrow() {
    let mut h = Harness::builder()
        .with_size((outer(180.0), 140.0))
        .build_ui_state(
            |ui, (styled, choice): &mut (bool, usize)| {
                if styling_first_frame(ui, styled) {
                    return;
                }
                button_group(
                    ui,
                    "Filter",
                    choice,
                    &[(0, "All (9)"), (1, "Installed (5)"), (2, "Updates (2)")],
                );
            },
            (false, 0),
        );
    h.run_steps(4);
    let all = h.get_by_role_and_label(Role::RadioButton, "All (9)").rect();
    let updates = h
        .get_by_role_and_label(Role::RadioButton, "Updates (2)")
        .rect();
    assert!(updates.min.y > all.max.y - 1.0, "wrapped onto next line");
    assert!(
        updates.max.x <= outer(180.0) + 1.0,
        "stays inside narrow window"
    );
}

#[test]
fn an_info_toast_floats_at_the_bottom_without_a_dismiss_button() {
    let mut h = Harness::builder().with_size((480.0, 320.0)).build_ui_state(
        |ui, (styled, shown): &mut (bool, bool)| {
            if styling_first_frame(ui, styled) {
                return;
            }
            title(ui, "Security");
            if *shown && toast(ui.ctx(), Tone::Info, "Saved.") {
                *shown = false;
            }
        },
        (false, true),
    );
    h.run_steps(4);
    let heading = h.get_by_label("Security").rect();
    let label = h.get_by_label("Saved.").rect();
    assert!(
        label.min.y > heading.max.y + 100.0,
        "toast {label:?} should float near the bottom, not inline below {heading:?}"
    );
    assert!(
        h.query_by_role_and_label(Role::Button, "Dismiss").is_none(),
        "info toasts auto-dismiss without a Dismiss button"
    );
}

#[test]
fn an_error_toast_persists_until_dismissed() {
    let mut h = Harness::builder().with_size((480.0, 320.0)).build_ui_state(
        |ui, (styled, shown): &mut (bool, bool)| {
            if styling_first_frame(ui, styled) {
                return;
            }
            if *shown && toast(ui.ctx(), Tone::Error, "Could not save.") {
                *shown = false;
            }
        },
        (false, true),
    );
    h.run_steps(4);
    h.get_by_label("Could not save.");
    h.get_by_role_and_label(Role::Button, "Dismiss").click();
    h.run_steps(2);
    assert!(!h.state().1, "clicking Dismiss clears the error toast");
}

#[test]
fn a_toast_action_reports_action_and_dismiss() {
    let mut h = Harness::builder().with_size((480.0, 320.0)).build_ui_state(
        |ui, (styled, acted, dismissed): &mut (bool, bool, bool)| {
            if styling_first_frame(ui, styled) {
                return;
            }
            if !*dismissed {
                match toast_action(ui.ctx(), Tone::Info, "Exported to ~/out.md.", "Open") {
                    ToastOutcome::Open => {}
                    ToastOutcome::Action => *acted = true,
                    ToastOutcome::Dismissed => *dismissed = true,
                }
            }
        },
        (false, false, false),
    );
    h.run_steps(4);
    h.get_by_role_and_label(Role::Button, "Open").click();
    h.run_steps(2);
    assert!(h.state().1, "action button reports ToastOutcome::Action");
    h.get_by_role_and_label(Role::Button, "Dismiss").click();
    h.run_steps(2);
    assert!(
        h.state().2,
        "dismiss button reports ToastOutcome::Dismissed"
    );
}

const LANGUAGES: [&str; 7] = [
    "Arabic", "English", "Finnish", "French", "German", "Spanish", "Swedish",
];

fn combo_harness() -> Harness<'static, (bool, &'static str)> {
    Harness::builder().with_size((400.0, 360.0)).build_ui_state(
        |ui, (styled, language): &mut (bool, &'static str)| {
            if styling_first_frame(ui, styled) {
                return;
            }
            group(ui, |ui| {
                Row::new("Language").show(ui, |ui, named| {
                    let picked =
                        combo(ui, "language", (*language).to_owned(), 200.0).show_ui(ui, |ui| {
                            for option in LANGUAGES {
                                ui.selectable_value(language, option, option);
                            }
                        });
                    named(picked.response);
                });
            });
        },
        (false, "English"),
    )
}

#[test]
fn a_combo_box_jumps_to_matching_items_as_you_type() {
    let mut h = combo_harness();
    h.run();
    h.get_by_role_and_label(Role::ComboBox, "Language").click();
    h.run();

    h.event(egui::Event::Text("f".to_owned()));
    h.run();
    assert!(
        h.get_by_role_and_label(Role::Button, "Finnish")
            .is_focused()
    );

    h.event(egui::Event::Text("r".to_owned()));
    h.run();
    assert!(h.get_by_role_and_label(Role::Button, "French").is_focused());

    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(h.state().1, "French");
    assert!(h.query_by_role_and_label(Role::Button, "French").is_none());
}

#[test]
fn a_combo_box_cycles_matches_when_a_letter_is_repeated() {
    let mut h = combo_harness();
    h.run();
    h.get_by_role_and_label(Role::ComboBox, "Language").click();
    h.run();

    h.event(egui::Event::Text("s".to_owned()));
    h.run();
    assert!(
        h.get_by_role_and_label(Role::Button, "Spanish")
            .is_focused()
    );

    h.event(egui::Event::Text("s".to_owned()));
    h.run();
    assert!(
        h.get_by_role_and_label(Role::Button, "Swedish")
            .is_focused()
    );

    h.event(egui::Event::Text("s".to_owned()));
    h.run();
    assert!(
        h.get_by_role_and_label(Role::Button, "Spanish")
            .is_focused()
    );

    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(h.state().1, "Spanish");
}

#[test]
fn a_combo_box_resets_typeahead_after_a_pause() {
    let mut h = combo_harness();
    h.run();
    h.get_by_role_and_label(Role::ComboBox, "Language").click();
    h.run();

    h.event(egui::Event::Text("f".to_owned()));
    h.run();
    assert!(
        h.get_by_role_and_label(Role::Button, "Finnish")
            .is_focused()
    );

    let after_pause = h.ctx.input(|i| i.time) + 2.0;
    h.input_mut().time = Some(after_pause);
    h.event(egui::Event::Text("g".to_owned()));
    h.run();
    assert!(h.get_by_role_and_label(Role::Button, "German").is_focused());

    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(h.state().1, "German");
}

#[test]
fn a_combo_box_handles_backspace_and_arrow_keys() {
    let mut h = combo_harness();
    h.run();
    h.get_by_role_and_label(Role::ComboBox, "Language").click();
    h.run();

    h.event(egui::Event::Text("fz".to_owned()));
    h.run();
    h.key_press(egui::Key::Backspace);
    h.run();
    h.event(egui::Event::Text("r".to_owned()));
    h.run();
    assert!(h.get_by_role_and_label(Role::Button, "French").is_focused());

    h.key_press(egui::Key::ArrowDown);
    h.run();
    assert!(h.get_by_role_and_label(Role::Button, "German").is_focused());

    h.key_press(egui::Key::ArrowUp);
    h.run();
    assert!(h.get_by_role_and_label(Role::Button, "French").is_focused());

    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(h.state().1, "French");
}

/// A window drawing `add` with the theme on, over state `T`.
fn themed<T: 'static>(
    state: T,
    mut add: impl FnMut(&mut Ui, &mut T) + 'static,
) -> Harness<'static, (bool, T)> {
    let mut h = Harness::builder().with_size((420.0, 420.0)).build_ui_state(
        move |ui, (styled, state): &mut (bool, T)| {
            if !styling_first_frame(ui, styled) {
                add(ui, state);
            }
        },
        (false, state),
    );
    h.run();
    h
}

/// The corners of the filled shapes as big as `rect`.
fn corners_at<T>(h: &Harness<'_, T>, rect: egui::Rect) -> Vec<u8> {
    let same = |r: egui::Rect| (r.min - rect.min).length() + (r.max - rect.max).length() < 2.0;
    let shapes = &h.output().shapes;
    shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Rect(r) if same(r.rect) => Some(r.corner_radius.nw),
            _ => None,
        })
        .collect()
}

#[test]
fn a_button_is_round_and_squares_up_when_pressed() {
    let mut h = themed((), |ui, ()| {
        ui.add(Button::primary("Save"));
    });
    let rect = h.get_by_label("Save").rect();
    let round = *corners_at(&h, rect).iter().max().expect("a filled button");
    assert_eq!(f32::from(round), (rect.height() / 2.0).round());
    h.hover_at(rect.center());
    h.event(egui::Event::PointerButton {
        pos: rect.center(),
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    // Held any longer, it is no longer a click and lets go by itself.
    h.run_steps(3);

    let held = *corners_at(&h, rect).iter().max().expect("a filled button");
    assert!(held < round, "{held} is as round as {round}");
}

#[test]
fn a_busy_button_takes_no_clicks() {
    let mut h = themed((true, 0), |ui, (busy, clicks): &mut (bool, u32)| {
        if ui.add(Button::primary("Save").busy(*busy)).clicked() {
            *clicks += 1;
        }
    });
    h.get_by_label("Save").click();
    h.run_steps(3);
    assert_eq!(h.state().1.1, 0);
    h.state_mut().1.0 = false;
    h.run_steps(3);
    h.get_by_label("Save").click();
    h.run_steps(3);
    assert_eq!(h.state().1.1, 1);
}

#[test]
fn a_toggle_button_says_whether_it_is_on() {
    let mut h = themed(false, |ui, on| {
        toggle_button(ui, on, ButtonKind::Ghost, Icon::Excluded, "Mute");
    });
    let toggled =
        |h: &Harness<'static, (bool, bool)>| h.get_by_label("Mute").accesskit_node().toggled();
    assert_eq!(toggled(&h), Some(Toggled::False));
    h.get_by_label("Mute").click();
    h.run();
    assert!(h.state().1);
    assert_eq!(toggled(&h), Some(Toggled::True));
}

#[test]
fn a_checkbox_flips_from_its_label_and_the_keyboard() {
    let mut h = themed(false, |ui, on| {
        checkbox(ui, on, "Keep the original");
    });
    h.get_by_role_and_label(Role::CheckBox, "Keep the original")
        .click();
    h.run();
    assert!(h.state().1);
    h.key_press(egui::Key::Space);
    h.run();
    h.get_by_label("Keep the original").focus();
    h.run();
    let before = h.state().1;
    h.key_press(egui::Key::Space);
    h.run();
    assert_ne!(h.state().1, before);
}

#[test]
fn radio_buttons_are_a_group_that_arrows_move() {
    let mut h = themed(0, |ui, picked| {
        radio_group(ui, "Keep", picked, &[(0, "Everything"), (1, "A week")]);
    });
    h.get_by_role_and_label(Role::RadioGroup, "Keep");
    h.get_by_role_and_label(Role::RadioButton, "Everything")
        .focus();
    h.run();
    h.key_press(egui::Key::ArrowDown);
    h.run();
    assert_eq!(h.state().1, 1);
    assert!(h.get_by_label("A week").accesskit_node().is_focused());
    h.key_press(egui::Key::ArrowDown);
    h.run();
    assert_eq!(h.state().1, 0);
}

#[test]
fn a_segmented_controls_pill_slides_to_the_choice() {
    let mut h = themed(0, |ui, picked| {
        segmented(ui, "Runs on", picked, &[(0, "NPU"), (1, "GPU")]);
    });
    let (npu, gpu) = (h.get_by_label("NPU").rect(), h.get_by_label("GPU").rect());
    let lit = |h: &Harness<'static, (bool, i32)>, rect| !corners_at(h, rect).is_empty();
    assert!(lit(&h, npu) && !lit(&h, gpu));
    h.get_by_label("GPU").click();
    h.run();
    assert!(!lit(&h, npu) && lit(&h, gpu));
}

#[test]
fn a_field_says_what_is_wrong_with_it() {
    let mut h = themed("http://".to_owned(), |ui, url| {
        let error = (!url.starts_with("https://")).then_some("Start with https://");
        TextField::new(url).name("Server").error(error).show(ui);
    });
    let shown = h.get_by_label("Start with https://");
    assert!(shown.accesskit_node().data().live().is_some());
    let field = h.get_by_role_and_label(Role::TextInput, "Server");
    assert!(field.accesskit_node().data().invalid().is_some());
    h.state_mut().1 = "https://a".to_owned();
    h.run();
    assert!(h.query_by_label("Start with https://").is_none());
}

fn slider_harness() -> Harness<'static, (bool, (u32, u32))> {
    themed((50, 0), |ui, (value, let_goes): &mut (u32, u32)| {
        let slider = Slider::new(value, 0..=100)
            .name("Volume")
            .suffix(" %")
            .number(false)
            .width(200.0);
        if let_go(&ui.add(slider)) {
            *let_goes += 1;
        }
    })
}

#[test]
fn a_slider_moves_from_the_keyboard() {
    let mut h = slider_harness();
    h.get_by_role_and_label(Role::Slider, "Volume").focus();
    h.run();
    for (key, value) in [
        (egui::Key::ArrowRight, 51),
        (egui::Key::ArrowDown, 50),
        (egui::Key::PageUp, 60),
        (egui::Key::End, 100),
        (egui::Key::ArrowRight, 100),
        (egui::Key::Home, 0),
    ] {
        h.key_press(key);
        h.run();
        assert_eq!(h.state().1.0, value, "after {key:?}");
    }
    let node = h.get_by_role_and_label(Role::Slider, "Volume");
    assert_eq!(node.accesskit_node().numeric_value(), Some(0.0));
    assert_eq!(node.accesskit_node().value().as_deref(), Some("0 %"));
}

#[test]
fn a_key_step_moves_the_keys_and_not_the_pointer() {
    let mut h = themed(50.0_f32, |ui, volume| {
        let slider = Slider::new(volume, 0.0..=100.0).name("Volume");
        ui.add(slider.decimals(0).key_step(5.0).number(false).width(110.0));
    });
    h.get_by_role_and_label(Role::Slider, "Volume").focus();
    h.run();
    for (key, value) in [(egui::Key::ArrowRight, 55.0), (egui::Key::PageUp, 75.0)] {
        h.key_press(key);
        h.run();
        assert_eq!(h.state().1, value);
    }
    let rect = h.get_by_label("Volume").rect();
    let pos = rect.left_center() + vec2(35.0, 0.0);
    h.hover_at(pos);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.run();
    }
    assert_eq!(h.state().1, 31.0);
}

#[test]
fn a_dragged_slider_says_when_it_is_let_go() {
    let mut h = slider_harness();
    let rect = h.get_by_label("Volume").rect();
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    h.hover_at(rect.center());
    h.event(button(rect.center(), true));
    h.run_steps(2);
    for x in [120.0, 150.0, 190.0] {
        h.hover_at(rect.left_center() + vec2(x, 0.0));
        h.run_steps(2);
    }
    assert!(h.state().1.0 > 90, "{}", h.state().1.0);
    assert_eq!(h.state().1.1, 0, "still held");
    h.event(button(rect.left_center() + vec2(190.0, 0.0), false));
    h.run_steps(3);
    assert_eq!(h.state().1.1, 1);
    h.key_press(egui::Key::ArrowLeft);
    h.run_steps(3);
    assert_eq!(h.state().1.1, 2, "a key is let go of at once");
}

fn dialog_harness() -> Harness<'static, (bool, bool)> {
    themed(true, |ui, open| {
        if *open {
            let shown = Dialog::new("Rename session").show(ui.ctx(), |ui| {
                small(ui, "What to call it.");
            });
            *open = !shown.closed;
        }
    })
}

#[test]
fn a_dialog_closes_on_escape_and_outside() {
    let mut h = dialog_harness();
    h.get_by_role_and_label(Role::Dialog, "Rename session");
    h.get_by_label("What to call it.").click();
    h.run();
    assert!(h.state().1, "a click inside closed it");
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(!h.state().1);

    let mut h = dialog_harness();
    h.hover_at(egui::pos2(5.0, 5.0));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: egui::pos2(5.0, 5.0),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.run();
    }
    assert!(!h.state().1);
}

#[test]
fn a_click_outside_leaves_a_dialog_that_holds_work() {
    for (holds_work, closed) in [(false, true), (true, false)] {
        let mut h = themed(false, move |ui, closed| {
            let mut dialog = Dialog::new("Edit snippet");
            if holds_work {
                dialog = dialog.holds_work();
            }
            *closed |= dialog.show(ui.ctx(), |_| {}).closed;
        });
        let outside = egui::pos2(4.0, 4.0);
        h.event(egui::Event::PointerMoved(outside));
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton {
                pos: outside,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
        h.run();
        assert_eq!(h.state().1, closed);
        h.key_press(egui::Key::Escape);
        h.run();
        assert!(h.state().1);
    }
}

#[test]
fn a_tall_dialog_scrolls_inside_a_short_window() {
    let mut h = themed((), |ui, _| {
        Dialog::new("Wizard").show(ui.ctx(), |ui| {
            ui.add_space(900.0);
            ui.add(Button::primary("Save"));
        });
    });
    h.set_size(vec2(340.0, 320.0));
    h.run();
    h.get_by_label("Save").scroll_to_me();
    h.run();
    let title = h.get_by_role_and_label(Role::Heading, "Wizard").rect();
    let save = h.get_by_label("Save").rect();
    assert!(title.top() >= 0.0 && title.bottom() < save.top(), "{title}");
    assert!(save.bottom() <= 320.0, "{save}");
}

#[test]
fn a_confirmation_answers_yes_or_no() {
    for (button, answer) in [("Delete", Answer::Yes), ("Cancel", Answer::No)] {
        let mut h = themed(None, |ui, answer| {
            if answer.is_none() {
                *answer = confirm(ui.ctx(), "Delete it?", "It can't be undone.", "Delete");
            }
        });
        assert_eq!(h.state().1, None);
        h.get_by_label(button).click();
        h.run();
        assert_eq!(h.state().1, Some(answer));
    }
}

#[test]
fn a_menu_item_reads_as_one_and_closes_the_menu() {
    let mut h = themed(0, |ui, copies| {
        ui.menu_button("Edit", |ui| {
            let copy = MenuItem::new("Copy").icon(Icon::Copy).shortcut("Ctrl+C");
            if ui.add(copy).clicked() {
                *copies += 1;
            }
            menu_rule(ui);
            ui.add(MenuItem::new("Wrap lines").checked(true));
            ui.add(MenuItem::new("Delete").danger());
        });
    });
    h.get_by_label("Edit").click();
    h.run();
    h.get_by_role_and_label(Role::MenuItemCheckBox, "Wrap lines");
    let (copy, delete) = (h.get_by_label("Copy"), h.get_by_label("Delete"));
    assert_eq!(copy.rect().width(), delete.rect().width());
    copy.click();
    h.run();
    assert_eq!(h.state().1, 1);
    assert!(h.query_by_label("Delete").is_none());
}

#[test]
fn a_tile_and_a_swatch_are_one_of_a_set_to_pick_from() {
    let mut h = themed(0, |ui, picked| {
        ui.horizontal(|ui| {
            let tile = Tile::new(vec2(90.0, 50.0), "Beach").selected(*picked == 1);
            if tile.show(ui, |_, _, _| {}).clicked() {
                *picked = 1;
            }
            if swatch(ui, egui::Color32::RED, *picked == 2, "Red").clicked() {
                *picked = 2;
            }
            Tile::new(vec2(50.0, 50.0), "Add").show(ui, |_, _, _| {});
        });
    });
    for (name, i) in [("Beach", 1), ("Red", 2)] {
        h.get_by_role_and_label(Role::RadioButton, name).click();
        h.run();
        assert_eq!(h.state().1, i);
    }
    h.get_by_role_and_label(Role::Button, "Add");
}

#[test]
fn expandable_content_takes_its_room_gradually() {
    let draw = |ui: &mut Ui, open: &mut bool| {
        let id = ui.scope_id().with("effect");
        if expander(ui, *open, "Blur").clicked() {
            *open = !*open;
        }
        expandable(ui, id, *open, |ui| {
            ui.add_space(100.0);
            small(ui, "Strength");
        });
        small(ui, "Below");
    };
    let mut h = Harness::builder()
        .with_size((420.0, 420.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            move |ui, (styled, open): &mut (bool, bool)| {
                if !styling_first_frame(ui, styled) {
                    draw(ui, open);
                }
            },
            (false, false),
        );
    h.ctx.all_styles_mut(|style| style.animation_time = 0.1);
    let below = |h: &Harness<'static, (bool, bool)>| h.get_by_label("Below").rect().top();
    h.run_steps(5);
    let shut = below(&h);
    h.get_by_label("Expand Blur").click();
    h.run_steps(3);
    let partway = below(&h);
    assert!(
        partway - shut < 100.0,
        "the first frames jumped to {partway}"
    );
    h.run_steps(60);
    let open = below(&h);
    assert!(shut < partway && partway < open, "{shut} {partway} {open}");
    h.get_by_label("Collapse Blur").click();
    h.run_steps(60);
    assert_eq!(below(&h), shut);
    assert!(h.query_by_label("Strength").is_none());
}

#[test]
fn a_stacked_slider_keeps_its_width_as_its_number_is_edited() {
    let mut h = themed(50.0_f32, |ui, value| {
        ui.set_max_width(300.0);
        group(ui, |ui| {
            Row::new("Threshold").show(ui, |ui, named| {
                Slider::new(value, 0.0..=100.0).suffix(" %").show(ui, named);
            });
        });
    });
    let bar = |h: &Harness<'static, (bool, f32)>| {
        let bar = h.get_by_role_and_label(Role::Slider, "Threshold");
        bar.rect().width()
    };
    let rest = bar(&h);
    assert_eq!(rest, 200.0);
    for _ in 0..3 {
        h.get_by_role_and_label(Role::SpinButton, "Threshold")
            .focus();
        h.run();
        h.key_press(egui::Key::Tab);
        h.run();
    }
    assert_eq!(bar(&h), rest);
}

#[test]
fn a_number_box_is_as_wide_at_zero_as_at_the_top() {
    let mut h = themed(0.0_f32, |ui, value| {
        let slider = Slider::new(value, 0.0..=1.0).zero("Off").decimals(2);
        ui.add(slider.name("Smallest face"));
    });
    let width = |h: &Harness<'static, (bool, f32)>| {
        let number = h.get_by_role_and_label(Role::SpinButton, "Smallest face");
        number.rect().width()
    };
    let at_zero = width(&h);
    h.state_mut().1 = 1.0;
    h.run();
    assert_eq!(width(&h), at_zero);
}

#[test]
fn a_stacked_slider_keeps_its_ends_and_number_on_one_line() {
    let h = themed(0.5_f32, |ui, value| {
        ui.set_max_width(320.0);
        group(ui, |ui| {
            Row::new("Text").show(ui, |ui, named| {
                let slider = Slider::new(value, 0.0..=1.0).step(0.01);
                slider.ends("Broader", "Stricter").show(ui, named);
            });
        });
    });
    let bar = h.get_by_role_and_label(Role::Slider, "Text").rect();
    let number = h.get_by_role_and_label(Role::SpinButton, "Text").rect();
    assert!((bar.center().y - number.center().y).abs() < 1.0);
    assert!(bar.right() < number.left());
}

#[test]
fn down_goes_into_an_open_menu() {
    let mut h = themed((), |ui, ()| {
        ui.menu_button("Edit", |ui| {
            ui.add(MenuItem::new("Copy"));
            ui.add(MenuItem::new("Paste"));
        });
        ui.add_space(200.0);
        ui.add(Button::primary("Behind"));
    });
    h.get_by_label("Edit").focus();
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    for item in ["Copy", "Paste"] {
        h.key_press(egui::Key::ArrowDown);
        h.run();
        assert!(h.get_by_label(item).accesskit_node().is_focused(), "{item}");
    }
}

#[test]
fn a_field_with_an_error_stays_beside_its_label() {
    let mut h = Harness::builder().with_size((800.0, 200.0)).build_ui_state(
        |ui, (styled, text): &mut (bool, String)| {
            if styling_first_frame(ui, styled) {
                return;
            }
            Row::new("Server").show(ui, |ui, named| {
                let field = TextField::new(text).width(200.0);
                named(field.error(Some("Start with https://")).show(ui));
            });
        },
        (false, String::new()),
    );
    h.run();
    let field = h.get_by_role(Role::TextInput).rect();
    let label = h.get_by_role_and_label(Role::Label, "Server").rect();
    assert!(label.right() < field.left(), "{label} {field}");
    assert_eq!(field.width(), 200.0);
}

fn primary(pos: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

/// A row whose way back to the default comes and goes with the value.
fn resettable_slider() -> Harness<'static, (bool, u32)> {
    themed(50, |ui, value: &mut u32| {
        Row::new("Threshold").show(ui, |ui, named| {
            if *value != 50 {
                ui.add(Button::ghost("Default").small());
            }
            Slider::new(value, 0..=100).show(ui, named);
        });
    })
}

#[test]
fn a_drag_goes_on_when_a_control_appears_beside_the_slider() {
    let mut h = resettable_slider();
    h.run();
    let from = h
        .get_by_role_and_label(Role::Slider, "Threshold")
        .rect()
        .center();
    h.hover_at(from);
    h.event(primary(from, true));
    h.run_steps(2);
    let mut seen = Vec::new();
    for dx in [10.0, 20.0, 30.0, 40.0] {
        h.hover_at(from + vec2(dx, 0.0));
        h.run_steps(3);
        seen.push(h.state().1);
    }
    assert_eq!(seen, [55, 60, 65, 70]);
}

#[test]
fn a_slider_keeps_the_keyboard_when_a_control_appears_beside_it() {
    let mut h = resettable_slider();
    h.get_by_role_and_label(Role::Slider, "Threshold").focus();
    h.run();
    for value in [51, 52, 53] {
        h.key_press(egui::Key::ArrowRight);
        h.run();
        assert_eq!(h.state().1, value);
    }
}

#[test]
fn taking_hold_of_the_handle_moves_nothing() {
    let mut h = slider_harness();
    let rect = h.get_by_label("Volume").rect();
    let beside = rect.center() + vec2(6.0, 0.0);
    h.hover_at(beside);
    h.event(primary(beside, true));
    h.run_steps(2);
    assert_eq!(h.state().1.0, 50);
    h.hover_at(beside + vec2(20.0, 0.0));
    h.run_steps(2);
    assert_eq!(h.state().1.0, 60, "moved as far as the pointer did");
}

#[test]
fn a_click_on_the_track_is_let_go_of_once_at_the_release() {
    let mut h = slider_harness();
    let pos = h.get_by_label("Volume").rect().left_center() + vec2(150.0, 0.0);
    h.hover_at(pos);
    h.event(primary(pos, true));
    h.run_steps(3);
    assert_eq!(h.state().1.0, 76);
    assert_eq!(h.state().1.1, 0, "still held");
    h.event(primary(pos, false));
    h.run_steps(3);
    assert_eq!(h.state().1.1, 1);
}

#[test]
fn a_drag_without_a_step_lands_on_round_numbers() {
    let mut h = themed(50.0_f32, |ui, ms: &mut f32| {
        let slider = Slider::new(ms, 50.0..=1000.0).name("Debounce");
        ui.add(slider.number(false).width(200.0));
    });
    let start = h.get_by_label("Debounce").rect().left_center();
    h.hover_at(start);
    h.event(primary(start, true));
    h.run_steps(2);
    for x in 1..200 {
        h.hover_at(start + vec2(x as f32, 0.0));
        h.run_steps(1);
        let ms = h.state().1;
        assert_eq!(ms % 5.0, 0.0, "{ms} at {x}");
    }
}

#[test]
fn two_copy_buttons_with_the_same_label_stay_independent() {
    let mut h = themed((), |ui, ()| {
        copy_button(ui, "first", "Copy");
        copy_button(ui, "second", "Copy");
    });
    let buttons: Vec<_> = h.get_all_by_role_and_label(Role::Button, "Copy").collect();
    assert_eq!(buttons.len(), 2);
    buttons[0].click();
    h.run_steps(2);
    assert_eq!(
        h.get_all_by_role_and_label(Role::Button, "Copied").count(),
        1
    );
    assert_eq!(h.get_all_by_role_and_label(Role::Button, "Copy").count(), 1);
}

#[test]
fn disabled_slider_radio_group_and_segmented_ignore_keyboard_input() {
    let mut h = themed((50_u32, 0_usize, 0_usize), |ui, (val, radio, seg)| {
        ui.add_enabled_ui(false, |ui| {
            ui.add(Slider::new(val, 0..=100).name("Level").number(false));
            radio_group(ui, "Mode", radio, &[(0, "Alpha"), (1, "Beta")]);
            segmented(ui, "Tier", seg, &[(0, "Low"), (1, "High")]);
        });
    });
    h.get_by_role_and_label(Role::Slider, "Level").focus();
    h.run();
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert_eq!(h.state().1.0, 50);

    h.get_by_role_and_label(Role::RadioButton, "Alpha").focus();
    h.run();
    h.key_press(egui::Key::ArrowDown);
    h.run();
    assert_eq!(h.state().1.1, 0);

    h.get_by_role_and_label(Role::RadioButton, "Low").focus();
    h.run();
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert_eq!(h.state().1.2, 0);
}

#[test]
fn hover_card_text_sets_description_and_shows_on_focus() {
    let mut h = themed((), |ui, ()| {
        let btn = ui.add(Button::secondary("Model"));
        hover_card_text(btn, "Model details", "1.7 GB quantized INT8");
    });
    let btn = h.get_by_role_and_label(Role::Button, "Model");
    assert_eq!(
        btn.accesskit_node().data().description(),
        Some("1.7 GB quantized INT8")
    );
    btn.focus();
    h.run();
    h.get_by_label("Model details");
    h.get_by_label("1.7 GB quantized INT8");
}
