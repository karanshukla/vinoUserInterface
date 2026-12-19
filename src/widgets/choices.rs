//! Controls that hold a choice or a value: switch, segmented control,
//! connected button group, filter chip, combo box and fields.

use std::ops::{Deref, DerefMut};
use std::time::Duration;

use egui::{
    Align, Color32, CornerRadius, FontId, Id, InnerResponse, IntoAtoms, Key, Layout, Modifiers,
    PopupCloseBehavior, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, pos2,
    vec2,
};

use super::{CONTROL_HEIGHT, faded, lerp_color, paint_focus_ring, palette, weight};
use crate::icons::{self, Icon};
use crate::theme;

/// A switch: 36 × 20, green when on. `name` is what a screen reader calls it,
/// usually the row's title; nothing is painted beside it.
pub fn switch(ui: &mut Ui, on: &mut bool, name: &str) -> Response {
    let p = palette(ui);
    let enabled = ui.is_enabled();
    let (rect, mut response) = ui.allocate_exact_size(vec2(36.0, 20.0), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let is_on = *on;
    response.widget_info(|| WidgetInfo::selected(Role::Switch, enabled, is_on, name));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let t = theme::animate_spatial(ui.ctx(), response.id, is_on);
    let pressed = response.is_pointer_button_down_on() && enabled;
    let press_t = theme::animate_spatial(ui.ctx(), response.id.with("press"), pressed);
    let track = p.pressed.lerp_to_gamma(p.on, t);
    let edge = p.edge.lerp_to_gamma(p.on, t);
    let knob = p.edge.lerp_to_gamma(p.switch_knob, t);
    let painter = ui.painter();
    painter.rect(
        rect,
        10.0,
        faded(track, enabled),
        Stroke::new(1.0_f32, faded(edge, enabled)),
        StrokeKind::Inside,
    );
    let slide_stretch = 4.0 * t * (1.0 - t) * 2.5;
    let stretch = (press_t * 2.5 + slide_stretch).min(3.5);
    let knob_w = 14.0 + stretch;
    let x = (rect.left() + 10.0 + 16.0 * t).clamp(
        rect.left() + 3.0 + knob_w / 2.0,
        rect.right() - 3.0 - knob_w / 2.0,
    );
    let knob_rect = Rect::from_center_size(pos2(x, rect.center().y), vec2(knob_w, 14.0));
    painter.rect_filled(knob_rect, 7.0, faded(knob, enabled));
    if response.has_focus() {
        paint_focus_ring(painter, rect.expand(3.0), 13.0, p);
    }
    response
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
    let recessed_track = egui::Frame::new()
        .fill(faded(p.pressed, enabled))
        .corner_radius(8.0)
        .inner_margin(SEGMENT_GAP);
    recessed_track.show(ui, |ui| {
        ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
            node.set_role(Role::RadioGroup);
            node.set_label(name);
        });
        ui.spacing_mut().item_spacing.x = SEGMENT_GAP;
        ui.allocate_ui_with_layout(
            vec2(total, SEGMENT_HEIGHT),
            Layout::left_to_right(Align::Center),
            |ui| {
                let mut ids = Vec::with_capacity(options.len());
                let mut move_focus = None;
                for (i, ((value, label), galley)) in options.iter().zip(galleys).enumerate() {
                    let selected = *current == *value;
                    let size = vec2(galley.size().x + SEGMENT_PADDING, SEGMENT_HEIGHT);
                    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
                    ids.push(response.id);
                    response.widget_info(|| {
                        WidgetInfo::selected(Role::RadioButton, enabled, selected, *label)
                    });
                    if response.clicked() {
                        *current = *value;
                    }
                    if response.has_focus() {
                        take_arrow_keys(ui, response.id);
                        let step = arrow_step(ui);
                        if step != 0 {
                            let to = (i as i32 + step).rem_euclid(options.len() as i32) as usize;
                            *current = options[to].0;
                            move_focus = Some(to);
                        }
                    }
                    paint_segment(ui, rect, &response, galley, selected, enabled);
                }
                if let Some(to) = move_focus {
                    ui.memory_mut(|m| m.request_focus(ids[to]));
                }
            },
        );
    });
    *current != before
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

