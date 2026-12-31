//! The desktop's own colours in place of ours, for an app whose user asks
//! for them: a KDE colour scheme whole, or the accent alone where that is
//! all the desktop says. Every colour is moved as far as contrast needs, and
//! a scheme that still can't be read gives only its accent.

use egui::{Color32, Context, Id, Theme};

use super::desktop::{desktop_colours, desktop_preference, effective_forced_theme, follow_desktop};
use super::{DARK, LIGHT, Palette, dress, ours};

/// Text (WCAG 1.4.3) and control edges (1.4.11).
pub(super) const TEXT: f64 = 4.5;
pub(crate) const EDGE: f64 = 3.0;
/// How much a tinted control's fill deepens on hover or press.
pub(crate) const TINT_HOVER: f32 = 1.35;
/// A toast's fill against the page, so that its own text and buttons have
/// room to stand out on it.
const TOAST: f64 = 7.0;
/// How far a tonal button stands from the page. It has no outline, so its
/// fill alone has to show; ours are 1.2 and 1.3.
const FILL: f64 = 1.2;
/// Steps from a colour to black or white, looking for enough contrast.
const STEPS: u8 = 20;

/// The colours of a KDE scheme that a palette is made from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scheme {
    /// Behind a window's controls: the page.
    pub window: Color32,
    /// Behind lists and text: the sidebar.
    pub view: Color32,
    /// Buttons and fields.
    pub button: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
}

/// What a desktop says about its colours.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum SystemColours {
    Scheme(Scheme),
    Accent(Color32),
}

impl SystemColours {
    /// The palette to draw in, and its theme. A `forced` theme that isn't the
    /// scheme's leaves the scheme's accent.
    fn palette(&self, forced: Option<Theme>, preferred: Theme) -> (Theme, Palette) {
        let (accent, theme) = match self {
            SystemColours::Scheme(scheme) => {
                let own = theme_of(scheme.window);
                if forced.is_none_or(|theme| theme == own)
                    && let Some(p) = Palette::from_scheme(scheme)
                {
                    return (own, p);
                }
                (scheme.accent, forced.unwrap_or(own))
            }
            SystemColours::Accent(accent) => (*accent, forced.unwrap_or(preferred)),
        };
        (theme, Palette::with_accent(theme, accent))
    }
}

/// WCAG 2.x relative luminance of an sRGB colour.
fn luminance(c: Color32) -> f64 {
    let channel = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
}

pub fn contrast(a: Color32, b: Color32) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Black or white, whichever reads better on `on`: 4.5:1 or more on anything.
pub(crate) fn ink(on: Color32) -> Color32 {
    if contrast(on, Color32::WHITE) > contrast(on, Color32::BLACK) {
        Color32::WHITE
    } else {
        Color32::BLACK
    }
}

pub(super) fn theme_of(bg: Color32) -> Theme {
    if ink(bg) == Color32::WHITE {
        Theme::Dark
    } else {
        Theme::Light
    }
}

/// `color`, moved toward `toward` only as far as it must to reach `ratio` on
/// every one of `grounds`; `toward` itself when nothing before it does.
fn moved(color: Color32, toward: Color32, grounds: &[Color32], ratio: f64) -> Color32 {
    (0..=STEPS)
        .map(|step| color.lerp_to_gamma(toward, f32::from(step) / f32::from(STEPS)))
        .find(|c| grounds.iter().all(|ground| contrast(*c, *ground) >= ratio))
        .unwrap_or(toward)
}

/// [`moved`] toward black or white, whichever reads on `grounds`.
pub(crate) fn readable(color: Color32, grounds: &[Color32], ratio: f64) -> Color32 {
    moved(color, ink(grounds[0]), grounds, ratio)
}

impl Palette {
    fn grounds(&self) -> [Color32; 3] {
        [self.bg, self.surface, self.field]
    }

    /// Everything text is drawn on at rest: the page, a surface and a field,
    /// a tonal button, a segmented control's track, and the tints as they
    /// land on the page and a surface.
    fn under_text(&self) -> Vec<Color32> {
        let [bg, surface, field] = self.grounds();
        let mut under = vec![bg, surface, field, self.tonal_fill, self.pressed];
        for ground in [bg, surface] {
            let tints = [self.tint, self.warn_tint, self.error_tint];
            under.extend(tints.map(|tint| ground.blend(tint)));
        }
        under
    }

