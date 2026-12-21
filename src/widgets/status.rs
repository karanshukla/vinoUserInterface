//! Status and facts in passing: status text, tags, key caps, bars and the
//! spinner.

use egui::{
    Align, Color32, FontId, Layout, Mesh, Painter, Pos2, Rect, Response, RichText, Role, Sense,
    Shape, Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2,
};

use super::{TAG_PAD, palette, small};
use crate::a11y;
use crate::theme::{self, Palette, Spring, shape};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChipKind {
    Ok,
    Warn,
    Err,
    Neutral,
}

/// The colour a status is written in: muted unless it needs the user (amber)
/// or failed (red). All is well needs no colour.
fn chip_color(p: &Palette, kind: ChipKind) -> Color32 {
    match kind {
        ChipKind::Warn => p.warn,
        ChipKind::Err => p.error,
        ChipKind::Ok | ChipKind::Neutral => p.muted,
    }
}

/// A status in a few words: its text and nothing else, 24 tall to sit in a
/// row, read as its text. Muted for `Ok` and `Neutral`, amber for `Warn`,
/// red for `Err`. No dot and no pill: the words say it.
pub fn chip(ui: &mut Ui, kind: ChipKind, text: &str) -> Response {
    let color = chip_color(palette(ui), kind);
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        FontId::new(12.5, theme::medium()),
        Color32::PLACEHOLDER,
    );
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x, 24.0), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    if ui.is_rect_visible(rect) {
        ui.painter().galley(
            pos2(rect.left(), rect.center().y - galley.size().y / 2.0),
            galley,
            color,
        );
    }
    response
}

/// Was a chip with a turning dot. The words already say something is under
/// way, so it now draws exactly as [`chip`].
#[deprecated(
    since = "0.2.1",
    note = "draws as `chip` now; use `chip`, and a `spinner` beside it only for a wait over about a second that nothing else shows"
)]
pub fn chip_busy(ui: &mut Ui, kind: ChipKind, text: &str) -> Response {
    chip(ui, kind, text)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// Worth knowing: a banner's icon in the text colour.
    Info,
    /// Needs the user: amber.
    Warn,
    /// Failed: red.
    Error,
    /// In passing: grey throughout.
    Neutral,
}

/// A small caps tag: a kind or "Beta" in grey, amber only when it needs the
/// user.
pub fn tag(ui: &mut Ui, tone: Tone, text: &str) -> Response {
    let p = palette(ui);
    let (fill, color) = match tone {
        Tone::Warn => (p.warn_tint, p.warn),
        Tone::Error => (p.error_tint, p.error),
        Tone::Info | Tone::Neutral => (p.field, p.muted),
    };
    let galley = ui.painter().layout_no_wrap(
        text.to_uppercase(),
        FontId::new(10.5, theme::semibold()),
        Color32::PLACEHOLDER,
    );
    let size = vec2(galley.size().x + 2.0 * TAG_PAD, 16.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, shape::full(rect.height()), fill);
        painter.galley(rect.center() - galley.size() / 2.0, galley, color);
    }
    response
}

/// One key as a cap.
pub fn keycap(ui: &mut Ui, text: &str) -> Response {
    let p = palette(ui);
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        FontId::new(12.5, theme::semibold()),
        Color32::PLACEHOLDER,
    );
    let size = vec2(galley.size().x + 16.0, 24.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect(
            rect,
            7.0,
            p.field,
            Stroke::new(1.0_f32, p.rule_strong),
            StrokeKind::Inside,
        );
        painter.hline(
            rect.left() + 5.0..=rect.right() - 5.0,
            rect.bottom() - 1.5,
            Stroke::new(1.0_f32, p.rule_strong),
        );
        painter.galley(
            pos2(
                rect.left() + 8.0,
                rect.center().y - galley.size().y / 2.0 - 0.5,
            ),
            galley,
            p.text,
        );
    }
    response
}

/// Sized up front and laid out left to right, as a segmented control is.
fn keys_width(ui: &Ui, keys: &[&str]) -> f32 {
    let measure = |text: &str, font: FontId| {
        ui.painter()
            .layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER)
            .size()
            .x
    };
    let plus = measure("+", FontId::proportional(12.5));
    keys.iter()
        .map(|key| measure(key, FontId::new(12.5, theme::semibold())) + 16.0)
        .sum::<f32>()
        + keys.len().saturating_sub(1) as f32 * (plus + 8.0)
}

/// A shortcut as key caps: "Meta+Alt+C" is three caps with pluses between.
/// Read as the whole trigger.
pub fn keys(ui: &mut Ui, trigger: &str) -> Response {
    let p = palette(ui);
    let keys: Vec<&str> = trigger.split('+').map(str::trim).collect();
    let total = keys_width(ui, &keys);
    let response = ui
        .allocate_ui_with_layout(
            vec2(total, 24.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (i, key) in keys.iter().enumerate() {
                    if i > 0 {
                        let plus = ui.label(RichText::new("+").size(12.5).color(p.muted));
                        a11y::decorative(ui, plus.id);
                    }
                    let cap = keycap(ui, key);
                    a11y::decorative(ui, cap.id);
                }
            },
        )
        .response;
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, trigger));
    response
}

