//! Pure shader-technique, blend-state, depth-state, and extended-material descriptors.

use super::Texture;

/// High-level shader technique family for viewport pipeline dispatch and grouping.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TechniqueFamily {
    /// Technique name is absent or unrecognized.
    #[default]
    Unknown,
    /// Character, NPC, armor, monster, skin subsurface, soft-body, tattoo, and adhesion shaders.
    Character,
    /// Stage, terrain, water, foliage, sky, mirror, and mirage shaders.
    Stage,
    /// VFX, particles, light shafts, and procedural/additive blend shaders.
    Vfx,
    /// Deferred lighting, shadow cast/receive, post-filters, velocity, occlusion, and fog shaders.
    Deferred,
    /// 2D GUI, browser font, and 2D primitive overlay shaders.
    Gui,
    /// Debug, dummy, null, picker, outline, and collision shaders.
    Debug,
}

impl TechniqueFamily {
    /// Classifies an MFX technique name into its [`TechniqueFamily`].
    #[must_use]
    pub fn classify(name: &str) -> Self {
        TechniqueKind::of(name).family()
    }
}

/// Specific MFX technique classification preserved alongside the raw technique name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TechniqueKind {
    /// Technique name is absent or unrecognized.
    #[default]
    Unknown,
    /// Standard character/object PBR/Blinn-Phong (`TMaterialStd*`).
    Standard,
    /// Skin/organic subsurface scattering (`TMaterialSSS`).
    SubsurfaceScattering,
    /// Character tattoo/decal overlay (`TTattoo`).
    Tattoo,
    /// Cloth/soft-body simulation (`TSoftBody`).
    SoftBody,
    /// Surface adhesion overlay (`TAdhesion`).
    Adhesion,
    /// Stage object/scenery standard (`TDDMaterialStdEstObj`, `TDDMaterialStdEstScr`).
    StageStandard,
    /// Stage VFX mesh (`TDDMaterialStdEstVfx`).
    StageVfx,
    /// Multi-layer vertex-alpha terrain blending (`TDDMaterialStdScrVtxAlpBld`).
    TerrainVertexAlphaBlend,
    /// Water surface and depth-fade (`TWater`, `TDDMaterial*Water*`, `TSimWaterSimpleTex`).
    Water,
    /// Foliage/grass wind and cutout (`TGrass`, `TGrassOutsourceing`, `TGrassDummy`).
    Grass,
    /// Grass shadow proxy (`TGrassShadowDummy`).
    GrassShadowDummy,
    /// Sky dome (`TSky`).
    Sky,
    /// Planar mirror reflection (`TMirror`).
    Mirror,
    /// Refraction/heat mirage (`TMirage`).
    Mirage,
    /// Particle billboard/mesh (`TGPUParticle`, `TInfParticle`).
    Particle,
    /// 3D VFX primitive (`TPrimitive`).
    VfxPrimitive,
    /// Volumetric light shaft (`TLightShaft`).
    LightShaft,
    /// Multi-texture blend pass (`TTextureBlend`).
    TextureBlend,
    /// Procedural texture generation (`TProceduralTexture`).
    ProceduralTexture,
    /// Deferred lighting pass (`TDeferredLighting`).
    DeferredLighting,
    /// Shadow caster pass (`TShadowCast`, `TReflectiveShadowMap`).
    ShadowCast,
    /// Shadow receiver pass (`TShadowReceive`).
    ShadowReceive,
    /// Ambient shadow pass (`TAmbientShadow`).
    AmbientShadow,
    /// Screen-space post-processing filter (`TBloomFilter`, `TAntialiasing`, etc.).
    PostFilter,
    /// Hardware occlusion query proxy (`TOcclusionQuery`).
    OcclusionQuery,
    /// Motion-vector velocity pass (`TMaterialVelocity*`).
    Velocity,
    /// Model/distance fog pass (`TModelFog`).
    ModelFog,
    /// 2D GUI element (`TGUI`).
    Gui,
    /// Browser font rendering (`TBrowserFont`).
    Font,
    /// 2D overlay primitive (`TPrimitive2D`).
    GuiPrimitive,
    /// Dummy/picker helper (`TDummy`, `TMaterialDummy*`).
    Dummy,
    /// Null material (`TMaterialNull`).
    Null,
    /// Flat constant colour (`TMaterialConstant`).
    Constant,
    /// Silhouette outline (`TMaterialOutline`).
    Outline,
    /// Collision mesh material (`TCollision`).
    Collision,
    /// Debug/developer helper (`TMaterialDebug`, `TDevelop`, `TBuilder`, `TSystem`).
    Debug,
}

