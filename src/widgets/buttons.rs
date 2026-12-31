//! The five kinds of button, toggle buttons and connected split buttons.

use egui::{
    Align, Color32, CornerRadius, FontFamily, FontId, Layout, Popup, Rect, Response, Role, Sense,
    Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2,
};

use super::{
    CONTROL_HEIGHT, ICON, LARGE_HEIGHT, SMALL_HEIGHT, faded, lerp_color, paint_chevron,
    paint_focus_ring, paint_spinner, palette,
};
use crate::icons::{self, Icon};
use crate::theme::{self, Palette, motion, shape};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    /// Ink on light, near-white on dark: one per view.
    Primary,
    /// Soft filled container between `Primary` and `Secondary` for contextual
    /// recommended actions without spending the view's single primary button.
    Tonal,
    /// Field-coloured with a rule.
    Secondary,
    /// Bare text until hovered.
    Ghost,
    /// Deep red with white text: only inside a confirmation.
    Destructive,
}

/// How tall a button is, and with it its padding, text and icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonSize {
    /// [`SMALL_HEIGHT`]: list rows and banners.
    Small,
    /// [`CONTROL_HEIGHT`].
    #[default]
    Medium,
    /// [`LARGE_HEIGHT`]: the one thing a view is for.
    Large,
}

struct SizeMetrics {
    height: f32,
    padding: f32,
    text: f32,
    icon: f32,
    /// The corner while pressed; at rest the ends are fully round.
    pressed_corner: f32,
}

impl ButtonSize {
    fn metrics(self) -> SizeMetrics {
        match self {
            ButtonSize::Small => SizeMetrics {
                height: SMALL_HEIGHT,
                padding: 12.0,
                text: 12.5,
                icon: ICON,
                pressed_corner: 6.0,
            },
            ButtonSize::Medium => SizeMetrics {
                height: CONTROL_HEIGHT,
                padding: 14.0,
                text: 13.5,
                icon: ICON,
                pressed_corner: shape::SMALL,
            },
            ButtonSize::Large => SizeMetrics {
                height: LARGE_HEIGHT,
                padding: 20.0,
                text: 14.0,
                icon: 20.0,
                pressed_corner: shape::MEDIUM,
            },
        }
    }
}

/// Between a button's icon and the text after it.
const ICON_TEXT_GAP: f32 = 6.0;
/// The inner corners of a split button's halves, at rest and once hovered or
/// pressed, and the gap between them.
const SPLIT_INNER: f32 = shape::EXTRA_SMALL;
const SPLIT_INNER_LIT: f32 = shape::SMALL;
const SPLIT_GAP: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Corners {
    All,
    Leading,
    Trailing,
}

impl Corners {
    fn radius(self, outer: f32, inner: f32) -> CornerRadius {
        let (outer, inner) = (outer.round() as u8, inner.round() as u8);
        let (west, east) = match self {
            Corners::All => (outer, outer),
            Corners::Leading => (outer, inner),
            Corners::Trailing => (inner, outer),
        };
        CornerRadius {
            nw: west,
            sw: west,
            ne: east,
            se: east,
        }
    }
}

struct ButtonStates {
    rest: Color32,
    hovered: Color32,
    pressed: Color32,
    stroke: Stroke,
    text: Color32,
    active_text: Color32,
}

struct ButtonMetrics {
    width: f32,
    height: f32,
    text_w: f32,
    /// The icon and its gap to the text.
    icon_w: f32,
    icon: f32,
    pressed_corner: f32,
    galley: std::sync::Arc<egui::Galley>,
}

