//! The window's own title bar: minimise, maximise and close drawn by the app,
//! a header to drag it by, and edges to resize it from, for a window opened
//! without the desktop's decorations. The page's header is the title bar, so
//! the buttons sit in the app's colours instead of a strip above it.
//!
//! The desktop's bar does things this one can't: its window menu (egui has
//! no way to open it), its button layout setting, its shadow. So a tiling
//! compositor, which wants no buttons at all, keeps the desktop's (none),
//! [`title_bar_group`] is the setting that brings the desktop's back, and
//! `VINO_UI_TITLE_BAR=system` does so for one run. [`desktop_group`] offers
//! it with the desktop's colours.
//!
//! In an app: open the window with [`viewport`], drag the header with
//! [`drag`] before drawing into it, put [`controls`] at its right end, and
//! call [`edges`] last in the frame. A wide window, whose pages have a
//! sidebar and no header, gets [`bar`] above the page instead. A window with
//! a header at every width puts the buttons up in its corner with [`corner`].

use egui::{
    Align, Color32, CursorIcon, Id, Layout, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui,
    ViewportBuilder, ViewportCommand, WidgetInfo, pos2, vec2,
};

use crate::icons;
use crate::theme::{self, SystemColours, ThemeMode};
use crate::widgets::{self, Row};

/// A window button's square.
pub const BUTTON: f32 = 28.0;
/// The gap between two window buttons.
const BUTTON_GAP: f32 = 6.0;
/// How far in from the window's edge a resize can start. The scroll bar is
/// on the right edge, so this stays narrow enough to leave most of it.
const EDGE: f32 = 5.0;
/// A corner's grip, along each edge.
const CORNER: f32 = 14.0;
/// A window button's glyph stroke: on the icons' grid, a little lighter
/// than an icon's.
const GLYPH_STROKE: f32 = 1.6;
/// Close, pressed: the destructive red this much darker.
const CLOSE_PRESSED_DARKEN: f32 = 0.18;
const FOCUS_RING: f32 = 2.0;
/// The setting's name, for its row and its switch.
const THEME_LABEL: &str = "Theme";
const TITLE_BAR_LABEL: &str = "System title bar";
const COLOURS_LABEL: &str = "System colors";

/// Whether this desktop gets the app's title bar. `VINO_UI_TITLE_BAR=app` or
/// `system` decides; otherwise every desktop but a tiling one, where windows
/// have no title bars at all.
pub fn app_title_bar() -> bool {
    app_title_bar_unless(false)
}

/// [`app_title_bar`], unless the user's saved choice is the `system` one.
/// `VINO_UI_TITLE_BAR` still wins over the setting.
pub fn app_title_bar_unless(system: bool) -> bool {
    fixed_title_bar().unwrap_or(!system)
}

/// Whose title bar it is when the setting has no say: `Some(true)` for the
/// app's, `Some(false)` for the desktop's.
fn fixed_title_bar() -> Option<bool> {
    fixed_by(
        &std::env::var("VINO_UI_TITLE_BAR").unwrap_or_default(),
        &std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default(),
    )
}

fn fixed_by(forced: &str, desktops: &str) -> Option<bool> {
    match forced {
        "app" => Some(true),
        "system" => Some(false),
        _ => tiling(desktops).then_some(false),
    }
}

/// Brings an open window in line with the saved `system` choice, for one
/// changed in another window. Does nothing when it already is.
pub fn follow_title_bar(ctx: &egui::Context, app_title_bar: &mut bool, system: bool) {
    let wanted = app_title_bar_unless(system);
    if wanted != *app_title_bar {
        *app_title_bar = wanted;
        ctx.send_viewport_cmd(ViewportCommand::Decorations(!wanted));
    }
}

