//! Controls that hold a choice: switch, checkbox, radio buttons, segmented
//! control, connected button group and filter chip.

use egui::{
    Align, Color32, CornerRadius, FontId, Layout, Rangef, Rect, Response, Role, Sense, Stroke,
    StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2,
};

use super::{faded, lerp_color, paint_focus_ring, palette, weight};
use crate::icons::{self, Icon};
use crate::theme::{self, Spring, motion, shape};

const SWITCH: Vec2 = vec2(40.0, 24.0);
/// The knob's width when the switch is off, on and held.
const KNOB_OFF: f32 = 12.0;
const KNOB_ON: f32 = 18.0;
const KNOB_HELD: f32 = 20.0;

/// A switch: 40 × 24, green when on, with a tick on its knob so colour isn't
/// all that says so. `name` is what a screen reader calls it, usually the
/// row's title; nothing is painted beside it.
pub fn switch(ui: &mut Ui, on: &mut bool, name: &str) -> Response {
    let p = palette(ui);
    let enabled = ui.is_enabled();
    let (rect, mut response) = ui.allocate_exact_size(SWITCH, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let is_on = *on;
    response.widget_info(|| WidgetInfo::selected(Role::Switch, enabled, is_on, name));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let ctx = ui.ctx();
    let slide = theme::animate_spatial(ctx, response.id, is_on);
    let mix = slide.clamp(0.0, 1.0);
    let held = motion::press(ctx, &response).clamp(0.0, 1.0);
    let hovered = response.hovered() && enabled;
    let hover_t = theme::animate_effect(ctx, response.id.with("hover"), hovered);
    let off_track = lerp_color(p.pressed, p.rule_strong, hover_t);
    let off_knob = lerp_color(p.edge, p.muted, hover_t.max(held));
    let painter = ui.painter();
    painter.rect(
        rect,
        shape::full(rect.height()),
        faded(off_track.lerp_to_gamma(p.on, mix), enabled),
        Stroke::new(1.0_f32, faded(p.edge.lerp_to_gamma(p.on, mix), enabled)),
        StrokeKind::Inside,
    );
    let resting = KNOB_OFF + (KNOB_ON - KNOB_OFF) * mix;
    let knob = resting + (KNOB_HELD - resting) * held;
    let inset = rect.height() / 2.0;
    let travel = Rangef::new(rect.left() + inset, rect.right() - inset);
    let x = (travel.min + travel.span() * slide).clamp(travel.min - 1.0, travel.max + 1.0);
    let centre = pos2(x, rect.center().y);
    painter.circle_filled(
        centre,
        knob / 2.0,
        faded(off_knob.lerp_to_gamma(p.switch_knob, mix), enabled),
    );
    if mix > 0.5 {
        let tick = Rect::from_center_size(centre, Vec2::splat(12.0));
        let color = p.on.gamma_multiply((mix - 0.5) * 2.0);
        icons::paint(painter, tick, Icon::Check, faded(color, enabled));
    }
    if response.has_focus() {
        paint_focus_ring(
            painter,
            rect.expand(3.0),
            shape::full(rect.height()) + 3.0,
            p,
        );
    }
    response
}

/// A checkbox or radio button's box, and the least its whole line is tall.
const MARK: f32 = 18.0;
const MARK_LINE: f32 = 28.0;
const MARK_GAP: f32 = 10.0;

/// The line a checkbox and a radio button share: the whole of it is the
/// target, `paint` draws the mark.
fn marked_line(ui: &mut Ui, text: &str, paint: impl FnOnce(&Ui, Rect, &Response, f32)) -> Response {
    let p = palette(ui);
    let enabled = ui.is_enabled();
    let room = (ui.available_width() - MARK - MARK_GAP).max(MARK);
    let galley = ui.painter().layout(
        text.to_owned(),
        FontId::proportional(14.0),
        Color32::PLACEHOLDER,
        room,
    );
    let height = (galley.size().y + 6.0).max(MARK_LINE);
    let (rect, response) = ui.allocate_exact_size(
        vec2(MARK + MARK_GAP + galley.size().x, height),
        Sense::click(),
    );
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let ctx = ui.ctx();
    let hovered = response.hovered() && enabled;
    let hover_t = theme::animate_effect(ctx, response.id.with("hover"), hovered);
    let mark = Rect::from_center_size(
        pos2(rect.left() + MARK / 2.0, rect.center().y),
        Vec2::splat(MARK),
    );
    paint(ui, mark, &response, hover_t);
    let painter = ui.painter();
    painter.galley(
        pos2(
            mark.right() + MARK_GAP,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        faded(p.text, enabled),
    );
    if response.has_focus() {
        paint_focus_ring(painter, rect.expand2(vec2(5.0, 1.0)), shape::SMALL, p);
    }
    response
}

/// A checkbox with its label, for picking any of a list or agreeing to
/// something. A setting that applies at once is a [`switch`] in a row.
pub fn checkbox(ui: &mut Ui, on: &mut bool, text: &str) -> Response {
    let was_on = *on;
    let mut response = marked_line(ui, text, |ui, mark, response, hover_t| {
        let p = palette(ui);
        let enabled = ui.is_enabled();
        let on_t = theme::animate_spatial(ui.ctx(), response.id.with("on"), was_on);
        let press_t = motion::press(ui.ctx(), response);
        let radius = shape::morph(5.0, 9.0, press_t, MARK);
        let painter = ui.painter();
        let edge = lerp_color(p.edge, p.text, hover_t);
        painter.rect(
            mark,
            radius,
            faded(p.field, enabled),
            Stroke::new(1.5_f32, faded(edge, enabled)),
            StrokeKind::Inside,
        );
        if on_t > 0.0 {
            let filled = mark.shrink(MARK / 2.0 * (1.0 - on_t.clamp(0.0, 1.0)));
            painter.rect_filled(filled, radius, faded(p.on, enabled));
            let tick = Rect::from_center_size(mark.center(), Vec2::splat(13.0 * on_t));
            icons::paint(painter, tick, Icon::Check, faded(p.switch_knob, enabled));
        }
    });
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let (enabled, is_on) = (ui.is_enabled(), *on);
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, is_on, text));
    response
}

