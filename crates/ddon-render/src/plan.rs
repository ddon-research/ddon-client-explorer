//! Device-free render planning: view configuration, image mipmaps, sampler slots, packed
//! surface uniforms, merged geometry batches, frame uniforms and ordered draw steps.

mod batches;
mod instanced;
mod pipelines;
mod surface;

pub use batches::{BatchData, BatchLimits, MeshSlice, ScenePlan, edges_bytes};
pub use instanced::{
    INSTANCE_BYTES, InstanceInput, InstanceRange, InstancedDrawList, InstancedDrawStep,
    InstancedPlan,
};
pub use pipelines::{CullMode, PipelineKey, TechniqueShaderKind};
pub use surface::{
    CompressedImagePlan, CompressedMipPlan, ImageKind, ImagePlan, MipLevel, SAMPLER_SLOTS,
    SURFACE_BYTES, SurfaceBinding, SurfacePlan, SurfaceTextureSlots, image_kinds,
    pack_surface_uniform, sampler_index,
};

use crate::RenderError;
use crate::camera::{Bounds, Camera};
pub use crate::scene::SceneLight;
use crate::scene::{Image, MaterialRole, Scene, ShadingTier};
use glam::{Mat4, Vec3, Vec4};
use std::fmt::Write as _;

/// Maximum number of stage point lights evaluated per frame in the shader.
pub const MAX_POINT_LIGHTS: usize = 32;

/// The direction towards the key light: above, to the camera's left and in front.
pub const LIGHT: Vec3 = Vec3::new(0.2, 0.8, 0.6);

/// The bounds framed when a scene has no finite vertices: a unit box at the origin.
pub const EMPTY_BOUNDS: Bounds = Bounds {
    min: Vec3::splat(-0.5),
    max: Vec3::splat(0.5),
};

/// A vertex's size in bytes: position, normal, tangent, uv, uv1 and colour, as `f32`s.
pub const VERTEX_BYTES: u64 = 4 * (3 + 3 + 4 + 2 + 2 + 4);

/// Size in bytes of the packed `Frame` uniform (`view_projection`, lighting controls, and 32 point lights).
pub const FRAME_BYTES: usize = 64 + 16 * 6 + MAX_POINT_LIGHTS * 32;

/// Error returned when parsing an unrecognized [`Shading`] mode name.
#[derive(Clone, Debug, PartialEq, Eq, Hash, thiserror::Error)]
#[error("unknown shading mode '{0}'")]
pub struct ParseShadingError(pub String);

/// How a surface is coloured.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shading {
    /// Raw material and vertex colours (plus emissive), without lighting.
    Unlit,
    /// Its material and vertex colours under the key light.
    #[default]
    Lit,
    /// Normal-mapped, specular, hemisphere-lit, and emissive shading.
    Shaded,
    /// Its normal's direction as a colour: x red, y green, z blue, each from -1 at 0 to 1 at
    /// full.
    Normals,
}

impl Shading {
    /// Returns the canonical `snake_case` name of this shading mode.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unlit => "unlit",
            Self::Lit => "lit",
            Self::Shaded => "shaded",
            Self::Normals => "normals",
        }
    }
}

impl std::str::FromStr for Shading {
    type Err = ParseShadingError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "unlit" => Ok(Self::Unlit),
            "lit" => Ok(Self::Lit),
            "shaded" => Ok(Self::Shaded),
            "normals" => Ok(Self::Normals),
            _ => Err(ParseShadingError(s.to_owned())),
        }
    }
}

/// What of each triangle is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fill {
    /// The faces.
    #[default]
    Faces,
    /// The edges alone, in one light colour.
    Edges,
}

/// Whether helper or shadow-proxy primitives are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShadowProxies {
    /// Omit helper/null/invisible primitives.
    #[default]
    Hide,
    /// Draw helper/null/invisible primitives for inspection.
    Show,
}