/// The settings page's Window group: a switch for the desktop's title bar in
/// place of the app's, off by default, that changes this window at once. True
/// when it was flipped, for the app to save `system`. Draws nothing where the
/// setting has no say.
pub fn title_bar_group(ui: &mut Ui, system: &mut bool, app_title_bar: &mut bool) -> bool {
    if fixed_title_bar().is_some() {
        return false;
    }
    widgets::group_label(ui, "Window");
    widgets::group(ui, |ui| title_bar_row(ui, system, app_title_bar))
}

/// [`title_bar_group`]'s row alone, for a settings popup without groups.
pub fn title_bar_row(ui: &mut Ui, system: &mut bool, app_title_bar: &mut bool) -> bool {
    if fixed_title_bar().is_some() {
        return false;
    }
    let mut changed = false;
    Row::new(TITLE_BAR_LABEL)
        .help("Use the desktop's title bar and window buttons.")
        .show(ui, |ui, _| {
            changed = widgets::switch(ui, system, TITLE_BAR_LABEL).changed();
        });
    if changed {
        follow_title_bar(ui.ctx(), app_title_bar, *system);
    }
    changed
}

/// The settings page's Appearance group: Light/Dark/System theme, the
/// desktop's colours (where available), and the desktop's title bar (where
/// not fixed). True when any of them changed, for the app to save them.
pub fn appearance_group(
    ui: &mut Ui,
    mode: &mut ThemeMode,
    title_bar: &mut bool,
    app_title_bar: &mut bool,
    colours: &mut bool,
) -> bool {
    widgets::group_label(ui, "Appearance");
    widgets::group(ui, |ui| {
        let theme = theme_row(ui, mode);
        let colours = system_colours_row(ui, colours);
        let title_bar = title_bar_row(ui, title_bar, app_title_bar);
        theme || colours || title_bar
    })
}

/// A segmented control for Light/Dark/System mode, System by default, that
/// changes this window at once. True when it changed, for the app to save
/// `mode`.
pub fn theme_row(ui: &mut Ui, mode: &mut ThemeMode) -> bool {
    let mut changed = false;
    Row::new(THEME_LABEL)
        .help("Follow the desktop, or pick light or dark.")
        .show(ui, |ui, _| {
            changed = widgets::segmented(
                ui,
                THEME_LABEL,
                mode,
                &[
                    (ThemeMode::System, "System"),
                    (ThemeMode::Light, "Light"),
                    (ThemeMode::Dark, "Dark"),
                ],
            );
        });
    if changed {
        theme::use_mode(ui.ctx(), *mode);
    }
    changed
}

/// [`title_bar_group`] with [`system_colours_row`] in it, for an app that
/// offers both. True when either was flipped, for the app to save them.
pub fn desktop_group(
    ui: &mut Ui,
    title_bar: &mut bool,
    app_title_bar: &mut bool,
    colours: &mut bool,
) -> bool {
    if fixed_title_bar().is_some() && theme::found(ui.ctx()).is_none() {
        return false;
    }
    widgets::group_label(ui, "Window");
    widgets::group(ui, |ui| {
        let title_bar = title_bar_row(ui, title_bar, app_title_bar);
        let colours = system_colours_row(ui, colours);
        title_bar || colours
    })
}

/// A switch for the desktop's colours in place of ours, off by default, that
/// changes this window at once. True when it was flipped, for the app to save
/// `system`. Draws nothing on a desktop that says no colours.
pub fn system_colours_row(ui: &mut Ui, system: &mut bool) -> bool {
    let help = match theme::found(ui.ctx()) {
        Some(SystemColours::Scheme(_)) => "Use the desktop's color scheme.",
        Some(SystemColours::Accent(_)) => "Use the desktop's accent color.",
        None => return false,
    };
    let mut changed = false;
    Row::new(COLOURS_LABEL).help(help).show(ui, |ui, _| {
        changed = widgets::switch(ui, system, COLOURS_LABEL).changed();
    });
    if changed {
        theme::use_system_colours(ui.ctx(), *system);
    }
    changed
}

