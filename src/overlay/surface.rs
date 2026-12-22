use egui::epaint::{ImageData, Primitive};
use egui::{ColorImage, Context, RawInput, Rect, TextureId, Theme, Ui, ViewportId, vec2};

use super::fonts::{self, SystemFonts};
use super::raster::Target;
use crate::theme;

/// egui with no window and no GPU, for a surface winit can't make, such as a
/// layer-shell overlay: it paints into the pixels it is handed.
pub struct Surface {
    ctx: Context,
    atlas: ColorImage,
}

impl Default for Surface {
    fn default() -> Self {
        Self::new()
    }
}

impl Surface {
    /// With vino UI's fonts and colours, dark until [`Surface::set_theme`].
    pub fn new() -> Self {
        let surface = Self::without_system_fonts();
        surface
            .ctx
            .add_font_provider(std::sync::Arc::new(SystemFonts::default()));
        surface
    }

    fn without_system_fonts() -> Self {
        let ctx = Context::default();
        theme::apply(&ctx);
        ctx.set_fonts(fonts::definitions());
        ctx.set_theme(Theme::Dark);
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        // Pre-drawn discs are scaled to size, which nearest-texel sampling
        // would show.
        ctx.tessellation_options_mut(|options| options.prerasterized_discs = false);
        Surface {
            ctx,
            atlas: ColorImage::default(),
        }
    }

    pub fn set_theme(&self, theme: Theme) {
        self.ctx.set_theme(theme);
    }

    /// Clears `pixels` and draws one frame over them: premultiplied BGRA,
    /// `width` by `height` pixels with no padding, `scale` pixels to a point.
    /// egui may call `draw` more than once for a frame.
    pub fn paint(
        &mut self,
        pixels: &mut [u8],
        width: u32,
        height: u32,
        scale: f32,
        draw: impl FnMut(&mut Ui),
    ) {
        let mut target = Target::new(pixels, width, height);
        let size = vec2(width as f32, height as f32) / scale;
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..RawInput::default()
        };
        input
            .viewports
            .entry(ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(scale);

        let mut output = self.ctx.run_ui(input, draw);
        for (id, deltas) in &output.textures_delta.set {
            if *id == TextureId::default() {
                for delta in deltas {
                    self.update_atlas(delta.pos, &delta.image);
                }
            }
        }
        // epaint panics on a delta that is dropped without being applied.
        output.textures_delta.clear();
        for primitive in self.ctx.tessellate(output.shapes, output.pixels_per_point) {
            if let Primitive::Mesh(mesh) = &primitive.primitive {
                target.mesh(
                    mesh,
                    primitive.clip_rect,
                    output.pixels_per_point,
                    &self.atlas,
                );
            }
        }
    }

    fn update_atlas(&mut self, at: Option<[usize; 2]>, image: &ImageData) {
        let ImageData::Color(image) = image;
        let Some([left, top]) = at else {
            self.atlas = ColorImage::clone(image);
            return;
        };
        let [stride, _] = self.atlas.resolution();
        let [width, _] = image.resolution();
        for (row, line) in image.pixels().chunks_exact(width).enumerate() {
            let start = (top + row) * stride + left;
            self.atlas.pixels_mut()[start..start + width].copy_from_slice(line);
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub struct Frame {
        pub pixels: Vec<u8>,
        pub width: u32,
    }

    impl Frame {
        pub fn alpha(&self, x: u32, y: u32) -> u8 {
            self.pixels[((y * self.width + x) * 4 + 3) as usize]
        }
    }

    /// One frame with Inter only, so a test sees the same thing everywhere.
    pub fn frame(size: [u32; 2], scale: f32, theme: Theme, draw: impl FnMut(&mut Ui)) -> Frame {
        let [width, height] = size;
        let mut pixels = vec![9; (width * height * 4) as usize];
        let mut surface = Surface::without_system_fonts();
        surface.set_theme(theme);
        surface.paint(&mut pixels, width, height, scale, draw);
        Frame { pixels, width }
    }

    #[test]
    fn an_empty_frame_is_transparent() {
        let frame = frame([20, 10], 1.0, Theme::Dark, |_| {});
        assert!(frame.pixels.iter().all(|byte| *byte == 0));
    }

    #[test]
    fn text_added_later_still_reaches_the_atlas() {
        let mut surface = Surface::without_system_fonts();
        let mut ink = |text: &str| {
            let mut pixels = vec![0; 200 * 40 * 4];
            surface.paint(&mut pixels, 200, 40, 1.0, |ui| {
                ui.label(text);
            });
            pixels.iter().filter(|byte| **byte > 0).count()
        };
        let first = ink("one");
        let second = ink("QWERTY");
        assert!(first > 0 && second > first, "{first} {second}");
        assert_eq!(ink("one"), first);
    }
}