impl TechniqueKind {
    /// Classifies an MFX technique name into its [`TechniqueKind`].
    #[must_use]
    pub fn of(name: &str) -> Self {
        match name {
            "TMaterialStd"
            | "TMaterialStdEst"
            | "TMaterialStdCld"
            | "TMaterialStdDM"
            | "TMaterialStdPH"
            | "TMaterialStdPN"
            | "TMaterialStdCafeTes" => Self::Standard,
            "TMaterialSSS" => Self::SubsurfaceScattering,
            "TTattoo" => Self::Tattoo,
            "TSoftBody" => Self::SoftBody,
            "TAdhesion" => Self::Adhesion,
            "TDDMaterialStdEstObj" | "TDDMaterialStdEstScr" => Self::StageStandard,
            "TDDMaterialStdEstVfx" => Self::StageVfx,
            "TDDMaterialStdScrVtxAlpBld" => Self::TerrainVertexAlphaBlend,
            "TDDMaterialStdEstScrWater"
            | "TDDMaterialWaterDepth"
            | "TWater"
            | "TSimWaterSimpleTex" => Self::Water,
            "TGrass" | "TGrassDummy" | "TGrassOutsourceing" => Self::Grass,
            "TGrassShadowDummy" => Self::GrassShadowDummy,
            "TSky" => Self::Sky,
            "TMirror" => Self::Mirror,
            "TMirage" => Self::Mirage,
            "TGPUParticle" | "TInfParticle" => Self::Particle,
            "TPrimitive" => Self::VfxPrimitive,
            "TLightShaft" => Self::LightShaft,
            "TTextureBlend" => Self::TextureBlend,
            "TProceduralTexture" => Self::ProceduralTexture,
            "TDeferredLighting" => Self::DeferredLighting,
            "TReflectiveShadowMap" | "TShadowCast" => Self::ShadowCast,
            "TShadowReceive" => Self::ShadowReceive,
            "TAmbientShadow" => Self::AmbientShadow,
            "TAntialiasing" | "TBloomFilter" | "TFilter" | "TGSDOFFilter" | "TImagePlaneFilter"
            | "TLogAverage" | "TRadialBlurFilter" | "TTVNoiseFilter" | "TTangentFilter"
            | "TVarianceFilter" | "TCubeMapFilter" | "TAppCubeMapFilter" | "TDualParaboloid"
            | "TReCalcNormal" => Self::PostFilter,
            "TOcclusionQuery" => Self::OcclusionQuery,
            "TModelFog" => Self::ModelFog,
            "TGUI" => Self::Gui,
            "TBrowserFont" => Self::Font,
            "TPrimitive2D" => Self::GuiPrimitive,
            "TDummy" | "TMaterialDummy" | "TMaterialDummyEdge" | "TMaterialDummyPicker" => {
                Self::Dummy
            }
            "TMaterialNull" => Self::Null,
            "TMaterialConstant" => Self::Constant,
            "TMaterialOutline" => Self::Outline,
            "TCollision" => Self::Collision,
            "TMaterialDebug" | "TDevelop" | "TBuilder" | "TSystem" => Self::Debug,
            other if other.starts_with("TMaterialVelocity") => Self::Velocity,
            _ => Self::Unknown,
        }
    }

    /// Returns the high-level [`TechniqueFamily`] for `self`.
    #[must_use]
    pub const fn family(self) -> TechniqueFamily {
        match self {
            Self::Unknown => TechniqueFamily::Unknown,
            Self::Standard
            | Self::SubsurfaceScattering
            | Self::Tattoo
            | Self::SoftBody
            | Self::Adhesion => TechniqueFamily::Character,
            Self::StageStandard
            | Self::StageVfx
            | Self::TerrainVertexAlphaBlend
            | Self::Water
            | Self::Grass
            | Self::GrassShadowDummy
            | Self::Sky
            | Self::Mirror
            | Self::Mirage => TechniqueFamily::Stage,
            Self::Particle
            | Self::VfxPrimitive
            | Self::LightShaft
            | Self::TextureBlend
            | Self::ProceduralTexture => TechniqueFamily::Vfx,
            Self::DeferredLighting
            | Self::ShadowCast
            | Self::ShadowReceive
            | Self::AmbientShadow
            | Self::PostFilter
            | Self::OcclusionQuery
            | Self::Velocity
            | Self::ModelFog => TechniqueFamily::Deferred,
            Self::Gui | Self::Font | Self::GuiPrimitive => TechniqueFamily::Gui,
            Self::Dummy
            | Self::Null
            | Self::Constant
            | Self::Outline
            | Self::Collision
            | Self::Debug => TechniqueFamily::Debug,
        }
    }
}