fn tiling(desktops: &str) -> bool {
    const TILING: [&str; 6] = ["sway", "i3", "Hyprland", "niri", "river", "qtile"];
    desktops
        .split(':')
        .any(|name| TILING.iter().any(|t| name.eq_ignore_ascii_case(t)))
}

/// The window without the desktop's decorations when the app draws its own.
pub fn viewport(builder: ViewportBuilder, app_title_bar: bool) -> ViewportBuilder {
    builder.with_decorations(!app_title_bar)
}

/// Whether the window fills the screen, maximised or full screen: it then
/// has no edges to resize from and no outline.
pub fn maximised(ui: &Ui) -> bool {
    ui.input(|input| {
        let viewport = input.viewport();
        viewport.maximized.unwrap_or(false) || viewport.fullscreen.unwrap_or(false)
    })
}

/// Makes `rect` the handle the window moves by: a press and drag moves it, a
/// double click maximises or restores it. Call it before drawing what is in
/// `rect`, so the buttons and tabs there still take their own clicks.
pub fn drag(ui: &Ui, rect: Rect, id: &str) -> Response {
    let response = ui.interact(
        rect,
        Id::unique(("vino-window-drag", id)),
        Sense::click_and_drag(),
    );
    if response.double_clicked() {
        let maximised = maximised(ui);
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::Maximized(!maximised));
    } else if response.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
    response
}

#[derive(Clone, Copy)]
enum Action {
    Minimise,
    Maximise,
    Restore,
    Close,
}

impl Action {
    fn name(self) -> &'static str {
        match self {
            Action::Minimise => "Minimise",
            Action::Maximise => "Maximise",
            Action::Restore => "Restore",
            Action::Close => "Close",
        }
    }

    fn path(self) -> &'static str {
        match self {
            Action::Minimise => "M7 12h10",
            Action::Maximise => "M7 7h10v10H7z",
            Action::Restore => "M7 10h7v7H7z M10 10V7h7v7h-3",
            Action::Close => "M7 7l10 10M17 7 7 17",
        }
    }
}

/// Minimise, maximise (or restore) and close, right to left from the end of
/// the space they are given, centred on its height.
pub fn controls(ui: &mut Ui) {
    let maximise = if maximised(ui) {
        Action::Restore
    } else {
        Action::Maximise
    };
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = BUTTON_GAP;
        for action in [Action::Close, maximise, Action::Minimise] {
            if button(ui, action).clicked() {
                ui.ctx().send_viewport_cmd(match action {
                    Action::Minimise => ViewportCommand::Minimized(true),
                    Action::Maximise => ViewportCommand::Maximized(true),
                    Action::Restore => ViewportCommand::Maximized(false),
                    Action::Close => ViewportCommand::Close,
                });
            }
        }
    });
}

/// How far the buttons sit from the window's top and right edges in [`bar`]:
/// up in the corner, where a desktop's own are, and clear of the strip along
/// each edge that resizes the window ([`edges`]).
pub const BAR_GAP: f32 = 8.0;
/// How much lower than the buttons the bar's title starts. With `BAR_GAP`
/// it leaves the title's row centred on the sidebar logo's.
const TITLE_DROP: f32 = 7.0;
/// The least room between the bar's title and what is beside the buttons.
const TITLE_GAP: f32 = 12.0;

/// A wide window's bar, above the page and beside the sidebar: the page's
/// `title` at `inset` from the left, [`controls`] in the top right corner,
/// and `beside` to their left (a status chip, or nothing). All of it drags
/// the window. A top panel of `root`: show it after the sidebar's panel and
/// before the page's.
pub fn bar(root: &mut Ui, inset: f32, title: impl FnOnce(&mut Ui), beside: impl FnOnce(&mut Ui)) {
    let p = theme::palette(root.ctx());
    egui::Panel::top("window-bar")
        .show_separator_line(false)
        .frame(egui::Frame::NONE.fill(p.bg).inner_margin(egui::Margin {
            left: inset as i8,
            right: BAR_GAP as i8,
            top: BAR_GAP as i8,
            bottom: 6,
        }))
        .show(root, |ui| {
            drag(ui, ui.clip_rect(), "bar");
            ui.style_mut().interaction.selectable_labels = false;
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                buttons_and_beside(ui, beside);
                ui.add_space(TITLE_GAP);
                title_in_what_is_left(ui, title);
            });
        });
}

