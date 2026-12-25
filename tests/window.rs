//! The app's own title bar, driven the way a pointer meets it: each button
//! asks the desktop for what it says, the bar drags and maximises the
//! window, the edges resize it, and none of that takes clicks from the page.

#[path = "../examples/gallery.rs"]
mod gallery;

use egui::accesskit::Role;
use egui::{Pos2, ResizeDirection, ViewportCommand, ViewportId, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gallery::{Gallery, Page};
use vino_user_interface::{egui, theme, window};

/// A frame a sixtieth apart, as a real one is: at kittest's default 0.25 s
/// two clicks are never a double click.
const FRAME_STEP: f32 = 1.0 / 60.0;

struct State {
    gallery: Gallery,
    styled: bool,
}

fn harness(width: f32, height: f32, maximised: bool) -> Harness<'static, State> {
    let mut gallery = Gallery::on(Page::General);
    gallery.app_title_bar = true;
    let mut h = Harness::builder()
        .with_size((width, height))
        .with_step_dt(FRAME_STEP)
        .build_ui_state(
            |ui, state: &mut State| {
                if !state.styled {
                    theme::apply(ui.ctx());
                    ui.ctx().all_styles_mut(|style| style.animation_time = 0.0);
                    state.styled = true;
                    ui.ctx().request_repaint();
                    return;
                }
                state.gallery.ui(ui);
                window::edges(ui);
            },
            State {
                gallery,
                styled: false,
            },
        );
    if maximised {
        h.input_mut()
            .viewports
            .entry(ViewportId::ROOT)
            .or_default()
            .maximized = Some(true);
    }
    h.run_steps(3);
    h
}

fn commands(h: &Harness<'_, State>) -> Vec<ViewportCommand> {
    h.output()
        .viewport_output
        .get(&ViewportId::ROOT)
        .map(|v| v.commands.clone())
        .unwrap_or_default()
}

