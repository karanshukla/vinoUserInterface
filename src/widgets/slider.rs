//! A value picked by dragging, with the number beside it.

use std::ops::RangeInclusive;

use egui::accesskit::{Action, ActionData};
use egui::emath::Numeric;
use egui::{
    Color32, CornerRadius, EventFilter, FontId, Key, LayerId, Order, Rect, Response, Sense, Ui,
    Vec2, WidgetInfo, pos2, vec2,
};

use super::{faded, palette, small};
use crate::theme::{self, Palette, motion, shape};

const HEIGHT: f32 = 28.0;
const TRACK: f32 = 12.0;
const HANDLE: Vec2 = vec2(4.0, 26.0);
/// The handle thins out while it is held.
const HANDLE_HELD: f32 = 2.0;
/// The bare strip between the handle and the track on each side of it.
const GAP: f32 = 5.0;
const INNER_CORNER: f32 = 2.0;
/// The dot that marks the track's far end.
const STOP: f32 = 4.0;
/// The bar's width when nothing asks for another.
const NARROWEST: f32 = 48.0;
const WIDEST: f32 = 200.0;
/// How many steps Page Up and Page Down take.
const PAGE: f64 = 10.0;
/// Arrow presses from one end to the other when no step is set.
const KEY_STEPS: f64 = 100.0;
/// On a logarithmic scale from 0, the share of the bar that means 0.
const ZERO_ROOM: f64 = 0.04;

/// A slider: a thick track that ends short of a tall, thin handle, with an
/// optional number box to type in. The arrow keys, Page Up, Page Down, Home and
/// End move it (pinned by `widgets::tests::a_slider_moves_from_the_keyboard`).
///
/// ```
/// # use vino_user_interface::{Row, Slider, egui::Ui};
/// # fn ui(ui: &mut Ui, minutes: &mut u32) {
/// Row::new("Unload after").show(ui, |ui, named| {
///     Slider::new(minutes, 0..=120).suffix(" min").zero("Never").show(ui, named);
/// });
/// # }
/// ```
#[must_use = "call .show(ui, named), or add it with a .name()"]
pub struct Slider<'a, Num> {
    value: &'a mut Num,
    range: RangeInclusive<Num>,
    name: &'a str,
    suffix: &'a str,
    zero: Option<&'a str>,
    ends: Option<(&'a str, &'a str)>,
    step: Option<f64>,
    key_step: Option<f64>,
    decimals: Option<usize>,
    logarithmic: bool,
    number: bool,
    dimmed: bool,
    width: Option<f32>,
}

/// What a slider's position means, apart from the widget (pinned by
/// `widgets::slider::tests`).
#[derive(Debug, Clone, Copy)]
struct Scale {
    min: f64,
    max: f64,
    step: Option<f64>,
    key_step: Option<f64>,
    logarithmic: bool,
    /// The smallest value above 0 a logarithmic scale can tell from it.
    finest: f64,
}

impl Scale {
    fn clamp(&self, value: f64) -> f64 {
        value.clamp(self.min.min(self.max), self.min.max(self.max))
    }

    /// 0 at the left end, 1 at the right.
    fn position(&self, value: f64) -> f64 {
        let value = self.clamp(value);
        if self.max == self.min {
            return 0.0;
        }
        if !self.logarithmic {
            return (value - self.min) / (self.max - self.min);
        }
        if self.min > 0.0 {
            return (value / self.min).ln() / (self.max / self.min).ln();
        }
        if value < self.finest {
            return 0.0;
        }
        let along = (value / self.finest).ln() / (self.max / self.finest).ln();
        ZERO_ROOM + along * (1.0 - ZERO_ROOM)
    }

    fn value(&self, position: f64) -> f64 {
        let position = position.clamp(0.0, 1.0);
        let raw = if !self.logarithmic {
            self.min + position * (self.max - self.min)
        } else if self.min > 0.0 {
            self.min * (self.max / self.min).powf(position)
        } else if position < ZERO_ROOM / 2.0 {
            0.0
        } else {
            let along = ((position - ZERO_ROOM) / (1.0 - ZERO_ROOM)).max(0.0);
            self.finest * (self.max / self.finest).powf(along)
        };
        self.rounded(raw)
    }

