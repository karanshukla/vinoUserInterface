//! What an app shows over other windows: live captions and the dictation
//! pill. An overlay is a layer-shell surface with no window behind it, so
//! [`Surface`] draws egui on the CPU, and the binary can link nothing but
//! libc.
//!
//! An overlay follows the desktop's theme like a window does. What is under
//! it can be any colour, so [`backdrop`] is close to opaque and its text
//! keeps 4.5:1 over black and over white (pinned by
//! `tests::overlay_text_has_enough_contrast_over_anything`).

use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{
    Align2, Color32, FontId, Galley, Painter, Pos2, Rect, Stroke, StrokeKind, Theme, Ui, pos2, vec2,
};
use std::sync::Arc;

mod fonts;
mod raster;
mod surface;

pub use surface::Surface;

use crate::theme::{self, Palette, shape};

/// How much of what is under an overlay it hides, of 255.
const OPACITY: u8 = 230;

/// The rows of words a lane of captions shows.
pub const CAPTION_LINES: usize = 2;

/// The surface to give a [`pill`], in points. The pill is centred in it and
/// only as wide as its words.
pub const PILL_WIDTH: f32 = 640.0;
pub const PILL_HEIGHT: f32 = 44.0;

const PILL_TEXT: f32 = 15.0;
const PILL_PAD: f32 = 16.0;
const PILL_MARK: f32 = 18.0;
const PILL_GAP: f32 = 10.0;

const HAIRLINE: f32 = 1.0;
const ALERT_LINE: f32 = 1.5;

/// The colour of a run of words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ink {
    Text,
    /// Not final yet, or secondary.
    Muted,
    Good,
    Warn,
    Error,
}

impl Ink {
    fn color(self, p: &Palette) -> Color32 {
        match self {
            Ink::Text => p.text,
            Ink::Muted => p.muted,
            Ink::Good => p.accent,
            Ink::Warn => p.warn,
            Ink::Error => p.error,
        }
    }
}

/// Words in one colour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub ink: Ink,
}

impl Span {
    pub fn new(text: impl Into<String>, ink: Ink) -> Self {
        Span {
            text: text.into(),
            ink,
        }
    }
}

/// The fill behind an overlay's words.
pub fn backdrop(p: &Palette) -> Color32 {
    let [r, g, b, _] = p.bg.to_array();
    Color32::from_rgba_unmultiplied(r, g, b, OPACITY)
}

/// A card of live captions: a status line, then [`CAPTION_LINES`] rows of
/// words for each lane.
#[derive(Debug, Clone, Copy)]
pub struct CaptionCard {
    text: f32,
}

impl CaptionCard {
    /// `text` is the captions' size in points; everything else follows it.
    pub fn new(text: f32) -> Self {
        CaptionCard { text }
    }

    pub fn height(&self, lanes: usize) -> f32 {
        let words = self.line() * (lanes * CAPTION_LINES) as f32;
        (self.pad_y() * 2.0 + self.status_line() + self.gap() + words).ceil()
    }

    fn line(&self) -> f32 {
        (self.text * 1.35).round()
    }

    fn status_text(&self) -> f32 {
        (self.text * 0.5).max(12.5)
    }

    fn status_line(&self) -> f32 {
        (self.status_text() * 1.5).round()
    }

    fn pad_x(&self) -> f32 {
        (self.text * 0.8).round()
    }

    fn pad_y(&self) -> f32 {
        (self.text * 0.45).round()
    }

    fn gap(&self) -> f32 {
        (self.text * 0.2).round()
    }

    fn max_width(&self) -> f32 {
        self.text * 36.0
    }

    /// Paints the card centred in `ui` and its status line. `alert` puts a red
    /// edge round it. Add each lane to what it returns.
    pub fn show(&self, ui: &Ui, status: &[Span], alert: bool) -> CaptionLanes {
        let area = ui.ctx().content_rect();
        let width = self.max_width().min(area.width());
        let card = Rect::from_center_size(area.center(), vec2(width, area.height()));
        let p = theme::palette(ui.ctx());
        let edge = if alert {
            Stroke::new(ALERT_LINE, p.error)
        } else {
            Stroke::new(HAIRLINE, p.rule_strong)
        };
        ui.painter()
            .rect(card, shape::LARGE, backdrop(p), edge, StrokeKind::Inside);

        let inside = card.shrink2(vec2(self.pad_x(), self.pad_y()));
        let font = FontId::proportional(self.status_text());
        let galley = layout(ui.painter(), status, font, inside.width());
        let row = Rect::from_min_size(inside.min, vec2(inside.width(), self.status_line()));
        paint_in_row(ui.painter(), row, galley);
        CaptionLanes {
            card: *self,
            left: inside.left(),
            right: inside.right(),
            top: row.bottom() + self.gap(),
        }
    }
}

