//! Persistent banners and floating Material 3 snackbar toasts.
//!
//! Use [`banner`] for page-level conditions that remain true until resolved
//! (such as an unreadable config or a missing model). Use [`toast`] or
//! [`toast_action`] for transient feedback after an action (such as `"Saved."`
//! or a failure notice) so the page layout does not shift.

use std::time::Duration;

use egui::{
    Align, Align2, Area, Color32, Context, CornerRadius, FontId, Id, Layout, Order, Rect, Response,
    RichText, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2,
};

use super::{CONTROL_HEIGHT, Tone, lerp_color, palette};
use crate::a11y;
use crate::icons::{self, Icon};
use crate::theme::{self, Palette, Spring, shape};

/// How long an informational toast stays visible before auto-dismissing.
pub const TOAST_DURATION: f64 = 4.0;

/// Distance from the bottom edge of the window to a floating toast.
const TOAST_MARGIN_BOTTOM: f32 = 20.0;

/// Maximum width of a floating toast (roughly 40–60 characters of body copy).
const TOAST_MAX_WIDTH: f32 = 520.0;

/// Corner radius of a floating toast, matching menus and popups.
const TOAST_CORNER: CornerRadius = CornerRadius::same(shape::LARGE as u8);

/// How far below its place a toast starts as it slides in.
const TOAST_RISE: f32 = 28.0;

/// Square hit target for a toast's close button (>= 24 px for WCAG 2.5.8).
const TOAST_BUTTON_HEIGHT: f32 = 28.0;

/// Outcome of a [`toast_action`] overlay for the current frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastOutcome {
    /// Still visible; the user has not acted or dismissed it.
    Open,
    /// The user clicked the toast's action button.
    Action,
    /// The user dismissed the toast.
    Dismissed,
}

#[derive(Clone, PartialEq)]
struct ToastTimer {
    text: String,
    tone: Tone,
    started_at: f64,
}

const BANNER_MARGIN: egui::Margin = egui::Margin::symmetric(14, 10);

/// A banner's fill, outline and mark. Only a warning or a failure has a mark,
/// so the tone isn't carried by colour alone; an info banner's text says it
/// all, on a quiet neutral ground.
fn tone_look(p: &Palette, tone: Tone) -> (Color32, Color32, Option<(Icon, Color32)>) {
    match tone {
        Tone::Warn => (p.warn_tint, p.warn_rule, Some((Icon::Warning, p.warn))),
        Tone::Error => (p.error_tint, p.error_rule, Some((Icon::Error, p.error))),
        Tone::Info | Tone::Neutral => (p.surface, p.rule, None),
    }
}

/// A persistent banner across the column: a rounded, tinted container with,
/// for a warning or a failure, its mark; text that wraps and whatever
/// `actions` adds at the right. The text is read out when it appears.
pub fn banner<R>(ui: &mut Ui, tone: Tone, text: &str, actions: impl FnOnce(&mut Ui) -> R) -> R {
    let (fill, outline, mark) = tone_look(palette(ui), tone);
    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, outline))
        .corner_radius(shape::LARGE)
        .inner_margin(BANNER_MARGIN)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                ui.set_min_height(CONTROL_HEIGHT);
                if let Some((icon, color)) = mark {
                    icons::icon(ui, icon, 16.0, color);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let out = actions(ui);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        let shown = ui.add(egui::Label::new(RichText::new(text)).wrap());
                        a11y::live(&shown);
                    });
                    out
                })
                .inner
            })
            .inner
        })
        .inner
}

/// A floating Material 3 inverse-surface snackbar anchored at the bottom-centre
/// of the window.
///
/// - [`Tone::Info`] and [`Tone::Neutral`] auto-dismiss after [`TOAST_DURATION`]
///   seconds (4 s) without requiring a click.
/// - [`Tone::Warn`] and [`Tone::Error`] stay open with a Dismiss button until
///   the user closes them.
///
/// Returns `true` when the toast has been dismissed (or its timer expired) so
/// the caller can clear its stored message.
pub fn toast(ctx: &Context, tone: Tone, text: &str) -> bool {
    matches!(show_toast(ctx, tone, text, None), ToastOutcome::Dismissed)
}