    fn rounded(&self, value: f64) -> f64 {
        match self.step {
            Some(step) if step > 0.0 => {
                self.clamp(self.min + ((value - self.min) / step).round() * step)
            }
            _ => self.clamp(value),
        }
    }

    /// Arrow presses in one Page Up: ten, or a fifth of the way across when
    /// ten would go further.
    fn page(&self) -> f64 {
        let step = self.key_step.or(self.step).unwrap_or(0.0);
        if step <= 0.0 || self.logarithmic {
            return PAGE;
        }
        ((self.max - self.min) / step / 5.0)
            .round()
            .clamp(1.0, PAGE)
    }

    /// `value` moved by `steps` presses of an arrow key.
    fn stepped(&self, value: f64, steps: f64) -> f64 {
        match self.key_step.or(self.step) {
            Some(step) if !self.logarithmic => self.rounded(value + steps * step),
            _ => self.value(self.position(value) + steps / KEY_STEPS),
        }
    }
}

/// `value` with float noise past `decimals` gone, so a saved file doesn't say
/// 0.30000000000000004.
fn tidy(value: f64, decimals: usize) -> f64 {
    let scale = 10_f64.powi(decimals.min(12) as i32);
    (value * scale).round() / scale
}

/// The decimals that show every step, or about one part in a few hundred.
fn decimals_for(step: Option<f64>, span: f64) -> usize {
    let finest = step.unwrap_or(span.abs() / 200.0);
    if finest <= 0.0 {
        return 2;
    }
    (0..=6)
        .find(|d| {
            let scaled = finest * 10_f64.powi(*d);
            match step {
                Some(_) => (scaled - scaled.round()).abs() < 1e-6 && scaled.round() >= 1.0,
                None => scaled >= 1.0,
            }
        })
        .unwrap_or(6) as usize
}

impl<'a, Num: Numeric> Slider<'a, Num> {
    pub fn new(value: &'a mut Num, range: RangeInclusive<Num>) -> Self {
        Slider {
            value,
            range,
            name: "",
            suffix: "",
            zero: None,
            ends: None,
            step: None,
            key_step: None,
            decimals: None,
            logarithmic: false,
            number: true,
            dimmed: false,
            width: None,
        }
    }

    /// What a screen reader calls it, outside a [`crate::Row`].
    pub fn name(mut self, name: &'a str) -> Self {
        self.name = name;
        self
    }

    /// The unit after the number, with its space: `" min"`.
    pub fn suffix(mut self, suffix: &'a str) -> Self {
        self.suffix = suffix;
        self
    }

    /// The word for 0, "Never" or "Off". It can be typed too.
    pub fn zero(mut self, word: &'a str) -> Self {
        self.zero = Some(word);
        self
    }

    /// What the two ends mean, in small text beside the bar.
    pub fn ends(mut self, low: &'a str, high: &'a str) -> Self {
        self.ends = Some((low, high));
        self
    }

    /// The distance between two values, 1 for a whole number.
    pub fn step(mut self, step: f64) -> Self {
        self.step = Some(step);
        self
    }

    /// How far an arrow key moves it, when a drag should land anywhere: 5 for
    /// a volume in percent (pinned by
    /// `widgets::tests::a_key_step_moves_the_keys_and_not_the_pointer`).
    pub fn key_step(mut self, step: f64) -> Self {
        self.key_step = Some(step);
        self
    }