/// Time-of-day lighting phase selected for stage lights.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LightingTime {
    /// Daytime light colours.
    #[default]
    Day,
    /// Nighttime light colours.
    Night,
}

/// How a scene is drawn: its shading, its fill, whether helper proxies are shown, time-of-day
/// lighting, and optional double-sided face override.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    /// Surface shading mode.
    pub shading: Shading,
    /// Primitive fill mode.
    pub fill: Fill,
    /// Helper / shadow-proxy visibility.
    pub proxies: ShadowProxies,
    /// Stage time-of-day light selection.
    pub lighting_time: LightingTime,
    /// Draw both faces of single-sided geometry (for enclosed interior shells).
    pub double_sided_override: bool,
    /// Active shading tier (Standard baseline, Technique-Mapped forward, or Native `.spkg`).
    pub shading_tier: ShadingTier,
}

impl Look {
    /// Constant default [`Look`] usable in `const` contexts.
    pub const DEFAULT: Self = Self {
        shading: Shading::Lit,
        fill: Fill::Faces,
        proxies: ShadowProxies::Hide,
        lighting_time: LightingTime::Day,
        double_sided_override: false,
        shading_tier: ShadingTier::TechniqueMapped,
    };
}

/// The image drawn: its size in pixels, what shows where nothing is drawn, and how.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Linear RGBA clear colour.
    pub background: [f64; 4],
    /// Shading and fill mode.
    pub look: Look,
}

impl View {
    /// The background a view has unless it names one: a mid grey.
    pub const BACKGROUND: [f64; 4] = [0.18, 0.18, 0.2, 1.0];

    /// A square image of `size` pixels on a mid grey, lit, its faces drawn.
    pub fn square(size: u32) -> Self {
        Self {
            width: size,
            height: size,
            background: Self::BACKGROUND,
            look: Look::default(),
        }
    }
}

/// What one frame shows: the camera, how the scene is drawn and what shows behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    /// Camera transform and projection.
    pub camera: Camera,
    /// Shading and fill mode.
    pub look: Look,
    /// Linear RGBA clear colour.
    pub background: [f64; 4],
}

/// Validates that a render target of `width` by `height` fits `max_texture_dimension_2d`.
pub fn validate_size(
    width: u32,
    height: u32,
    max_texture_dimension_2d: u32,
) -> Result<(), RenderError> {
    let refused = |reason: String| RenderError::Size {
        width,
        height,
        reason,
    };
    if width == 0 || height == 0 {
        return Err(refused("an image needs a pixel".to_owned()));
    }
    if width > max_texture_dimension_2d || height > max_texture_dimension_2d {
        return Err(refused(format!(
            "the device's largest image is {max_texture_dimension_2d} pixels a side"
        )));
    }
    Ok(())
}

/// Row alignment and byte layout for reading a rendered RGBA8 target back from a buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadbackLayout {
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Aligned byte stride per row.
    pub bytes_per_row: u32,
    /// Total readback buffer byte size.
    pub byte_size: u64,
}

impl ReadbackLayout {
    /// Computes the row-aligned readback buffer layout for `width` by `height`.
    #[must_use]
    pub fn new(width: u32, height: u32, copy_bytes_per_row_alignment: u32) -> Self {
        let align = copy_bytes_per_row_alignment.max(4);
        let bytes_per_row = width.saturating_mul(4).next_multiple_of(align);
        let byte_size = u64::from(bytes_per_row).saturating_mul(u64::from(height));
        Self {
            width,
            height,
            bytes_per_row,
            byte_size,
        }
    }