/// Options one under the other, for choices too long for a [`segmented`]
/// control that are worth seeing without opening a [`super::combo`]. The
/// arrow keys move the choice, round from the last to the first (pinned by
/// `widgets::tests::radio_buttons_are_a_group_that_arrows_move`). True when it
/// changed.
pub fn radio_group<T: Copy + PartialEq>(
    ui: &mut Ui,
    name: &str,
    current: &mut T,
    options: &[(T, &str)],
) -> bool {
    let enabled = ui.is_enabled();
    let before = *current;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
            node.set_role(Role::RadioGroup);
            node.set_label(name);
        });
        let mut ids = Vec::with_capacity(options.len());
        let mut move_focus = None;
        for (i, (value, label)) in options.iter().enumerate() {
            let selected = *current == *value;
            let response = marked_line(ui, label, |ui, mark, r, h| {
                paint_radio(ui, mark, r, h, selected);
            });
            ids.push(response.id);
            if response.clicked() {
                *current = *value;
            }
            if let Some(to) = arrowed_to(ui, &response, i, options.len()).filter(|_| enabled) {
                *current = options[to].0;
                move_focus = Some(to);
            }
            let selected = *current == *value;
            response
                .widget_info(|| WidgetInfo::selected(Role::RadioButton, enabled, selected, *label));
        }
        if let Some(to) = move_focus {
            ui.memory_mut(|m| m.request_focus(ids[to]));
        }
    });
    *current != before
}

fn paint_radio(ui: &Ui, mark: Rect, response: &Response, hover_t: f32, selected: bool) {
    let p = palette(ui);
    let enabled = ui.is_enabled();
    let on_t = theme::animate_spatial(ui.ctx(), response.id.with("on"), selected);
    let press_t = motion::press(ui.ctx(), response).clamp(0.0, 1.0);
    let edge = lerp_color(lerp_color(p.edge, p.text, hover_t), p.on, on_t);
    let painter = ui.painter();
    painter.circle(
        mark.center(),
        MARK / 2.0 - 0.75,
        faded(p.field, enabled),
        Stroke::new(1.5_f32, faded(edge, enabled)),
    );
    let dot = 4.75 * on_t + press_t;
    if on_t > 0.0 {
        painter.circle_filled(mark.center(), dot, faded(p.on, enabled));
    }
}

/// A segment's padding beside its label, and the gap between two.
const SEGMENT_PADDING: f32 = 20.0;
const SEGMENT_GAP: f32 = 2.0;
const SEGMENT_HEIGHT: f32 = 24.0;