impl ButtonKind {
    /// The fill, outline and text colour at rest, hovered and pressed.
    fn states(self, p: &Palette) -> ButtonStates {
        match self {
            ButtonKind::Primary => ButtonStates {
                rest: p.primary_fill,
                hovered: p.primary_held(0.12),
                pressed: p.primary_held(0.22),
                stroke: Stroke::NONE,
                text: p.primary_text,
                active_text: p.primary_text,
            },
            ButtonKind::Tonal => ButtonStates {
                rest: p.tonal_fill,
                hovered: p.tonal_fill.lerp_to_gamma(p.primary_fill, 0.08),
                pressed: p.tonal_fill.lerp_to_gamma(p.primary_fill, 0.16),
                stroke: Stroke::NONE,
                text: p.text,
                active_text: p.text,
            },
            ButtonKind::Secondary => ButtonStates {
                rest: p.field,
                hovered: p.hovered(),
                pressed: p.pressed,
                stroke: Stroke::new(1.0_f32, p.rule_strong),
                text: p.text,
                active_text: p.text,
            },
            ButtonKind::Ghost => ButtonStates {
                rest: Color32::TRANSPARENT,
                hovered: p.field,
                pressed: p.pressed,
                stroke: Stroke::NONE,
                text: p.muted,
                active_text: p.text,
            },
            ButtonKind::Destructive => ButtonStates {
                rest: p.danger,
                hovered: p.danger.lerp_to_gamma(Color32::BLACK, 0.1),
                pressed: p.danger.lerp_to_gamma(Color32::BLACK, 0.18),
                stroke: Stroke::NONE,
                text: p.danger_text,
                active_text: p.danger_text,
            },
        }
    }

    fn look(self, p: &Palette, hover_t: f32, press_t: f32) -> (Color32, Stroke, Color32) {
        let s = self.states(p);
        let fill = lerp_color(lerp_color(s.rest, s.hovered, hover_t), s.pressed, press_t);
        let text = lerp_color(s.text, s.active_text, hover_t.max(press_t));
        (fill, s.stroke, text)
    }

    fn text_weight(self) -> FontFamily {
        match self {
            ButtonKind::Primary | ButtonKind::Tonal | ButtonKind::Destructive => theme::semibold(),
            ButtonKind::Secondary | ButtonKind::Ghost => theme::medium(),
        }
    }
}

/// A button in one of the five kinds, with an optional icon before its text.
/// Its ends are round at rest and square up under a press (pinned by
/// `widgets::tests::a_button_is_round_and_squares_up_when_pressed`).
pub struct Button {
    kind: ButtonKind,
    text: String,
    icon: Option<Icon>,
    size: ButtonSize,
    min_width: f32,
    busy: bool,
    /// For a toggle button, whether it is on.
    on: Option<bool>,
    corners: Corners,
}

impl Button {
    pub fn new(kind: ButtonKind, text: impl Into<String>) -> Self {
        Button {
            kind,
            text: text.into(),
            icon: None,
            size: ButtonSize::Medium,
            min_width: 0.0,
            busy: false,
            on: None,
            corners: Corners::All,
        }
    }

    pub fn primary(text: impl Into<String>) -> Self {
        Button::new(ButtonKind::Primary, text)
    }

    pub fn tonal(text: impl Into<String>) -> Self {
        Button::new(ButtonKind::Tonal, text)
    }

    pub fn secondary(text: impl Into<String>) -> Self {
        Button::new(ButtonKind::Secondary, text)
    }

    pub fn ghost(text: impl Into<String>) -> Self {
        Button::new(ButtonKind::Ghost, text)
    }

    pub fn destructive(text: impl Into<String>) -> Self {
        Button::new(ButtonKind::Destructive, text)
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    pub fn small(self) -> Self {
        self.size(ButtonSize::Small)
    }

    pub fn large(self) -> Self {
        self.size(ButtonSize::Large)
    }

    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }

    /// While its work is under way: a spinner in the icon's place, and clicks
    /// do nothing (pinned by `widgets::tests::a_busy_button_takes_no_clicks`).
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    fn metrics(&self, ui: &Ui) -> ButtonMetrics {
        let size = self.size.metrics();
        let galley = ui.painter().layout_no_wrap(
            self.text.clone(),
            FontId::new(size.text, self.kind.text_weight()),
            Color32::PLACEHOLDER,
        );
        let text_w = if self.text.is_empty() {
            0.0
        } else {
            galley.size().x
        };
        let has_icon = self.icon.is_some() || self.busy;
        let icon_w = match (has_icon, text_w > 0.0) {
            (true, true) => size.icon + ICON_TEXT_GAP,
            (true, false) => size.icon,
            (false, _) => 0.0,
        };
        let width = if self.text.is_empty() && has_icon {
            size.height
        } else {
            (text_w + icon_w + 2.0 * size.padding).max(self.min_width)
        };
        ButtonMetrics {
            width,
            height: size.height,
            text_w,
            icon_w,
            icon: size.icon,
            pressed_corner: size.pressed_corner,
            galley,
        }
    }

