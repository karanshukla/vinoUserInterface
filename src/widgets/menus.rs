//! What goes in a menu: items with an icon and a shortcut, and the rule
//! between groups of them.

use egui::{
    Color32, FocusDirection, FontId, Id, Key, Rect, Response, Role, Sense, Stroke, Ui, Vec2,
    WidgetInfo, pos2, vec2,
};

use super::{ICON, faded, lerp_color, paint_focus_ring, palette};
use crate::icons::{self, Icon};
use crate::theme::{self, shape};

const ITEM_HEIGHT: f32 = 30.0;
const ITEM_PADDING: f32 = 10.0;
const ITEM_GAP: f32 = 10.0;
/// Between an item's text and its shortcut.
const SHORTCUT_GAP: f32 = 28.0;
/// An item's corner: the theme's menus are rounded to wrap it.
const ITEM_CORNER: f32 = 10.0;

/// One item in a popup or context menu, as wide as the menu. egui closes the
/// menu when it is clicked. The first press of Down goes to the first item,
/// wherever the focus was (pinned by
/// `widgets::tests::down_goes_into_an_open_menu`).
///
/// ```
/// # use vino_user_interface::{Icon, MenuItem, egui::Ui};
/// # fn ui(ui: &mut Ui) {
/// if ui.add(MenuItem::new("Copy").icon(Icon::Copy).shortcut("Ctrl+C")).clicked() {
///     // …
/// }
/// # }
/// ```
#[must_use = "add it with ui.add"]
pub struct MenuItem<'a> {
    text: &'a str,
    icon: Option<Icon>,
    shortcut: &'a str,
    checked: Option<bool>,
    danger: bool,
}

impl<'a> MenuItem<'a> {
    pub fn new(text: &'a str) -> Self {
        MenuItem {
            text,
            icon: None,
            shortcut: "",
            checked: None,
            danger: false,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// The keys that do the same, in grey on the right.
    pub fn shortcut(mut self, shortcut: &'a str) -> Self {
        self.shortcut = shortcut;
        self
    }

    /// An item that is on or off, with a tick when on. Items without one keep
    /// its place if you pass `false`.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    /// In red: it deletes something.
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
}

impl egui::Widget for MenuItem<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let p = palette(ui);
        let enabled = ui.is_enabled();
        let layout = |text: &str, font: FontId| {
            ui.painter()
                .layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER)
        };
        let text = layout(self.text, FontId::proportional(14.0));
        let keys = layout(self.shortcut, FontId::proportional(12.5));
        let mark = self.icon.or(self.checked.map(|_| Icon::Check));
        let mark_w = if mark.is_some() { ICON + ITEM_GAP } else { 0.0 };
        let keys_w = if self.shortcut.is_empty() {
            0.0
        } else {
            keys.size().x + SHORTCUT_GAP
        };
        let wanted = vec2(
            text.size().x + mark_w + keys_w + 2.0 * ITEM_PADDING,
            ITEM_HEIGHT,
        );
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_at_least(wanted, sense);
        if enabled {
            step_into_menu(ui, &response);
        }
        response.widget_info(|| match self.checked {
            Some(on) => WidgetInfo::selected(Role::MenuItemCheckBox, enabled, on, self.text),
            None => WidgetInfo::labeled(Role::MenuItem, enabled, self.text),
        });
        if !ui.is_rect_visible(rect) {
            return response;
        }
        let lit = enabled && (response.hovered() || response.has_focus());
        let lit_t = theme::animate_effect(ui.ctx(), response.id.with("lit"), lit);
        let held = enabled && response.is_pointer_button_down_on();
        let (over, color) = if self.danger {
            (p.error_tint, p.error)
        } else {
            (if held { p.pressed } else { p.hovered() }, p.text)
        };
        let painter = ui.painter();
        painter.rect_filled(
            rect,
            ITEM_CORNER,
            lerp_color(Color32::TRANSPARENT, over, lit_t),
        );
        let color = faded(color, enabled);
        let y = rect.center().y;
        let mut x = rect.left() + ITEM_PADDING;
        if let Some(mark) = mark {
            let at = Rect::from_center_size(pos2(x + ICON / 2.0, y), Vec2::splat(ICON));
            if self.icon.is_some() || self.checked == Some(true) {
                let quiet = if self.danger { p.error } else { p.muted };
                let color = if self.checked == Some(true) {
                    p.accent
                } else {
                    quiet
                };
                icons::paint(painter, at, mark, faded(color, enabled));
            }
            x += mark_w;
        }
        painter.galley(pos2(x, y - text.size().y / 2.0), text, color);
        if !self.shortcut.is_empty() {
            let at = pos2(
                rect.right() - ITEM_PADDING - keys.size().x,
                y - keys.size().y / 2.0,
            );
            painter.galley(at, keys, faded(p.muted, enabled));
        }
        if response.has_focus() {
            paint_focus_ring(painter, rect, ITEM_CORNER, p);
        }
        response
    }
}

/// Focuses `item` on Down when no item in its menu has focus: the button that
/// opened the menu still has it, and Down there would go to the page behind.
fn step_into_menu(ui: &Ui, item: &Response) {
    let ctx = ui.ctx();
    let in_menu = Id::unique(("vino-menu-focus", ui.layer_id()));
    let pass = ctx.cumulative_pass_nr();
    if item.has_focus() {
        ctx.data_mut(|d| d.insert_temp(in_menu, pass));
        return;
    }
    let last: Option<u64> = ctx.data(|d| d.get_temp(in_menu));
    let inside = last.is_some_and(|last| pass.saturating_sub(last) <= 2);
    if !inside && ui.input(|i| i.key_pressed(Key::ArrowDown)) {
        ctx.data_mut(|d| d.insert_temp(in_menu, pass));
        ctx.memory_mut(|m| m.move_focus(FocusDirection::None));
        item.request_focus();
    }
}

/// The rule between two groups of menu items.
pub fn menu_rule(ui: &mut Ui) {
    let p = palette(ui);
    let width = ui.available_width();
    let (rect, _) = ui.allocate_at_least(vec2(width.min(1.0), 5.0), Sense::hover());
    ui.painter().hline(
        rect.shrink2(vec2(shape::SMALL, 0.0)).x_range(),
        rect.center().y,
        Stroke::new(1.0_f32, p.rule_strong),
    );
}
