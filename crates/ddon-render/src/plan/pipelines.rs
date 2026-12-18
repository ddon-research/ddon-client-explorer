//! Pure pipeline descriptors and deterministic MFX technique-to-shader mapping.

use crate::scene::{Alpha, BlendMode, DepthState, Material, MaterialRole, TechniqueKind};

/// Hardware face culling mode derived from material double-sided and foliage state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CullMode {
    /// Cull back-facing triangles (CCW front faces).
    Back,
    /// Disable face culling (draw both front and back faces).
    None,
}

/// WGSL shader family entry point selected for a [`Material`]'s [`TechniqueKind`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TechniqueShaderKind {
    /// Standard Blinn-Phong / PBR character, armor, and stage shading (`fs_main`).
    #[default]
    Standard,
    /// Skin and organic subsurface wrap lighting (`TMaterialSSS`, `fs_skin_sss`).
    SkinSss,
    /// Character tattoo / detail decal overlay (`TTattoo`, `fs_tattoo`).
    Tattoo,
    /// Multi-layer vertex-alpha terrain blending (`TDDMaterialStdScrVtxAlpBld`, `fs_terrain_blend`).
    TerrainBlend,
    /// Two-sided alpha-cutout foliage with wrap translucency (`TGrass*`, `fs_foliage`).
    Foliage,
    /// Fresnel + water tint / wave normal modulation (`TWater`, `TDDMaterial*Water*`, `fs_water`).
    Water,
    /// Unlit sky dome shading without directional key-light darkening (`TSky`, `fs_sky`).
    Sky,
    /// Unlit/emissive VFX particles, primitives, light shafts, and texture blends (`fs_vfx`).
    Vfx,
    /// Clean 2D GUI, font, and primitive overlay compositing (`fs_gui`).
    Gui,
    /// Flat constant/debug/outline surface shading (`fs_debug_constant`).
    DebugConstant,
    /// Wireframe triangle edge lines (`fs_edge`).
    Edges,
}

impl TechniqueShaderKind {
    /// Maps any [`TechniqueKind`] (covering all 70 MFX techniques) to its shader family.
    #[must_use]
    pub const fn of(kind: TechniqueKind) -> Self {
        match kind {
            TechniqueKind::Unknown
            | TechniqueKind::Standard
            | TechniqueKind::SoftBody
            | TechniqueKind::Adhesion
            | TechniqueKind::StageStandard
            | TechniqueKind::GrassShadowDummy
            | TechniqueKind::Mirror
            | TechniqueKind::Mirage
            | TechniqueKind::DeferredLighting
            | TechniqueKind::ShadowCast
            | TechniqueKind::ShadowReceive
            | TechniqueKind::AmbientShadow
            | TechniqueKind::PostFilter
            | TechniqueKind::OcclusionQuery
            | TechniqueKind::Velocity => Self::Standard,
            TechniqueKind::SubsurfaceScattering => Self::SkinSss,
            TechniqueKind::Tattoo => Self::Tattoo,
            TechniqueKind::TerrainVertexAlphaBlend => Self::TerrainBlend,
            TechniqueKind::Grass => Self::Foliage,
            TechniqueKind::Water => Self::Water,
            TechniqueKind::Sky => Self::Sky,
            TechniqueKind::StageVfx
            | TechniqueKind::Particle
            | TechniqueKind::VfxPrimitive
            | TechniqueKind::LightShaft
            | TechniqueKind::TextureBlend
            | TechniqueKind::ProceduralTexture
            | TechniqueKind::ModelFog => Self::Vfx,
            TechniqueKind::Gui | TechniqueKind::Font | TechniqueKind::GuiPrimitive => Self::Gui,
            TechniqueKind::Dummy
            | TechniqueKind::Null
            | TechniqueKind::Constant
            | TechniqueKind::Outline
            | TechniqueKind::Collision
            | TechniqueKind::Debug => Self::DebugConstant,
        }
    }

