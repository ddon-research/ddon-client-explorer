//! Device-free 3D camera-facing billboard and particle quad planning.

use crate::camera::{Bounds, Camera};
use crate::scene::Image;
use glam::{Vec3, Vec4};
use std::cmp::Ordering;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};

static NEXT_TEXTURE_GEN: AtomicU64 = AtomicU64::new(1);

fn next_texture_gen() -> u64 {
    NEXT_TEXTURE_GEN.fetch_add(1, AtomicOrdering::Relaxed)
}

/// Size in bytes of one packed billboard vertex (`center: [f32; 3]`, `local_xy: [f32; 2]`,
/// `uv: [f32; 2]`, `color: [f32; 4]`).
pub const BILLBOARD_VERTEX_BYTES: u64 = 4 * (3 + 2 + 2 + 4);

/// Size in bytes of the packed billboard basis uniform (`view_projection`, `right`, `up`).
pub const BILLBOARD_BASIS_BYTES: usize = 96;

/// Blending mode for camera-facing billboard quads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BillboardBlend {
    /// Standard alpha blending (`src_alpha`, `1 - src_alpha`).
    #[default]
    Alpha,
    /// Additive blending (`src_alpha`, `1`) for glowing particles and emitters.
    Additive,
}

/// A single 3D camera-facing billboard quad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Billboard {
    /// World-space quad center.
    pub position: Vec3,
    /// Full quad width in world units.
    pub width: f32,
    /// Full quad height in world units.
    pub height: f32,
    /// Counter-clockwise in-plane rotation around the camera view axis, in radians.
    pub rotation: f32,
    /// Linear RGBA colour tint multiplied with the sampled texture.
    pub tint: [f32; 4],
    /// Optional normalized UV rectangle `[u0, v0, u1, v1]` (`None` uses `[0.0, 0.0, 1.0, 1.0]`).
    pub uv_rect: Option<[f32; 4]>,
    /// Blending mode (`Alpha` or `Additive`).
    pub blend: BillboardBlend,
    /// Optional texture index in [`BillboardBatch::textures`]; `None` uses a 1x1 white texture.
    pub texture: Option<usize>,
}

impl Default for Billboard {
    fn default() -> Self {
        Self {
            position: Vec3::ZERO,
            width: 1.0,
            height: 1.0,
            rotation: 0.0,
            tint: [1.0; 4],
            uv_rect: None,
            blend: BillboardBlend::Alpha,
            texture: None,
        }
    }
}

impl Billboard {
    /// Rotated 2D corner offsets `(x, y)` in the camera plane (top-left, top-right, bottom-right,
    /// bottom-left).
    #[must_use]
    pub fn local_corners(&self) -> [[f32; 2]; 4] {
        let hw = if self.width.is_finite() {
            self.width * 0.5
        } else {
            0.0
        };
        let hh = if self.height.is_finite() {
            self.height * 0.5
        } else {
            0.0
        };
        let (sin, cos) = if self.rotation.is_finite() {
            self.rotation.sin_cos()
        } else {
            (0.0, 1.0)
        };
        [[-hw, hh], [hw, hh], [hw, -hh], [-hw, -hh]]
            .map(|[x, y]| [x * cos - y * sin, x * sin + y * cos])
    }

    /// World-space corner positions `(TL, TR, BR, BL)` aligned to camera basis vectors `right` and
    /// `up`.
    #[must_use]
    pub fn quad_corners(&self, right: Vec3, up: Vec3) -> [Vec3; 4] {
        self.local_corners()
            .map(|[x, y]| self.position + right * x + up * y)
    }
}

/// CPU-side collection of camera-facing billboards and their optional RGBA textures.
#[derive(Clone, Debug, Default)]
pub struct BillboardBatch {
    /// Billboards to render.
    pub billboards: Vec<Billboard>,
    /// Optional RGBA textures referenced by [`Billboard::texture`].
    pub textures: Arc<Vec<Image>>,
    /// Monotonic revision tag bumped whenever [`Self::textures`] changes.
    pub texture_gen: u64,
}

impl PartialEq for BillboardBatch {
    fn eq(&self, other: &Self) -> bool {
        self.billboards == other.billboards && self.textures == other.textures
    }
}