/// Laid out first, from the right, so the title only gets what they leave
/// (pinned by `tests/window.rs::a_long_title_stops_short_of_the_buttons`).
/// `beside` is as high as a button, so it is centred on them.
fn buttons_and_beside(ui: &mut Ui, beside: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(
        vec2(controls_width(), BUTTON),
        Layout::right_to_left(Align::Center),
        controls,
    );
    ui.add_space(4.0);
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), BUTTON),
        Layout::right_to_left(Align::Center),
        beside,
    );
}

/// The title, clipped to what is left of the bar.
fn title_in_what_is_left(ui: &mut Ui, title: impl FnOnce(&mut Ui)) {
    ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
        let clip = ui.max_rect().intersect(ui.clip_rect());
        ui.set_clip_rect(clip);
        ui.vertical(|ui| {
            ui.add_space(TITLE_DROP);
            ui.horizontal(title);
        });
    });
}

/// [`controls`] up in the window's top right corner, [`BAR_GAP`] from its
/// top and right edges, for a window with a header at every width and no
/// [`bar`]. They take no room in `ui`'s layout: keep the width this returns
/// clear at the right end of the header's rows that reach the corner, measured
/// from the window's right edge.
pub fn corner(ui: &mut Ui) -> f32 {
    let window = ui.ctx().content_rect();
    let room = BAR_GAP + controls_width();
    let rect = Rect::from_min_size(
        pos2(window.right() - room, window.top() + BAR_GAP),
        vec2(controls_width(), BUTTON),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::right_to_left(Align::Center)),
    );
    child.set_clip_rect(rect.expand(4.0));
    controls(&mut child);
    room
}

/// The width [`controls`] takes, for laying out what sits beside them.
pub fn controls_width() -> f32 {
    3.0 * BUTTON + 2.0 * BUTTON_GAP
}

fn button(ui: &mut Ui, action: Action) -> Response {
    let p = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(BUTTON, BUTTON), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, action.name()));
    let response = response.on_hover_text(action.name());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let (fill, color) = button_colours(
        p,
        action,
        response.is_pointer_button_down_on(),
        response.hovered(),
    );
    let painter = ui.painter();
    painter.rect_filled(rect, BUTTON / 2.0, fill);
    let glyph = Rect::from_center_size(rect.center(), vec2(icons::SIZE, icons::SIZE));
    icons::paint_path(painter, glyph, action.path(), GLYPH_STROKE, color);
    if response.has_focus() {
        painter.circle_stroke(
            rect.center(),
            BUTTON / 2.0 + FOCUS_RING,
            Stroke::new(FOCUS_RING, p.accent),
        );
    }
    response
}

/// Fill and glyph colour: Close in the destructive red under the pointer, as
/// a desktop's is; the others ghost buttons.
fn button_colours(
    p: &theme::Palette,
    action: Action,
    pressed: bool,
    hovered: bool,
) -> (Color32, Color32) {
    match action {
        Action::Close if pressed => (
            p.danger.lerp_to_gamma(Color32::BLACK, CLOSE_PRESSED_DARKEN),
            p.danger_text,
        ),
        Action::Close if hovered => (p.danger, p.danger_text),
        _ if pressed => (p.pressed, p.text),
        _ if hovered => (p.field, p.text),
        _ => (Color32::TRANSPARENT, p.muted),
    }
}