const PROGRESS_HEIGHT: f32 = 10.0;
const PROGRESS_LINE: f32 = 4.0;
const WAVE_AMPLITUDE: f32 = 2.5;
const WAVE_LENGTH: f32 = 22.0;
/// Between what is done and what is left, clear of the round ends.
const PROGRESS_GAP: f32 = 4.0;

/// How tall the wave is at `done`: flat as it starts and as it ends, so
/// neither end of the bar looks cut off (pinned by
/// `widgets::status::tests::a_progress_wave_is_flat_at_both_ends`).
fn wave_height(done: f32) -> f32 {
    let rise = (done / 0.1).clamp(0.0, 1.0);
    let fall = ((1.0 - done) / 0.05).clamp(0.0, 1.0);
    WAVE_AMPLITUDE * rise.min(fall)
}

/// A bar of progress, `width` wide: a wave for what is done, a plain line and
/// a dot for what is left. It moves only when `fraction` does, so a long
/// download doesn't keep the GPU awake.
pub fn progress(ui: &mut Ui, fraction: f32, width: f32) -> Response {
    let p = palette(ui);
    let (rect, response) = ui.allocate_exact_size(vec2(width, PROGRESS_HEIGHT), Sense::hover());
    a11y::decorative(ui, response.id);
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let shown = theme::spring(
        ui.ctx(),
        response.id,
        fraction.clamp(0.0, 1.0),
        Spring::SPATIAL,
    )
    .clamp(0.0, 1.0);
    let painter = ui.painter();
    let half = PROGRESS_LINE / 2.0;
    let line = rect.shrink2(vec2(half, 0.0));
    let y = rect.center().y;
    let x = line.left() + line.width() * shown;
    let started = shown > 0.005;
    let rest = if started {
        x + PROGRESS_LINE + PROGRESS_GAP
    } else {
        line.left()
    };
    if rest < line.right() {
        round_line(
            painter,
            vec![pos2(rest, y), pos2(line.right(), y)],
            PROGRESS_LINE,
            p.pressed,
        );
        painter.circle_filled(pos2(line.right(), y), half, p.primary_fill);
    }
    if started {
        let tall = wave_height(shown);
        let steps = ((x - line.left()) / 1.5).ceil().max(1.0) as usize;
        let points = (0..=steps)
            .map(|i| {
                let along = (x - line.left()) * i as f32 / steps as f32;
                let turn = along / WAVE_LENGTH * std::f32::consts::TAU;
                pos2(line.left() + along, y - turn.sin() * tall)
            })
            .collect();
        round_line(painter, points, PROGRESS_LINE, p.primary_fill);
    }
    response
}

/// A line with round ends, which egui's own lines don't have.
fn round_line(painter: &Painter, points: Vec<Pos2>, width: f32, color: Color32) {
    for end in [points.first(), points.last()].into_iter().flatten() {
        painter.circle_filled(*end, width / 2.0, color);
    }
    painter.add(Shape::line(points, Stroke::new(width, color)));
}

/// Shares of a whole as one bar: (fraction, colour) each, 2 px apart.
pub fn share_bar(ui: &mut Ui, shares: &[(f32, Color32)], height: f32) -> Response {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    a11y::decorative(ui, response.id);
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let total: f32 = shares.iter().map(|(f, _)| f.max(0.0)).sum();
    if total <= 0.0 {
        ui.painter()
            .rect_filled(rect, height / 2.0, palette(ui).pressed);
        return response;
    }
    let gaps = 2.0
        * (shares
            .iter()
            .filter(|(f, _)| *f > 0.0)
            .count()
            .saturating_sub(1)) as f32;
    let mut x = rect.left();
    for (fraction, color) in shares {
        if *fraction <= 0.0 {
            continue;
        }
        let w = (rect.width() - gaps) * fraction / total;
        let piece = Rect::from_min_size(pos2(x, rect.top()), vec2(w, height));
        ui.painter().rect_filled(piece, height / 2.0, *color);
        x += w + 2.0;
    }
    response
}

/// A legend entry: a small square in a colour, then text.
pub fn legend(ui: &mut Ui, color: Color32, text: &str) -> Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (rect, swatch) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
        a11y::decorative(ui, swatch.id);
        ui.painter().rect_filled(rect, 2.0, color);
        small(ui, text)
    })
    .inner
}

/// A spinner, 14 px, drawn at 10 fps rather than every frame: egui's own asks
/// for a repaint as fast as the GPU goes. For a wait over about a second that
/// nothing else on screen shows, beside words saying what it waits for; not
/// for a wait the words already describe. It stands still when the desktop
/// asks for less motion, and a screen reader skips it: the text beside it
/// says what is going on.
pub fn spinner(ui: &mut Ui) -> Response {
    let color = ui.visuals().strong_text_color();
    spinner_colored(ui, 14.0, color)
}