    /// A hovered or pressed active toggle/chip/button-group, which draws
    /// `accent` over `tint * TINT_HOVER`.
    fn under_tint_hover(&self) -> [Color32; 2] {
        let tint_hovered = self.tint.gamma_multiply(TINT_HOVER);
        [
            self.bg.blend(tint_hovered),
            self.surface.blend(tint_hovered),
        ]
    }

    /// A toast behind a button held on it.
    fn held_toast(&self) -> Color32 {
        let held = self.inverse_text.gamma_multiply(crate::widgets::TOAST_HELD);
        self.inverse_surface.blend(held)
    }

    /// What only `text` is drawn on: a tonal button pressed, and a choice
    /// hovered, half way to the strong rule.
    fn under_strong_text(&self) -> [Color32; 2] {
        [
            self.tonal_fill.lerp_to_gamma(self.primary_fill, 0.16),
            self.tonal_fill.lerp_to_gamma(self.rule_strong, 0.5),
        ]
    }

    /// The primary button's fill, `t` of the way to a pressed look: toward
    /// the page, as ours goes, or away from its text where that would leave
    /// the text hard to read (pinned by
    /// `widgets::buttons::tests::a_buttons_text_reads_at_rest_hovered_and_pressed`).
    pub(crate) fn primary_held(&self, t: f32) -> Color32 {
        const PRESSED: f32 = 0.22;
        let pressed = self.primary_fill.lerp_to_gamma(self.bg, PRESSED);
        let toward = if contrast(self.primary_text, pressed) >= TEXT {
            self.bg
        } else {
            ink(self.primary_text)
        };
        self.primary_fill.lerp_to_gamma(toward, t)
    }

    /// The lighter of the page and the surface, for a part that stands up
    /// from a track.
    pub(crate) fn raised(&self) -> Color32 {
        if luminance(self.bg) >= luminance(self.surface) {
            self.bg
        } else {
            self.surface
        }
    }

    /// Ours, with `accent` where green is: on, selected, links and focus
    /// rings.
    pub fn with_accent(theme: Theme, accent: Color32) -> Palette {
        let mut p = *ours(theme);
        p.take_accent(theme, accent);
        let under = [p.under_text(), p.under_tint_hover().to_vec()].concat();
        p.accent = readable(p.accent, &under, TEXT);
        p
    }

    fn take_accent(&mut self, theme: Theme, accent: Color32) {
        let grounds = self.grounds();
        let accent = accent.to_opaque();
        self.tint = accent.gamma_multiply_u8(self.tint.a());
        self.accent = accent;
        // On light it goes dark enough for a white knob, as our green does.
        let (on, mark) = match theme {
            Theme::Dark => (readable(accent, &grounds, EDGE), DARK.switch_knob),
            Theme::Light => {
                let [bg, surface, field] = grounds;
                let grounds = [bg, surface, field, Color32::WHITE];
                (readable(accent, &grounds, TEXT), LIGHT.switch_knob)
            }
        };
        self.on = on;
        self.switch_knob = if contrast(mark, on) >= TEXT {
            mark
        } else {
            ink(on)
        };
        self.inverse_accent = readable(accent, &[self.inverse_surface], TEXT);
    }

    /// The desktop's whole scheme, its accent on the primary button too.
    /// Warnings, errors and the index's kinds keep our hues, moved as far as
    /// contrast needs. None when its
    /// colours can't be made readable, as with a light view in a dark window.
    pub fn from_scheme(scheme: &Scheme) -> Option<Palette> {
        let theme = theme_of(scheme.window);
        let mut p = *ours(theme);
        (p.bg, p.surface, p.field) = (scheme.window, scheme.view, scheme.button);
        let grounds = p.grounds();
        let text = readable(scheme.text, &grounds, TEXT);
        let mix = |from: Color32, t: f32| from.lerp_to_gamma(text, t);
        p.pressed = mix(scheme.button, 0.14);
        p.tonal_fill = moved(mix(scheme.button, 0.08), text, &[p.bg], FILL);
        p.rule = mix(scheme.window, 0.12);
        p.rule_strong = mix(scheme.window, 0.24);
        let [bg, surface, field] = grounds;
        let under_edge = [bg, surface, field, p.pressed];
        p.edge = readable(mix(scheme.window, 0.4), &under_edge, EDGE);
        p.kinds = p.kinds.map(|kind| readable(kind, &grounds, EDGE));

        p.inverse_surface = readable(text, &grounds, TOAST);
        for color in [
            &mut p.inverse_text,
            &mut p.inverse_warn,
            &mut p.inverse_error,
        ] {
            *color = readable(*color, &[p.inverse_surface], TEXT);
        }
        p.take_accent(theme, scheme.accent);
        (p.primary_fill, p.primary_text) = (p.on, p.switch_knob);

        let under = p.under_text();
        p.text = readable(text, &[&under[..], &p.under_strong_text()].concat(), TEXT);
        p.muted = readable(scheme.muted, &under, TEXT);
        p.accent = readable(
            p.accent,
            &[&under[..], &p.under_tint_hover()].concat(),
            TEXT,
        );
        p.warn = readable(p.warn, &under, TEXT);
        p.error = readable(p.error, &under, TEXT);
        p.is_readable().then_some(p)
    }