    /// Strips row padding from `mapped` into a tightly packed RGBA [`Image`].
    #[must_use]
    pub fn unpack(self, mapped: &[u8]) -> Image {
        let row_bytes = usize::try_from(self.width.saturating_mul(4)).unwrap_or(0);
        let stride = usize::try_from(self.bytes_per_row).unwrap_or(row_bytes);
        let pixels = if stride == 0 {
            Vec::new()
        } else {
            mapped
                .chunks(stride)
                .take(usize::try_from(self.height).unwrap_or(usize::MAX))
                .flat_map(|line| line.get(..row_bytes).unwrap_or_default())
                .copied()
                .collect()
        };
        Image {
            width: self.width,
            height: self.height,
            pixels,
        }
    }
}

/// Fitted camera [`Shot`] framing `scene`'s bounds (or [`EMPTY_BOUNDS`]) for `view`.
#[must_use]
pub fn fitted_shot(scene: &Scene, view: &View) -> Shot {
    #[expect(
        clippy::cast_precision_loss,
        reason = "an image side is at most the device's largest texture, far below 2^24"
    )]
    let aspect = if view.height == 0 {
        1.0
    } else {
        view.width as f32 / view.height as f32
    };
    Shot {
        camera: Camera::fit(scene.bounds().unwrap_or(EMPTY_BOUNDS), aspect),
        look: view.look,
        background: view.background,
    }
}

/// Packs the frame uniform buffer (`view_projection` matrix, key light, camera position, and
/// default lighting) for `shot`.
#[must_use]
pub fn frame_uniform_bytes(shot: &Shot) -> [u8; FRAME_BYTES] {
    frame_uniform_bytes_with_lights(shot, &[])
}

/// Packs the frame uniform buffer for `shot` with `lights` (evaluating up to
/// [`MAX_POINT_LIGHTS`] point lights plus directional, hemisphere, and ambient fill).
#[must_use]
pub fn frame_uniform_bytes_with_lights(shot: &Shot, lights: &[SceneLight]) -> [u8; FRAME_BYTES] {
    frame_uniform_with_lights_from_parts(
        shot.camera.view_projection(),
        shot.camera.eye,
        shot.look.shading,
        shot.look.lighting_time,
        lights,
    )
}

struct PackedLights {
    dir: Vec3,
    dir_color: [f32; 3],
    hemi_sky: [f32; 3],
    hemi_ground: [f32; 3],
    ambient: [f32; 3],
    point_slots: [[f32; 8]; MAX_POINT_LIGHTS],
    point_count: usize,
    has_stage_lights: f32,
}

impl Default for PackedLights {
    fn default() -> Self {
        Self {
            dir: LIGHT.normalize(),
            dir_color: [0.75, 0.75, 0.75],
            hemi_sky: [0.55 * 0.40, 0.65 * 0.40, 0.85 * 0.40],
            hemi_ground: [0.25 * 0.40, 0.22 * 0.40, 0.18 * 0.40],
            ambient: [0.35, 0.35, 0.35],
            point_slots: [[0.0; 8]; MAX_POINT_LIGHTS],
            point_count: 0,
            has_stage_lights: 0.0,
        }
    }
}

fn pack_scene_lights(lighting_time: LightingTime, lights: &[SceneLight]) -> PackedLights {
    if lights.is_empty() {
        return PackedLights::default();
    }
    let night = matches!(lighting_time, LightingTime::Night);
    let mut out = PackedLights {
        dir_color: [0.0; 3],
        hemi_sky: [0.0; 3],
        hemi_ground: [0.0; 3],
        ambient: [0.0; 3],
        has_stage_lights: 1.0,
        ..PackedLights::default()
    };
    let mut dir_set = false;
    for light in lights {
        match *light {
            SceneLight::Directional {
                direction,
                day_color,
                night_color,
            } => {
                let chosen = if night { night_color } else { day_color };
                let n = Vec3::from(direction).normalize_or_zero();
                if !dir_set && n != Vec3::ZERO {
                    out.dir = n;
                    dir_set = true;
                }
                add_rgb(&mut out.dir_color, chosen);
            }
            SceneLight::Hemisphere {
                sky_day,
                ground_day,
                sky_night,
                ground_night,
            } => {
                add_rgb(&mut out.hemi_sky, if night { sky_night } else { sky_day });
                add_rgb(
                    &mut out.hemi_ground,
                    if night { ground_night } else { ground_day },
                );
            }
            SceneLight::Ambient {
                day_color,
                night_color,
            } => add_rgb(
                &mut out.ambient,
                if night { night_color } else { day_color },
            ),
            SceneLight::Point {
                position,
                day_color,
                night_color,
                start,
                end,
            } if out.point_count < MAX_POINT_LIGHTS => {
                let chosen = if night { night_color } else { day_color };
                out.point_slots[out.point_count] = [
                    position[0],
                    position[1],
                    position[2],
                    start,
                    chosen[0].max(0.0),
                    chosen[1].max(0.0),
                    chosen[2].max(0.0),
                    end,
                ];
                out.point_count += 1;
            }
            SceneLight::Point { .. } => {}
        }
    }
    out
}