pub fn spinner_colored(ui: &mut Ui, size: f32, color: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    a11y::decorative(ui, response.id);
    if ui.is_rect_visible(rect) {
        paint_spinner(ui, rect, color);
    }
    response
}

pub(super) fn paint_spinner(ui: &Ui, rect: Rect, color: Color32) {
    let start = turning_time(ui, 100) * 6.0 % std::f64::consts::TAU;
    let radius = rect.width() / 2.0 - 1.5;
    let points: Vec<Pos2> = (0..=16)
        .map(|i| {
            let a = start + i as f64 / 16.0 * std::f64::consts::PI * 1.5;
            rect.center() + vec2(a.cos() as f32, a.sin() as f32) * radius
        })
        .collect();
    round_line(ui.painter(), points, 2.0, color);
}

/// The time an endless animation is at, asking for its next frame in
/// `every_ms`; always 0, and no frame, when the desktop asks for less motion.
fn turning_time(ui: &Ui, every_ms: u64) -> f64 {
    if theme::still(ui.ctx()) {
        return 0.0;
    }
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(every_ms));
    ui.input(|i| i.time)
}

/// The shapes [`loader`] turns through: how many lobes, and how deep, as a
/// share of the radius.
const LOADER_SHAPES: [(f32, f32); 5] = [
    (10.0, 0.10),
    (9.0, 0.06),
    (5.0, 0.07),
    (2.0, 0.17),
    (4.0, 0.12),
];
/// Seconds each shape holds the stage, and how much of that it takes to
/// become the next.
const LOADER_STEP: f64 = 0.65;
const LOADER_MORPH: f64 = 0.6;
const LOADER_POINTS: usize = 96;

/// How far out the loader's edge is at `angle`, `t` seconds in, as a share of
/// its radius (pinned by `widgets::status::tests::a_loader_stays_inside_its_box`).
fn loader_edge(angle: f32, t: f64) -> f32 {
    let step = t / LOADER_STEP;
    let now = step.floor();
    let along = ((step - now) / LOADER_MORPH).clamp(0.0, 1.0) as f32;
    let along = along * along * (3.0 - 2.0 * along);
    let shape = |i: f64| {
        let (lobes, depth) = LOADER_SHAPES[i as usize % LOADER_SHAPES.len()];
        1.0 - depth + depth * (lobes * angle).cos()
    };
    shape(now) * (1.0 - along) + shape(now + 1.0) * along
}

/// A larger wait than a [`spinner`]: a shape, `size` across, that turns from
/// one form into the next. For a view that has nothing to show yet, such as a
/// preview before its first frame, above the words that say what it waits
/// for. Still, and one shape, when the desktop asks for less motion.
pub fn loader(ui: &mut Ui, size: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    a11y::decorative(ui, response.id);
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let color = palette(ui).primary_fill;
    let t = turning_time(ui, 33);
    let turn = (t * 1.4 % std::f64::consts::TAU) as f32;
    let radius = size / 2.0 - 0.5;
    let edge: Vec<Pos2> = (0..LOADER_POINTS)
        .map(|i| {
            let a = i as f32 / LOADER_POINTS as f32 * std::f32::consts::TAU;
            let (sin, cos) = (a + turn).sin_cos();
            rect.center() + vec2(cos, sin) * radius * loader_edge(a, t)
        })
        .collect();
    let mut fan = Mesh::default();
    fan.colored_vertex(rect.center(), color);
    for point in &edge {
        fan.colored_vertex(*point, color);
    }
    for i in 0..LOADER_POINTS as u32 {
        fan.add_triangle(0, 1 + i, 1 + (i + 1) % LOADER_POINTS as u32);
    }
    let painter = ui.painter();
    painter.add(Shape::mesh(fan));
    // The mesh has hard edges; a hairline in its colour smooths them.
    painter.add(Shape::closed_line(edge, Stroke::new(1.0_f32, color)));
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_progress_wave_is_flat_at_both_ends() {
        assert_eq!(wave_height(0.0), 0.0);
        assert_eq!(wave_height(0.5), WAVE_AMPLITUDE);
        assert_eq!(wave_height(1.0), 0.0);
        const { assert!(2.0 * WAVE_AMPLITUDE + PROGRESS_LINE <= PROGRESS_HEIGHT) };
    }

    #[test]
    fn a_loader_stays_inside_its_box() {
        for tenth in 0..60 {
            for degree in 0..360 {
                let angle = (degree as f32).to_radians();
                let edge = loader_edge(angle, f64::from(tenth) / 10.0);
                assert!((0.6..=1.0001).contains(&edge), "{tenth} {degree}: {edge}");
            }
        }
    }
}