    fn is_readable(&self) -> bool {
        let reach = |colors: &[Color32], grounds: &[Color32], ratio: f64| {
            colors
                .iter()
                .all(|c| grounds.iter().all(|ground| contrast(*c, *ground) >= ratio))
        };
        reach(
            &[self.text, self.muted, self.accent, self.warn, self.error],
            &self.under_text(),
            TEXT,
        ) && reach(&[self.text], &self.under_strong_text(), TEXT)
            && reach(&[self.accent], &self.under_tint_hover(), TEXT)
            && reach(&[self.edge, self.on], &self.grounds(), EDGE)
            && reach(&self.kinds, &self.grounds(), EDGE)
            && reach(&[self.inverse_accent], &[self.inverse_surface], TEXT)
            && reach(&[self.inverse_text], &[self.held_toast()], TEXT)
    }
}

/// The desktop's palette, and the theme it stands in for.
#[derive(Clone, Copy, PartialEq)]
struct Own {
    theme: Theme,
    palette: &'static Palette,
}

fn own_id() -> Id {
    Id::unique("vino-own-palette")
}

fn own(ctx: &Context) -> Option<Own> {
    ctx.data(|data| data.get_temp::<Option<Own>>(own_id()))
        .flatten()
}

/// The palette standing in for ours in `theme`. Only in its own theme, so an
/// app that sets the other one itself gets ours.
pub(super) fn own_palette(ctx: &Context, theme: Theme) -> Option<&'static Palette> {
    own(ctx)
        .filter(|own| own.theme == theme)
        .map(|own| own.palette)
}

/// Draws in `palette`, and in the theme it belongs to; None goes back to
/// [`DARK`] and [`LIGHT`]. For an app's tests: a window calls
/// [`use_system_colours`]. Each new palette stays in memory until the app
/// quits, so that [`super::palette`] can hand it out for good.
pub fn use_palette(ctx: &Context, palette: Option<Palette>) {
    let new = palette.map(|p| Own {
        theme: theme_of(p.bg),
        palette: Box::leak(Box::new(p)),
    });
    ctx.data_mut(|data| data.insert_temp(own_id(), new));
    for theme in [Theme::Dark, Theme::Light] {
        dress(
            ctx,
            theme,
            own_palette(ctx, theme).unwrap_or_else(|| ours(theme)),
        );
    }
    if let Some(own) = new {
        ctx.set_theme(own.theme);
    }
}

fn wanted_id() -> Id {
    Id::unique("vino-system-colours")
}

fn wanted(ctx: &Context) -> bool {
    ctx.data(|data| data.get_temp(wanted_id())).unwrap_or(false)
}

/// Whether to draw in the desktop's colours, from the app's saved setting.
/// Call it after [`super::install`], and before [`follow_desktop`] when the
/// setting may have changed in another window. Only a change does anything.
pub fn use_system_colours(ctx: &Context, on: bool) {
    if wanted(ctx) != on {
        ctx.data_mut(|data| data.insert_temp(wanted_id(), on));
        follow_desktop(ctx);
    }
}

/// The desktop's part in [`follow_desktop`]: its colours read again when they
/// are wanted, ours back when they aren't.
pub(super) fn follow_colours(ctx: &Context) {
    let colours = wanted(ctx).then(|| read(ctx)).flatten();
    show(
        ctx,
        colours,
        effective_forced_theme(ctx),
        desktop_preference,
    );
}