    fn look(&self, p: &Palette, hover_t: f32, press_t: f32) -> (Color32, Stroke, Color32) {
        if self.on == Some(true) {
            let fill = lerp_color(
                p.tint,
                p.tint.gamma_multiply(theme::TINT_HOVER),
                hover_t.max(press_t),
            );
            return (fill, Stroke::NONE, p.accent);
        }
        self.kind.look(p, hover_t, press_t)
    }
}

impl egui::Widget for Button {
    fn ui(self, ui: &mut Ui) -> Response {
        let p = palette(ui);
        let enabled = ui.is_enabled();
        let live = enabled && !self.busy;
        let ButtonMetrics {
            width,
            height,
            text_w,
            icon_w,
            icon: icon_size,
            pressed_corner,
            galley,
        } = self.metrics(ui);
        let sense = if live { Sense::click() } else { Sense::hover() };
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
        let text = self.text.clone();
        response.widget_info(|| match self.on {
            Some(on) => WidgetInfo::selected(Role::Button, live, on, &text),
            None => WidgetInfo::labeled(Role::Button, live, &text),
        });
        if !ui.is_rect_visible(rect) {
            return response;
        }
        let ctx = ui.ctx();
        let hovered = response.hovered() && live;
        let menu_open = self.corners == Corners::Trailing
            && Popup::is_id_open(ctx, Popup::default_response_id(&response));
        let hover_t = theme::animate_effect(ctx, response.id.with("hover"), hovered);
        let press_t = motion::press(ctx, &response);
        let open_t = theme::animate_spatial(ctx, response.id.with("open"), menu_open);
        let on_t = theme::animate_spatial(ctx, response.id.with("on"), self.on == Some(true));
        let (fill, stroke, color) = self.look(p, hover_t.max(open_t.min(1.0)), press_t);

        let round = shape::full(height);
        let rest = shape::morph(round, pressed_corner, on_t, height);
        let outer = shape::morph(rest, pressed_corner, press_t, height);
        let lit = hover_t.max(press_t);
        let inner = shape::morph(SPLIT_INNER, SPLIT_INNER_LIT, lit, height);
        let inner = shape::morph(inner, round, open_t, height);
        let painter = ui.painter();
        painter.rect(
            rect,
            self.corners.radius(outer, inner),
            faded(fill, enabled),
            Stroke::new(stroke.width, faded(stroke.color, enabled)),
            StrokeKind::Inside,
        );
        let color = faded(color, enabled);
        let mut x = rect.center().x - (text_w + icon_w) / 2.0;
        let icon_rect = Rect::from_center_size(
            pos2(x + icon_size / 2.0, rect.center().y),
            vec2(icon_size, icon_size),
        );
        if self.busy {
            paint_spinner(ui, icon_rect.shrink(1.0), color);
        } else if self.corners == Corners::Trailing {
            let angle = open_t * std::f32::consts::PI;
            paint_chevron(painter, icon_rect.center(), 8.0, angle, color);
        } else if let Some(icon) = self.icon {
            icons::paint(painter, icon_rect, icon, color);
        }
        x += icon_w;
        if text_w > 0.0 {
            painter.galley(
                pos2(x, rect.center().y - galley.size().y / 2.0),
                galley,
                color,
            );
        }
        if response.has_focus() {
            paint_focus_ring(painter, rect.expand(2.0), outer + 2.0, p);
        }
        response
    }
}

/// What [`split_button`] returns: the leading action's response, the trailing
/// chevron button's response, and whatever the menu closure returned while open.
pub struct SplitResponse<R> {
    pub primary: Response,
    pub menu: Response,
    pub menu_output: Option<R>,
}

/// A leading action button paired with a connected chevron menu trigger, which
/// rounds into a circle and turns its chevron over while the menu is open.
/// Sized up front so it keeps left-to-right order inside a [`crate::Row`] (pinned by
/// `widgets::tests::a_split_button_runs_its_action_and_opens_its_menu`).
pub fn split_button<R>(
    ui: &mut Ui,
    mut button: Button,
    menu_name: &str,
    menu: impl FnOnce(&mut Ui) -> R,
) -> SplitResponse<R> {
    button.corners = Corners::Leading;
    let metrics = button.metrics(ui);
    let lead_w = metrics.width;
    let height = metrics.height;
    let trigger_w = height;
    let total_w = lead_w + SPLIT_GAP + trigger_w;
    let mut trigger = Button::new(button.kind, "")
        .icon(Icon::ChevronDown)
        .size(button.size);
    trigger.corners = Corners::Trailing;

    ui.allocate_ui_with_layout(
        vec2(total_w, height),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = SPLIT_GAP;
            let primary = ui.add(button);
            let menu_btn = ui.add(trigger);
            let enabled = ui.is_enabled();
            menu_btn.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, menu_name));
            let menu_btn = menu_btn.on_hover_text(menu_name);
            let menu_output = egui::Popup::menu(&menu_btn)
                .show(menu)
                .map(|inner| inner.inner);
            SplitResponse {
                primary,
                menu: menu_btn,
                menu_output,
            }
        },
    )
    .inner
}