/// Like [`toast`], with a single high-contrast action button (for example
/// `"Show in folder"` or `"Open"`).
///
/// Per Material 3 guidelines, actionable toasts never auto-dismiss; they stay
/// open until the user clicks the action or the Dismiss button.
pub fn toast_action(ctx: &Context, tone: Tone, text: &str, action_label: &str) -> ToastOutcome {
    show_toast(ctx, tone, text, Some(action_label))
}

/// A transient notice shown as a floating bottom-centre [`toast`].
///
/// Prefer calling [`toast`] directly at the window level so there is no spacer
/// left behind inside a scrolling page. Returns `true` when dismissed.
pub fn notice(ui: &mut Ui, tone: Tone, text: &str) -> bool {
    toast(ui.ctx(), tone, text)
}

fn show_toast(ctx: &Context, tone: Tone, text: &str, action: Option<&str>) -> ToastOutcome {
    let persistent = action.is_some() || matches!(tone, Tone::Warn | Tone::Error);
    let timer_id = Id::unique("vino-toast-timer");
    if !persistent {
        let now = ctx.input(|i| i.time);
        let started_at = match ctx
            .data(|d| d.get_temp::<Option<ToastTimer>>(timer_id))
            .flatten()
        {
            Some(entry) if entry.text == text && entry.tone == tone => entry.started_at,
            _ => {
                ctx.data_mut(|d| {
                    d.insert_temp(
                        timer_id,
                        Some(ToastTimer {
                            text: text.to_owned(),
                            tone,
                            started_at: now,
                        }),
                    );
                });
                now
            }
        };
        let elapsed = now - started_at;
        if elapsed >= TOAST_DURATION {
            ctx.data_mut(|d| d.insert_temp(timer_id, None::<ToastTimer>));
            return ToastOutcome::Dismissed;
        }
        let left = (TOAST_DURATION - elapsed).max(0.05);
        ctx.request_repaint_after(Duration::from_secs_f64(left));
    }

    let p = theme::palette(ctx);
    let mark = match tone {
        Tone::Warn => Some((Icon::Warning, p.inverse_warn)),
        Tone::Error => Some((Icon::Error, p.inverse_error)),
        Tone::Info | Tone::Neutral => None,
    };
    let announce: fn(&Response) = match tone {
        Tone::Warn | Tone::Error => a11y::assertive,
        Tone::Info | Tone::Neutral => a11y::live,
    };
    let max_total = (ctx.content_rect().width() - 32.0).clamp(200.0, TOAST_MAX_WIDTH);
    let margin = egui::Margin {
        left: 16,
        right: if persistent { 10 } else { 16 },
        top: 10,
        bottom: 10,
    };
    let stroke = Stroke::new(1.0_f32, p.inverse_text.gamma_multiply(0.12));

    let arrival = Id::unique(("vino-toast-arrival", text));
    let arrived = theme::spring_from(ctx, arrival, 0.0, 1.0, Spring::SPATIAL);
    let below = TOAST_RISE * (1.0 - arrived);

    let outcome = Area::new(Id::unique("vino-toast"))
        .order(Order::Foreground)
        .anchor(
            Align2::CENTER_BOTTOM,
            vec2(0.0, below - TOAST_MARGIN_BOTTOM),
        )
        .movable(false)
        .fade_in(!theme::still(ctx))
        .role(Role::Alert)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(p.inverse_surface)
                .corner_radius(TOAST_CORNER)
                .shadow(p.shadow())
                .stroke(stroke)
                .inner_margin(margin)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let gap = 10.0;
                        ui.spacing_mut().item_spacing.x = gap;
                        ui.set_min_height(TOAST_BUTTON_HEIGHT);

                        let action_galley = action.map(|label| {
                            ui.painter().layout_no_wrap(
                                label.to_owned(),
                                FontId::new(13.5, theme::semibold()),
                                Color32::PLACEHOLDER,
                            )
                        });
                        let leading = if mark.is_some() { 16.0 + gap } else { 0.0 };
                        let action_w = action_galley
                            .as_ref()
                            .map_or(0.0, |g| (g.size().x + 16.0).max(TOAST_BUTTON_HEIGHT) + gap);
                        let dismiss_w = if persistent {
                            TOAST_BUTTON_HEIGHT + gap
                        } else {
                            0.0
                        };
                        let pad = f32::from(margin.left) + f32::from(margin.right);
                        let text_max =
                            (max_total - pad - leading - action_w - dismiss_w).max(120.0);

                        if let Some((icon, color)) = mark {
                            icons::icon(ui, icon, 16.0, color);
                        }
                        ui.scope(|ui| {
                            ui.set_max_width(text_max);
                            let shown = ui.add(
                                egui::Label::new(RichText::new(text).color(p.inverse_text)).wrap(),
                            );
                            announce(&shown);
                        });

                        let mut outcome = ToastOutcome::Open;
                        if let (Some(label), Some(galley)) = (action, action_galley)
                            && toast_action_button(ui, p, label, galley)
                        {
                            outcome = ToastOutcome::Action;
                        }
                        if persistent && toast_dismiss_button(ui, p) {
                            outcome = ToastOutcome::Dismissed;
                        }
                        outcome
                    })
                    .inner
                })
                .inner
        })
        .inner;

    if outcome != ToastOutcome::Open {
        ctx.data_mut(|d| d.insert_temp(timer_id, None::<ToastTimer>));
    }
    outcome
}