    /// Digits after the point; as many as the step needs when not set.
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = Some(decimals);
        self
    }

    /// For a range over several powers of ten.
    pub fn logarithmic(mut self, logarithmic: bool) -> Self {
        self.logarithmic = logarithmic;
        self
    }

    /// Whether the number box shows. Without it the value floats over the
    /// handle while it is held.
    pub fn number(mut self, number: bool) -> Self {
        self.number = number;
        self
    }

    /// Greyed but still working: the volume of something muted.
    pub fn dimmed(mut self, dimmed: bool) -> Self {
        self.dimmed = dimmed;
        self
    }

    /// The bar's width; from 48 to 200, as there is room, when not set.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Shows the bar and its number box, both named by `named`, usually a
    /// [`crate::Row`]'s callback. The response covers both. While the bar is
    /// dragged it changes with every move; [`let_go`] says when to act on it.
    pub fn show(self, ui: &mut Ui, mut named: impl FnMut(Response) -> Response) -> Response {
        let from_the_right = ui.layout().prefer_right_to_left();
        let ends = self.ends;
        let number = self.number;
        let mut slider = self;
        let mut named = |response: Response| named(response);
        if from_the_right {
            let boxed = number.then(|| named(slider.number_box(ui)));
            if let Some((_, high)) = ends {
                small_word(ui, high);
            }
            let low_width = ends.map_or(0.0, |(low, _)| word_width(ui, low));
            let bar = named(slider.bar(ui, low_width));
            if let Some((low, _)) = ends {
                small_word(ui, low);
            }
            return boxed.map_or(bar.clone(), |boxed| bar | boxed);
        }
        if let Some((low, _)) = ends {
            small_word(ui, low);
        }
        let bar = named(slider.bar(ui, 0.0));
        if let Some((_, high)) = ends {
            small_word(ui, high);
        }
        if number {
            return bar | named(slider.number_box(ui));
        }
        bar
    }

    fn scale(&self) -> Scale {
        let (min, max) = (self.range.start().to_f64(), self.range.end().to_f64());
        let step = self.step.or(Num::INTEGRAL.then_some(1.0));
        let decimals = self
            .decimals
            .unwrap_or_else(|| decimals_for(step, max - min));
        Scale {
            min,
            max,
            step,
            key_step: self.key_step,
            logarithmic: self.logarithmic,
            finest: 10_f64
                .powi(-(decimals as i32))
                .min(max.abs() / 10.0)
                .max(f64::MIN_POSITIVE),
        }
    }

    fn shown_decimals(&self, scale: &Scale) -> usize {
        self.decimals
            .unwrap_or_else(|| decimals_for(scale.step, scale.max - scale.min))
    }

    fn words(&self, scale: &Scale) -> String {
        let value = self.value.to_f64();
        let decimals = self.shown_decimals(scale);
        match self.zero {
            Some(word) if tidy(value, decimals) == 0.0 => word.to_owned(),
            _ => format!("{value:.decimals$}{}", self.suffix),
        }
    }

    /// Room for the longest thing the box can say, so bars in a column line up
    /// and none moves as its number changes (pinned by
    /// `widgets::tests::a_number_box_is_as_wide_at_zero_as_at_the_top`).
    fn number_width(&self, ui: &Ui, scale: &Scale) -> f32 {
        let decimals = self.shown_decimals(scale);
        let font = ui.style().drag_value_text_style.resolve(ui.style());
        let width = |words: String| {
            let galley = ui
                .painter()
                .layout_no_wrap(words, font.clone(), Color32::PLACEHOLDER);
            galley.size().x
        };
        let number = |value: f64| {
            let words = format!("{value:.decimals$}{}", self.suffix);
            // A 1 is narrower than the other digits.
            width(words.replace(|c: char| c.is_ascii_digit(), "0"))
        };
        let zero = self.zero.map_or(0.0, |word| width(word.to_owned()));
        let widest = number(scale.min).max(number(scale.max)).max(zero);
        (widest + 2.0 * ui.spacing().button_padding.x).ceil()
    }

    fn number_box(&mut self, ui: &mut Ui) -> Response {
        let scale = self.scale();
        let decimals = self.shown_decimals(&scale);
        let speed = scale.step.unwrap_or((scale.max - scale.min) / 200.0);
        let suffix = self.suffix;
        let zero = self.zero;
        let size = vec2(self.number_width(ui, &scale), ui.spacing().interact_size.y);
        let number = egui::DragValue::new(&mut *self.value)
            .range(self.range.clone())
            .speed(speed)
            .min_size(size)
            .custom_formatter(move |value, _| match zero {
                Some(word) if tidy(value, decimals) == 0.0 => word.to_owned(),
                _ => format!("{value:.decimals$}{suffix}"),
            })
            .custom_parser(move |typed| parse(typed, zero, suffix));
        ui.add(number)
    }

    fn bar(&mut self, ui: &mut Ui, spare: f32) -> Response {
        let scale = self.scale();
        let decimals = self.shown_decimals(&scale);
        let enabled = ui.is_enabled();
        let gap = ui.spacing().item_spacing.x;
        let spare = if spare > 0.0 { spare + gap } else { 0.0 };
        // In a row that wraps, `available_width` is the whole line's.
        let left = ui.available_size_before_wrap().x - spare;
        let room = if left < NARROWEST {
            ui.available_width() - spare
        } else {
            left
        };
        let width = match self.width {
            Some(width) => width.min(ui.available_width()),
            None => room.clamp(NARROWEST, WIDEST),
        };
        let sense = if enabled {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        };
        let (rect, mut response) = ui.allocate_exact_size(vec2(width, HEIGHT), sense);
        let span = rect.shrink2(vec2(HANDLE.x / 2.0, 0.0)).x_range();
        let before = self.value.to_f64();
        let mut value = before;
        if let Some(pointer) = response.interact_pointer_pos() {
            if response.drag_started() || response.clicked() {
                response.request_focus();
            }
            value = scale.value(f64::from((pointer.x - span.min) / span.span()));
        }
        value = keyboard(ui, &response, &scale, value);
        if value != before {
            let fine = if self.logarithmic && scale.step.is_none() {
                decimals.max(3)
            } else {
                decimals
            };
            *self.value = Num::from_f64(tidy(value, fine));
            if self.value.to_f64() != before {
                response.mark_changed();
            }
        }
        let value = self.value.to_f64();
        let words = self.words(&scale);
        response.widget_info(|| WidgetInfo::slider(enabled, value, self.name));
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_min_numeric_value(scale.min);
            node.set_max_numeric_value(scale.max);
            let step = scale.key_step.or(scale.step);
            node.set_numeric_value_step(step.unwrap_or((scale.max - scale.min) / KEY_STEPS));
            node.set_value(words.as_str());
            if enabled {
                node.add_action(Action::SetValue);
                node.add_action(Action::Increment);
                node.add_action(Action::Decrement);
            }
        });
        if ui.is_rect_visible(rect) {
            let x = span.min + span.span() * scale.position(value) as f32;
            self.paint(ui, rect, &response, x, &words);
        }
        response
    }

    fn paint(&self, ui: &Ui, rect: Rect, response: &Response, x: f32, words: &str) {
        let p = palette(ui);
        let ctx = ui.ctx();
        let enabled = ui.is_enabled();
        let held = response.is_pointer_button_down_on() && enabled;
        let held_t = motion::spring(
            ctx,
            response.id.with("held"),
            f32::from(held),
            motion::Spring::FAST_SPATIAL,
        );
        let hovered = theme::animate_effect(
            ctx,
            response.id.with("hover"),
            enabled && (response.hovered() || held),
        );
        let fill = if self.dimmed { p.muted } else { p.primary_fill };
        paint_track(ui, rect, x, faded(fill, enabled), enabled);
        let painter = ui.painter();
        let handle = Rect::from_center_size(
            pos2(x, rect.center().y),
            vec2(HANDLE.x + (HANDLE_HELD - HANDLE.x) * held_t, HANDLE.y),
        );
        let halo = fill.gamma_multiply(0.12 * hovered);
        painter.rect_filled(handle.expand2(vec2(4.0, 1.0)), shape::SMALL, halo);
        painter.rect_filled(handle, HANDLE.x / 2.0, faded(fill, enabled));
        if response.has_focus() {
            super::paint_focus_ring(painter, handle.expand2(vec2(5.0, 2.0)), 7.0, p);
        }
        if held && !self.number {
            paint_bubble(ui, response, handle, words, p);
        }
    }
}