fn add_rgb(dst: &mut [f32; 3], src: [f32; 3]) {
    for (d, s) in dst.iter_mut().zip(src) {
        *d += s.max(0.0);
    }
}

fn frame_uniform_with_lights_from_parts(
    view_projection: Mat4,
    camera_eye: Vec3,
    shading: Shading,
    lighting_time: LightingTime,
    lights: &[SceneLight],
) -> [u8; FRAME_BYTES] {
    let shading_flag = match shading {
        Shading::Lit => 0.0,
        Shading::Normals => 1.0,
        Shading::Unlit => 2.0,
        Shading::Shaded => 3.0,
    };
    let packed = pack_scene_lights(lighting_time, lights);
    let light: Vec4 = packed.dir.extend(shading_flag);
    let camera_pos: Vec4 = camera_eye.extend(packed.has_stage_lights);
    let dir_vec = Vec4::new(
        packed.dir_color[0],
        packed.dir_color[1],
        packed.dir_color[2],
        f32::from(u8::try_from(packed.point_count).unwrap_or(32)),
    );
    let hemi_sky_vec = Vec4::new(
        packed.hemi_sky[0],
        packed.hemi_sky[1],
        packed.hemi_sky[2],
        0.0,
    );
    let hemi_ground_vec = Vec4::new(
        packed.hemi_ground[0],
        packed.hemi_ground[1],
        packed.hemi_ground[2],
        0.0,
    );
    let ambient_vec = Vec4::new(packed.ambient[0], packed.ambient[1], packed.ambient[2], 0.0);
    let mut floats = [0.0_f32; FRAME_BYTES / 4];
    floats[0..16].copy_from_slice(&view_projection.to_cols_array());
    floats[16..20].copy_from_slice(&light.to_array());
    floats[20..24].copy_from_slice(&camera_pos.to_array());
    floats[24..28].copy_from_slice(&dir_vec.to_array());
    floats[28..32].copy_from_slice(&hemi_sky_vec.to_array());
    floats[32..36].copy_from_slice(&hemi_ground_vec.to_array());
    floats[36..40].copy_from_slice(&ambient_vec.to_array());
    floats[40..].copy_from_slice(packed.point_slots.as_flattened());
    bytemuck::cast(floats)
}

/// Which render pass stage emits a [`DrawStep`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawPass {
    /// Opaque and alpha-masked triangles.
    Opaque,
    /// Alpha-blended triangles drawn after opaque geometry.
    Blend,
    /// Wireframe edge lines.
    Edges,
}

impl DrawPass {
    /// Short name used in draw-list snapshots.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Opaque => "opaque",
            Self::Blend => "blend",
            Self::Edges => "edges",
        }
    }
}