    /// WGSL fragment entry-point symbol for this technique family.
    #[must_use]
    pub const fn fragment_entry(self) -> &'static str {
        match self {
            Self::Standard => "fs_main",
            Self::SkinSss => "fs_skin_sss",
            Self::Tattoo => "fs_tattoo",
            Self::TerrainBlend => "fs_terrain_blend",
            Self::Foliage => "fs_foliage",
            Self::Water => "fs_water",
            Self::Sky => "fs_sky",
            Self::Vfx => "fs_vfx",
            Self::Gui => "fs_gui",
            Self::DebugConstant => "fs_debug_constant",
            Self::Edges => "fs_edge",
        }
    }
}

/// Complete pure render-pipeline key cached on the GPU renderer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PipelineKey {
    /// Hardware color blend equation.
    pub blend: BlendMode,
    /// Depth buffer comparison and write enables.
    pub depth: DepthState,
    /// Triangle face culling mode.
    pub cull_mode: CullMode,
    /// Multisample alpha-to-coverage enabled (`BLEND_DESC::atc_enable`).
    pub alpha_to_coverage: bool,
    /// Technique-family WGSL shader entry point (or wireframe edges).
    pub technique_shader: TechniqueShaderKind,
}

impl PipelineKey {
    /// Wireframe triangle-edge pipeline key.
    pub const EDGES: Self = Self {
        blend: BlendMode::Opaque,
        depth: DepthState {
            test: true,
            write: true,
        },
        cull_mode: CullMode::None,
        alpha_to_coverage: false,
        technique_shader: TechniqueShaderKind::Edges,
    };

    /// Standard face pipeline key for `blend` and `double_sided`.
    #[must_use]
    pub const fn faces(blend: bool, double_sided: bool) -> Self {
        Self {
            blend: if blend {
                BlendMode::AlphaBlend
            } else {
                BlendMode::Opaque
            },
            depth: DepthState {
                test: true,
                write: !blend,
            },
            cull_mode: if double_sided {
                CullMode::None
            } else {
                CullMode::Back
            },
            alpha_to_coverage: false,
            technique_shader: TechniqueShaderKind::Standard,
        }
    }

    /// Resolves the effective [`BlendMode`] for `material`, honoring explicit non-opaque blend
    /// equations and falling back to glTF `alpha` when `material.blend_mode` is `Opaque`.
    #[must_use]
    pub const fn resolve_blend(material: &Material) -> BlendMode {
        match material.blend_mode {
            BlendMode::Opaque => match material.alpha {
                Alpha::Opaque => BlendMode::Opaque,
                Alpha::Mask(_) => BlendMode::Mask,
                Alpha::Blend => BlendMode::AlphaBlend,
            },
            explicit => explicit,
        }
    }

    /// Resolves the effective [`MaterialRole`], falling back to [`TechniqueKind`] when
    /// `material.role` was left at [`MaterialRole::Standard`].
    #[must_use]
    pub const fn resolve_role(material: &Material) -> MaterialRole {
        if !matches!(material.role, MaterialRole::Standard) {
            return material.role;
        }
        match material.technique_kind {
            TechniqueKind::Null | TechniqueKind::Dummy => MaterialRole::Helper,
            TechniqueKind::OcclusionQuery => MaterialRole::OcclusionProxy,
            TechniqueKind::ShadowCast | TechniqueKind::GrassShadowDummy => {
                MaterialRole::ShadowProxy
            }
            TechniqueKind::Collision => MaterialRole::Collision,
            TechniqueKind::DeferredLighting
            | TechniqueKind::ShadowReceive
            | TechniqueKind::AmbientShadow
            | TechniqueKind::PostFilter
            | TechniqueKind::Velocity => MaterialRole::DeferredPass,
            TechniqueKind::Debug => MaterialRole::DebugOverlay,
            _ => MaterialRole::Standard,
        }
    }

    /// Whether `blend` draws in the deferred transparent/additive pass after opaque geometry.
    #[must_use]
    pub const fn is_transparent_blend(blend: BlendMode) -> bool {
        !matches!(blend, BlendMode::Opaque | BlendMode::Mask)
    }