fn paint_segment(
    ui: &Ui,
    rect: Rect,
    response: &Response,
    galley: std::sync::Arc<egui::Galley>,
    selected: bool,
    enabled: bool,
) {
    let p = palette(ui);
    let painter = ui.painter();
    if selected {
        let selected_fill = if p.bg == theme::LIGHT.bg {
            p.bg
        } else {
            p.surface
        };
        painter.rect(
            rect,
            6.0,
            faded(selected_fill, enabled),
            Stroke::new(1.0_f32, faded(p.rule_strong, enabled)),
            StrokeKind::Inside,
        );
    } else if response.hovered() && enabled {
        painter.rect_filled(rect, 6.0, p.field);
    }
    let color = if selected { p.text } else { p.muted };
    painter.galley(
        rect.center() - galley.size() / 2.0,
        galley,
        faded(color, enabled),
    );
    if response.has_focus() {
        paint_focus_ring(painter, rect.expand(2.0), 8.0, p);
    }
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
const GROUP_OUTER: f32 = 8.0;
const GROUP_INNER: f32 = 2.0;
const GROUP_PRESSED: f32 = 5.0;

/// Connected mutually exclusive buttons (outer corners `8 px`, inner corners
/// `2 px` that round out to `8 px` on the selected segment). Automatically
/// tightens padding and wraps cleanly on narrow windows or at 2x text scale.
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
        let mut ids = Vec::with_capacity(count);
        let mut move_focus = None;
        for (i, ((value, label), galley)) in options.iter().zip(galleys).enumerate() {
            let selected = *current == *value;
            let size = vec2(galley.size().x + pad, GROUP_HEIGHT);
            let (rect, response) = ui.allocate_exact_size(
                size,
                if enabled {
                    Sense::click()
                } else {
                    Sense::hover()
                },
            );
            ids.push(response.id);
            response
                .widget_info(|| WidgetInfo::selected(Role::RadioButton, enabled, selected, *label));
            if enabled && response.clicked() {
                *current = *value;
            }
            if enabled && response.has_focus() {
                take_arrow_keys(ui, response.id);
                let step = arrow_step(ui);
                if step != 0 {
                    let to = (i as i32 + step).rem_euclid(count as i32) as usize;
                    *current = options[to].0;
                    move_focus = Some(to);
                }
            }
            paint_group_button(
                ui,
                rect,
                &response,
                galley,
                selected,
                if wraps { 0 } else { i },
                if wraps { 1 } else { count },
                enabled,
            );
        }
        if let Some(to) = move_focus {
            ui.memory_mut(|m| m.request_focus(ids[to]));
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

#[allow(clippy::too_many_arguments)]
fn paint_group_button(
    ui: &Ui,
    rect: Rect,
    response: &Response,
    galley: std::sync::Arc<egui::Galley>,
    selected: bool,
    index: usize,
    count: usize,
    enabled: bool,
) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let p = palette(ui);
    let hovered = response.hovered() && enabled;
    let pressed = response.is_pointer_button_down_on() && enabled;
    let select_t = theme::animate_spatial(ui.ctx(), response.id.with("select"), selected);
    let hover_t = theme::animate_effect(ui.ctx(), response.id.with("hover"), hovered);
    let press_t = theme::animate_spatial(ui.ctx(), response.id.with("press"), pressed);
    let outer = (GROUP_OUTER + (GROUP_PRESSED - GROUP_OUTER) * press_t).round() as u8;
    let inner = (GROUP_INNER + (GROUP_OUTER - GROUP_INNER) * select_t).round() as u8;
    let left_r = if index == 0 { outer } else { inner };
    let right_r = if index + 1 == count { outer } else { inner };
    let radius = CornerRadius {
        nw: left_r,
        sw: left_r,
        ne: right_r,
        se: right_r,
    };
    let (fill, stroke, color) = if selected {
        (p.tint, Stroke::NONE, p.accent)
    } else {
        let base = lerp_color(p.field, p.hovered(), hover_t);
        let fill = lerp_color(base, p.pressed, press_t);
        let color = lerp_color(p.muted, p.text, hover_t);
        (fill, Stroke::new(1.0_f32, p.rule_strong), color)
    };
    let painter = ui.painter();
    painter.rect(
        rect,
        radius,
        faded(fill, enabled),
        Stroke::new(stroke.width, faded(stroke.color, enabled)),
        StrokeKind::Inside,
    );
    painter.galley(
        rect.center() - galley.size() / 2.0,
        galley,
        faded(color, enabled),
    );
    if response.has_focus() {
        paint_focus_ring(painter, rect.expand(2.0), f32::from(outer) + 2.0, p);
    }
}

/// Resting pill, selected squircle, and pressed radii for [`toggle_chip`].
const CHIP_PILL_RADIUS: f32 = 14.0;
const CHIP_SELECTED_RADIUS: f32 = 7.0;
const CHIP_PRESSED_RADIUS: f32 = 5.0;

/// A filter chip with an optional count: a pill when off that morphs to a
/// squircle when on so state is carried by shape as well as colour.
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
    let size = vec2(galley.size().x + count_w + 24.0, 28.0);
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
    let pressed = response.is_pointer_button_down_on() && enabled;
    let on_t = theme::animate_spatial(ui.ctx(), response.id.with("on"), is_on);
    let hover_t = theme::animate_effect(ui.ctx(), response.id.with("hover"), hovered);
    let press_t = theme::animate_spatial(ui.ctx(), response.id.with("press"), pressed);
    let rest_r = CHIP_PILL_RADIUS + (CHIP_SELECTED_RADIUS - CHIP_PILL_RADIUS) * on_t;
    let radius = rest_r + (CHIP_PRESSED_RADIUS - rest_r) * press_t;
    let painter = ui.painter();
    let (fill, stroke, color, count_color) = if is_on {
        (p.tint, Stroke::NONE, p.accent, p.accent)
    } else {
        let fill = lerp_color(Color32::TRANSPARENT, p.field, hover_t);
        let stroke_color = lerp_color(p.rule, p.rule_strong, hover_t);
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
        stroke,
        StrokeKind::Inside,
    );
    let mut x = rect.left() + 12.0;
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

/// The chevron a combo box shows, in the muted colour.
pub fn combo_chevron(ui: &Ui, rect: Rect, _visuals: &egui::style::WidgetVisuals, _open: bool) {
    let p = palette(ui);
    icons::paint(
        ui.painter(),
        Rect::from_center_size(rect.center(), vec2(14.0, 14.0)),
        Icon::ChevronDown,
        p.muted,
    );
}

/// How long after the last keystroke before typing starts a new prefix
/// (pinned by `widgets::tests::a_combo_box_resets_typeahead_after_a_pause`).
const TYPEAHEAD_TIMEOUT: f64 = 1.0;
const TYPEAHEAD_MIN_REPAINT: f64 = 0.05;

/// A combo box at the row's height, with the chevron, a width that never
/// passes the edge, and type-ahead search while the menu is open (pinned by
/// `widgets::tests::a_combo_box_jumps_to_matching_items_as_you_type`).
pub fn combo(ui: &Ui, id_salt: &str, selected: String, width: f32) -> ComboBox {
    ComboBox {
        inner: egui::ComboBox::from_id_salt(id_salt)
            .width(width.min(ui.available_width()))
            .height(260.0)
            .selected_text(selected)
            .icon(combo_chevron)
            .truncate(),
        id_salt: id_salt.to_owned(),
        close_on_select: true,
    }
}

/// A combo box with type-ahead keyboard search while its menu is open.
///
/// Created by [`combo`]. Typing one or more letters jumps to, focuses, and
/// scrolls to the first matching option; repeating the same single letter
/// cycles through matching options; Enter confirms the focused option.
#[must_use = "You should call .show_ui"]
pub struct ComboBox {
    inner: egui::ComboBox<'static>,
    id_salt: String,
    close_on_select: bool,
}

impl ComboBox {
    /// Set the outer width of the button and menu.
    pub fn width(mut self, width: f32) -> Self {
        self.inner = self.inner.width(width);
        self
    }

    /// Set the maximum height of the popup menu.
    pub fn height(mut self, height: f32) -> Self {
        self.inner = self.inner.height(height);
        self
    }

    /// Wrap the selected text when it is wider than the button.
    pub fn wrap(mut self) -> Self {
        self.inner = self.inner.wrap();
        self
    }

    /// Truncate the selected text when it is wider than the button.
    pub fn truncate(mut self) -> Self {
        self.inner = self.inner.truncate();
        self
    }

    /// Controls when the popup menu closes on clicks.
    pub fn close_behavior(mut self, close_behavior: PopupCloseBehavior) -> Self {
        self.close_on_select = matches!(close_behavior, PopupCloseBehavior::CloseOnClick);
        self.inner = self.inner.close_behavior(close_behavior);
        self
    }

    /// Show the combo box with type-ahead search across the items added to
    /// [`ComboUi`].
    pub fn show_ui<R>(
        self,
        ui: &mut Ui,
        menu_contents: impl FnOnce(&mut ComboUi<'_>) -> R,
    ) -> InnerResponse<Option<R>> {
        let button_id = ui.make_persistent_id(self.id_salt.as_str());
        let state_id = button_id.with("vino-typeahead");
        let close_on_select = self.close_on_select;
        let shown = self.inner.show_ui(ui, |ui| {
            let mut state = ui
                .ctx()
                .data(|d| d.get_temp::<TypeAheadState>(state_id))
                .unwrap_or_default();
            let jump_this_frame = read_typeahead_input(ui, &mut state);
            let mut combo_ui = ComboUi {
                ui,
                button_id,
                close_on_select,
                highlighted: state.highlighted,
                jump_this_frame,
                item_index: 0,
                labels: Vec::with_capacity(state.labels.len()),
                selected: None,
            };
            let out = menu_contents(&mut combo_ui);
            state.labels = combo_ui.labels;
            state.selected = combo_ui.selected;
            if state
                .highlighted
                .is_some_and(|idx| idx >= state.labels.len())
            {
                state.highlighted = None;
            }
            paint_typeahead_badge(combo_ui.ui, &state.query);
            combo_ui
                .ui
                .ctx()
                .data_mut(|d| d.insert_temp(state_id, state));
            out
        });
        if shown.inner.is_none() {
            ui.ctx().data_mut(|d| d.remove::<TypeAheadState>(state_id));
        }
        shown
    }
}

/// The menu `Ui` passed to [`ComboBox::show_ui`].
///
/// Dereferences to [`egui::Ui`] for headers, spacing, and layout, while its
/// [`selectable_value`](Self::selectable_value) and
/// [`selectable_label`](Self::selectable_label) methods register items for
/// type-ahead search.
pub struct ComboUi<'a> {
    ui: &'a mut Ui,
    button_id: Id,
    close_on_select: bool,
    highlighted: Option<usize>,
    jump_this_frame: bool,
    item_index: usize,
    labels: Vec<String>,
    selected: Option<usize>,
}

impl Deref for ComboUi<'_> {
    type Target = Ui;

    fn deref(&self) -> &Ui {
        self.ui
    }
}