/// The window's edges and corners to resize it from, and a hairline round it
/// so it stands apart from a window of the same colour behind: the desktop
/// draws neither without its decorations. Call it last in the frame, so the
/// edges are on top of what is under them. Nothing when maximised.
pub fn edges(ui: &Ui) {
    if maximised(ui) {
        return;
    }
    let window = ui.ctx().content_rect();
    for (i, (direction, rect)) in grips(window).into_iter().enumerate().rev() {
        let response = ui.interact(rect, Id::unique(("vino-window-edge", i)), Sense::drag());
        if response.hovered() || response.dragged() {
            ui.ctx().set_cursor_icon(cursor(direction));
        }
        if response.drag_started_by(egui::PointerButton::Primary) {
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::BeginResize(direction));
        }
    }
    let p = theme::palette(ui.ctx());
    ui.ctx()
        .layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            Id::unique("vino-window-outline"),
        ))
        .rect_stroke(
            window,
            0.0,
            Stroke::new(1.0_f32, p.rule_strong),
            StrokeKind::Inside,
        );
}

/// The four corners, then the four edges. egui gives the pointer to the
/// last one registered, so [`edges`] registers them in reverse and a corner
/// wins where it overlaps an edge (pinned by
/// `tests/window.rs::a_corner_wins_where_it_overlaps_an_edge`).
fn grips(r: Rect) -> [(egui::ResizeDirection, Rect); 8] {
    use egui::ResizeDirection as D;
    let (l, t, rt, b) = (r.left(), r.top(), r.right(), r.bottom());
    [
        (
            D::NorthWest,
            Rect::from_min_max(pos2(l, t), pos2(l + CORNER, t + CORNER)),
        ),
        (
            D::NorthEast,
            Rect::from_min_max(pos2(rt - CORNER, t), pos2(rt, t + CORNER)),
        ),
        (
            D::SouthWest,
            Rect::from_min_max(pos2(l, b - CORNER), pos2(l + CORNER, b)),
        ),
        (
            D::SouthEast,
            Rect::from_min_max(pos2(rt - CORNER, b - CORNER), pos2(rt, b)),
        ),
        (D::North, Rect::from_min_max(pos2(l, t), pos2(rt, t + EDGE))),
        (D::South, Rect::from_min_max(pos2(l, b - EDGE), pos2(rt, b))),
        (D::West, Rect::from_min_max(pos2(l, t), pos2(l + EDGE, b))),
        (D::East, Rect::from_min_max(pos2(rt - EDGE, t), pos2(rt, b))),
    ]
}