/// The room for words in a [`CaptionCard`], top lane first.
pub struct CaptionLanes {
    card: CaptionCard,
    left: f32,
    right: f32,
    top: f32,
}

impl CaptionLanes {
    /// Paints one lane, with `label` before its words. `rows` gets a test of
    /// whether some text fits on one row and returns the rows to show; those
    /// after [`CAPTION_LINES`] are dropped.
    pub fn lane(
        &mut self,
        ui: &Ui,
        label: Option<&Span>,
        rows: impl FnOnce(&dyn Fn(&str) -> bool) -> Vec<Vec<Span>>,
    ) {
        let painter = ui.painter();
        let font = FontId::new(self.card.text, theme::medium());
        let line = self.card.line();
        let row = |left: f32, i: usize| {
            let top = self.top + line * i as f32;
            Rect::from_min_max(pos2(left, top), pos2(self.right, top + line))
        };

        let mut left = self.left;
        if let Some(label) = label {
            let room = row(left, 0);
            let galley = layout(
                painter,
                std::slice::from_ref(label),
                font.clone(),
                room.width(),
            );
            left += galley.size().x + self.card.text * 0.35;
            paint_in_row(painter, room, galley);
        }
        let width = self.right - left;
        let fits = |text: &str| {
            let span = [Span::new(text, Ink::Text)];
            layout(painter, &span, font.clone(), f32::INFINITY).size().x <= width
        };
        for (i, spans) in rows(&fits).iter().take(CAPTION_LINES).enumerate() {
            let galley = layout(painter, spans, font.clone(), width);
            paint_in_row(painter, row(left, i), galley);
        }
        self.top += line * CAPTION_LINES as f32;
    }
}

/// A one-line pill for dictation: a mark, then `text`. With a `level` from 0
/// to 1 the mark is a sound meter, otherwise a dot, in `mark`'s colour.
pub fn pill(ui: &Ui, mark: Ink, level: Option<f32>, text: &Span) {
    let area = ui.ctx().content_rect();
    let p = theme::palette(ui.ctx());
    let painter = ui.painter();
    let around = PILL_PAD * 2.0 + PILL_MARK;
    let galley = layout(
        painter,
        std::slice::from_ref(text),
        FontId::new(PILL_TEXT, theme::medium()),
        (area.width() - around - PILL_GAP).max(1.0),
    );
    let words = if text.text.is_empty() {
        0.0
    } else {
        PILL_GAP + galley.size().x
    };
    let body = Rect::from_center_size(
        area.center(),
        vec2((around + words).min(area.width()), area.height()),
    );
    painter.rect(
        body,
        shape::full(body.height()),
        backdrop(p),
        Stroke::new(HAIRLINE, p.rule_strong),
        StrokeKind::Inside,
    );
    let mark_at = Rect::from_center_size(
        pos2(body.left() + PILL_PAD + PILL_MARK / 2.0, body.center().y),
        vec2(PILL_MARK, PILL_MARK),
    );
    match level {
        Some(level) => meter(painter, mark_at, level, mark.color(p)),
        None => {
            painter.circle_filled(mark_at.center(), PILL_MARK * 0.3, mark.color(p));
        }
    }
    let row = Rect::from_min_max(pos2(mark_at.right() + PILL_GAP, body.top()), body.max);
    paint_in_row(painter, row, galley);
}

/// Four bars that rise with `level`, the middle ones most.
fn meter(painter: &Painter, area: Rect, level: f32, color: Color32) {
    const REACH: [f32; 4] = [0.55, 1.0, 0.75, 0.45];
    let level = level.clamp(0.0, 1.0);
    let bar = area.width() / 7.0;
    for (i, reach) in REACH.into_iter().enumerate() {
        let tall = area.height() * (0.25 + 0.75 * (level * reach * 1.4).min(1.0));
        let x = area.left() + bar * (2 * i) as f32 + bar / 2.0;
        let rect = Rect::from_center_size(pos2(x, area.center().y), vec2(bar, tall));
        painter.rect_filled(rect, shape::full(bar), color);
    }
}

/// One row of `spans`, cut with an ellipsis at `width`.
fn layout(painter: &Painter, spans: &[Span], font: FontId, width: f32) -> Arc<Galley> {
    let p = theme::palette(painter.ctx());
    let mut job = LayoutJob {
        wrap: TextWrapping::truncate_at_width(width),
        break_on_newline: false,
        ..LayoutJob::default()
    };
    for span in spans {
        let format = TextFormat::simple(font.clone(), span.ink.color(p));
        job.append(&span.text, 0.0, format);
    }
    painter.layout_job(job)
}

