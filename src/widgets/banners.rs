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
use crate::theme::{self, Palette};

/// Width of the semantic left accent bar on a persistent banner.
const ACCENT_BAR: f32 = 3.0;

/// How long an informational toast stays visible before auto-dismissing.
pub const TOAST_DURATION: f64 = 4.0;

/// Distance from the bottom edge of the window to a floating toast.
const TOAST_MARGIN_BOTTOM: f32 = 20.0;

/// Maximum width of a floating toast (roughly 40–60 characters of body copy).
const TOAST_MAX_WIDTH: f32 = 520.0;

/// Corner radius of a floating toast, matching menus and popups.
const TOAST_CORNER: CornerRadius = CornerRadius::same(10);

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

/// Padding inside an edge-anchored banner: leaves room past the left accent bar.
fn banner_margin() -> egui::Margin {
    egui::Margin {
        left: 15,
        right: 12,
        top: 10,
        bottom: 10,
    }
}

/// A banner's fill, left accent bar colour, and mark. Only a warning or a
/// failure has a mark, so the tone isn't carried by colour alone; an info
/// banner's text says it all, on a quiet neutral strip.
fn tone_look(p: &Palette, tone: Tone) -> (Color32, Color32, Option<(Icon, Color32)>) {
    match tone {
        Tone::Warn => (p.warn_tint, p.warn, Some((Icon::Warning, p.warn))),
        Tone::Error => (p.error_tint, p.error, Some((Icon::Error, p.error))),
        Tone::Info | Tone::Neutral => (p.surface, p.rule_strong, None),
    }
}

/// A persistent banner across the column: a tinted surface with a left accent
/// bar and, for a warning or a failure, its mark; text that wraps and whatever
/// `actions` adds at the right. The text is read out when it appears.
pub fn banner<R>(ui: &mut Ui, tone: Tone, text: &str, actions: impl FnOnce(&mut Ui) -> R) -> R {
    let (fill, accent, mark) = tone_look(palette(ui), tone);
    let shown = egui::Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius {
            nw: 0,
            sw: 0,
            ne: 6,
            se: 6,
        })
        .inner_margin(banner_margin())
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
        });
    let bar = Rect::from_min_size(
        shown.response.rect.min,
        vec2(ACCENT_BAR, shown.response.rect.height()),
    );
    ui.painter().rect_filled(bar, 0.0, accent);
    shown.inner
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

    let outcome = Area::new(Id::unique("vino-toast"))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -TOAST_MARGIN_BOTTOM))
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
                                p.inverse_accent,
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
        let bg = if response.is_pointer_button_down_on() {
            p.inverse_text.gamma_multiply(0.20)
        } else {
            lerp_color(
                Color32::TRANSPARENT,
                p.inverse_text.gamma_multiply(0.12),
                hover_t,
            )
        };
        if bg != Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, 6.0, bg);
        }
        let pos = pos2(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(pos, galley, p.inverse_accent);
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect,
                6.0,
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
            p.inverse_text.gamma_multiply(0.22)
        } else {
            lerp_color(
                Color32::TRANSPARENT,
                p.inverse_text.gamma_multiply(0.14),
                hover_t,
            )
        };
        if bg != Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, 6.0, bg);
        }
        let icon_rect = Rect::from_center_size(rect.center(), vec2(14.0, 14.0));
        icons::paint(ui.painter(), icon_rect, Icon::Close, p.inverse_text);
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect,
                6.0,
                Stroke::new(2.0_f32, p.inverse_accent),
                StrokeKind::Inside,
            );
        }
    }
    response.on_hover_text("Dismiss").clicked()
}