impl BillboardBatch {
    /// Allocates a globally unique monotonic texture revision tag for shared texture lists.
    #[must_use]
    pub fn next_texture_gen() -> u64 {
        next_texture_gen()
    }

    /// Creates an empty billboard batch.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an empty billboard batch sharing `textures` tagged with `texture_gen`.
    #[must_use]
    pub fn with_textures(textures: Arc<Vec<Image>>, texture_gen: u64) -> Self {
        Self {
            billboards: Vec::new(),
            textures,
            texture_gen,
        }
    }

    /// Number of billboards in the batch.
    #[must_use]
    pub fn len(&self) -> usize {
        self.billboards.len()
    }

    /// Whether the batch holds no billboards.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.billboards.is_empty()
    }

    /// Appends a billboard to the batch.
    pub fn push(&mut self, billboard: Billboard) {
        self.billboards.push(billboard);
    }

    /// Appends `image` to [`Self::textures`] and returns its texture index.
    pub fn add_texture(&mut self, image: Image) -> usize {
        let textures = Arc::make_mut(&mut self.textures);
        let idx = textures.len();
        textures.push(image);
        self.texture_gen = next_texture_gen();
        idx
    }

    /// Replaces the texture at `index` with `image` and bumps [`Self::texture_gen`].
    pub fn replace_texture(&mut self, index: usize, image: Image) {
        if let Some(slot) = Arc::make_mut(&mut self.textures).get_mut(index) {
            *slot = image;
            self.texture_gen = next_texture_gen();
        }
    }

    /// Removes all billboards while keeping uploaded texture slots intact.
    pub fn clear_billboards(&mut self) {
        self.billboards.clear();
    }

    /// Axis-aligned bounds enclosing every finite billboard quad; `None` when empty.
    #[must_use]
    pub fn bounds(&self) -> Option<Bounds> {
        let points = self.billboards.iter().filter_map(|bb| {
            if !bb.position.is_finite() {
                return None;
            }
            let r = (bb.width.abs().max(bb.height.abs()) * 0.5).max(0.0);
            let ext = if r.is_finite() {
                Vec3::splat(r)
            } else {
                Vec3::ZERO
            };
            Some([bb.position - ext, bb.position + ext])
        });
        Bounds::of(points.flatten())
    }

    /// Packs vertex/index buffers and coalesced draw steps, sorting [`BillboardBlend::Alpha`]
    /// quads back-to-front when `camera` is given.
    #[must_use]
    pub fn plan_draws(&self, camera: Option<&Camera>) -> BillboardPlan {
        if self.billboards.is_empty() {
            return BillboardPlan::default();
        }
        let order = ordered_indices(&self.billboards, camera);
        let vertex_bytes_per = usize::try_from(BILLBOARD_VERTEX_BYTES).unwrap_or(44);
        let mut vertex_bytes = Vec::with_capacity(order.len() * 4 * vertex_bytes_per);
        let mut index_bytes = Vec::with_capacity(order.len() * 6 * 4);
        let mut steps: Vec<BillboardStep> = Vec::new();
        let texture_count = self.textures.len();

        for bb_idx in order {
            let bb = &self.billboards[bb_idx];
            if !bb.position.is_finite() {
                continue;
            }
            let quad_idx = vertex_bytes.len() / (4 * vertex_bytes_per);
            let base_v = u32::try_from(quad_idx * 4).unwrap_or(u32::MAX);
            let first_index = u32::try_from(index_bytes.len() / 4).unwrap_or(u32::MAX);
            push_billboard_quad(bb, base_v, &mut vertex_bytes, &mut index_bytes);
            let texture = bb.texture.filter(|&idx| idx < texture_count);
            if let Some(last) = steps.last_mut()
                && last.blend == bb.blend
                && last.texture == texture
            {
                last.index_count = last.index_count.saturating_add(6);
            } else {
                steps.push(BillboardStep {
                    blend: bb.blend,
                    texture,
                    first_index,
                    index_count: 6,
                });
            }
        }

        BillboardPlan {
            vertex_bytes,
            index_bytes,
            steps,
        }
    }
}