    /// Derives the deterministic [`PipelineKey`] for `material` with optional
    /// `double_sided_override`.
    #[must_use]
    pub const fn from_material(material: &Material, double_sided_override: bool) -> Self {
        let resolved = Self::resolve_blend(material);
        // Hardware-wise, `Mask` and `Opaque` share `BlendState::REPLACE`; alpha-cutoff lives in
        // the `Surface` uniform so opaque and masked primitives share one pipeline.
        let blend = match resolved {
            BlendMode::Mask => BlendMode::Opaque,
            other => other,
        };
        let technique_shader = TechniqueShaderKind::of(material.technique_kind);
        let transparent = Self::is_transparent_blend(blend);
        let depth_write = material.depth.write && !transparent;
        let two_sided = material.double_sided
            || double_sided_override
            || matches!(technique_shader, TechniqueShaderKind::Foliage);
        Self {
            blend,
            depth: DepthState {
                test: material.depth.test,
                write: depth_write,
            },
            cull_mode: if two_sided {
                CullMode::None
            } else {
                CullMode::Back
            },
            alpha_to_coverage: material.extended.alpha_to_coverage,
            technique_shader,
        }
    }

    /// Slot in `[0..4)` for standard single/double opaque/blended face pipelines; `None` for
    /// edges or specialized states.
    #[must_use]
    pub const fn face_index(self) -> Option<usize> {
        if !matches!(self.technique_shader, TechniqueShaderKind::Standard)
            || !self.depth.test
            || self.alpha_to_coverage
        {
            return None;
        }
        match (self.blend, self.depth.write, self.cull_mode) {
            (BlendMode::Opaque | BlendMode::Mask, true, CullMode::Back) => Some(0),
            (BlendMode::Opaque | BlendMode::Mask, true, CullMode::None) => Some(1),
            (BlendMode::AlphaBlend, false, CullMode::Back) => Some(2),
            (BlendMode::AlphaBlend, false, CullMode::None) => Some(3),
            _ => None,
        }
    }

    /// Whether this pipeline draws in a blended/transparent mode.
    #[must_use]
    pub const fn is_blended(self) -> bool {
        !self.is_edges() && Self::is_transparent_blend(self.blend)
    }

    /// Whether this pipeline disables back-face culling.
    #[must_use]
    pub const fn is_double_sided(self) -> bool {
        matches!(self.cull_mode, CullMode::None)
    }

    /// Whether this pipeline draws wireframe triangle edges.
    #[must_use]
    pub const fn is_edges(self) -> bool {
        matches!(self.technique_shader, TechniqueShaderKind::Edges)
    }

    /// Short name used in draw-list snapshots.
    #[must_use]
    pub const fn label(self) -> &'static str {
        if self.is_edges() {
            return "edges";
        }
        if matches!(self.technique_shader, TechniqueShaderKind::Standard)
            && self.depth.test
            && !self.alpha_to_coverage
        {
            match (self.blend, self.depth.write, self.cull_mode) {
                (BlendMode::Opaque | BlendMode::Mask, true, CullMode::Back) => {
                    return "opaque-single";
                }
                (BlendMode::Opaque | BlendMode::Mask, true, CullMode::None) => {
                    return "opaque-double";
                }
                (BlendMode::AlphaBlend, false, CullMode::Back) => return "blended-single",
                (BlendMode::AlphaBlend, false, CullMode::None) => return "blended-double",
                _ => {}
            }
        }
        match self.blend {
            BlendMode::Opaque => "opaque-tech",
            BlendMode::Mask => "mask-tech",
            BlendMode::AlphaBlend => "alpha-tech",
            BlendMode::Additive => "additive-tech",
            BlendMode::PremultipliedAlpha => "premul-tech",
            BlendMode::Subtract => "subtract-tech",
            BlendMode::Custom => "custom-tech",
        }
    }
}
