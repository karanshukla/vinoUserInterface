//! Dialogs over the window, for what can't be done in the page.

use egui::{Color32, Context, Id, Layout, Modal, RichText, Role, Ui, vec2};

use super::{Button, CONTROL_HEIGHT, palette, popup_width};
use crate::a11y;
use crate::theme::{self, Spring, shape};

const DIALOG_WIDTH: f32 = 420.0;
const DIALOG_MARGIN: i8 = 22;
/// How far below its place a dialog starts as it arrives.
const RISE: f32 = 18.0;
/// What a dialog leaves of the window above and below it.
const EDGE: f32 = 12.0;

/// A dialog over a dimmed window that keeps the keyboard to itself. Escape and
/// a click outside close it (pinned by `widgets::tests::a_dialog_closes_on_escape_and_outside`).
/// For editing one thing without losing the page behind it; ask before a
/// delete in the row itself, and use [`confirm`] only where there is no row.
///
/// ```
/// # use vino_user_interface::{Button, Dialog, TextField, egui::Context, widgets};
/// # fn ui(ctx: &Context, open: &mut bool, name: &mut String) {
/// if *open {
///     let shown = Dialog::new("Rename session").show(ctx, |ui| {
///         TextField::new(name).name("Name").show(ui);
///         widgets::dialog_actions(ui, |ui| {
///             let save = ui.add(Button::primary("Rename")).clicked();
///             save || ui.add(Button::ghost("Cancel")).clicked()
///         })
///     });
///     *open = !(shown.closed || shown.inner);
/// }
/// # }
/// ```
#[must_use = "call .show(ctx, …)"]
pub struct Dialog<'a> {
    title: &'a str,
    text: &'a str,
    width: f32,
    holds_work: bool,
}

/// What [`Dialog::show`] returns.
pub struct DialogResponse<R> {
    pub inner: R,
    /// Escape, or a click outside unless it [`Dialog::holds_work`]: stop
    /// showing it.
    pub closed: bool,
}

impl<'a> Dialog<'a> {
    pub fn new(title: &'a str) -> Self {
        Dialog {
            title,
            text: "",
            width: DIALOG_WIDTH,
            holds_work: false,
        }
    }

    /// A sentence or two under the title.
    pub fn text(mut self, text: &'a str) -> Self {
        self.text = text;
        self
    }

    /// As wide as this, or as the window leaves.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// For a dialog with something typed into it: a stray click outside leaves
    /// it open (pinned by
    /// `widgets::tests::a_click_outside_leaves_a_dialog_that_holds_work`).
    pub fn holds_work(mut self) -> Self {
        self.holds_work = true;
        self
    }

    /// `body` scrolls when it is taller than the window (pinned by
    /// `widgets::tests::a_tall_dialog_scrolls_inside_a_short_window`).
    pub fn show<R>(self, ctx: &Context, body: impl FnOnce(&mut Ui) -> R) -> DialogResponse<R> {
        let p = theme::palette(ctx);
        let id = Id::unique(("vino-dialog", self.title));
        let arrived = theme::spring_from(ctx, id.with("arrive"), 0.0, 1.0, Spring::SPATIAL);
        let frame = egui::Frame::new()
            .fill(p.surface)
            .stroke(egui::Stroke::new(1.0_f32, p.rule_strong))
            .corner_radius(shape::EXTRA_LARGE)
            .shadow(p.shadow())
            .inner_margin(DIALOG_MARGIN);
        let area = Modal::default_area(id).anchor(
            egui::Align2::CENTER_CENTER,
            vec2(0.0, RISE * (1.0 - arrived)),
        );
        let scrim = Color32::from_black_alpha((arrived.clamp(0.0, 1.0) * 130.0) as u8);
        let width = popup_width(ctx, self.width + 2.0 * f32::from(DIALOG_MARGIN))
            - 2.0 * f32::from(DIALOG_MARGIN);
        let height = ctx.content_rect().height() - 2.0 * (f32::from(DIALOG_MARGIN) + EDGE);
        let shown = Modal::new(id)
            .area(area)
            .frame(frame)
            .backdrop_color(scrim)
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = 12.0;
                let top = ui.cursor().top();
                let title = ui.add(
                    egui::Label::new(
                        RichText::new(self.title)
                            .size(18.0)
                            .family(theme::bold())
                            .color(p.text),
                    )
                    .wrap(),
                );
                a11y::heading(&title, self.title, 1);
                if !self.text.is_empty() {
                    ui.add(egui::Label::new(RichText::new(self.text).color(p.muted)).wrap());
                }
                let above = ui.cursor().top() - top;
                egui::ScrollArea::vertical()
                    .max_height((height - above).max(CONTROL_HEIGHT))
                    .show(ui, |ui| {
                        ui.set_width(width);
                        body(ui)
                    })
                    .inner
            });
        ctx.accesskit_node_builder(shown.response.id, |node| {
            node.set_role(Role::Dialog);
            node.set_label(self.title);
            node.set_modal();
        });
        let outside = shown.backdrop_response.clicked();
        let closed = shown.should_close() && !(self.holds_work && outside);
        DialogResponse {
            inner: shown.inner,
            closed,
        }
    }
}

/// The buttons at the foot of a [`Dialog`], from its right edge: add the one
/// that does it first, then Cancel.
pub fn dialog_actions<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.add_space(4.0);
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), CONTROL_HEIGHT),
        Layout::right_to_left(egui::Align::Center),
        add,
    )
    .inner
}

/// The answer to a [`confirm`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Yes,
    No,
}

/// Asks before something that can't be undone: `action` is the verb on the red
/// button ("Delete"), `text` what is lost. `None` while it waits (pinned by
/// `widgets::tests::a_confirmation_answers_yes_or_no`).
pub fn confirm(ctx: &Context, title: &str, text: &str, action: &str) -> Option<Answer> {
    let shown = Dialog::new(title).text(text).width(360.0).show(ctx, |ui| {
        dialog_actions(ui, |ui| {
            let yes = ui.add(Button::destructive(action)).clicked();
            let no = ui.add(Button::ghost("Cancel")).clicked();
            match (yes, no) {
                (true, _) => Some(Answer::Yes),
                (_, true) => Some(Answer::No),
                _ => None,
            }
        })
    });
    shown.inner.or(shown.closed.then_some(Answer::No))
}

/// A box of related things on the page, rounded and a shade off it: an app in
/// a grid of them, a preview. Settings stay in a [`super::group`].
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = palette(ui);
    egui::Frame::new()
        .fill(p.surface)
        .stroke(egui::Stroke::new(1.0_f32, p.rule))
        .corner_radius(shape::LARGE_INCREASED)
        .inner_margin(16)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}