impl DerefMut for ComboUi<'_> {
    fn deref_mut(&mut self) -> &mut Ui {
        self.ui
    }
}

impl ComboUi<'_> {
    /// Show selectable text and register it for type-ahead search.
    pub fn selectable_label<'t>(&mut self, checked: bool, text: impl IntoAtoms<'t>) -> Response {
        let atoms = text.into_atoms();
        let label = atoms
            .text()
            .map(|s| s.trim_start().to_lowercase())
            .unwrap_or_default();
        let index = self.item_index;
        self.item_index += 1;
        self.labels.push(label);
        if checked {
            self.selected = Some(index);
        }

        let response = self.ui.selectable_label(checked, atoms);
        if self.highlighted == Some(index) {
            if self.jump_this_frame {
                response.request_focus();
                response.scroll_to_me(Some(Align::Center));
            }
            if response.has_focus() || self.jump_this_frame {
                lock_vertical_arrows(self.ui, response.id);
            }
        }
        if response.clicked() && self.close_on_select {
            self.ui.close();
            if response.has_focus() {
                self.ui.memory_mut(|m| m.request_focus(self.button_id));
            }
        }
        response
    }

    /// Show a selectable value and register it for type-ahead search.
    pub fn selectable_value<'t, Value: PartialEq>(
        &mut self,
        current_value: &mut Value,
        selected_value: Value,
        text: impl IntoAtoms<'t>,
    ) -> Response {
        let mut response = self.selectable_label(*current_value == selected_value, text);
        if response.clicked() && *current_value != selected_value {
            *current_value = selected_value;
            response.mark_changed();
        }
        response
    }
}