/// One ordered indexed draw command with deduplicated pipeline, material and batch state changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawStep {
    /// Pass stage for this draw.
    pub pass: DrawPass,
    /// Pipeline active for this draw.
    pub pipeline: PipelineKey,
    /// `Some(key)` when the active pipeline changes before this draw.
    pub set_pipeline: Option<PipelineKey>,
    /// `Some(material)` when the active surface bind group changes before this draw.
    pub set_material: Option<usize>,
    /// `Some(batch)` when the active vertex/index buffers change before this draw.
    pub set_batch: Option<usize>,
    /// Material index in the uploaded scene.
    pub material: usize,
    /// Batch index in the uploaded scene.
    pub batch: usize,
    /// Base vertex added to each index.
    pub base_vertex: i32,
    /// First index in the active index buffer.
    pub first_index: u32,
    /// Number of indices drawn.
    pub index_count: u32,
}

/// Complete device-free draw plan for a single frame.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawList {
    /// Packed 96-byte frame uniform buffer.
    pub frame_uniform: [u8; FRAME_BYTES],
    /// Linear RGBA clear colour.
    pub background: [f64; 4],
    /// Surface shading mode.
    pub shading: Shading,
    /// Active shading tier.
    pub shading_tier: ShadingTier,
    /// Primitive fill mode.
    pub fill: Fill,
    /// Ordered draw steps with redundant state bindings eliminated.
    pub steps: Vec<DrawStep>,
}

impl DrawList {
    /// Builds the ordered draw list for `meshes` (`surface_count` materials, `batch_count`
    /// batches) viewed through `shot` using default lighting.
    #[must_use]
    pub fn build(
        meshes: &[MeshSlice],
        surface_count: usize,
        batch_count: usize,
        shot: &Shot,
    ) -> Self {
        Self::build_with_lights(meshes, surface_count, batch_count, shot, &[])
    }

    /// Builds the ordered draw list for `meshes` (`surface_count` materials, `batch_count`
    /// batches) viewed through `shot` with `lights`.
    #[must_use]
    pub fn build_with_lights(
        meshes: &[MeshSlice],
        surface_count: usize,
        batch_count: usize,
        shot: &Shot,
        lights: &[SceneLight],
    ) -> Self {
        let passes: &[DrawPass] = match shot.look.fill {
            Fill::Faces => &[DrawPass::Opaque, DrawPass::Blend],
            Fill::Edges => &[DrawPass::Edges],
        };
        let mut steps = Vec::new();
        let mut current_pipeline = None;
        let mut current_material = None;
        let mut current_batch = None;

        let eye = shot.camera.eye;
        for &pass in passes {
            let candidates = collect_pass_candidates(
                pass,
                meshes,
                surface_count,
                batch_count,
                shot.look.proxies,
                shot.look.double_sided_override,
                shot.look.shading_tier,
                eye,
            );
            for (mesh, pipeline, first_index, index_count) in candidates {
                let set_pipeline = if current_pipeline == Some(pipeline) {
                    None
                } else {
                    current_pipeline = Some(pipeline);
                    Some(pipeline)
                };
                let set_material = if current_material == Some(mesh.material) {
                    None
                } else {
                    current_material = Some(mesh.material);
                    Some(mesh.material)
                };
                let set_batch = if current_batch == Some(mesh.batch) {
                    None
                } else {
                    current_batch = Some(mesh.batch);
                    Some(mesh.batch)
                };
                steps.push(DrawStep {
                    pass,
                    pipeline,
                    set_pipeline,
                    set_material,
                    set_batch,
                    material: mesh.material,
                    batch: mesh.batch,
                    base_vertex: mesh.base_vertex,
                    first_index,
                    index_count,
                });
            }
        }

        Self {
            frame_uniform: frame_uniform_bytes_with_lights(shot, lights),
            background: shot.background,
            shading: shot.look.shading,
            shading_tier: shot.look.shading_tier,
            fill: shot.look.fill,
            steps,
        }
    }