fn cursor(direction: egui::ResizeDirection) -> CursorIcon {
    use egui::ResizeDirection as D;
    match direction {
        D::North => CursorIcon::ResizeNorth,
        D::South => CursorIcon::ResizeSouth,
        D::West => CursorIcon::ResizeWest,
        D::East => CursorIcon::ResizeEast,
        D::NorthWest => CursorIcon::ResizeNorthWest,
        D::NorthEast => CursorIcon::ResizeNorthEast,
        D::SouthWest => CursorIcon::ResizeSouthWest,
        D::SouthEast => CursorIcon::ResizeSouthEast,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiling_compositors_keep_no_title_bar() {
        assert!(tiling("sway"));
        assert!(tiling("Hyprland"));
        assert!(tiling("niri:GNOME"));
        assert!(!tiling("KDE"));
        assert!(!tiling("GNOME"));
        assert!(!tiling("ubuntu:GNOME"));
        assert!(!tiling(""));
    }

    #[test]
    fn the_setting_has_a_say_unless_the_variable_or_a_tiling_desktop_decides() {
        assert_eq!(fixed_by("", "KDE"), None);
        assert_eq!(fixed_by("", "ubuntu:GNOME"), None);
        assert_eq!(fixed_by("", "sway"), Some(false));
        assert_eq!(fixed_by("app", "sway"), Some(true));
        assert_eq!(fixed_by("app", "KDE"), Some(true));
        assert_eq!(fixed_by("system", "KDE"), Some(false));
    }
    /// Runs `add` as a page would, on a desktop that says `colours`, and
    /// names the switches it drew.
    fn switches(colours: Option<SystemColours>, mut add: impl FnMut(&mut Ui)) -> Vec<String> {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        theme::apply(&ctx);
        theme::pretend(&ctx, colours);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| add(ui));
        output.textures_delta.clear();
        let tree = output.platform_output.accesskit_update.unwrap();
        tree.nodes
            .iter()
            .filter(|(_, node)| node.role() == Role::Switch)
            .filter_map(|(_, node)| node.label().map(str::to_owned))
            .collect()
    }

    #[test]
    fn the_colours_are_offered_only_where_the_desktop_has_some() {
        let row = |ui: &mut Ui| {
            system_colours_row(ui, &mut false);
        };
        let scheme = SystemColours::Scheme(theme::system_tests::NORDIC);
        let accent = SystemColours::Accent(Color32::RED);
        assert_eq!(switches(Some(scheme), row), [COLOURS_LABEL]);
        assert_eq!(switches(Some(accent), row), [COLOURS_LABEL]);
        assert!(switches(None, row).is_empty());
    }

    #[test]
    fn the_group_holds_both_settings() {
        let accent = SystemColours::Accent(Color32::RED);
        let drawn = switches(Some(accent), |ui| {
            desktop_group(ui, &mut false, &mut true, &mut false);
        });
        let mut wanted = vec![COLOURS_LABEL];
        if fixed_title_bar().is_none() {
            wanted.insert(0, TITLE_BAR_LABEL);
        }
        assert_eq!(drawn, wanted);
    }

    #[test]
    fn theme_mode_round_trips_and_defaults_to_system() {
        for mode in ThemeMode::ALL {
            assert_eq!(ThemeMode::parse(mode.as_str()), mode);
            assert_eq!(mode.to_string().parse::<ThemeMode>().unwrap(), mode);
        }
        assert_eq!(ThemeMode::parse("LIGHT"), ThemeMode::Light);
        assert_eq!(ThemeMode::parse("  dark  "), ThemeMode::Dark);
        assert_eq!(ThemeMode::parse("unknown"), ThemeMode::System);
        assert_eq!(ThemeMode::parse(""), ThemeMode::System);
    }

    #[test]
    fn use_mode_switches_theme_immediately() {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        assert_eq!(theme::mode(&ctx), ThemeMode::System);
        theme::use_mode(&ctx, ThemeMode::Light);
        assert_eq!(theme::mode(&ctx), ThemeMode::Light);
        assert_eq!(ctx.theme(), egui::Theme::Light);
        theme::use_mode(&ctx, ThemeMode::Dark);
        assert_eq!(theme::mode(&ctx), ThemeMode::Dark);
        assert_eq!(ctx.theme(), egui::Theme::Dark);
    }

    #[test]
    fn appearance_group_offers_theme_and_desktop_switches() {
        let accent = SystemColours::Accent(Color32::RED);
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        theme::apply(&ctx);
        theme::pretend(&ctx, Some(accent));
        let mut mode = ThemeMode::System;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            appearance_group(ui, &mut mode, &mut false, &mut true, &mut false);
        });
        output.textures_delta.clear();
        let tree = output.platform_output.accesskit_update.unwrap();
        let radio_groups: Vec<_> = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.role() == Role::RadioGroup)
            .filter_map(|(_, node)| node.label().map(str::to_owned))
            .collect();
        assert_eq!(radio_groups, [THEME_LABEL]);
        let drawn: Vec<_> = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.role() == Role::Switch)
            .filter_map(|(_, node)| node.label().map(str::to_owned))
            .collect();
        let mut wanted = vec![COLOURS_LABEL];
        if fixed_title_bar().is_none() {
            wanted.push(TITLE_BAR_LABEL);
        }
        assert_eq!(drawn, wanted);
    }
}
