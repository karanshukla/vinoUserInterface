//! Text in: one line, several lines, a password, and search.

use egui::{FontId, Id, Rect, Response, Role, Sense, Stroke, Ui, WidgetInfo, vec2};

use super::{CONTROL_HEIGHT, faded, paint_focus_ring, palette};
use crate::a11y;
use crate::icons::{self, Icon};
use crate::theme::shape;

/// A text field at the row's height.
pub fn field<'t>(text: &'t mut String, hint: &str, width: f32) -> egui::TextEdit<'t> {
    egui::TextEdit::singleline(text)
        .hint_text(hint)
        .desired_width(width)
        .min_size(vec2(0.0, CONTROL_HEIGHT))
        .margin(egui::Margin::symmetric(10, 5))
        .align(egui::Align2::LEFT_CENTER)
}

/// Inside a field: matches [`field`].
const FIELD_MARGIN: egui::Margin = egui::Margin::symmetric(10, 5);
/// Several lines need more room above and below than one.
const AREA_MARGIN: egui::Margin = egui::Margin::symmetric(12, 10);

/// A text field that can also be several lines tall, hide what is typed, and
/// say what is wrong with it underneath.
///
/// ```
/// # use vino_user_interface::{TextField, egui::Ui};
/// # fn ui(ui: &mut Ui, url: &mut String) {
/// let problem = (!url.starts_with("https://")).then_some("Start with https://");
/// TextField::new(url).name("Server").error(problem).show(ui);
/// # }
/// ```
#[must_use = "call .show(ui)"]
pub struct TextField<'t> {
    text: &'t mut String,
    name: &'t str,
    hint: &'t str,
    error: Option<&'t str>,
    width: f32,
    rows: usize,
    password: bool,
    mono: bool,
    id: Option<Id>,
}

impl<'t> TextField<'t> {
    pub fn new(text: &'t mut String) -> Self {
        TextField {
            text,
            name: "",
            hint: "",
            error: None,
            width: f32::INFINITY,
            rows: 1,
            password: false,
            mono: false,
            id: None,
        }
    }

    /// What a screen reader calls it. Inside a [`crate::Row`], pass the
    /// response through `named` instead.
    pub fn name(mut self, name: &'t str) -> Self {
        self.name = name;
        self
    }

    pub fn hint(mut self, hint: &'t str) -> Self {
        self.hint = hint;
        self
    }

    /// The width, at most what is available. All of it when not set.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Several lines: `rows` tall when empty, taller as the text grows.
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows.max(1);
        self
    }

    pub fn password(mut self) -> Self {
        self.password = true;
        self
    }

    /// For code, paths and commands.
    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }

    /// What is wrong with the text, in red under the field with a red
    /// outline, and read out when it appears (pinned by
    /// `widgets::tests::a_field_says_what_is_wrong_with_it`).
    pub fn error(mut self, error: Option<&'t str>) -> Self {
        self.error = error;
        self
    }

    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let Some(error) = self.error else {
            return self.edit(ui);
        };
        // Only as wide as the field: a row's controls are laid out from the
        // right, and would put it on the label.
        let size = vec2(self.width.min(ui.available_width()), CONTROL_HEIGHT);
        let below = egui::Layout::top_down(egui::Align::Min);
        ui.allocate_ui_with_layout(size, below, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            let p = palette(ui);
            let response = ui
                .scope(|ui| {
                    let w = &mut ui.visuals_mut().widgets;
                    w.inactive.bg_stroke.color = p.error;
                    w.hovered.bg_stroke.color = p.error;
                    ui.visuals_mut().selection.stroke.color = p.error;
                    self.edit(ui)
                })
                .inner;
            let text = egui::RichText::new(error).size(12.5).color(p.error);
            let shown = ui.add(egui::Label::new(text).wrap());
            a11y::live(&shown);
            ui.ctx().accesskit_node_builder(response.id, |node| {
                node.set_invalid(egui::accesskit::Invalid::True);
                node.set_description(error);
            });
            response
        })
        .inner
    }

    fn edit(self, ui: &mut Ui) -> Response {
        let width = self.width.min(ui.available_width());
        let one_line = self.rows == 1;
        let margin = if one_line { FIELD_MARGIN } else { AREA_MARGIN };
        let mut edit = if one_line {
            egui::TextEdit::singleline(self.text)
                .min_size(vec2(0.0, CONTROL_HEIGHT))
                .align(egui::Align2::LEFT_CENTER)
        } else {
            egui::TextEdit::multiline(self.text).desired_rows(self.rows)
        };
        edit = edit
            .hint_text(self.hint)
            .password(self.password)
            .desired_width(width)
            .margin(margin);
        if self.mono {
            edit = edit.font(egui::TextStyle::Monospace);
        }
        if let Some(id) = self.id {
            edit = edit.id(id);
        }
        let response = ui.add(edit);
        if !self.name.is_empty() {
            ui.ctx()
                .accesskit_node_builder(response.id, |node| node.set_label(self.name));
        }
        response
    }
}

const SEARCH_HEIGHT: f32 = 38.0;
const SEARCH_PADDING: i8 = 14;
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
    let enabled = ui.is_enabled();
    let id = ui.scope_id().with(("search-field", name));
    let focused = enabled && ui.memory(|m| m.has_focus(id));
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
        Stroke::new(1.0_f32, faded(p.edge, enabled))
    };
    // A Frame adds its stroke outside the margin, so the stroke's width comes
    // off the margin and the height (pinned by
    // `widgets::tests::a_search_field_stays_put_when_its_ring_thickens`).
    let ring = stroke.width as i8;
    let frame = egui::Frame::new()
        .fill(faded(p.field, enabled))
        .stroke(stroke)
        .corner_radius(shape::full(SEARCH_HEIGHT))
        .inner_margin(egui::Margin::symmetric(SEARCH_PADDING - ring, 0));
    let width = width.min(ui.available_width());
    let inner_w = (width - 2.0 * f32::from(SEARCH_PADDING)).max(0.0);
    frame
        .show(ui, |ui| {
            ui.set_width(inner_w);
            ui.set_height(SEARCH_HEIGHT - 2.0 * stroke.width);
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                icons::icon(ui, Icon::Search, 16.0, faded(p.muted, enabled));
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
    let enabled = ui.is_enabled();
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) =
        ui.allocate_exact_size(vec2(CLEAR_BUTTON_SIZE, CLEAR_BUTTON_SIZE), sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, "Clear search"));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let round = shape::full(CLEAR_BUTTON_SIZE);
        let hovered = enabled && response.hovered();
        if hovered {
            painter.rect_filled(rect, round, p.pressed);
        }
        let color = faded(if hovered { p.text } else { p.muted }, enabled);
        let mark = Rect::from_center_size(rect.center(), vec2(14.0, 14.0));
        icons::paint(painter, mark, Icon::Close, color);
        if response.has_focus() {
            paint_focus_ring(painter, rect, round, p);
        }
    }
    response.on_hover_text("Clear (Esc)")
}
