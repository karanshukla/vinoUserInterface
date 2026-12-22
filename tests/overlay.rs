//! DESIGN.md's picture of the overlay, over something bright and something
//! dark: `cargo test --features overlay --test overlay -- --ignored`, then
//! commit docs/images.

use image::{Rgba, RgbaImage};
use vino_user_interface::egui::{Theme, Ui};
use vino_user_interface::overlay::pill;
use vino_user_interface::overlay::{CaptionCard, Ink, PILL_HEIGHT, PILL_WIDTH, Span, Surface};

const SCALE: f32 = 2.0;
const TEXT: f32 = 28.0;

fn draw(size: [f32; 2], theme: Theme, ui: impl FnMut(&mut Ui)) -> RgbaImage {
    let [width, height] = size.map(|side| (side * SCALE) as u32);
    let mut pixels = vec![0; (width * height * 4) as usize];
    let mut surface = Surface::new();
    surface.set_theme(theme);
    surface.paint(&mut pixels, width, height, SCALE, ui);
    RgbaImage::from_raw(width, height, pixels).expect("the buffer is that big")
}

/// `over` is premultiplied BGRA, as [`Surface::paint`] leaves it.
fn lay(picture: &mut RgbaImage, over: &RgbaImage, left: u32, top: u32) {
    for (x, y, Rgba([b, g, r, a])) in over.enumerate_pixels() {
        let under = picture.get_pixel_mut(left + x, top + y);
        for (under, over) in under.0.iter_mut().zip([*r, *g, *b]) {
            *under = over + (u16::from(*under) * u16::from(255 - a) / 255) as u8;
        }
    }
}

fn captions(theme: Theme) -> RgbaImage {
    let card = CaptionCard::new(TEXT);
    let text = |words: &str, ink| Span::new(words, ink);
    draw([1040.0, card.height(1)], theme, |ui| {
        let status = [text("live · NPU · speakers", Ink::Muted)];
        card.show(ui, &status, false).lane(ui, None, |_| {
            vec![
                vec![text(
                    "Captions are drawn with the same fonts and colours",
                    Ink::Text,
                )],
                vec![
                    text("as the windows, Привет, Καλημέρα,", Ink::Text),
                    text(" and these may change", Ink::Muted),
                ],
            ]
        });
    })
}

#[test]
#[ignore = "writes docs/images; run by hand"]
fn design_picture() {
    let height = (CaptionCard::new(TEXT).height(1) * SCALE) as u32;
    let mut picture = RgbaImage::from_fn(2160, height + 220, |x, y| {
        let light = (x / 60 + y / 60) % 2 == 0;
        Rgba(if light {
            [235, 225, 200, 255]
        } else {
            [30, 50, 90, 255]
        })
    });
    let mut whole = RgbaImage::new(2160, (height + 220) * 2);
    for (i, theme) in [Theme::Dark, Theme::Light].into_iter().enumerate() {
        let mut half = picture.clone();
        let dictation = draw([PILL_WIDTH, PILL_HEIGHT], theme, |ui| {
            pill(
                ui,
                Ink::Good,
                Some(0.6),
                &Span::new("Dictating into any app", Ink::Text),
            );
        });
        lay(&mut half, &dictation, 440, 40);
        lay(&mut half, &captions(theme), 40, 170);
        image::imageops::replace(&mut whole, &half, 0, i64::from(i as u32 * half.height()));
    }
    picture = whole;
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/images/overlay.png");
    picture.save(path).unwrap_or_else(|e| panic!("{path}: {e}"));
}
