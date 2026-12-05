//! A screen's draw list ([`ddon_client::gui_scene`]) drawn into an RGBA image.
//!
//! Each quad's pixels are those whose centre it covers, as a GPU rasterises without
//! multisampling: tiny-skia fills the quad's path into a coverage mask without anti-aliasing.
//! Each covered pixel then takes its colour from the quad's corners (bilinear in the quad's
//! two edges), times its texel (the nearest to the pixel's texture coordinate), and is blended
//! into the image by the quad's `BLEND_DESC` ([`blend`]): its source and destination factors
//! and operation as the effect file defines them, in a loop over the pixels, since tiny-skia's
//! blend modes are Porter-Duff and separable modes and not a factor pair. A blend whose entry has
//! the alpha test on drops a pixel whose alpha is 0 (inferred: the reference value is not read).
//!
//! A stencil mask's quad writes no colour: its pixels that pass the alpha test are its shape,
//! and the steps until its end draw only inside or outside it ([`MaskKind`]).

mod blend;
mod screen;

pub use screen::{Rendered, render, textures};

use ddon_client::gui_scene::{MaskKind, Quad, Scene, Step};
use image::RgbaImage;
use std::collections::BTreeMap;
use tiny_skia::{FillRule, Mask, PathBuilder, Transform};

/// The image drawn, and the quads whose texture the caller gave no image of.
#[derive(Clone, Debug)]
pub struct Raster {
    /// The image, the scene's size.
    pub image: RgbaImage,
    /// Each quad not drawn for want of its texture's image: the node and the texture id.
    pub untextured: Vec<(String, u32)>,
}

/// One stencil level: the mask's shape and where the steps under it draw.
struct Level {
    area: Vec<bool>,
    allowed: Vec<bool>,
}

/// The image being drawn: straight RGBA from 0 to 1 per pixel, and the stencil levels.
struct Canvas<'a> {
    width: u32,
    height: u32,
    pixels: Vec<[f32; 4]>,
    levels: Vec<Level>,
    textures: &'a BTreeMap<u32, RgbaImage>,
    untextured: Vec<(String, u32)>,
}

/// `scene` drawn over `background`, each quad's texture from `textures` by its `TEXTURE` id.
pub fn rasterise(
    scene: &Scene,
    textures: &BTreeMap<u32, RgbaImage>,
    background: [u8; 4],
) -> Raster {
    let [width, height] = scene.size;
    let count = usize::try_from(u64::from(width) * u64::from(height)).unwrap_or_default();
    let mut canvas = Canvas {
        width,
        height,
        pixels: vec![background.map(|channel| f32::from(channel) / 255.0); count],
        levels: Vec::new(),
        textures,
        untextured: Vec::new(),
    };
    for step in &scene.steps {
        match step {
            Step::Draw(quad) => canvas.draw(quad),
            Step::BeginMask { kind, quad } => canvas.begin_mask(*kind, quad),
            Step::EndMask => {
                canvas.levels.pop();
            }
        }
    }
    let mut image = RgbaImage::new(width, height);
    for (out, pixel) in image.pixels_mut().zip(&canvas.pixels) {
        out.0 = pixel.map(to_byte);
    }
    Raster {
        image,
        untextured: canvas.untextured,
    }
}

