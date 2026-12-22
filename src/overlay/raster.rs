//! Fills egui's triangles into a pixel buffer on the CPU. Wayland's shared
//! memory wants what egui paints: premultiplied colour, blended in gamma space.

use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::{Color32, ColorImage, Pos2, Rect};

/// Sub-pixel steps per pixel. Vertices snap to them, so two triangles that
/// share an edge agree on it exactly.
const STEPS: f32 = 256.0;

/// Premultiplied BGRA bytes, which is `wl_shm`'s `Argb8888` on a
/// little-endian machine.
pub(super) struct Target<'a> {
    pixels: &'a mut [u8],
    width: usize,
    height: usize,
}

impl<'a> Target<'a> {
    pub fn new(pixels: &'a mut [u8], width: u32, height: u32) -> Self {
        let (width, height) = (width as usize, height as usize);
        assert!(
            pixels.len() >= width * height * 4,
            "a {width}x{height} surface needs {} bytes, got {}",
            width * height * 4,
            pixels.len()
        );
        pixels.fill(0);
        Target {
            pixels,
            width,
            height,
        }
    }

    /// `mesh` and `clip` are in points, `scale` pixels to each.
    pub fn mesh(&mut self, mesh: &Mesh, clip: Rect, scale: f32, atlas: &ColorImage) {
        let clip = Clip {
            x0: pixel(clip.min.x * scale, self.width),
            y0: pixel(clip.min.y * scale, self.height),
            x1: pixel(clip.max.x * scale, self.width),
            y1: pixel(clip.max.y * scale, self.height),
        };
        for corners in mesh.indices.as_chunks::<3>().0 {
            let corners = corners.map(|i| mesh.vertices[i as usize]);
            self.triangle(corners, &clip, scale, atlas);
        }
    }

    fn triangle(
        &mut self,
        [a, mut b, mut c]: [Vertex; 3],
        clip: &Clip,
        scale: f32,
        atlas: &ColorImage,
    ) {
        let (pa, mut pb, mut pc) = (
            Point::new(a.pos, scale),
            Point::new(b.pos, scale),
            Point::new(c.pos, scale),
        );
        let mut area = pa.cross(pb, pc);
        if area == 0 {
            return;
        }
        // egui winds triangles both ways.
        if area < 0 {
            std::mem::swap(&mut b, &mut c);
            std::mem::swap(&mut pb, &mut pc);
            area = -area;
        }
        let edges = [Edge::new(pb, pc), Edge::new(pc, pa), Edge::new(pa, pb)];
        let span = |values: [i64; 3], low: usize, high: usize| {
            let steps = STEPS as i64;
            let first = values.into_iter().min().unwrap_or(0).div_euclid(steps);
            let last = values.into_iter().max().unwrap_or(0).div_euclid(steps) + 1;
            (first.max(low as i64), last.min(high as i64))
        };
        let (x0, x1) = span([pa.x, pb.x, pc.x], clip.x0, clip.x1);
        let (y0, y1) = span([pa.y, pb.y, pc.y], clip.y0, clip.y1);
        let flat = (a.color == b.color && b.color == c.color).then_some(a.color);
        let plain = [a.uv, b.uv, c.uv] == [WHITE_UV; 3];

        for y in y0..y1 {
            for x in x0..x1 {
                let at = Point::centre(x, y);
                let weights = [edges[0].at(at), edges[1].at(at), edges[2].at(at)];
                if !edges.iter().zip(weights).all(|(edge, w)| edge.covers(w)) {
                    continue;
                }
                let share = weights.map(|w| w as f32 / area as f32);
                let mut color = flat.unwrap_or_else(|| mix([a.color, b.color, c.color], share));
                if !plain {
                    color = color * texel(atlas, mix_uv([a.uv, b.uv, c.uv], share));
                }
                self.blend(x as usize, y as usize, color);
            }
        }
    }

    fn blend(&mut self, x: usize, y: usize, color: Color32) {
        if color == Color32::TRANSPARENT {
            return;
        }
        let at = (y * self.width + x) * 4;
        let keep = 255 - u32::from(color.a());
        let source = [color.b(), color.g(), color.r(), color.a()];
        for (under, over) in self.pixels[at..at + 4].iter_mut().zip(source) {
            let kept = (u32::from(*under) * keep + 127) / 255;
            *under = (u32::from(over) + kept).min(255) as u8;
        }
    }
}

struct Clip {
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
}

fn pixel(at: f32, limit: usize) -> usize {
    at.round().clamp(0.0, limit as f32) as usize
}

#[derive(Clone, Copy)]
struct Point {
    x: i64,
    y: i64,
}

impl Point {
    fn new(at: Pos2, scale: f32) -> Self {
        Point {
            x: (at.x * scale * STEPS).round() as i64,
            y: (at.y * scale * STEPS).round() as i64,
        }
    }