    /// Builds a deterministic human-readable snapshot of the frame configuration and draw steps.
    #[must_use]
    pub fn snapshot(&self) -> String {
        let shading = self.shading.as_str();
        let fill = match self.fill {
            Fill::Faces => "faces",
            Fill::Edges => "edges",
        };
        let [r, g, b, a] = self.background;
        let mut out = format!(
            "frame shading={shading} fill={fill} bg=[{r:.3},{g:.3},{b:.3},{a:.3}] steps={}\n",
            self.steps.len()
        );
        for (idx, step) in self.steps.iter().enumerate() {
            let _ = write!(
                out,
                "  #{idx} pass={} pipe={}",
                step.pass.label(),
                step.pipeline.label()
            );
            if let Some(p) = step.set_pipeline {
                let _ = write!(out, " +pipe({})", p.label());
            }
            if let Some(m) = step.set_material {
                let _ = write!(out, " +mat({m})");
            }
            if let Some(b) = step.set_batch {
                let _ = write!(out, " +batch({b})");
            }
            let end = step.first_index.saturating_add(step.index_count);
            let _ = writeln!(
                out,
                " draw({}..{}, base={})",
                step.first_index, end, step.base_vertex
            );
        }
        out
    }
}

/// Whether `mesh` is visible under `proxies`: standard materials draw normally;
/// helpers/proxies/collision/debug draw only when `ShadowProxies::Show` is enabled, while
/// deferred/post-process passes are always skipped in forward viewport passes.
#[must_use]
pub(crate) const fn role_visible(mesh: &MeshSlice, proxies: ShadowProxies) -> bool {
    if matches!(mesh.role, MaterialRole::DeferredPass) {
        return false;
    }
    match proxies {
        ShadowProxies::Hide => !mesh.is_helper && !mesh.role.is_helper(),
        ShadowProxies::Show => true,
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "pass collection filters meshes by visibility, overrides, shading tier, and camera depth"
)]
fn collect_pass_candidates(
    pass: DrawPass,
    meshes: &[MeshSlice],
    surface_count: usize,
    batch_count: usize,
    proxies: ShadowProxies,
    double_sided_override: bool,
    shading_tier: ShadingTier,
    eye: Vec3,
) -> Vec<(&MeshSlice, PipelineKey, u32, u32)> {
    let mut candidates: Vec<(usize, &MeshSlice, PipelineKey, u32, u32)> = Vec::new();
    for (idx, mesh) in meshes.iter().enumerate() {
        if mesh.material >= surface_count || mesh.batch >= batch_count {
            continue;
        }
        if !role_visible(mesh, proxies) {
            continue;
        }
        let (pipeline, first_index, index_count) = match pass {
            DrawPass::Opaque if mesh.is_blended() => continue,
            DrawPass::Blend if !mesh.is_blended() => continue,
            DrawPass::Opaque | DrawPass::Blend => (
                mesh.pipeline_key_for_tier(double_sided_override, shading_tier),
                mesh.first_index,
                mesh.triangle_indices,
            ),
            DrawPass::Edges => (PipelineKey::EDGES, mesh.edge_first, mesh.edge_indices),
        };
        if index_count > 0 {
            candidates.push((idx, mesh, pipeline, first_index, index_count));
        }
    }
    match pass {
        DrawPass::Opaque => {
            candidates.sort_by_key(|(idx, _, pipeline, _, _)| (!pipeline.depth.write, *idx));
        }
        DrawPass::Blend => {
            candidates.sort_by(|(idx_a, mesh_a, _, _, _), (idx_b, mesh_b, _, _, _)| {
                let dist_a = Vec3::from(mesh_a.center).distance_squared(eye);
                let dist_b = Vec3::from(mesh_b.center).distance_squared(eye);
                dist_b.total_cmp(&dist_a).then_with(|| idx_a.cmp(idx_b))
            });
        }
        DrawPass::Edges => {}
    }
    candidates
        .into_iter()
        .map(|(_, mesh, pipeline, first_index, index_count)| {
            (mesh, pipeline, first_index, index_count)
        })
        .collect()
}