impl Canvas<'_> {
    /// The pixels whose centre `quad` covers, by index, with the quad's (s, t) there: s along
    /// its top edge, t along its left.
    fn covered(&self, quad: &Quad) -> Vec<(usize, [f32; 2])> {
        let [lt, rt, lb, rb] = quad.corners;
        let mut path = PathBuilder::new();
        path.move_to(lt[0], lt[1]);
        path.line_to(rt[0], rt[1]);
        path.line_to(rb[0], rb[1]);
        path.line_to(lb[0], lb[1]);
        path.close();
        let (Some(path), Some(mut mask)) = (path.finish(), Mask::new(self.width, self.height))
        else {
            return Vec::new();
        };
        mask.fill_path(&path, FillRule::Winding, false, Transform::identity());
        let edge_s = [rt[0] - lt[0], rt[1] - lt[1]];
        let edge_t = [lb[0] - lt[0], lb[1] - lt[1]];
        let det = edge_s[0].mul_add(edge_t[1], -(edge_s[1] * edge_t[0]));
        if det == 0.0 {
            return Vec::new();
        }
        let width = usize::try_from(self.width).unwrap_or_default();
        mask.data()
            .iter()
            .enumerate()
            .filter(|(_, coverage)| **coverage != 0)
            .map(|(index, _)| {
                let x = to_f32(index % width.max(1)) + 0.5 - lt[0];
                let y = to_f32(index / width.max(1)) + 0.5 - lt[1];
                let s = x.mul_add(edge_t[1], -(y * edge_t[0])) / det;
                let t = edge_s[0].mul_add(y, -(edge_s[1] * x)) / det;
                (index, [s, t])
            })
            .collect()
    }

    /// The colour of `quad` at (s, t): its corners' colours times its texel; `None` where its
    /// texture has no image.
    fn shade(&self, quad: &Quad, st: [f32; 2]) -> Option<[f32; 4]> {
        let color = bilinear(&quad.colors, st);
        let Some(texture) = &quad.texture else {
            return Some(color);
        };
        let image = self.textures.get(&texture.id)?;
        let uv = bilinear(&texture.uv.map(|[u, v]| [u, v, 0.0, 0.0]), st);
        let x = texel(uv[0], image.width());
        let y = texel(uv[1], image.height());
        let texel = image
            .get_pixel(x, y)
            .0
            .map(|channel| f32::from(channel) / 255.0);
        Some(std::array::from_fn(|at| color[at] * texel[at]))
    }

    fn draw(&mut self, quad: &Quad) {
        if let Some(texture) = &quad.texture
            && !self.textures.contains_key(&texture.id)
        {
            self.untextured.push((quad.node.clone(), texture.id));
            return;
        }
        let allowed = self.levels.last().map(|level| &level.allowed);
        let mut writes = Vec::new();
        for (index, st) in self.covered(quad) {
            if allowed.is_some_and(|allowed| !allowed.get(index).copied().unwrap_or(false)) {
                continue;
            }
            let Some(source) = self.shade(quad, st) else {
                continue;
            };
            if quad.blend.alpha_test && source[3] <= 0.0 {
                continue;
            }
            writes.push((index, source));
        }
        for (index, source) in writes {
            if let Some(pixel) = self.pixels.get_mut(index) {
                *pixel = blend::blend(&quad.blend.desc, source, *pixel);
            }
        }
    }

    /// A mask's level: its shape, the pixels of `quad` that pass the alpha test, and where the
    /// steps under it draw.
    fn begin_mask(&mut self, kind: MaskKind, quad: &Quad) {
        let count = self.pixels.len();
        let mut shape = vec![false; count];
        for (index, st) in self.covered(quad) {
            let passes = self.shade(quad, st).is_some_and(|color| color[3] > 0.0);
            if let Some(slot) = shape.get_mut(index) {
                *slot = passes;
            }
        }
        let inside = matches!(kind, MaskKind::On | MaskKind::OnAdd);
        let adds =
            matches!(kind, MaskKind::OnAdd | MaskKind::ReverseAdd) && !self.levels.is_empty();
        let level = if adds {
            self.add_to_enclosing(shape, inside)
        } else {
            let outer = self.levels.last().map(|level| &level.allowed);
            let allowed = (0..count)
                .map(|index| {
                    let open = outer.is_none_or(|outer| outer.get(index).copied().unwrap_or(false));
                    open && shape.get(index).copied().unwrap_or(false) == inside
                })
                .collect();
            Level {
                area: shape,
                allowed,
            }
        };
        self.levels.push(level);
    }

    /// An `_ADD` mask's level: its shape added to the enclosing mask's, the steps under it drawn
    /// inside or outside the sum, within what encloses that mask.
    fn add_to_enclosing(&mut self, shape: Vec<bool>, inside: bool) -> Level {
        let depth = self.levels.len();
        let outer = depth
            .checked_sub(2)
            .and_then(|at| self.levels.get(at))
            .map(|level| level.allowed.clone());
        let Some(enclosing) = self.levels.last_mut() else {
            return Level {
                allowed: shape.clone(),
                area: shape,
            };
        };
        for (area, added) in enclosing.area.iter_mut().zip(&shape) {
            *area |= *added;
        }
        let allowed = enclosing
            .area
            .iter()
            .enumerate()
            .map(|(index, area)| {
                let open = outer
                    .as_ref()
                    .is_none_or(|outer| outer.get(index).copied().unwrap_or(false));
                open && *area == inside
            })
            .collect();
        Level {
            area: shape,
            allowed,
        }
    }
}

/// The value at (s, t) of four corners' values: left-top, right-top, left-bottom, right-bottom.
fn bilinear(corners: &[[f32; 4]; 4], [s, t]: [f32; 2]) -> [f32; 4] {
    let [lt, rt, lb, rb] = corners;
    std::array::from_fn(|at| {
        let top = (rt[at] - lt[at]).mul_add(s, lt[at]);
        let bottom = (rb[at] - lb[at]).mul_add(s, lb[at]);
        (bottom - top).mul_add(t, top)
    })
}

/// The texel nearest coordinate `coordinate` (0 to 1) of a side of `size` texels, clamped.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "floored and clamped to the side first"
)]
fn texel(coordinate: f32, size: u32) -> u32 {
    let last = size.saturating_sub(1);
    let at = (coordinate * u32_to_f32(size)).floor();
    if at <= 0.0 { 0 } else { (at as u32).min(last) }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to 0..=255 first"
)]
fn to_byte(channel: f32) -> u8 {
    (channel.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[expect(clippy::cast_precision_loss, reason = "a pixel's place is under 2^24")]
const fn to_f32(value: usize) -> f32 {
    value as f32
}

#[expect(clippy::cast_precision_loss, reason = "a texture's side is under 2^24")]
const fn u32_to_f32(value: u32) -> f32 {
    value as f32
}