/// The track either side of the handle at `x`, and the dot at its far end.
fn paint_track(ui: &Ui, rect: Rect, x: f32, fill: Color32, enabled: bool) {
    let p = palette(ui);
    let painter = ui.painter();
    let (top, bottom) = (rect.center().y - TRACK / 2.0, rect.center().y + TRACK / 2.0);
    let outer = shape::full(TRACK);
    let piece = |from: f32, to: f32, west: f32, east: f32, color: Color32| {
        let width = to - from;
        if width < 1.0 {
            return;
        }
        let corner = |r: f32| r.min(width / 2.0).round() as u8;
        painter.rect_filled(
            Rect::from_min_max(pos2(from, top), pos2(to, bottom)),
            CornerRadius {
                nw: corner(west),
                sw: corner(west),
                ne: corner(east),
                se: corner(east),
            },
            color,
        );
    };
    let clear = HANDLE.x / 2.0 + GAP;
    piece(rect.left(), x - clear, outer, INNER_CORNER, fill);
    piece(
        x + clear,
        rect.right(),
        INNER_CORNER,
        outer,
        faded(p.pressed, enabled),
    );
    let stop = pos2(rect.right() - outer, rect.center().y);
    if stop.x - STOP / 2.0 > x + clear {
        painter.circle_filled(stop, STOP / 2.0, faded(p.edge, enabled));
    }
}