/// Hardware blend factor (`nDraw::BLEND_DESC`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlendFactor {
    Zero,
    One,
    SrcColor,
    OneMinusSrcColor,
    SrcAlpha,
    OneMinusSrcAlpha,
    DestAlpha,
    OneMinusDestAlpha,
    DestColor,
    OneMinusDestColor,
    SrcAlphaSaturate,
    ConstantColor,
    OneMinusConstantColor,
    Other(u8),
}

impl BlendFactor {
    /// Parses a serialized blend factor name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "Zero" => Self::Zero,
            "One" => Self::One,
            "SrcColor" => Self::SrcColor,
            "OneMinusSrcColor" => Self::OneMinusSrcColor,
            "SrcAlpha" => Self::SrcAlpha,
            "OneMinusSrcAlpha" => Self::OneMinusSrcAlpha,
            "DestAlpha" => Self::DestAlpha,
            "OneMinusDestAlpha" => Self::OneMinusDestAlpha,
            "DestColor" => Self::DestColor,
            "OneMinusDestColor" => Self::OneMinusDestColor,
            "SrcAlphaSaturate" => Self::SrcAlphaSaturate,
            "ConstantColor" => Self::ConstantColor,
            "OneMinusConstantColor" => Self::OneMinusConstantColor,
            _ => return None,
        })
    }
}

/// Hardware blend operation (`nDraw::BLEND_DESC`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlendOp {
    Add,
    Subtract,
    ReverseSubtract,
    Min,
    Max,
    Other(u8),
}

impl BlendOp {
    /// Parses a serialized blend operation name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "Add" => Self::Add,
            "Subtract" => Self::Subtract,
            "ReverseSubtract" => Self::ReverseSubtract,
            "Min" => Self::Min,
            "Max" => Self::Max,
            _ => return None,
        })
    }
}

/// One blend equation (`src * source op dest * destination`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BlendEquation {
    pub src: BlendFactor,
    pub dest: BlendFactor,
    pub op: BlendOp,
}

/// Resolved pipeline blend mode for a material.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BlendMode {
    /// Opaque replacement (`One`, `Zero`, `Add` or blending disabled).
    #[default]
    Opaque,
    /// Alpha-tested cutout (`alphaMode == MASK`).
    Mask,
    /// Standard over-blending (`SrcAlpha`, `OneMinusSrcAlpha`, `Add`).
    AlphaBlend,
    /// Additive glow/trail blending (`SrcAlpha`/`One`, `One`, `Add`).
    Additive,
    /// Premultiplied alpha blending (`One`, `OneMinusSrcAlpha`, `Add`).
    PremultipliedAlpha,
    /// Subtractive / reverse-subtractive blending.
    Subtract,
    /// Non-standard blend equation (raw details in [`super::Material::blend_equation`]).
    Custom,
}

impl BlendMode {
    /// Classifies a hardware [`BlendEquation`] into [`BlendMode`].
    #[must_use]
    pub const fn from_equation(eq: BlendEquation) -> Self {
        match (eq.src, eq.dest, eq.op) {
            (BlendFactor::One, BlendFactor::Zero, BlendOp::Add) => Self::Opaque,
            (BlendFactor::SrcAlpha, BlendFactor::OneMinusSrcAlpha, BlendOp::Add) => {
                Self::AlphaBlend
            }
            (BlendFactor::SrcAlpha | BlendFactor::One, BlendFactor::One, BlendOp::Add) => {
                Self::Additive
            }
            (BlendFactor::One, BlendFactor::OneMinusSrcAlpha, BlendOp::Add) => {
                Self::PremultipliedAlpha
            }
            (_, _, BlendOp::Subtract | BlendOp::ReverseSubtract) => Self::Subtract,
            _ => Self::Custom,
        }
    }
}