/// How much of a toast's text colour fills a button held on it (pinned by
/// `theme::system::tests::a_toasts_buttons_read_at_rest_and_held`).
pub(crate) const TOAST_HELD: f32 = 0.20;

fn toast_action_button(
    ui: &mut Ui,
    p: &Palette,
    label: &str,
    galley: std::sync::Arc<egui::Galley>,
) -> bool {
    let width = (galley.size().x + 16.0).max(TOAST_BUTTON_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(vec2(width, TOAST_BUTTON_HEIGHT), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    if ui.is_rect_visible(rect) {
        let hover_t =
            theme::animate_effect(ui.ctx(), response.id.with("hover"), response.hovered());
        let held = response.is_pointer_button_down_on();
        let bg = if held {
            p.inverse_text.gamma_multiply(TOAST_HELD)
        } else {
            lerp_color(
                Color32::TRANSPARENT,
                p.inverse_text.gamma_multiply(0.12),
                hover_t,
            )
        };
        if bg != Color32::TRANSPARENT {
            ui.painter()
                .rect_filled(rect, shape::full(TOAST_BUTTON_HEIGHT), bg);
        }
        let pos = pos2(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        );
        // The accent is too faint on the fill behind a held label.
        let color = lerp_color(
            p.inverse_accent,
            p.inverse_text,
            if held { 1.0 } else { hover_t },
        );
        ui.painter().galley(pos, galley, color);
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect,
                shape::full(TOAST_BUTTON_HEIGHT),
                Stroke::new(2.0_f32, p.inverse_accent),
                StrokeKind::Inside,
            );
        }
    }
    response.clicked()
}

fn toast_dismiss_button(ui: &mut Ui, p: &Palette) -> bool {
    let (rect, response) = ui.allocate_exact_size(
        vec2(TOAST_BUTTON_HEIGHT, TOAST_BUTTON_HEIGHT),
        Sense::click(),
    );
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Dismiss"));
    if ui.is_rect_visible(rect) {
        let hover_t =
            theme::animate_effect(ui.ctx(), response.id.with("hover"), response.hovered());
        let bg = if response.is_pointer_button_down_on() {
            p.inverse_text.gamma_multiply(TOAST_HELD)
        } else {
            lerp_color(
                Color32::TRANSPARENT,
                p.inverse_text.gamma_multiply(0.14),
                hover_t,
            )
        };
        if bg != Color32::TRANSPARENT {
            ui.painter()
                .rect_filled(rect, shape::full(TOAST_BUTTON_HEIGHT), bg);
        }
        let icon_rect = Rect::from_center_size(rect.center(), vec2(14.0, 14.0));
        icons::paint(ui.painter(), icon_rect, Icon::Close, p.inverse_text);
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect,
                shape::full(TOAST_BUTTON_HEIGHT),
                Stroke::new(2.0_f32, p.inverse_accent),
                StrokeKind::Inside,
            );
        }
    }
    response.on_hover_text("Dismiss").clicked()
}