/// The value, floating over the handle while it is held.
fn paint_bubble(ui: &Ui, response: &Response, handle: Rect, words: &str, p: &Palette) {
    let layer = LayerId::new(Order::Tooltip, response.id.with("bubble"));
    let painter = ui.ctx().layer_painter(layer);
    let galley = painter.layout_no_wrap(
        words.to_owned(),
        FontId::new(12.5, theme::semibold()),
        p.inverse_text,
    );
    let size = galley.size() + vec2(18.0, 8.0);
    let centre = pos2(handle.center().x, handle.top() - 6.0 - size.y / 2.0);
    let screen = ui.ctx().content_rect().shrink(4.0);
    let half = size.x / 2.0;
    let x = centre.x.clamp(
        screen.left() + half,
        (screen.right() - half).max(screen.left() + half),
    );
    let bubble = Rect::from_center_size(pos2(x, centre.y), size);
    painter.rect_filled(bubble, shape::full(size.y), p.inverse_surface);
    painter.galley(
        bubble.center() - galley.size() / 2.0,
        galley,
        p.inverse_text,
    );
}

/// Where the keys, or a screen reader, move `value` this frame.
fn keyboard(ui: &Ui, response: &Response, scale: &Scale, value: f64) -> f64 {
    let mut steps = 0.0;
    let mut value = value;
    if response.has_focus() {
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                response.id,
                EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    ..Default::default()
                },
            );
        });
        ui.input(|i| {
            let presses = |key: Key| i.num_presses(key) as f64;
            steps += presses(Key::ArrowRight) + presses(Key::ArrowUp);
            steps -= presses(Key::ArrowLeft) + presses(Key::ArrowDown);
            steps += scale.page() * (presses(Key::PageUp) - presses(Key::PageDown));
            if i.key_pressed(Key::Home) {
                value = scale.min;
            }
            if i.key_pressed(Key::End) {
                value = scale.max;
            }
        });
    }
    ui.input(|i| {
        steps += i.num_accesskit_action_requests(response.id, Action::Increment) as f64;
        steps -= i.num_accesskit_action_requests(response.id, Action::Decrement) as f64;
        for request in i.accesskit_action_requests(response.id, Action::SetValue) {
            if let Some(ActionData::NumericValue(asked)) = request.data {
                value = scale.rounded(asked);
            }
        }
    });
    if steps == 0.0 {
        value
    } else {
        scale.stepped(value, steps)
    }
}

/// What was typed in the number box: the word for 0, or a number with or
/// without its unit.
fn parse(typed: &str, zero: Option<&str>, suffix: &str) -> Option<f64> {
    let typed = typed.trim();
    if zero.is_some_and(|word| typed.eq_ignore_ascii_case(word)) {
        return Some(0.0);
    }
    let unit = suffix.trim();
    let number = typed.strip_suffix(unit).unwrap_or(typed);
    number.trim().parse().ok()
}

fn small_word(ui: &mut Ui, word: &str) {
    ui.scope(|ui| {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        ui.set_width(word_width(ui, word));
        small(ui, word);
    });
}