#[derive(Clone, Default)]
struct TypeAheadState {
    query: String,
    last_typed: Option<f64>,
    highlighted: Option<usize>,
    labels: Vec<String>,
    selected: Option<usize>,
}

fn read_typeahead_input(ui: &mut Ui, state: &mut TypeAheadState) -> bool {
    if ui.ctx().text_edit_focused() {
        return false;
    }
    let now = ui.input(|i| i.time);
    if !state.query.is_empty()
        && state
            .last_typed
            .is_some_and(|t| now - t > TYPEAHEAD_TIMEOUT)
    {
        state.query.clear();
        state.last_typed = None;
    }

    let mut jumped = false;

    let arrow_step = ui.input_mut(|i| {
        if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
            1
        } else if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
            -1
        } else {
            0
        }
    });
    if arrow_step != 0 && !state.labels.is_empty() {
        let len = state.labels.len() as i32;
        let next = match state.highlighted.or(state.selected) {
            Some(idx) => (idx as i32 + arrow_step).rem_euclid(len) as usize,
            None if arrow_step > 0 => 0,
            None => state.labels.len() - 1,
        };
        state.query.clear();
        state.last_typed = None;
        state.highlighted = Some(next);
        jumped = true;
    }

    if !state.query.is_empty() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Backspace)) {
        state.query.pop();
        if state.query.is_empty() {
            state.last_typed = None;
        } else {
            state.last_typed = Some(now);
            if let Some(found) = find_prefix_match(&state.labels, &state.query, None) {
                state.highlighted = Some(found);
                jumped = true;
            }
        }
    }

    let typed: Vec<char> = ui.input(|i| {
        if i.modifiers.ctrl || i.modifiers.command || i.modifiers.alt {
            return Vec::new();
        }
        i.events
            .iter()
            .filter_map(|event| match event {
                egui::Event::Text(text) => Some(text.chars()),
                _ => None,
            })
            .flatten()
            .collect()
    });

    let mut consume_space = false;
    for ch in typed {
        if ch == ' ' && !state.query.is_empty() {
            consume_space = true;
        }
        if apply_typeahead_char(state, ch, now) {
            jumped = true;
        }
    }
    if consume_space {
        ui.input_mut(|i| {
            let _ = i.consume_key(Modifiers::NONE, Key::Space);
        });
    }

    if !state.query.is_empty()
        && let Some(last) = state.last_typed
    {
        let remaining = (TYPEAHEAD_TIMEOUT - (now - last)).max(TYPEAHEAD_MIN_REPAINT);
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f64(remaining));
    }

    jumped
}

