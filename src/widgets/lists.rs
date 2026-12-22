//! What a list row or tile is made of: its selected looks, tiles to pick from,
//! colour swatches and a file's tile.

use egui::{
    Color32, Rect, Response, Role, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, vec2,
};

use super::{faded, lerp_color, muted, paint_focus_ring, palette};
use crate::a11y;
use crate::icons::{self, Icon};
use crate::theme::{self, motion, shape};

const SELECT_BAR: f32 = 3.0;
/// A list row's tint is rounded inside the hairlines.
const LIST_ROW_CORNER: f32 = 10.0;
/// The selection bar stops short of the rounded corners.
const SELECT_BAR_INSET: f32 = 8.0;

/// A selected list row's look: the tint, with a 1 px accent inside.
pub fn paint_selected(ui: &Ui, rect: Rect, radius: f32) {
    let p = palette(ui);
    let painter = ui.painter();
    painter.rect(
        rect,
        radius,
        p.tint,
        Stroke::new(1.0_f32, p.accent),
        StrokeKind::Inside,
    );
}

/// A borderless hairline list row's background, top divider, and rounded
/// selection bar, painted into `background` under the row's content.
pub fn paint_list_row(
    ui: &Ui,
    background: egui::layers::ShapeIdx,
    rect: Rect,
    response: &Response,
    selected: bool,
) {
    let p = palette(ui);
    let painter = ui.painter();
    if selected {
        painter.set(
            background,
            Shape::rect_filled(rect, LIST_ROW_CORNER, p.tint),
        );
        painter.rect_filled(
            Rect::from_min_size(
                rect.min + vec2(0.0, SELECT_BAR_INSET),
                vec2(
                    SELECT_BAR,
                    (rect.height() - 2.0 * SELECT_BAR_INSET).max(SELECT_BAR),
                ),
            ),
            SELECT_BAR / 2.0,
            p.accent,
        );
    } else if response.hovered() {
        painter.set(
            background,
            Shape::rect_filled(rect, LIST_ROW_CORNER, p.field),
        );
    }
    painter.hline(
        rect.left()..=rect.right(),
        rect.top(),
        Stroke::new(1.0_f32, p.rule),
    );
    if response.has_focus() {
        paint_focus_ring(painter, rect, LIST_ROW_CORNER, p);
    }
}

/// Closes the bottom of a list of rows painted with [`paint_list_row`].
pub fn paint_list_end(ui: &Ui, last_rect: Rect) {
    let p = palette(ui);
    ui.painter().hline(
        last_rect.left()..=last_rect.right(),
        last_rect.bottom(),
        Stroke::new(1.0_f32, p.rule),
    );
}

/// A single-line muted empty state with an optional inline recovery action
/// (such as `"Clear filters"` or `"Add folder…"`), avoiding hero bloat.
pub fn empty_state<R>(ui: &mut Ui, message: &str, action: impl FnOnce(&mut Ui) -> R) -> R {
    ui.add_space(12.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let shown = muted(ui, message);
        a11y::live(&shown);
        action(ui)
    })
    .inner
}

/// A selected tile's look: a 2 px accent ring with a gap of page colour
/// between it and the tile.
pub fn paint_ring(ui: &Ui, rect: Rect, radius: f32) {
    let p = palette(ui);
    let painter = ui.painter();
    painter.rect_stroke(
        rect.expand(2.0),
        radius + 2.0,
        Stroke::new(2.0_f32, p.bg),
        StrokeKind::Inside,
    );
    painter.rect_stroke(
        rect.expand(4.0),
        radius + 4.0,
        Stroke::new(2.0_f32, p.accent),
        StrokeKind::Inside,
    );
}

/// A square tile for a file icon, as a list row starts.
pub fn file_tile(ui: &mut Ui, icon: Icon, size: f32) -> Response {
    let p = palette(ui);
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    a11y::decorative(ui, response.id);
    if ui.is_rect_visible(rect) {
        ui.painter()
            .rect_filled(rect, shape::MEDIUM.min(size / 3.0), p.field);
        icons::paint(
            ui.painter(),
            Rect::from_center_size(rect.center(), vec2(16.0, 16.0)),
            icon,
            p.muted,
        );
    }
    response
}