/// Two to four short options in one control; a radio group for screen
/// readers, with Left and Right moving the choice and the focus, round from
/// the last to the first (pinned by
/// `widgets::tests::a_segmented_control_is_a_radio_group_that_arrows_move`).
/// True when it changed.
pub fn segmented<T: Copy + PartialEq>(
    ui: &mut Ui,
    name: &str,
    current: &mut T,
    options: &[(T, &str)],
) -> bool {
    let p = palette(ui);
    let enabled = ui.is_enabled();
    let before = *current;
    let galleys: Vec<_> = options
        .iter()
        .map(|(value, label)| {
            let selected = *current == *value;
            ui.painter().layout_no_wrap(
                (*label).to_owned(),
                FontId::new(13.0, weight(selected)),
                Color32::PLACEHOLDER,
            )
        })
        .collect();
    let total = segments_width(&galleys);
    let track = egui::Frame::new()
        .fill(faded(p.pressed, enabled))
        .corner_radius(shape::full(SEGMENT_HEIGHT + 2.0 * SEGMENT_GAP))
        .inner_margin(SEGMENT_GAP);
    track.show(ui, |ui| {
        ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
            node.set_role(Role::RadioGroup);
            node.set_label(name);
        });
        ui.spacing_mut().item_spacing.x = SEGMENT_GAP;
        ui.allocate_ui_with_layout(
            vec2(total, SEGMENT_HEIGHT),
            Layout::left_to_right(Align::Center),
            |ui| {
                let mut segments = Vec::with_capacity(options.len());
                let mut move_focus = None;
                for (i, ((value, label), galley)) in options.iter().zip(galleys).enumerate() {
                    let size = vec2(galley.size().x + SEGMENT_PADDING, SEGMENT_HEIGHT);
                    let (_, response) = ui.allocate_exact_size(size, Sense::click());
                    if response.clicked() {
                        *current = *value;
                    }
                    if let Some(to) =
                        arrowed_to(ui, &response, i, options.len()).filter(|_| enabled)
                    {
                        *current = options[to].0;
                        move_focus = Some(to);
                    }
                    let selected = *current == *value;
                    response.widget_info(|| {
                        WidgetInfo::selected(Role::RadioButton, enabled, selected, *label)
                    });
                    segments.push((response, galley));
                }
                if let Some(to) = move_focus {
                    ui.memory_mut(|m| m.request_focus(segments[to].0.id));
                }
                let selected = options.iter().position(|(value, _)| *current == *value);
                paint_segments(ui, segments, selected, enabled);
            },
        );
    });
    *current != before
}

/// The option the arrow keys move to from the `i`th of `count` while it has
/// focus.
fn arrowed_to(ui: &Ui, response: &Response, i: usize, count: usize) -> Option<usize> {
    if !response.has_focus() {
        return None;
    }
    take_arrow_keys(ui, response.id);
    let step = arrow_step(ui);
    (step != 0).then(|| (i as i32 + step).rem_euclid(count as i32) as usize)
}

/// Sized up front: a row lays its controls out from the right.
fn segments_width(galleys: &[std::sync::Arc<egui::Galley>]) -> f32 {
    galleys
        .iter()
        .map(|g| g.size().x + SEGMENT_PADDING)
        .sum::<f32>()
        + SEGMENT_GAP * galleys.len().saturating_sub(1) as f32
}

/// Keeps the arrow keys from egui while `id` has focus: it would move focus
/// by them too, and can't wrap round.
fn take_arrow_keys(ui: &Ui, id: egui::Id) {
    ui.memory_mut(|m| {
        m.set_focus_lock_filter(
            id,
            egui::EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                ..Default::default()
            },
        )
    });
}

/// The segments, over a pill that slides to the selected one (pinned by
/// `widgets::tests::a_segmented_controls_pill_slides_to_the_choice`).
fn paint_segments(
    ui: &Ui,
    segments: Vec<(Response, std::sync::Arc<egui::Galley>)>,
    selected: Option<usize>,
    enabled: bool,
) {
    let Some((first, _)) = segments.first() else {
        return;
    };
    let p = palette(ui);
    let painter = ui.painter();
    if let Some((chosen, _)) = selected.and_then(|i| segments.get(i)) {
        let pill = selection_pill(ui, first.id, first.rect.left(), chosen.rect);
        let fill = p.raised();
        painter.rect(
            pill,
            shape::full(SEGMENT_HEIGHT),
            faded(fill, enabled),
            Stroke::new(1.0_f32, faded(p.rule_strong, enabled)),
            StrokeKind::Inside,
        );
    }
    for (i, (response, galley)) in segments.into_iter().enumerate() {
        let lit = selected == Some(i) || (response.hovered() && enabled);
        let lit_t = theme::animate_effect(ui.ctx(), response.id.with("lit"), lit);
        let color = lerp_color(p.muted, p.text, lit_t);
        painter.galley(
            response.rect.center() - galley.size() / 2.0,
            galley,
            faded(color, enabled),
        );
        if response.has_focus() {
            let ring = response.rect.expand(2.0);
            paint_focus_ring(painter, ring, shape::full(ring.height()), p);
        }
    }
}