fn apply_typeahead_char(state: &mut TypeAheadState, ch: char, now: f64) -> bool {
    if ch.is_control() || (ch == ' ' && state.query.is_empty()) {
        return false;
    }
    let lowered: String = ch.to_lowercase().collect();
    let candidate = format!("{}{lowered}", state.query);
    if let Some(found) = find_prefix_match(&state.labels, &candidate, None) {
        state.query = candidate;
        state.last_typed = Some(now);
        state.highlighted = Some(found);
        return true;
    }
    let same_single = !state.query.is_empty() && state.query == lowered;
    if same_single {
        let anchor = state.highlighted.or(state.selected);
        if let Some(found) = find_prefix_match(&state.labels, &state.query, anchor) {
            state.last_typed = Some(now);
            state.highlighted = Some(found);
            return true;
        }
    }
    state.query = candidate;
    state.last_typed = Some(now);
    false
}

fn find_prefix_match(labels: &[String], prefix: &str, start_after: Option<usize>) -> Option<usize> {
    if labels.is_empty() || prefix.is_empty() {
        return None;
    }
    let start = start_after.map_or(0, |i| (i + 1) % labels.len());
    (0..labels.len())
        .map(|offset| (start + offset) % labels.len())
        .find(|&i| labels[i].starts_with(prefix))
}