fn button(pos: Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

/// One frame per event, and every viewport command the frames sent.
fn frames(h: &mut Harness<'_, State>, events: Vec<egui::Event>) -> Vec<ViewportCommand> {
    let mut sent = Vec::new();
    for event in events {
        h.event(event);
        h.step();
        sent.extend(commands(h));
    }
    sent
}

fn click(h: &mut Harness<'_, State>, at: Pos2) -> Vec<ViewportCommand> {
    frames(
        h,
        vec![
            egui::Event::PointerMoved(at),
            button(at, true),
            button(at, false),
        ],
    )
}

fn drag(h: &mut Harness<'_, State>, from: Pos2) -> Vec<ViewportCommand> {
    let to = from + vec2(30.0, 20.0);
    frames(
        h,
        vec![
            egui::Event::PointerMoved(from),
            button(from, true),
            egui::Event::PointerMoved(from + vec2(10.0, 5.0)),
            egui::Event::PointerMoved(to),
            button(to, false),
        ],
    )
}

fn centre(h: &Harness<'_, State>, label: &str) -> Pos2 {
    h.get_by_label(label).rect().center()
}

#[test]
fn each_button_asks_for_what_it_says() {
    let mut h = harness(960.0, 640.0, false);
    let close = centre(&h, "Close");
    assert!(click(&mut h, close).contains(&ViewportCommand::Close));
    let mut h = harness(960.0, 640.0, false);
    let minimise = centre(&h, "Minimise");
    assert!(click(&mut h, minimise).contains(&ViewportCommand::Minimized(true)));
    let maximise = centre(&h, "Maximise");
    assert!(click(&mut h, maximise).contains(&ViewportCommand::Maximized(true)));
}

#[test]
fn a_maximised_window_offers_restore_and_has_no_edges() {
    let mut h = harness(960.0, 640.0, true);
    assert!(h.query_by_label("Maximise").is_none());
    let restore = centre(&h, "Restore");
    assert!(click(&mut h, restore).contains(&ViewportCommand::Maximized(false)));
    let sent = drag(&mut h, pos2(958.0, 320.0));
    assert!(
        !sent
            .iter()
            .any(|c| matches!(c, ViewportCommand::BeginResize(_))),
        "{sent:?}"
    );
}

fn empty_bar(h: &Harness<'_, State>) -> Pos2 {
    centre(h, "Minimise") - vec2(200.0, 0.0)
}

#[test]
fn dragging_the_bar_moves_the_window() {
    let mut h = harness(960.0, 640.0, false);
    let bar = empty_bar(&h);
    let sent = drag(&mut h, bar);
    assert!(sent.contains(&ViewportCommand::StartDrag), "{sent:?}");
}

#[test]
fn a_double_click_on_the_bar_maximises_the_window() {
    let mut h = harness(960.0, 640.0, false);
    let bar = empty_bar(&h);
    let sent = frames(
        &mut h,
        vec![
            egui::Event::PointerMoved(bar),
            button(bar, true),
            button(bar, false),
            button(bar, true),
            button(bar, false),
        ],
    );
    assert!(sent.contains(&ViewportCommand::Maximized(true)), "{sent:?}");
}

#[test]
fn the_sidebars_brand_moves_the_window_too() {
    let mut h = harness(960.0, 640.0, false);
    let sent = drag(&mut h, pos2(100.0, 20.0));
    assert!(sent.contains(&ViewportCommand::StartDrag), "{sent:?}");
}

fn assert_resizes(h: &mut Harness<'_, State>, grips: &[(Pos2, ResizeDirection)]) {
    for &(at, direction) in grips {
        let sent = drag(h, at);
        assert!(
            sent.contains(&ViewportCommand::BeginResize(direction)),
            "{direction:?} at {at:?}: {sent:?}"
        );
    }
}

#[test]
fn the_edges_resize_the_window() {
    let mut h = harness(960.0, 640.0, false);
    assert_resizes(
        &mut h,
        &[
            (pos2(958.0, 320.0), ResizeDirection::East),
            (pos2(2.0, 320.0), ResizeDirection::West),
            (pos2(480.0, 638.0), ResizeDirection::South),
            (pos2(480.0, 1.0), ResizeDirection::North),
        ],
    );
}

/// Both points are inside an edge's strip as well as a corner's grip.
#[test]
fn a_corner_wins_where_it_overlaps_an_edge() {
    let mut h = harness(960.0, 640.0, false);
    assert_resizes(
        &mut h,
        &[
            (pos2(957.0, 637.0), ResizeDirection::SouthEast),
            (pos2(3.0, 3.0), ResizeDirection::NorthWest),
        ],
    );
}

#[test]
fn the_page_keeps_its_clicks() {
    let mut h = harness(960.0, 640.0, false);
    let models = centre(&h, "Models");
    let sent = click(&mut h, models);
    assert!(sent.is_empty(), "{sent:?}");
    h.run_steps(2);
    assert_eq!(h.state().gallery.page, Page::Models);
}

#[test]
fn a_narrow_window_has_the_buttons_in_its_header() {
    let mut h = harness(420.0, 560.0, false);
    let close = centre(&h, "Close");
    assert!(close.y < 40.0, "{close:?}");
    let sent = drag(&mut h, close - vec2(150.0, 0.0));
    assert!(sent.contains(&ViewportCommand::StartDrag), "{sent:?}");
    let shortcuts = centre(&h, "Shortcuts");
    let sent = click(&mut h, shortcuts);
    assert!(sent.is_empty(), "{sent:?}");
    h.run_steps(2);
    assert_eq!(h.state().gallery.page, Page::Shortcuts);
}

/// A window drawn with `bar` or `corner` alone, outside the gallery.
fn plain(width: f32, add: impl FnMut(&mut egui::Ui) + 'static) -> Harness<'static> {
    let mut add = add;
    let mut styled = false;
    let mut h = Harness::builder()
        .with_size((width, 400.0))
        .build_ui(move |ui| {
            if !styled {
                theme::apply(ui.ctx());
                styled = true;
            }
            add(ui);
        });
    h.run_steps(3);
    h
}

#[test]
fn a_long_title_stops_short_of_the_buttons() {
    let h = plain(360.0, |ui| {
        window::bar(
            ui,
            20.0,
            |ui| {
                ui.label("vinoPilot 0.4.1 · update to 0.4.2, and a good deal more");
            },
            |ui| {
                ui.label("Indexing");
            },
        );
    });
    let close = h.get_by_label("Close").rect();
    let window = h.ctx.content_rect();
    assert!(
        close.right() <= window.right() - window::BAR_GAP,
        "{close:?}"
    );
    let minimise = h.get_by_label("Minimise").rect();
    let beside = h.get_by_label("Indexing").rect();
    assert!(beside.right() < minimise.left(), "{beside:?}");
    let title = h.get_by_label_contains("vinoPilot 0.4.1").rect();
    assert!(title.left() < beside.left(), "{title:?}");
}

/// A header with `window::corner` in it, and the room `corner` asked for.
fn header_with_corner() -> (Harness<'static>, f32) {
    let room = std::rc::Rc::new(std::cell::Cell::new(0.0));
    let kept = room.clone();
    let h = plain(600.0, move |ui| {
        egui::Panel::top("header").show(ui, |ui| {
            kept.set(window::corner(ui));
            ui.label("Header");
        });
    });
    (h, room.get())
}

#[test]
fn corner_puts_the_buttons_in_the_window_corner() {
    let (h, room) = header_with_corner();
    let close = h.get_by_label("Close").rect();
    assert!(
        (close.right() - (600.0 - window::BAR_GAP)).abs() < 0.5,
        "{close:?}"
    );
    assert!((close.top() - window::BAR_GAP).abs() < 0.5, "{close:?}");
    assert_eq!(room, window::BAR_GAP + window::controls_width());
}

#[test]
fn corner_takes_no_room_in_the_headers_layout() {
    let (h, _) = header_with_corner();
    assert!(h.get_by_label("Header").rect().top() < 20.0);
}

/// The setting's group over the app's title bar, as a settings page has it.
fn title_bar_setting(system: bool, app_title_bar: bool) -> Harness<'static, (bool, bool, bool)> {
    let mut h = Harness::builder().with_size((600.0, 400.0)).build_ui_state(
        |ui, (system, app_title_bar, saved): &mut (bool, bool, bool)| {
            theme::apply(ui.ctx());
            *saved |= window::title_bar_group(ui, system, app_title_bar);
        },
        (system, app_title_bar, false),
    );
    h.run_steps(3);
    h
}

fn decorations(h: &Harness<'_, (bool, bool, bool)>) -> Vec<bool> {
    h.output()
        .viewport_output
        .get(&ViewportId::ROOT)
        .map(|v| {
            v.commands
                .iter()
                .filter_map(|c| match c {
                    ViewportCommand::Decorations(on) => Some(*on),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Skipped on a tiling desktop, where the group draws nothing.
#[test]
fn the_setting_swaps_the_title_bar_at_once_and_back() {
    if !window::app_title_bar() {
        return;
    }
    let mut h = title_bar_setting(false, true);
    for system in [true, false] {
        h.get_by_role_and_label(Role::Switch, "System title bar")
            .click_accesskit();
        let mut sent = Vec::new();
        for _ in 0..3 {
            h.step();
            sent.extend(decorations(&h));
        }
        assert_eq!(sent, [system]);
        assert_eq!(*h.state(), (system, !system, true));
    }
}

#[test]
fn a_window_already_in_line_with_the_setting_is_left_alone() {
    let mut h = plain(600.0, |ui| {
        let mut app_title_bar = window::app_title_bar_unless(true);
        window::follow_title_bar(ui.ctx(), &mut app_title_bar, true);
        assert_eq!(app_title_bar, window::app_title_bar_unless(true));
    });
    h.step();
    let sent = &h.output().viewport_output[&ViewportId::ROOT].commands;
    assert!(sent.is_empty(), "{sent:?}");
}