/// Where the pill behind the selected segment is: on its way to `chosen`,
/// measured from `left` so it doesn't trail behind when the page scrolls or
/// the window is resized.
fn selection_pill(ui: &Ui, id: egui::Id, left: f32, chosen: Rect) -> Rect {
    let ctx = ui.ctx();
    let x = theme::spring(
        ctx,
        id.with("pill x"),
        chosen.left() - left,
        Spring::SPATIAL,
    );
    let width = theme::spring(ctx, id.with("pill width"), chosen.width(), Spring::SPATIAL);
    Rect::from_min_size(
        pos2((left + x).max(left), chosen.top()),
        vec2(width, chosen.height()),
    )
}

/// Which way the arrow keys move a choice this frame: 1 on, -1 back, 0 not
/// at all.
fn arrow_step(ui: &Ui) -> i32 {
    ui.input(|input| {
        if input.key_pressed(egui::Key::ArrowRight) || input.key_pressed(egui::Key::ArrowDown) {
            1
        } else if input.key_pressed(egui::Key::ArrowLeft) || input.key_pressed(egui::Key::ArrowUp) {
            -1
        } else {
            0
        }
    })
}

/// Connected button group sizing and corner radii.
const GROUP_HEIGHT: f32 = 28.0;
const GROUP_PADDING: f32 = 24.0;
const GROUP_COMPACT_PADDING: f32 = 14.0;
const GROUP_GAP: f32 = 2.0;
const GROUP_INNER: f32 = shape::SMALL;
const GROUP_PRESSED: f32 = shape::EXTRA_SMALL;
/// How much wider the pressed button gets, taken from the ones beside it.
const GROUP_EXPANSION: f32 = 0.15;

/// Connected mutually exclusive buttons: round at the group's ends and on the
/// selected one, squarer between, and the one under a press pushes its
/// neighbours aside. Tightens its padding, then wraps, on a narrow window or
/// at 2x text scale.
/// A radio group for screen readers, with arrow keys wrapping round (pinned by
/// `widgets::tests::a_button_group_is_a_radio_group_that_arrows_move`).
/// True when the choice changed.
pub fn button_group<T: Copy + PartialEq>(
    ui: &mut Ui,
    name: &str,
    current: &mut T,
    options: &[(T, &str)],
) -> bool {
    let enabled = ui.is_enabled();
    let before = *current;
    let galleys: Vec<_> = options
        .iter()
        .map(|(value, label)| {
            let selected = *current == *value;
            ui.painter().layout_no_wrap(
                (*label).to_owned(),
                FontId::new(13.0, weight(selected)),
                Color32::PLACEHOLDER,
            )
        })
        .collect();
    let count = options.len();
    let gaps = GROUP_GAP * count.saturating_sub(1) as f32;
    let sum_with = |pad: f32| galleys.iter().map(|g| g.size().x + pad).sum::<f32>() + gaps;
    let avail = ui.available_width();
    let pad = if sum_with(GROUP_PADDING) <= avail {
        GROUP_PADDING
    } else {
        GROUP_COMPACT_PADDING
    };
    let total = sum_with(pad);
    let wraps = total > avail;

    let draw = |ui: &mut Ui| {
        ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
            node.set_role(Role::RadioGroup);
            node.set_label(name);
        });
        ui.spacing_mut().item_spacing = vec2(GROUP_GAP, 4.0);
        let mut buttons = Vec::with_capacity(count);
        let mut move_focus = None;
        for (i, ((value, label), galley)) in options.iter().zip(galleys).enumerate() {
            let selected = *current == *value;
            let size = vec2(galley.size().x + pad, GROUP_HEIGHT);
            let sense = if enabled {
                Sense::click()
            } else {
                Sense::hover()
            };
            let (_, response) = ui.allocate_exact_size(size, sense);
            response
                .widget_info(|| WidgetInfo::selected(Role::RadioButton, enabled, selected, *label));
            if enabled && response.clicked() {
                *current = *value;
            }
            if let Some(to) = arrowed_to(ui, &response, i, count).filter(|_| enabled) {
                *current = options[to].0;
                move_focus = Some(to);
            }
            buttons.push(GroupButton {
                press: motion::press(ui.ctx(), &response),
                response,
                galley,
                selected,
            });
        }
        if let Some(to) = move_focus {
            ui.memory_mut(|m| m.request_focus(buttons[to].response.id));
        }
        for i in 0..buttons.len() {
            paint_group_button(ui, &buttons, i, wraps);
        }
    };

    if wraps {
        ui.horizontal_wrapped(draw);
    } else {
        ui.allocate_ui_with_layout(
            vec2(total, GROUP_HEIGHT),
            Layout::left_to_right(Align::Center),
            draw,
        );
    }
    *current != before
}