fn paint_in_row(painter: &Painter, row: Rect, galley: Arc<Galley>) {
    let at: Pos2 = Align2::LEFT_CENTER
        .align_size_within_rect(galley.size(), row)
        .min;
    painter.galley(at, galley, Color32::PLACEHOLDER);
}

/// The desktop's theme for an overlay: the portal's `color-scheme` value,
/// read the way a window reads it. Anything but "prefer dark" is light, and a
/// desktop with no portal gets dark.
pub fn theme_from_portal(color_scheme: Option<u32>) -> Theme {
    theme::forced_theme()
        .or_else(|| color_scheme.map(theme::theme_of_scheme))
        .unwrap_or(Theme::Dark)
}

#[cfg(test)]
mod tests {
    use super::surface::tests::{Frame, frame};
    use super::*;
    use crate::theme::{DARK, LIGHT, tests::contrast};

    fn card(size: [u32; 2], scale: f32, rows: Vec<Vec<Span>>) -> Frame {
        frame(size, scale, Theme::Dark, |ui| {
            let status = [Span::new("live", Ink::Muted)];
            let mut lanes = CaptionCard::new(28.0).show(ui, &status, false);
            lanes.lane(ui, None, |_| rows.clone());
        })
    }

    #[test]
    fn overlay_text_has_enough_contrast_over_anything() {
        for p in [&DARK, &LIGHT] {
            for under in [0u8, 255] {
                let keep = u16::from(255 - OPACITY);
                let over = |c: u8| {
                    ((u16::from(c) * u16::from(OPACITY) + u16::from(under) * keep) / 255) as u8
                };
                let bg = Color32::from_rgb(over(p.bg.r()), over(p.bg.g()), over(p.bg.b()));
                for ink in [Ink::Text, Ink::Muted, Ink::Good, Ink::Warn, Ink::Error] {
                    let ratio = contrast(ink.color(p), bg);
                    assert!(ratio >= 4.5, "{ink:?} on {bg:?}: {ratio:.2}");
                }
            }
        }
    }

    #[test]
    fn a_wide_surface_stays_clear_either_side_of_the_card() {
        let height = CaptionCard::new(28.0).height(1) as u32;
        let shown = card([3000, height], 1.0, vec![]);
        assert!(shown.alpha(1500, height / 2) >= OPACITY);
        assert_eq!(shown.alpha(0, height / 2), 0);
        assert_eq!(shown.alpha(2999, height / 2), 0);
    }

    #[test]
    fn a_card_draws_its_words_at_a_fractional_scale() {
        let height = (CaptionCard::new(28.0).height(1) * 1.5) as u32;
        let words = vec![vec![Span::new("hello", Ink::Text)]];
        let with = card([900, height], 1.5, words);
        let without = card([900, height], 1.5, vec![]);
        assert_ne!(with.pixels, without.pixels);
    }

    #[test]
    fn a_lane_can_ask_what_fits_on_its_row() {
        frame([400, 200], 1.0, Theme::Dark, |ui| {
            let mut lanes = CaptionCard::new(28.0).show(ui, &[], false);
            lanes.lane(ui, Some(&Span::new("them", Ink::Good)), |fits| {
                assert!(fits("short"));
                assert!(!fits(&"far too long for one row ".repeat(4)));
                vec![]
            });
        });
    }

    #[test]
    fn a_card_grows_with_its_text_and_its_lanes() {
        let height = |text, lanes| CaptionCard::new(text).height(lanes);
        assert!(height(22.0, 1) < height(28.0, 1));
        assert!(height(28.0, 1) < height(28.0, 2));
    }

    #[test]
    fn a_pill_is_centred_and_only_as_wide_as_its_words() {
        let (width, height) = (PILL_WIDTH as u32, PILL_HEIGHT as u32);
        let wide = |text: &str| {
            let shown = frame([width, height], 1.0, Theme::Light, |ui| {
                pill(ui, Ink::Good, Some(0.5), &Span::new(text, Ink::Text));
            });
            let row: Vec<bool> = (0..width).map(|x| shown.alpha(x, height / 2) > 0).collect();
            let (left, right) = (
                row.iter().take_while(|on| !**on).count(),
                row.iter().rev().take_while(|on| !**on).count(),
            );
            assert!(left.abs_diff(right) <= 1, "{left} and {right}");
            width as usize - left - right
        };
        let (empty, short, long) = (wide(""), wide("Listening"), wide(&"word ".repeat(100)));
        assert!(empty < short && short < long, "{empty} {short} {long}");
        assert!(
            long > width as usize - 20,
            "cut with an ellipsis, not early: {long}"
        );
    }

    #[test]
    fn no_portal_means_dark() {
        assert_eq!(theme_from_portal(None), Theme::Dark);
        assert_eq!(theme_from_portal(Some(1)), Theme::Dark);
        assert_eq!(theme_from_portal(Some(2)), Theme::Light);
    }
}