fn lock_vertical_arrows(ui: &Ui, id: Id) {
    ui.memory_mut(|m| {
        m.set_focus_lock_filter(
            id,
            egui::EventFilter {
                vertical_arrows: true,
                ..Default::default()
            },
        )
    });
}

fn paint_typeahead_badge(ui: &Ui, query: &str) {
    if query.is_empty() {
        return;
    }
    let p = palette(ui);
    let painter = ui.painter();
    let galley = painter.layout_no_wrap(
        query.to_owned(),
        FontId::new(11.5, theme::semibold()),
        Color32::PLACEHOLDER,
    );
    let pad = vec2(6.0, 2.0);
    let size = galley.size() + pad * 2.0;
    let clip = ui.clip_rect();
    let rect = Rect::from_min_size(pos2(clip.right() - size.x - 4.0, clip.top() + 4.0), size);
    painter.rect_filled(rect, 4.0, p.inverse_surface);
    painter.galley(rect.min + pad, galley, p.inverse_text);
}

/// A text field at the row's height.
pub fn field<'t>(text: &'t mut String, hint: &str, width: f32) -> egui::TextEdit<'t> {
    egui::TextEdit::singleline(text)
        .hint_text(hint)
        .desired_width(width)
        .min_size(vec2(0.0, CONTROL_HEIGHT))
        .margin(egui::Margin::symmetric(10, 5))
        .align(egui::Align2::LEFT_CENTER)
}

/// A slider and its number box, both named by `named` (usually a
/// [`crate::Row`]'s callback). `egui::Slider` leaves its built-in number box
/// unnamed, so this pairs a value-less slider with an explicit `DragValue` and
/// names both.
pub fn slider<Num: egui::emath::Numeric>(
    ui: &mut Ui,
    mut named: impl FnMut(Response) -> Response,
    value: &mut Num,
    range: std::ops::RangeInclusive<Num>,
    suffix: &str,
) -> Response {
    let mut number = egui::DragValue::new(value).range(range.clone());
    if !suffix.is_empty() {
        number = number.suffix(suffix);
    }
    let number = named(ui.add(number));
    let prev = ui.spacing().slider_width;
    ui.spacing_mut().slider_width = (ui.available_width() - 8.0).clamp(48.0, 200.0);
    let bar = named(ui.add(egui::Slider::new(value, range).show_value(false)));
    ui.spacing_mut().slider_width = prev;
    bar | number
}

const SEARCH_HEIGHT: f32 = 38.0;
const SEARCH_PADDING: i8 = 12;
const CLEAR_BUTTON_SIZE: f32 = 24.0;