struct GroupButton {
    response: Response,
    galley: std::sync::Arc<egui::Galley>,
    selected: bool,
    press: f32,
}

/// Where the `i`th button's edges are while buttons are pressed: a pressed one
/// grows into its neighbours, and the group's own ends stay put (pinned by
/// `widgets::choices::tests::a_pressed_button_takes_its_room_from_its_neighbours`).
fn squeezed(widths: &[f32], presses: &[f32], i: usize) -> (f32, f32) {
    // How far the edge between button `left` and the next moves right.
    let edge = |left: usize| {
        let push = |i: usize| {
            let inner_edges = f32::from(i > 0) + f32::from(i + 1 < widths.len());
            GROUP_EXPANSION * widths[i] * presses[i] / inner_edges.max(1.0)
        };
        push(left) - push(left + 1)
    };
    let left = if i == 0 { 0.0 } else { edge(i - 1) };
    let right = if i + 1 == widths.len() { 0.0 } else { edge(i) };
    (left, right)
}

fn paint_group_button(ui: &Ui, buttons: &[GroupButton], i: usize, wraps: bool) {
    let GroupButton {
        response,
        galley,
        selected,
        press,
    } = &buttons[i];
    let mut rect = response.rect;
    if !ui.is_rect_visible(rect) {
        return;
    }
    let p = palette(ui);
    let ctx = ui.ctx();
    let enabled = ui.is_enabled();
    if !wraps {
        let widths: Vec<f32> = buttons.iter().map(|b| b.response.rect.width()).collect();
        let presses: Vec<f32> = buttons.iter().map(|b| b.press).collect();
        let (left, right) = squeezed(&widths, &presses, i);
        rect.min.x += left;
        rect.max.x += right;
    }
    let hovered = response.hovered() && enabled;
    let select_t = theme::animate_spatial(ctx, response.id.with("select"), *selected);
    let hover_t = theme::animate_effect(ctx, response.id.with("hover"), hovered);
    let round = shape::full(GROUP_HEIGHT);
    let rest = shape::morph(GROUP_INNER, round, select_t, GROUP_HEIGHT);
    let inner = shape::morph(rest, GROUP_PRESSED, *press, GROUP_HEIGHT);
    let side = |outermost: bool| if outermost { round } else { inner }.round() as u8;
    let west = side(i == 0 || wraps);
    let east = side(i + 1 == buttons.len() || wraps);
    let radius = CornerRadius {
        nw: west,
        sw: west,
        ne: east,
        se: east,
    };
    let off_fill = lerp_color(p.tonal_fill, p.rule_strong, hover_t * 0.5);
    let off_text = lerp_color(p.muted, p.text, hover_t);
    let lit = hover_t.max(*press);
    let on_tint = lerp_color(p.tint, p.tint.gamma_multiply(theme::TINT_HOVER), lit);
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        radius,
        faded(lerp_color(off_fill, p.bg, select_t), enabled),
    );
    painter.rect_filled(
        rect,
        radius,
        faded(on_tint.gamma_multiply(select_t.clamp(0.0, 1.0)), enabled),
    );
    painter.galley(
        rect.center() - galley.size() / 2.0,
        galley.clone(),
        faded(lerp_color(off_text, p.accent, select_t), enabled),
    );
    if response.has_focus() {
        paint_focus_ring(painter, rect.expand(2.0), round + 2.0, p);
    }
}

/// Resting pill, selected squircle, and pressed radii for [`toggle_chip`].
const CHIP_HEIGHT: f32 = 28.0;
const CHIP_SELECTED_RADIUS: f32 = shape::SMALL;
const CHIP_PRESSED_RADIUS: f32 = shape::EXTRA_SMALL;
/// The tick a chip opens up for when it is on.
const CHIP_TICK: f32 = 14.0;
const CHIP_TICK_GAP: f32 = 4.0;