fn show(
    ctx: &Context,
    colours: Option<SystemColours>,
    forced: Option<Theme>,
    preference: impl Fn() -> Option<Theme>,
) {
    let new = colours.map(|colours| {
        let preferred = preference().unwrap_or_else(|| ctx.theme());
        colours.palette(forced, preferred)
    });
    let old = own(ctx).map(|own| (own.theme, *own.palette));
    if new != old {
        use_palette(ctx, new.map(|(_, p)| p));
    }
    if let Some((theme, _)) = new {
        ctx.set_theme(theme);
    }
}

fn found_id() -> Id {
    Id::unique("vino-found-colours")
}

fn read(ctx: &Context) -> Option<SystemColours> {
    let found = desktop_colours();
    ctx.data_mut(|data| data.insert_temp(found_id(), found));
    found
}

/// What the desktop said last, asked now if it never was. For the setting,
/// which has nothing to offer where there are no colours.
pub(crate) fn found(ctx: &Context) -> Option<SystemColours> {
    ctx.data(|data| data.get_temp::<Option<SystemColours>>(found_id()))
        .unwrap_or_else(|| read(ctx))
}

/// Stands in for a desktop that says `colours`.
#[cfg(test)]
pub(crate) fn pretend(ctx: &Context, colours: Option<SystemColours>) {
    ctx.data_mut(|data| data.insert_temp(found_id(), colours));
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const fn c(r: u8, g: u8, b: u8) -> Color32 {
        Color32::from_rgb(r, g, b)
    }

    pub const BREEZE_DARK: Scheme = Scheme {
        window: c(32, 35, 38),
        view: c(20, 22, 24),
        button: c(41, 44, 48),
        text: c(252, 252, 252),
        muted: c(161, 169, 177),
        accent: c(61, 174, 233),
    };
    pub const BREEZE_LIGHT: Scheme = Scheme {
        window: c(239, 240, 241),
        view: c(255, 255, 255),
        button: c(252, 252, 252),
        text: c(35, 38, 41),
        muted: c(112, 125, 138),
        accent: c(61, 174, 233),
    };
    pub const NORDIC: Scheme = Scheme {
        window: c(59, 66, 82),
        view: c(67, 76, 94),
        button: c(60, 68, 84),
        text: c(216, 222, 233),
        muted: c(102, 106, 115),
        accent: c(143, 188, 187),
    };

    /// Accents a user might pick, down to ones that vanish on the page.
    const ACCENTS: [Color32; 8] = [
        c(61, 174, 233),
        c(233, 61, 88),
        c(255, 230, 0),
        c(0, 0, 0),
        c(255, 255, 255),
        c(128, 128, 128),
        c(60, 0, 110),
        c(0, 255, 0),
    ];

    /// Every palette the tests hold to the contrast ours have.
    pub fn palettes() -> Vec<(String, Palette)> {
        let mut all = Vec::new();
        for accent in ACCENTS {
            for theme in [Theme::Dark, Theme::Light] {
                let p = Palette::with_accent(theme, accent);
                all.push((format!("{theme:?} with {accent:?}"), p));
            }
            for (name, scheme) in [
                ("Breeze Dark", BREEZE_DARK),
                ("Breeze Light", BREEZE_LIGHT),
                ("Nordic", NORDIC),
            ] {
                let p = Palette::from_scheme(&Scheme { accent, ..scheme });
                let p = p.unwrap_or_else(|| panic!("{name} with {accent:?} is unreadable"));
                all.push((format!("{name} with {accent:?}"), p));
            }
        }
        all
    }

    #[test]
    fn a_scheme_keeps_the_desktops_own_backgrounds() {
        let p = Palette::from_scheme(&BREEZE_LIGHT).unwrap();
        assert_eq!(
            p.grounds(),
            [c(239, 240, 241), c(255, 255, 255), c(252, 252, 252)]
        );
        assert_eq!(p.text, BREEZE_LIGHT.text);
        assert_eq!(p.raised(), BREEZE_LIGHT.view);
    }

    #[test]
    fn a_tonal_button_shows_on_the_page() {
        for (name, p) in palettes() {
            let ratio = contrast(p.tonal_fill, p.bg);
            assert!(ratio >= FILL, "{name}: {ratio:.2}:1");
        }
    }

    /// Beyond what `theme::tests` holds every palette to.
    #[test]
    fn what_the_widgets_draw_reads_in_the_desktops_colours() {
        let ours = [("dark".to_owned(), DARK), ("light".to_owned(), LIGHT)];
        for (name, p) in ours.into_iter().chain(palettes()) {
            assert!(p.is_readable(), "{name}: {p:?}");
        }
    }

    #[test]
    fn a_toasts_buttons_read_at_rest_and_held() {
        let ours = [("dark".to_owned(), DARK), ("light".to_owned(), LIGHT)];
        for (name, p) in ours.into_iter().chain(palettes()) {
            let rest = contrast(p.inverse_accent, p.inverse_surface);
            assert!(rest >= TEXT, "{name}: at rest {rest:.2}:1");
            let held = contrast(p.inverse_text, p.held_toast());
            assert!(held >= TEXT, "{name}: held {held:.2}:1");
        }
    }

    #[test]
    fn a_light_themes_knob_is_white_whatever_the_accent() {
        for accent in ACCENTS {
            let p = Palette::with_accent(Theme::Light, accent);
            assert_eq!(p.switch_knob, Color32::WHITE, "{accent:?}");
        }
        let p = Palette::from_scheme(&BREEZE_LIGHT).unwrap();
        assert_eq!(p.switch_knob, Color32::WHITE);
    }

    #[test]
    fn a_scheme_that_cant_be_read_gives_its_accent_alone() {
        let mixed = Scheme {
            view: Color32::WHITE,
            ..BREEZE_DARK
        };
        assert_eq!(Palette::from_scheme(&mixed), None);
        assert_eq!(
            SystemColours::Scheme(mixed).palette(None, Theme::Light),
            (Theme::Dark, Palette::with_accent(Theme::Dark, mixed.accent))
        );
    }

    #[test]
    fn a_forced_theme_keeps_only_the_accent_of_the_other_ones_scheme() {
        let colours = SystemColours::Scheme(BREEZE_DARK);
        let (theme, p) = colours.palette(Some(Theme::Light), Theme::Dark);
        assert_eq!((theme, p.bg), (Theme::Light, LIGHT.bg));
        let (theme, p) = colours.palette(Some(Theme::Dark), Theme::Light);
        assert_eq!((theme, p.bg), (Theme::Dark, BREEZE_DARK.window));
    }

    fn shown(ctx: &Context, colours: Option<SystemColours>) {
        show(ctx, colours, None, || Some(Theme::Dark));
    }

    #[test]
    fn the_schemes_theme_and_visuals_replace_ours_and_go_back() {
        let ctx = Context::default();
        super::super::apply(&ctx);
        ctx.set_theme(Theme::Dark);
        shown(&ctx, Some(SystemColours::Scheme(BREEZE_LIGHT)));
        assert_eq!(ctx.theme(), Theme::Light);
        assert_eq!(super::super::palette(&ctx).bg, BREEZE_LIGHT.window);
        let fill = |theme| ctx.style_of(theme).visuals.panel_fill;
        assert_eq!(fill(Theme::Light), BREEZE_LIGHT.window);
        shown(&ctx, Some(SystemColours::Scheme(BREEZE_DARK)));
        assert_eq!(fill(Theme::Light), LIGHT.bg, "the old one is undone");
        assert_eq!(fill(Theme::Dark), BREEZE_DARK.window);
        shown(&ctx, None);
        assert_eq!(*super::super::palette(&ctx), DARK);
        assert_eq!(fill(Theme::Dark), DARK.bg);
    }

    #[test]
    fn an_app_that_sets_the_other_theme_gets_ours() {
        let ctx = Context::default();
        super::super::apply(&ctx);
        shown(&ctx, Some(SystemColours::Scheme(BREEZE_DARK)));
        ctx.set_theme(Theme::Light);
        assert_eq!(*super::super::palette(&ctx), LIGHT);
    }

    #[test]
    fn the_same_colours_again_make_no_new_palette() {
        let ctx = Context::default();
        super::super::apply(&ctx);
        let accent = Some(SystemColours::Accent(BREEZE_DARK.accent));
        shown(&ctx, accent);
        let first = super::super::palette(&ctx);
        shown(&ctx, accent);
        assert!(std::ptr::eq(first, super::super::palette(&ctx)));
    }
}
