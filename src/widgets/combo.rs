//! A combo box with type-ahead search.

use std::ops::{Deref, DerefMut};
use std::time::Duration;

use egui::{
    Align, Color32, FontId, Id, InnerResponse, IntoAtoms, Key, Modifiers, PopupCloseBehavior, Rect,
    Response, Ui, pos2, vec2,
};

use super::{faded, paint_chevron, palette};
use crate::theme;

/// The chevron a combo box shows, in the muted colour, pointing up while its
/// menu is open.
pub fn combo_chevron(ui: &Ui, rect: Rect, _visuals: &egui::style::WidgetVisuals, open: bool) {
    let id = ui.unique_id().with("combo-chevron");
    let open_t = theme::animate_spatial(ui.ctx(), id, open);
    let angle = open_t * std::f32::consts::PI;
    paint_chevron(
        ui.painter(),
        rect.center(),
        7.5,
        angle,
        faded(palette(ui).muted, ui.is_enabled()),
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