/// A filter chip with an optional count: a pill when off, a squircle with a
/// tick when on, so its state isn't carried by colour alone.
pub fn toggle_chip(ui: &mut Ui, on: &mut bool, label: &str, count: Option<usize>) -> Response {
    let p = palette(ui);
    let enabled = ui.is_enabled();
    let font = FontId::new(13.0, weight(*on));
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, Color32::PLACEHOLDER);
    let count_galley = count.map(|n| {
        ui.painter().layout_no_wrap(
            n.to_string(),
            FontId::new(13.0, theme::semibold()),
            Color32::PLACEHOLDER,
        )
    });
    let count_w = count_galley.as_ref().map_or(0.0, |g| g.size().x + 6.0);
    let id = ui.next_auto_id().with("chip");
    let tick_t = theme::animate_spatial(ui.ctx(), id.with("tick"), *on).max(0.0);
    let tick_w = (CHIP_TICK + CHIP_TICK_GAP) * tick_t;
    let size = vec2(galley.size().x + count_w + tick_w + 24.0, CHIP_HEIGHT);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let is_on = *on;
    let name = match count {
        Some(n) => format!("{label} ({n})"),
        None => label.to_owned(),
    };
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, is_on, &name));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let hovered = response.hovered() && enabled;
    let hover_t = theme::animate_effect(ui.ctx(), response.id.with("hover"), hovered);
    let press_t = motion::press(ui.ctx(), &response);
    let pill = shape::full(CHIP_HEIGHT);
    let rest_r = shape::morph(pill, CHIP_SELECTED_RADIUS, tick_t, CHIP_HEIGHT);
    let radius = shape::morph(rest_r, CHIP_PRESSED_RADIUS, press_t, CHIP_HEIGHT);
    let painter = ui.painter();
    let (fill, stroke, color, count_color) = if is_on {
        let fill = lerp_color(
            p.tint,
            p.tint.gamma_multiply(theme::TINT_HOVER),
            hover_t.max(press_t),
        );
        (fill, Stroke::NONE, p.accent, p.accent)
    } else {
        let fill = lerp_color(Color32::TRANSPARENT, p.field, hover_t);
        let stroke_color = lerp_color(p.rule_strong, p.edge, hover_t);
        let text_color = lerp_color(p.muted, p.text, hover_t);
        (
            fill,
            Stroke::new(1.0_f32, stroke_color),
            text_color,
            p.muted,
        )
    };
    painter.rect(
        rect,
        radius,
        faded(fill, enabled),
        Stroke::new(stroke.width, faded(stroke.color, enabled)),
        StrokeKind::Inside,
    );
    let mut x = rect.left() + 12.0;
    if tick_t > 0.0 {
        let tick = Rect::from_center_size(
            pos2(x + CHIP_TICK / 2.0 - 1.0, rect.center().y),
            Vec2::splat(CHIP_TICK * tick_t.min(1.0)),
        );
        icons::paint(painter, tick, Icon::Check, faded(p.accent, enabled));
        x += tick_w;
    }
    let y = rect.center().y - galley.size().y / 2.0;
    painter.galley(pos2(x, y), galley.clone(), faded(color, enabled));
    x += galley.size().x + 6.0;
    if let Some(count) = count_galley {
        painter.galley(pos2(x, y), count, faded(count_color, enabled));
    }
    if response.has_focus() {
        paint_focus_ring(painter, rect.expand(2.0), radius + 2.0, p);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pressed_button_takes_its_room_from_its_neighbours() {
        let widths = [40.0, 60.0, 50.0];
        let pressed = |presses: [f32; 3]| -> Vec<f32> {
            (0..3)
                .map(|i| {
                    let (left, right) = squeezed(&widths, &presses, i);
                    widths[i] + right - left
                })
                .collect()
        };
        assert_eq!(pressed([0.0; 3]), widths);
        for i in 0..3 {
            let mut presses = [0.0; 3];
            presses[i] = 1.0;
            let now = pressed(presses);
            let grown = widths[i] * (1.0 + GROUP_EXPANSION);
            assert!((now[i] - grown).abs() < 0.01, "{i}: {now:?}");
            let total: f32 = now.iter().sum();
            assert!(
                (total - 150.0).abs() < 0.01,
                "{i}: the group kept its width"
            );
        }
    }
}