/// A tile to press or to pick one of: a background, an emoji. What is in it is
/// up to the caller; its shape, its ring and its name are not. Picking one
/// makes it rounder and rings it, so it isn't told by colour alone.
///
/// ```
/// # use vino_user_interface::{Tile, egui::{Color32, Ui, vec2}};
/// # fn ui(ui: &mut Ui, picked: &mut usize) {
/// for (i, name) in ["Dawn", "Dusk"].into_iter().enumerate() {
///     let tile = Tile::new(vec2(96.0, 54.0), name).selected(*picked == i);
///     let shown = tile.show(ui, |painter, rect, radius| {
///         painter.rect_filled(rect, radius, Color32::DARK_BLUE);
///     });
///     if shown.clicked() {
///         *picked = i;
///     }
/// }
/// # }
/// ```
#[must_use = "call .show(ui, …)"]
pub struct Tile<'a> {
    size: Vec2,
    name: &'a str,
    selected: Option<bool>,
}

const TILE_CORNER: f32 = shape::MEDIUM;
const TILE_SELECTED: f32 = shape::LARGE_INCREASED;
const TILE_PRESSED: f32 = shape::SMALL;

impl<'a> Tile<'a> {
    /// `name` is read out, and shows on hover.
    pub fn new(size: Vec2, name: &'a str) -> Self {
        Tile {
            size,
            name,
            selected: None,
        }
    }

    /// One of a set to pick from, and whether it is the one picked. A tile
    /// without this is a button.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    /// `paint` fills the rect it is given, with the corner it is given.
    pub fn show(self, ui: &mut Ui, paint: impl FnOnce(&egui::Painter, Rect, f32)) -> Response {
        let p = palette(ui);
        let enabled = ui.is_enabled();
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(self.size, sense);
        response.widget_info(|| match self.selected {
            Some(on) => WidgetInfo::selected(Role::RadioButton, enabled, on, self.name),
            None => WidgetInfo::labeled(Role::Button, enabled, self.name),
        });
        if ui.is_rect_visible(rect) {
            let ctx = ui.ctx();
            let on = self.selected == Some(true);
            let height = rect.height().min(rect.width());
            let on_t = theme::animate_spatial(ctx, response.id.with("on"), on);
            let press_t = motion::press(ctx, &response);
            let hovered = response.hovered() && enabled;
            let hover_t = theme::animate_effect(ctx, response.id.with("hover"), hovered);
            let rest = shape::morph(TILE_CORNER, TILE_SELECTED, on_t, height);
            let radius = shape::morph(rest, TILE_PRESSED, press_t, height);
            let painter = ui.painter();
            painter.rect_filled(
                rect,
                radius,
                faded(lerp_color(p.field, p.pressed, hover_t), enabled),
            );
            paint(painter, rect, radius);
            let (width, color) = if on {
                (2.5, p.accent)
            } else {
                (1.0, lerp_color(p.rule_strong, p.edge, hover_t))
            };
            painter.rect_stroke(
                rect,
                radius,
                Stroke::new(width, faded(color, enabled)),
                StrokeKind::Inside,
            );
            if response.has_focus() {
                paint_focus_ring(painter, rect.expand(3.0), radius + 3.0, p);
            }
        }
        response.on_hover_text(self.name)
    }
}

const SWATCH: f32 = 32.0;

/// A colour to pick: a circle that becomes a ringed squircle with a tick when
/// it is the one picked. `name` says the colour for a screen reader and on
/// hover. The outline is `muted`, since `edge` is lost on a mid-dark colour.
pub fn swatch(ui: &mut Ui, color: Color32, selected: bool, name: &str) -> Response {
    let p = palette(ui);
    let enabled = ui.is_enabled();
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(SWATCH), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, enabled, selected, name));
    if ui.is_rect_visible(rect) {
        let ctx = ui.ctx();
        let on_t = theme::animate_spatial(ctx, response.id.with("on"), selected);
        let press_t = motion::press(ctx, &response);
        let rest = shape::morph(shape::full(SWATCH), 11.0, on_t, SWATCH);
        let radius = shape::morph(rest, shape::SMALL, press_t, SWATCH);
        let painter = ui.painter();
        painter.rect(
            rect,
            radius,
            faded(color, enabled),
            Stroke::new(1.0_f32, faded(p.muted, enabled)),
            StrokeKind::Inside,
        );
        if selected {
            let bright = color.intensity() > 0.5;
            let ink = if bright {
                Color32::BLACK
            } else {
                Color32::WHITE
            };
            let tick = Rect::from_center_size(rect.center(), Vec2::splat(16.0));
            icons::paint(painter, tick, Icon::Check, faded(ink, enabled));
            let ring = Stroke::new(2.0_f32, faded(p.accent, enabled));
            painter.rect_stroke(rect.expand(3.0), radius + 3.0, ring, StrokeKind::Inside);
        }
        if response.has_focus() {
            paint_focus_ring(painter, rect.expand(5.0), radius + 5.0, p);
        }
    }
    response.on_hover_text(name)
}