    fn centre(x: i64, y: i64) -> Self {
        let steps = STEPS as i64;
        Point {
            x: x * steps + steps / 2,
            y: y * steps + steps / 2,
        }
    }

    /// Twice the signed area of the triangle `self`, `b`, `c`.
    fn cross(self, b: Point, c: Point) -> i64 {
        (b.x - self.x) * (c.y - self.y) - (b.y - self.y) * (c.x - self.x)
    }
}

struct Edge {
    from: Point,
    to: Point,
    owns_its_line: bool,
}

impl Edge {
    fn new(from: Point, to: Point) -> Self {
        let (dx, dy) = (to.x - from.x, to.y - from.y);
        Edge {
            from,
            to,
            owns_its_line: dy < 0 || (dy == 0 && dx > 0),
        }
    }

    fn at(&self, point: Point) -> i64 {
        self.from.cross(self.to, point)
    }

    /// A pixel centred exactly on a shared edge belongs to one of its two
    /// triangles, or a translucent fill shows the seam (pinned by
    /// `tests::a_translucent_square_has_no_seam_between_its_triangles`).
    fn covers(&self, weight: i64) -> bool {
        weight > 0 || (weight == 0 && self.owns_its_line)
    }
}

fn mix(colors: [Color32; 3], share: [f32; 3]) -> Color32 {
    let channel = |of: fn(&Color32) -> u8| {
        let sum: f32 = colors
            .iter()
            .zip(share)
            .map(|(color, share)| f32::from(of(color)) * share)
            .sum();
        sum.round() as u8
    };
    Color32::from_rgba_premultiplied(
        channel(Color32::r),
        channel(Color32::g),
        channel(Color32::b),
        channel(Color32::a),
    )
}

fn mix_uv(uv: [Pos2; 3], share: [f32; 3]) -> Pos2 {
    let sum = |of: fn(&Pos2) -> f32| uv.iter().zip(share).map(|(uv, s)| of(uv) * s).sum();
    Pos2::new(sum(|uv| uv.x), sum(|uv| uv.y))
}

/// The nearest texel is the exact one: egui lays glyphs on whole pixels, one
/// texel to each.
fn texel(atlas: &ColorImage, uv: Pos2) -> Color32 {
    let [width, height] = atlas.resolution();
    let x = ((uv.x * width as f32) as usize).min(width.saturating_sub(1));
    let y = ((uv.y * height as f32) as usize).min(height.saturating_sub(1));
    atlas
        .pixels()
        .get(y * width + x)
        .copied()
        .unwrap_or(Color32::TRANSPARENT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    const EVERYWHERE: Rect = Rect::EVERYTHING;

    fn atlas() -> ColorImage {
        ColorImage::filled([1, 1], Color32::WHITE)
    }

    fn square(from: f32, to: f32, color: Color32) -> Mesh {
        let mut mesh = Mesh::default();
        mesh.add_colored_rect(Rect::from_min_max(pos2(from, from), pos2(to, to)), color);
        mesh
    }

    fn drawn(mesh: &Mesh, clip: Rect, side: u32) -> Vec<[u8; 4]> {
        let mut pixels = vec![0; (side * side * 4) as usize];
        Target::new(&mut pixels, side, side).mesh(mesh, clip, 1.0, &atlas());
        pixels.as_chunks::<4>().0.to_vec()
    }

    #[test]
    fn a_translucent_square_has_no_seam_between_its_triangles() {
        let half = Color32::from_rgba_premultiplied(0, 0, 100, 128);
        let pixels = drawn(&square(0.0, 8.0, half), EVERYWHERE, 8);
        assert!(pixels.iter().all(|p| *p == [100, 0, 0, 128]), "{pixels:?}");
    }

    #[test]
    fn colour_is_written_blue_first_and_premultiplied() {
        let red = Color32::from_rgba_premultiplied(128, 0, 0, 128);
        assert_eq!(
            drawn(&square(0.0, 1.0, red), EVERYWHERE, 1),
            [[0, 0, 128, 128]]
        );
    }

    #[test]
    fn a_second_layer_goes_over_the_first() {
        let mut mesh = square(0.0, 1.0, Color32::WHITE);
        mesh.append(square(0.0, 1.0, Color32::from_black_alpha(128)));
        assert_eq!(drawn(&mesh, EVERYWHERE, 1), [[127, 127, 127, 255]]);
    }

    #[test]
    fn nothing_is_drawn_outside_the_clip_or_the_buffer() {
        let clip = Rect::from_min_max(pos2(1.0, 1.0), pos2(3.0, 3.0));
        let pixels = drawn(&square(-10.0, 20.0, Color32::WHITE), clip, 4);
        let filled = pixels.iter().filter(|p| p[3] == 255).count();
        assert_eq!(filled, 4);
        assert_eq!(pixels[0], [0; 4]);
    }
}