/// A larger search field with a search icon, an accent ring while focused,
/// and an inline clear button (plus Escape) when non-empty (pinned by
/// `widgets::tests::a_search_field_clears_from_its_inline_button_and_escape`).
/// `name` is its accessible name.
pub fn search_field(
    ui: &mut Ui,
    text: &mut String,
    hint: &str,
    name: &str,
    width: f32,
) -> Response {
    let p = palette(ui);
    let id = ui.scope_id().with(("search-field", name));
    let focused = ui.memory(|m| m.has_focus(id));
    let mut cleared = false;
    if focused
        && !text.is_empty()
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        text.clear();
        cleared = true;
    }
    let stroke = if focused {
        Stroke::new(2.0_f32, p.accent)
    } else {
        Stroke::new(1.0_f32, p.edge)
    };
    // A Frame adds its stroke outside the margin, so the stroke's width comes
    // off the margin and the height (pinned by
    // `widgets::tests::a_search_field_stays_put_when_its_ring_thickens`).
    let ring = stroke.width as i8;
    let frame = egui::Frame::new()
        .fill(p.field)
        .stroke(stroke)
        .corner_radius(10.0)
        .inner_margin(egui::Margin::symmetric(SEARCH_PADDING - ring, 0));
    let inner_w = width - 2.0 * f32::from(SEARCH_PADDING);
    frame
        .show(ui, |ui| {
            ui.set_width(inner_w);
            ui.set_height(SEARCH_HEIGHT - 2.0 * stroke.width);
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                icons::icon(ui, Icon::Search, 16.0, p.muted);
                let show_clear = !text.is_empty();
                let edit_w = if show_clear {
                    (inner_w - 16.0 - 10.0 - CLEAR_BUTTON_SIZE - 10.0).max(40.0)
                } else {
                    f32::INFINITY
                };
                let mut edit = ui.add(
                    egui::TextEdit::singleline(text)
                        .id(id)
                        .frame(egui::Frame::NONE)
                        .font(FontId::proportional(15.0))
                        .hint_text(hint)
                        .desired_width(edit_w)
                        .margin(egui::Margin::symmetric(0, 8))
                        .align(egui::Align2::LEFT_CENTER),
                );
                if show_clear && clear_button(ui).clicked() {
                    text.clear();
                    cleared = true;
                    ui.memory_mut(|m| m.request_focus(id));
                }
                if cleared {
                    edit.mark_changed();
                }
                if (focused || edit.has_focus()) && !text.is_empty() {
                    take_escape(ui, id);
                }
                ui.ctx()
                    .accesskit_node_builder(edit.id, |node| node.set_label(name));
                edit
            })
            .inner
        })
        .inner
}

/// Keeps Escape from surrendering focus while `search_field` has text so the
/// first Escape clears the query and a second Escape leaves the field, without
/// overwriting `TextEdit`'s arrow-key focus locks (pinned by
/// `widgets::tests::a_non_empty_search_field_keeps_arrow_keys`).
fn take_escape(ui: &Ui, id: egui::Id) {
    ui.memory_mut(|m| {
        m.set_focus_lock_filter(
            id,
            egui::EventFilter {
                tab: false,
                horizontal_arrows: true,
                vertical_arrows: true,
                escape: true,
            },
        )
    });
}

/// Inline clear button inside [`search_field`]: 24 x 24 hit target, muted at
/// rest and brightening on hover.
fn clear_button(ui: &mut Ui) -> Response {
    let p = palette(ui);
    let (rect, response) =
        ui.allocate_exact_size(vec2(CLEAR_BUTTON_SIZE, CLEAR_BUTTON_SIZE), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Clear search"));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if response.hovered() {
            painter.rect_filled(rect, 6.0, p.pressed);
        }
        let color = if response.hovered() { p.text } else { p.muted };
        let half = 4.0;
        let c = rect.center();
        let stroke = Stroke::new(1.5_f32, color);
        painter.line_segment(
            [pos2(c.x - half, c.y - half), pos2(c.x + half, c.y + half)],
            stroke,
        );
        painter.line_segment(
            [pos2(c.x + half, c.y - half), pos2(c.x - half, c.y + half)],
            stroke,
        );
        if response.has_focus() {
            paint_focus_ring(painter, rect, 6.0, p);
        }
    }
    response.on_hover_text("Clear (Esc)")
}