/// Functional role of a material in the scene, governing default visibility and proxy filtering.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MaterialRole {
    /// Normal visible surface material.
    #[default]
    Standard,
    /// Null, dummy, zero-alpha, or non-color-writing helper material.
    Helper,
    /// Shadow caster / shadow proxy geometry.
    ShadowProxy,
    /// Hardware occlusion query volume.
    OcclusionProxy,
    /// Deferred lighting, velocity, or screen-space post-process pass material.
    DeferredPass,
    /// Collision mesh geometry.
    Collision,
    /// Developer/editor debug overlay.
    DebugOverlay,
}

impl MaterialRole {
    /// Whether this role represents a non-standard helper/proxy hidden by default.
    #[must_use]
    pub const fn is_helper(self) -> bool {
        !matches!(self, Self::Standard)
    }
}

/// Water shading parameters extracted from stage/water material constants.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterParams {
    /// Base water tint color (linear RGBA).
    pub tint: [f32; 4],
    /// Depth-fade distance scale.
    pub depth_fade: f32,
    /// Fresnel exponent or intensity.
    pub fresnel_power: f32,
    /// UV scroll rates `(u0, v0, u1, v1)`.
    pub uv_scroll: [f32; 4],
}

impl Default for WaterParams {
    fn default() -> Self {
        Self {
            tint: [0.2, 0.5, 0.65, 0.85],
            depth_fade: 1.0,
            fresnel_power: 3.0,
            uv_scroll: [0.0; 4],
        }
    }
}

/// Specialized extended material surface mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ExtendedSurfaceKind {
    /// Standard surface shading.
    #[default]
    Standard,
    /// Vertex-alpha multi-layer terrain blending (`TDDMaterialStdScrVtxAlpBld`).
    VertexAlphaBlend,
    /// Foliage / grass technique (`TGrass*`).
    Foliage,
    /// Tattoo overlay technique (`TTattoo`).
    Tattoo,
}

/// Extended shader parameters and secondary texture slots for terrain splatting, detail/status
/// layers, skin subsurface scattering, foliage, tattoo overlays, and water.
#[derive(Clone, Debug, PartialEq)]
pub struct ExtendedMaterialParams {
    /// Detail or secondary albedo texture (`tDDMaterialAlbedoMapEx` or `tAlbedoMap2`).
    pub albedo_ex_texture: Option<Texture>,
    /// Detail or secondary normal texture (`tDDMaterialNormalMapEx` or `tNormalMap2`).
    pub normal_ex_texture: Option<Texture>,
    /// Albedo blend/tattoo/mask map (`tAlbedoBlendMap`).
    pub albedo_blend_texture: Option<Texture>,
    /// Baked stage lightmap texture (`tLightMap`).
    pub lightmap_texture: Option<Texture>,
    /// Tint/albedo multiplier (`$Globals.fAlbedoColor`, `$Globals.fAlbedoBlendColor`, or
    /// `CBBurnCommon.fBBlendMapColor`).
    pub tint_color: [f32; 4],
    /// `CBDDMaterialParam.fDDMaterialFactor` blend weights (`[x, y, z, w]`).
    pub dd_material_factor: [f32; 4],
    /// UV scale for detail/status texture sampling.
    pub dd_material_uv_scale: [f32; 2],
    /// UV offset for detail/status texture sampling.
    pub dd_material_uv_offset: [f32; 2],
    /// Subsurface scattering wrap/weight (`$Globals.fSSSFactor` / `CBMaterial.fSSSFactor`).
    pub sss_factor: f32,
    /// Subsurface scattering tint color (`$Globals.fSSSColor` / `CBMaterial.fSSSColor`).
    pub sss_color: [f32; 3],
    /// Alpha-to-coverage enabled on hardware blend state (`BLEND_DESC::atc_enable`).
    pub alpha_to_coverage: bool,
    /// Specialized extended surface mode (terrain vertex-alpha blend, foliage, or tattoo).
    pub surface_kind: ExtendedSurfaceKind,
    /// Water parameters when the material uses a water technique.
    pub water: Option<WaterParams>,
}

impl Default for ExtendedMaterialParams {
    fn default() -> Self {
        Self {
            albedo_ex_texture: None,
            normal_ex_texture: None,
            albedo_blend_texture: None,
            lightmap_texture: None,
            tint_color: [1.0; 4],
            dd_material_factor: [0.0; 4],
            dd_material_uv_scale: [1.0, 1.0],
            dd_material_uv_offset: [0.0, 0.0],
            sss_factor: 0.0,
            sss_color: [0.0; 3],
            alpha_to_coverage: false,
            surface_kind: ExtendedSurfaceKind::Standard,
            water: None,
        }
    }
}