/// An icon-only button, round, named for a screen reader and on hover.
pub fn icon_button(ui: &mut Ui, kind: ButtonKind, icon: Icon, name: &str) -> Response {
    icon_button_sized(ui, kind, ButtonSize::Medium, icon, name)
}

/// [`icon_button`] at another size: [`ButtonSize::Large`] for a player's Play.
pub fn icon_button_sized(
    ui: &mut Ui,
    kind: ButtonKind,
    size: ButtonSize,
    icon: Icon,
    name: &str,
) -> Response {
    let response = ui.add(Button::new(kind, "").icon(icon).size(size));
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, name));
    response.on_hover_text(name)
}

/// An icon-only button that stays on: mute, pin, bold. Round when off and a
/// tinted squircle when on, so its shape says it as well as its colour
/// (pinned by `widgets::tests::a_toggle_button_says_whether_it_is_on`).
pub fn toggle_button(
    ui: &mut Ui,
    on: &mut bool,
    kind: ButtonKind,
    icon: Icon,
    name: &str,
) -> Response {
    let mut button = Button::new(kind, "").icon(icon);
    button.on = Some(*on);
    let mut response = ui.add(button);
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let (enabled, is_on) = (ui.is_enabled(), *on);
    response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, is_on, name));
    response.on_hover_text(name)
}

const COPIED_FOR: f64 = 1.5;

/// A small secondary button that copies `text` to the clipboard and briefly
/// confirms with `"Copied"` before resetting to `label` (pinned by
/// `widgets::tests::a_copy_button_confirms_and_resets`).
pub fn copy_button(ui: &mut Ui, text: &str, label: &str) -> Response {
    let id = ui.next_auto_id().with(("vino-copy", label));
    let now = ui.input(|i| i.time);
    let copied_at = ui.data(|d| d.get_temp::<f64>(id));
    let recently_copied = copied_at.is_some_and(|at| now - at < COPIED_FOR);
    if let Some(at) = copied_at
        && now - at < COPIED_FOR
    {
        let left = (COPIED_FOR - (now - at)).max(0.05);
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs_f64(left));
    }
    let button = if recently_copied {
        Button::secondary("Copied").icon(Icon::Check).small()
    } else {
        Button::secondary(label).small()
    };
    let response = ui.add(button);
    if response.clicked() {
        ui.ctx().copy_text(text.to_owned());
        ui.data_mut(|d| d.insert_temp(id, now));
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs_f64(COPIED_FOR));
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{DARK, LIGHT, contrast, system_tests};

    #[test]
    fn a_buttons_text_reads_at_rest_hovered_and_pressed() {
        let ours = [("dark".to_owned(), DARK), ("light".to_owned(), LIGHT)];
        for (name, p) in ours.into_iter().chain(system_tests::palettes()) {
            for kind in [
                ButtonKind::Primary,
                ButtonKind::Tonal,
                ButtonKind::Secondary,
                ButtonKind::Ghost,
                ButtonKind::Destructive,
            ] {
                for (hover, press) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)] {
                    let (fill, _, text) = kind.look(&p, hover, press);
                    for ground in [p.bg, p.surface] {
                        let ratio = contrast(text, ground.blend(fill));
                        assert!(
                            ratio >= 4.5,
                            "{name}: {kind:?} at {hover}, {press} is {ratio:.2}:1"
                        );
                    }
                }
            }
            let mut toggle = Button::ghost("");
            toggle.on = Some(true);
            for (hover, press) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)] {
                let (fill, _, text) = toggle.look(&p, hover, press);
                for ground in [p.bg, p.surface] {
                    let ratio = contrast(text, ground.blend(fill));
                    assert!(
                        ratio >= 4.5,
                        "{name}: active toggle_button at {hover}, {press} is {ratio:.2}:1"
                    );
                }
            }
        }
    }
}