fn word_width(ui: &Ui, word: &str) -> f32 {
    ui.painter()
        .layout_no_wrap(
            word.to_owned(),
            FontId::proportional(12.5),
            Color32::PLACEHOLDER,
        )
        .size()
        .x
        .ceil()
}

impl<Num: Numeric> egui::Widget for Slider<'_, Num> {
    fn ui(self, ui: &mut Ui) -> Response {
        let name = self.name;
        self.show(ui, |response| {
            response
                .ctx
                .accesskit_node_builder(response.id, |node| node.set_label(name));
            response
        })
    }
}

/// Whether a slider has a value to act on: it was let go, clicked, or moved by
/// a key. For work too slow to do with every move of a drag, such as seeking
/// (pinned by `widgets::tests::a_dragged_slider_says_when_it_is_let_go`).
pub fn let_go(slider: &Response) -> bool {
    slider.drag_stopped() || (slider.changed() && !slider.dragged())
}

/// A slider and its number box, both named by `named` (usually a
/// [`crate::Row`]'s callback): [`Slider`] with nothing but a unit.
pub fn slider<Num: Numeric>(
    ui: &mut Ui,
    named: impl FnMut(Response) -> Response,
    value: &mut Num,
    range: RangeInclusive<Num>,
    suffix: &str,
) -> Response {
    Slider::new(value, range).suffix(suffix).show(ui, named)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scale(min: f64, max: f64, step: Option<f64>, logarithmic: bool) -> Scale {
        Scale {
            min,
            max,
            step,
            key_step: None,
            logarithmic,
            finest: 0.001,
        }
    }

    #[test]
    fn a_position_and_its_value_agree_on_every_scale() {
        for scale in [
            scale(0.0, 100.0, None, false),
            scale(-5.0, 5.0, None, false),
            scale(0.1, 1000.0, None, true),
            scale(0.0, 1.0, None, true),
        ] {
            assert_eq!(scale.position(scale.min), 0.0, "{scale:?}");
            assert!((scale.position(scale.max) - 1.0).abs() < 1e-9, "{scale:?}");
            for i in 0..=20 {
                let value = scale.value(f64::from(i) / 20.0);
                let back = scale.value(scale.position(value));
                assert!((value - back).abs() < 1e-6, "{scale:?}: {value} {back}");
            }
        }
    }

    #[test]
    fn a_drag_past_an_end_stops_at_it() {
        let scale = scale(10.0, 20.0, Some(1.0), false);
        assert_eq!(scale.value(-0.5), 10.0);
        assert_eq!(scale.value(1.5), 20.0);
        assert_eq!(scale.stepped(20.0, 1.0), 20.0);
        assert_eq!(scale.stepped(10.0, -1.0), 10.0);
    }

    #[test]
    fn a_value_lands_on_a_step() {
        let scale = scale(0.0, 1.0, Some(0.25), false);
        assert_eq!(scale.value(0.3), 0.25);
        assert_eq!(scale.stepped(0.25, 2.0), 0.75);
    }

    #[test]
    fn the_decimals_show_every_step() {
        assert_eq!(decimals_for(Some(1.0), 10.0), 0);
        assert_eq!(decimals_for(Some(0.5), 10.0), 1);
        assert_eq!(decimals_for(Some(0.05), 10.0), 2);
        assert_eq!(decimals_for(None, 100.0), 1);
        assert_eq!(decimals_for(None, 1.0), 3);
    }

    #[test]
    fn a_number_can_be_typed_with_its_unit_or_as_the_word_for_zero() {
        assert_eq!(parse("15 min", Some("Never"), " min"), Some(15.0));
        assert_eq!(parse(" 15 ", Some("Never"), " min"), Some(15.0));
        assert_eq!(parse("never", Some("Never"), " min"), Some(0.0));
        assert_eq!(parse("soon", Some("Never"), " min"), None);
        assert_eq!(parse("3", Some("Off"), ""), Some(3.0));
    }

    #[test]
    fn float_noise_is_gone_from_a_value() {
        assert_eq!(tidy(0.1 + 0.2, 2), 0.3);
    }
}