/// A single coalesced billboard draw range sharing a blend mode and optional texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BillboardStep {
    /// Blend pipeline for this draw range.
    pub blend: BillboardBlend,
    /// Texture index in [`BillboardBatch::textures`], or `None` for the 1x1 white fallback.
    pub texture: Option<usize>,
    /// First `u32` index in the planned index buffer.
    pub first_index: u32,
    /// Number of indices (`6` per billboard).
    pub index_count: u32,
}

/// Device-free packed billboard geometry and ordered draw steps.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BillboardPlan {
    /// Packed vertex buffer bytes (`44` bytes per corner, `4` corners per billboard).
    pub vertex_bytes: Vec<u8>,
    /// Packed `u32` triangle-list index bytes (`6` indices per billboard).
    pub index_bytes: Vec<u8>,
    /// Coalesced draw steps (`Alpha` before `Additive`).
    pub steps: Vec<BillboardStep>,
}

/// Computes orthonormal world-space `(right, up)` camera basis vectors matching [`Camera`].
#[must_use]
pub fn camera_basis(camera: &Camera) -> (Vec3, Vec3) {
    let forward = (camera.target - camera.eye).normalize_or(Vec3::NEG_Z);
    let up_hint = camera.up.normalize_or(Vec3::Y);
    let mut right = forward.cross(up_hint);
    if right.length_squared() < 1.0e-8 {
        let alt = if forward.y.abs() > 0.9 {
            Vec3::Z
        } else {
            Vec3::Y
        };
        right = forward.cross(alt);
    }
    let right = right.normalize_or(Vec3::X);
    let up = right.cross(forward).normalize_or(Vec3::Y);
    (right, up)
}

/// Packs the 96-byte `BillboardBasis` uniform (`view_projection`, `right`, `up`) for `camera`.
#[must_use]
pub fn pack_billboard_basis(camera: &Camera) -> [u8; BILLBOARD_BASIS_BYTES] {
    let (right, up) = camera_basis(camera);
    let vp = camera.view_projection().to_cols_array();
    let right_arr = Vec4::from((right, 0.0)).to_array();
    let up_arr = Vec4::from((up, 0.0)).to_array();
    let mut bytes = [0u8; BILLBOARD_BASIS_BYTES];
    for (dst, value) in bytes
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(vp.into_iter().chain(right_arr).chain(up_arr))
    {
        *dst = value.to_le_bytes();
    }
    bytes
}

fn ordered_indices(billboards: &[Billboard], camera: Option<&Camera>) -> Vec<usize> {
    let mut alpha = Vec::new();
    let mut additive = Vec::new();
    for (idx, bb) in billboards.iter().enumerate() {
        match bb.blend {
            BillboardBlend::Alpha => alpha.push(idx),
            BillboardBlend::Additive => additive.push(idx),
        }
    }
    if let Some(cam) = camera {
        alpha.sort_by(|&a, &b| {
            let da = billboards[a].position.distance_squared(cam.eye);
            let db = billboards[b].position.distance_squared(cam.eye);
            db.partial_cmp(&da).unwrap_or(Ordering::Equal)
        });
    }
    alpha.extend(additive);
    alpha
}

fn push_billboard_quad(
    bb: &Billboard,
    base_v: u32,
    vertex_bytes: &mut Vec<u8>,
    index_bytes: &mut Vec<u8>,
) {
    let corners = bb.local_corners();
    let [u0, v0, u1, v1] = bb.uv_rect.unwrap_or([0.0, 0.0, 1.0, 1.0]);
    let uvs = [[u0, v0], [u1, v0], [u1, v1], [u0, v1]];
    for (local_xy, uv) in corners.into_iter().zip(uvs) {
        for value in [
            bb.position.x,
            bb.position.y,
            bb.position.z,
            local_xy[0],
            local_xy[1],
            uv[0],
            uv[1],
            bb.tint[0],
            bb.tint[1],
            bb.tint[2],
            bb.tint[3],
        ] {
            vertex_bytes.extend_from_slice(&value.to_le_bytes());
        }
    }
    for offset in [0u32, 3, 2, 0, 2, 1] {
        index_bytes.extend_from_slice(&(base_v + offset).to_le_bytes());
    }
}
