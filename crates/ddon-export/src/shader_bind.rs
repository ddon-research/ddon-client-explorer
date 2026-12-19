//! Pure `.mfx` + `.spkg` shader resolution, constant/matrix register extraction, sampler
//! slot mapping, and forward-pass compatibility analysis.

mod attach;
mod constants;
mod playout;
mod uniforms;

pub use attach::{
    MaterialTextureSlots, OrderedMaterialMeta, UnresolvedMaterialBinding,
    collect_material_texture_formats, collect_ordered_materials, collect_slot_images,
    effective_skin_weights, find_material_by_name, probe_spkg_binding,
    probe_spkg_binding_with_textures, resolve_gltf_material_binding,
    spkg_texture_format_from_header,
};

use crate::shader::{ShaderError, translate};
use constants::extract_constants_and_samplers;
use ddon_client::Text;
use ddon_client::material::{
    EffectNames, MaterialClass, MaterialInfo, NamedMaterial, StateKind, TextureRef,
};
use ddon_client::shader::{Effect, HANDLE_ID_SHIFT, ObjectHandle, Pass, TECHNIQUE, object_id};
use ddon_client::shader_package::key::{
    AlphaTest, AmbientMask, ColorSpace, Dissolve, DrawState, Fog, Instancing, Lambert, Lighting,
    Placement, States, TextureUsage, request_words, shader_id, texture_crc,
};
use ddon_client::shader_package::program::{ProgramError, Stage, read_token_stream};
use ddon_client::shader_package::sm3::{self, Instruction, opcode, register_type};
use ddon_client::shader_package::{Package, Shader as PackageShader, ShaderPackage};
use playout::{PlayoutTable, scan_vs_declarations};
pub use playout::{SpkgChannelTransform, SpkgVertexChannel, SpkgVertexLayout, SpkgVertexSlot};
use std::collections::BTreeMap;
use std::sync::Arc;
use thiserror::Error;
pub use uniforms::{
    SpkgEngineSlot, SpkgEngineUniformSlots, SpkgOutputEncode, SpkgSamplerRole, SpkgStageSlot,
};

/// Selects a technique inside an [`Effect`] either by name or by material DTI / object hash.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TechniqueSelector<'a> {
    /// Exact MFX technique name, such as `"TMaterialStd"` or `"TDDMaterialStdEstObj"`.
    Name(&'a str),
    /// Material class DTI id (resolved via [`EffectNames`]) or technique object hash.
    Hash(u32),
}

/// Texture format and usage hint used to compute `sShader2::calcShaderID` texture CRCs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpkgTextureFormat {
    /// `rTexture` format index.
    pub format: u8,
    /// Texture usage (`DEFAULT` vs `RENDER_TARGET`).
    pub usage: TextureUsage,
}

pub use ddon_render_api::{
    MatrixRegisterSlots as SpkgMatrixSlots, MatrixRows as SpkgMatrixRows,
    NativePassKind as SpkgPassKind, VertexAttr as SpkgVertexAttr,
    VertexAttrKind as SpkgVertexAttrKind,
};

/// Texture dimension declared for a DX9 sampler `s#`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpkgTextureDimension {
    /// 1D texture (`texture_1d`).
    D1,
    /// 2D texture (`texture_2d`).
    D2,
    /// 3D volume texture (`texture_3d`).
    D3,
    /// Cube map texture (`texture_cube`).
    Cube,
}

/// DX9 sampler binding (`s0..s15`) paired with its MFX texture slot and resolved material ref.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpkgSamplerBinding {
    /// DX9 sampler register index `0..16`.
    pub sampler_index: u8,
    /// Sampler name from `CTAB` (e.g. `SSLinear__tAlbedoMap` or `tAlbedoMap`).
    pub sampler_name: String,
    /// Texture slot name in [`NamedMaterial::textures`] (e.g. `tAlbedoMap`), if identified.
    pub texture_slot: Option<String>,
    /// Resolved texture reference from [`NamedMaterial::textures`], if present.
    pub texture_ref: Option<TextureRef>,
    /// Declared texture dimension.
    pub dimension: SpkgTextureDimension,
    /// Engine semantic role for this sampler slot.
    pub role: SpkgSamplerRole,
}

/// Resolved `.spkg` shader pair, translated WGSL, constants, samplers, and forward compatibility.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedSpkgBinding {
    /// 64-bit `sShader2::calcShaderID` request hash.
    pub shader_id: u64,
    /// Vertex program index in `Package::vertex`.
    pub vs_index: u32,
    /// Pixel program index in `Package::pixel`.
    pub ps_index: u32,
    /// Resolved MFX technique name.
    pub technique_name: String,
    /// Engine draw pass index (`DrawState::scene_pass`).
    pub draw_pass: u8,
    /// Translated and validated WGSL vertex shader module (empty if translation failed).
    pub vs_wgsl: Arc<str>,
    /// Translated and validated WGSL pixel shader module (empty if translation failed).
    pub ps_wgsl: Arc<str>,
    /// Initialized vertex-stage DX9 `c#` float constant values `(reg, [x, y, z, w])`.
    pub vs_float_constants: Vec<(u16, [f32; 4])>,
    /// Initialized pixel-stage DX9 `c#` float constant values `(reg, [x, y, z, w])`.
    pub float_constants: Vec<(u16, [f32; 4])>,
    /// Initialized DX9 `i#` integer constant values `(reg, [x, y, z, w])`.
    pub int_constants: Vec<(u8, [i32; 4])>,
    /// Initialized DX9 `b#` boolean constant values `(reg, non_zero)`.
    pub bool_constants: Vec<(u8, u32)>,
    /// Transform matrix register assignments.
    pub matrix_slots: SpkgMatrixSlots,
    /// Engine constant-buffer register assignments across vertex and pixel stages.
    pub engine_slots: SpkgEngineUniformSlots,
    /// DX9 sampler bindings (`s0..s15`).
    pub samplers: Vec<SpkgSamplerBinding>,
    /// Post-pixel-shader color target encoding mode (`Raw`, `0x5`, `0x6`, `0x7`).
    pub output_encode: SpkgOutputEncode,
    /// Vertex shader input stream mappings.
    pub vertex_streams: Vec<SpkgVertexAttr>,
    /// `SHADER::playout`-derived co-packed vertex layout, when resolved from `.mfx` `InputLayout`.
    pub vertex_layout: Option<SpkgVertexLayout>,
    /// Pass topology (`Forward` or `LightPrePass`).
    pub pass_kind: SpkgPassKind,
    /// Paired G-buffer pass binding (`pass=1` or `pass=2`) when `pass_kind` is `LightPrePass`.
    pub gbuffer_pass: Option<Box<ResolvedSpkgBinding>>,
    /// Whether this shader executes cleanly in the single-target forward viewport pass.
    pub forward_compatible: bool,
    /// Explanation when `forward_compatible` is `false`.
    pub fallback_reason: Option<String>,
}

/// Errors while resolving a shader request against an `.mfx` and `.spkg`.
#[derive(Debug, Error)]
pub enum ResolveSpkgError {
    /// The `.spkg` version is not v36 (`PackageData::V36`).
    #[error("unsupported shader package version (expected v36)")]
    UnsupportedPackageVersion,
    /// No matching technique was found in the `.mfx` effect file.
    #[error("technique {0} not found in effect file")]
    UnknownTechnique(String),
    /// The technique has no passes.
    #[error("technique {0} has no passes")]
    NoPasses(String),
    /// The hashed request ID did not resolve in the `.spkg` hash table.
    #[error("shader id {shader_id:#018x} for technique {technique} not found in package")]
    ShaderNotFound {
        /// 64-bit hashed request ID.
        shader_id: u64,
        /// Technique name.
        technique: String,
    },
    /// The shader's `pvs` or `pps` index lies past the package's program lists.
    #[error("shader program index {stage} {index} out of bounds")]
    ProgramOutOfBounds {
        /// `"vs"` or `"ps"`.
        stage: &'static str,
        /// Program index.
        index: u64,
    },
    /// Schema error while reading effect passes or hashing shader states.
    #[error("{0}")]
    Schema(#[from] ddon_client::Error),
}

/// Builds a forward-pass [`DrawState`] from `rMaterial::MATERIAL_INFO` metadata.
#[must_use]
pub const fn draw_state_for_material_info(
    info: &MaterialInfo,
    inputlayout: u32,
    encode_targets: u32,
) -> DrawState {
    DrawState {
        weights: 0,
        inputlayout,
        placement: Placement::World,
        scene_pass: info.draw_pass as u32,
        lambert: if info.half_lambert {
            Lambert::Half
        } else {
            Lambert::Full
        },
        color: ColorSpace::Srgb,
        lighting: Lighting::Forward,
        alpha_test: if info.alphatest {
            AlphaTest::Compare(info.alphatest_func)
        } else {
            AlphaTest::Off
        },
        fog: Fog::Default,
        ambient_mask: AmbientMask::Off,
        instancing: Instancing::Off,
        dissolve: Dissolve::Own,
        encode_targets,
    }
}

/// Resolves a shader binding from `effect`, `package`, `technique`, `material`, and `draw_state`.
pub fn resolve_spkg_binding(
    effect: &Effect,
    package: &ShaderPackage,
    technique: TechniqueSelector<'_>,
    material: &NamedMaterial,
    draw_state: &DrawState,
) -> Result<ResolvedSpkgBinding, ResolveSpkgError> {
    resolve_spkg_binding_with_textures(
        effect,
        package,
        technique,
        material,
        draw_state,
        &BTreeMap::new(),
    )
}

/// Resolves a shader binding using explicit `texture_formats` (`slot_or_path -> format/usage`)
/// when computing `sShader2::calcShaderID` texture CRCs.
pub fn resolve_spkg_binding_with_textures(
    effect: &Effect,
    package: &ShaderPackage,
    technique: TechniqueSelector<'_>,
    material: &NamedMaterial,
    draw_state: &DrawState,
    texture_formats: &BTreeMap<String, SpkgTextureFormat>,
) -> Result<ResolvedSpkgBinding, ResolveSpkgError> {
    let pkg = package
        .package()
        .ok_or(ResolveSpkgError::UnsupportedPackageVersion)?;
    let (technique_name, passes) = find_technique(effect, technique)?;
    if passes.is_empty() {
        return Err(ResolveSpkgError::NoPasses(technique_name));
    }
    let pass_idx = draw_state
        .technique_pass()
        .saturating_sub(1)
        .min(passes.len() - 1);
    let pass = &passes[pass_idx];
    let states = build_states(effect, material, draw_state, texture_formats)?;
    let (id, shader) = lookup_shader(effect, pkg, pass, &states, draw_state, &technique_name)?;
    let draw_pass = u8::try_from(draw_state.scene_pass).unwrap_or(0);
    let mut resolved = resolve_program_pair(
        effect,
        pkg,
        id,
        shader,
        material,
        &technique_name,
        draw_pass,
    )?;
    resolved.output_encode = SpkgOutputEncode::from_encode_targets(draw_state.encode_targets);
    if matches!(draw_state.lighting, Lighting::Tangent) && resolved.forward_compatible {
        resolved.forward_compatible = false;
        resolved.fallback_reason = Some(format!(
            "draw lighting state {:?} targets tangent pass",
            draw_state.lighting
        ));
    }
    Ok(resolved)
}

/// Resolved G-buffer pass binding paired with whether the pixel shader actually writes `oC1`.
pub(super) struct ResolvedGbufferPass {
    pub(super) binding: ResolvedSpkgBinding,
    pub(super) ps_writes_mrt: bool,
}

/// Resolves a paired G-buffer pass binding (`pass=1` for 1-RT, `pass=2` for 2-RT MRT),
/// allowing `oC0` + `oC1` multi-render-target pixel outputs.
pub(super) fn resolve_gbuffer_pass_binding(
    effect: &Effect,
    package: &ShaderPackage,
    technique: TechniqueSelector<'_>,
    material: &NamedMaterial,
    draw_state: &DrawState,
    texture_formats: &BTreeMap<String, SpkgTextureFormat>,
    gbuffer_pass: u8,
) -> Result<ResolvedGbufferPass, ResolveSpkgError> {
    let pkg = package
        .package()
        .ok_or(ResolveSpkgError::UnsupportedPackageVersion)?;
    let (technique_name, passes) = find_technique(effect, technique)?;
    if passes.is_empty() {
        return Err(ResolveSpkgError::NoPasses(technique_name));
    }
    let pass_idx = usize::from(gbuffer_pass)
        .saturating_sub(1)
        .min(passes.len() - 1);
    let pass = &passes[pass_idx];
    let states = build_states(effect, material, draw_state, texture_formats)?;
    let (id, shader) = lookup_shader(effect, pkg, pass, &states, draw_state, &technique_name)?;
    let draw_pass = u8::try_from(draw_state.scene_pass).unwrap_or(0);
    let mut resolved = resolve_program_pair_with_mode(
        effect,
        pkg,
        id,
        shader,
        material,
        &technique_name,
        draw_pass,
        true,
    )?;
    resolved.binding.output_encode =
        SpkgOutputEncode::from_encode_targets(draw_state.encode_targets);
    Ok(resolved)
}

/// Resolves and translates an already-located `(shader_id, PackageShader)` pair against `effect`,
/// `package`, and `material`.
pub fn resolve_program_pair(
    effect: &Effect,
    package: &Package,
    id: u64,
    shader: &PackageShader,
    material: &NamedMaterial,
    technique_name: &str,
    draw_pass: u8,
) -> Result<ResolvedSpkgBinding, ResolveSpkgError> {
    Ok(resolve_program_pair_with_mode(
        effect,
        package,
        id,
        shader,
        material,
        technique_name,
        draw_pass,
        false,
    )?
    .binding)
}

fn lookup_program<'p, T>(
    programs: &'p [T],
    stage: &'static str,
    index: u64,
) -> Result<(u32, &'p T), ResolveSpkgError> {
    let idx = usize::try_from(index)
        .map_err(|_| ResolveSpkgError::ProgramOutOfBounds { stage, index })?;
    let prog = programs
        .get(idx)
        .ok_or(ResolveSpkgError::ProgramOutOfBounds { stage, index })?;
    Ok((u32::try_from(idx).unwrap_or(u32::MAX), prog))
}

#[expect(
    clippy::too_many_arguments,
    reason = "internal program pair resolver shares G-buffer MRT toggle with public wrapper"
)]
fn resolve_program_pair_with_mode(
    effect: &Effect,
    package: &Package,
    id: u64,
    shader: &PackageShader,
    material: &NamedMaterial,
    technique_name: &str,
    draw_pass: u8,
    allow_mrt_gbuffer: bool,
) -> Result<ResolvedGbufferPass, ResolveSpkgError> {
    let (vs_index, vs_prog) = lookup_program(&package.vertex, "vs", shader.pvs.0)?;
    let (ps_index, ps_prog) = lookup_program(&package.pixel, "ps", shader.pps.0)?;

    let mut fallback_reason = check_technique_compatibility(technique_name);
    let playout = PlayoutTable::build(effect, package, shader);
    let vs = inspect_and_translate(
        &vs_prog.code,
        Stage::Vertex,
        playout.as_ref(),
        &mut fallback_reason,
    );
    let (ps_wgsl, ps_stream, ps_samplers, ps_colors, ps_depth) =
        inspect_and_translate_ps(&ps_prog.code, &mut fallback_reason);

    if fallback_reason.is_none() {
        let disallowed_mrt = ps_colors
            .iter()
            .find(|&&c| if allow_mrt_gbuffer { c >= 2 } else { c >= 1 });
        if let Some(&mrt_idx) = disallowed_mrt {
            fallback_reason = Some(format!(
                "pixel shader writes multi-render-target output oC{mrt_idx} (deferred G-buffer)"
            ));
        } else if !ps_colors.contains(&0) {
            let what = if ps_depth { "depth-only" } else { "no-color" };
            fallback_reason = Some(format!(
                "pixel shader produces no oC0 color output ({what} pass)"
            ));
        }
    }

    let extracted = extract_constants_and_samplers(
        effect,
        material,
        vs.stream.as_ref(),
        ps_stream.as_ref(),
        vs.samplers,
        ps_samplers,
    );

    let ps_writes_mrt = ps_colors.contains(&1);
    Ok(ResolvedGbufferPass {
        binding: ResolvedSpkgBinding {
            shader_id: id,
            vs_index,
            ps_index,
            technique_name: technique_name.to_owned(),
            draw_pass,
            vs_wgsl: Arc::from(vs.wgsl),
            ps_wgsl: Arc::from(ps_wgsl),
            vs_float_constants: extracted.vs_float_constants,
            float_constants: extracted.float_constants,
            int_constants: extracted.int_constants,
            bool_constants: extracted.bool_constants,
            matrix_slots: extracted.matrix_slots,
            engine_slots: extracted.engine_slots,
            samplers: extracted.samplers,
            output_encode: SpkgOutputEncode::Raw,
            vertex_streams: vs.vertex_streams,
            vertex_layout: vs.vertex_layout,
            pass_kind: SpkgPassKind::Forward,
            gbuffer_pass: None,
            forward_compatible: fallback_reason.is_none(),
            fallback_reason,
        },
        ps_writes_mrt,
    })
}

fn find_technique(
    effect: &Effect,
    selector: TechniqueSelector<'_>,
) -> Result<(String, Vec<Pass>), ResolveSpkgError> {
    let target_name = match selector {
        TechniqueSelector::Name(name) => name.to_owned(),
        TechniqueSelector::Hash(hash) => {
            let names = EffectNames::new(effect);
            match names.class(hash) {
                MaterialClass::Named(c) => c.technique,
                MaterialClass::Unnamed(_) => effect
                    .objects
                    .iter()
                    .flatten()
                    .find(|obj| obj.kind == TECHNIQUE && obj.hash == hash)
                    .and_then(|obj| obj.name.as_ref().map(text_of))
                    .ok_or_else(|| ResolveSpkgError::UnknownTechnique(format!("{hash:#010x}")))?,
            }
        }
    };
    let obj = effect
        .objects
        .iter()
        .flatten()
        .find(|obj| {
            obj.kind == TECHNIQUE && obj.name.as_ref().is_some_and(|n| text_of(n) == target_name)
        })
        .ok_or_else(|| ResolveSpkgError::UnknownTechnique(target_name.clone()))?;
    let passes = obj.passes()?;
    Ok((target_name, passes))
}

fn build_states(
    effect: &Effect,
    material: &NamedMaterial,
    draw_state: &DrawState,
    texture_formats: &BTreeMap<String, SpkgTextureFormat>,
) -> Result<States, ResolveSpkgError> {
    let mut states = States::defaults(effect);
    let mut by_name: BTreeMap<String, (usize, u32)> = BTreeMap::new();
    for (idx, obj) in effect.objects.iter().enumerate() {
        if let Some(obj) = obj.as_ref()
            && let Some(name) = obj.name.as_ref()
        {
            let name_str = text_of(name);
            let handle = object_id(name_str.as_bytes()) << HANDLE_ID_SHIFT;
            by_name.entry(name_str).or_insert((idx, handle));
        }
    }
    for (slot_name, fn_name) in &material.functions {
        if let (Some(&(_, slot_h)), Some(&(_, fn_h))) =
            (by_name.get(slot_name), by_name.get(fn_name))
        {
            let _ = states.set_function(effect, slot_h, fn_h);
        }
    }
    for raw_state in &material.raw {
        if raw_state.kind == StateKind::Texture {
            let slot_idx = usize::try_from(raw_state.handle & 0xfff).unwrap_or(usize::MAX);
            if let Some(obj) = effect.object(slot_idx) {
                let slot_name = obj.name.as_ref().map(text_of).unwrap_or_default();
                let fmt = texture_formats.get(&slot_name).or_else(|| {
                    material
                        .textures
                        .get(&slot_name)
                        .and_then(|tref| match tref {
                            TextureRef::Path(path) => texture_formats.get(&text_of(path)),
                            _ => None,
                        })
                });
                let crc = fmt.map_or(0, |f| texture_crc(f.format, f.usage));
                let _ = states.set(slot_idx, (raw_state.handle & 0xffff_f000) | crc);
            }
        }
    }
    draw_state.apply(effect, &mut states)?;
    Ok(states)
}

fn lookup_shader<'p>(
    effect: &Effect,
    package: &'p Package,
    pass: &Pass,
    states: &States,
    draw_state: &DrawState,
    technique_name: &str,
) -> Result<(u64, &'p PackageShader), ResolveSpkgError> {
    let exact_head = draw_state.head();
    let exact_words = request_words(effect, pass, states, &exact_head)?;
    let exact_id = shader_id(&exact_words);
    if let Ok(shader) = package.shader(exact_id) {
        return Ok((exact_id, shader));
    }
    if draw_state.inputlayout == 0 {
        // `exact_head` had all-zero layouts, so `exact_words[0]` is `encode_targets` and
        // `exact_words[1..]` holds the pass stage CRCs shared by every `input.layouts`.
        let tail = &exact_words[1..];
        let mut words = Vec::with_capacity(5 + tail.len());
        for input in &package.inputs {
            words.clear();
            for (slot, handle) in (0u32..).zip(input.layouts) {
                if handle != 0 {
                    words.push(ObjectHandle(handle).with_index(slot).raw());
                }
            }
            words.push(draw_state.encode_targets);
            words.extend_from_slice(tail);
            let id = shader_id(&words);
            if let Ok(shader) = package.shader(id) {
                return Ok((id, shader));
            }
        }
    }
    Err(ResolveSpkgError::ShaderNotFound {
        shader_id: exact_id,
        technique: technique_name.to_owned(),
    })
}

fn check_technique_compatibility(name: &str) -> Option<String> {
    let is_incompatible = matches!(
        name,
        "TDeferredLighting"
            | "TReflectiveShadowMap"
            | "TShadowCast"
            | "TShadowReceive"
            | "TAmbientShadow"
            | "TAntialiasing"
            | "TBloomFilter"
            | "TFilter"
            | "TGSDOFFilter"
            | "TImagePlaneFilter"
            | "TLogAverage"
            | "TRadialBlurFilter"
            | "TTVNoiseFilter"
            | "TTangentFilter"
            | "TVarianceFilter"
            | "TCubeMapFilter"
            | "TAppCubeMapFilter"
            | "TDualParaboloid"
            | "TReCalcNormal"
            | "TOcclusionQuery"
            | "TGrassShadowDummy"
            | "TDummy"
            | "TMaterialDummy"
            | "TMaterialDummyEdge"
            | "TMaterialDummyPicker"
            | "TMaterialNull"
            | "TCollision"
    ) || name.starts_with("TMaterialVelocity");
    is_incompatible
        .then(|| format!("technique {name} is a deferred, shadow, filter, or proxy pass"))
}

struct InspectedVertexStage {
    wgsl: String,
    stream: Option<ddon_client::shader_package::program::TokenStream>,
    vertex_streams: Vec<SpkgVertexAttr>,
    vertex_layout: Option<SpkgVertexLayout>,
    samplers: BTreeMap<u8, SpkgTextureDimension>,
}

fn inspect_and_translate(
    code: &[u8],
    expected_stage: Stage,
    playout: Option<&PlayoutTable>,
    fallback_reason: &mut Option<String>,
) -> InspectedVertexStage {
    let stream = match read_token_stream(code) {
        Ok(stream) => stream,
        Err(err) => {
            set_reason(fallback_reason, format!("vertex token stream error: {err}"));
            return InspectedVertexStage {
                wgsl: String::new(),
                stream: None,
                vertex_streams: Vec::new(),
                vertex_layout: None,
                samplers: BTreeMap::new(),
            };
        }
    };
    if stream.version.stage != expected_stage
        || (stream.version.major, stream.version.minor) != (3, 0)
    {
        set_reason(
            fallback_reason,
            format!("unsupported vertex shader version {}", stream.version),
        );
        return InspectedVertexStage {
            wgsl: String::new(),
            stream: Some(stream),
            vertex_streams: Vec::new(),
            vertex_layout: None,
            samplers: BTreeMap::new(),
        };
    }
    let instructions = match sm3::instructions(code) {
        Ok(insts) => insts,
        Err(err) => {
            set_reason(fallback_reason, format!("vertex SM3 decode error: {err}"));
            return InspectedVertexStage {
                wgsl: String::new(),
                stream: Some(stream),
                vertex_streams: Vec::new(),
                vertex_layout: None,
                samplers: BTreeMap::new(),
            };
        }
    };
    let (vertex_streams, vertex_layout, samplers) =
        scan_vs_declarations(&instructions, playout, fallback_reason);
    let wgsl = translate_to_wgsl(code, "vertex", fallback_reason);
    InspectedVertexStage {
        wgsl,
        stream: Some(stream),
        vertex_streams,
        vertex_layout,
        samplers,
    }
}

fn inspect_and_translate_ps(
    code: &[u8],
    fallback_reason: &mut Option<String>,
) -> (
    String,
    Option<ddon_client::shader_package::program::TokenStream>,
    BTreeMap<u8, SpkgTextureDimension>,
    Vec<u32>,
    bool,
) {
    let stream = match read_token_stream(code) {
        Ok(stream) => stream,
        Err(err) => {
            set_reason(fallback_reason, format!("pixel token stream error: {err}"));
            return (String::new(), None, BTreeMap::new(), Vec::new(), false);
        }
    };
    if stream.version.stage != Stage::Pixel
        || (stream.version.major, stream.version.minor) != (3, 0)
    {
        set_reason(
            fallback_reason,
            format!("unsupported pixel shader version {}", stream.version),
        );
        return (
            String::new(),
            Some(stream),
            BTreeMap::new(),
            Vec::new(),
            false,
        );
    }
    let instructions = match sm3::instructions(code) {
        Ok(insts) => insts,
        Err(err) => {
            set_reason(fallback_reason, format!("pixel SM3 decode error: {err}"));
            return (
                String::new(),
                Some(stream),
                BTreeMap::new(),
                Vec::new(),
                false,
            );
        }
    };
    let (samplers, colors, depth) = scan_ps_declarations(&instructions);
    let wgsl = translate_to_wgsl(code, "pixel", fallback_reason);
    (wgsl, Some(stream), samplers, colors, depth)
}

fn translate_to_wgsl(
    code: &[u8],
    stage_label: &str,
    fallback_reason: &mut Option<String>,
) -> String {
    match translate(code).and_then(|tr| tr.wgsl()) {
        Ok(wgsl) => wgsl,
        Err(err) => {
            let why = match err {
                ShaderError::Stream(ProgramError::NoVersion(v)) => format!("bad version {v:#x}"),
                other => other.to_string(),
            };
            set_reason(
                fallback_reason,
                format!("{stage_label} WGSL translation failed: {why}"),
            );
            String::new()
        }
    }
}

fn set_reason(dst: &mut Option<String>, msg: String) {
    if dst.is_none() {
        *dst = Some(msg);
    }
}

fn scan_ps_declarations(
    instructions: &[Instruction],
) -> (BTreeMap<u8, SpkgTextureDimension>, Vec<u32>, bool) {
    let mut samplers = BTreeMap::new();
    let mut colors = Vec::new();
    let mut depth = false;
    for inst in instructions {
        if inst.opcode == opcode::DCL {
            if let (Some(&usage_tok), Some(&reg_tok)) = (inst.tokens.first(), inst.tokens.get(1)) {
                let reg = ddon_client::shader_package::sm3::Param::read(reg_tok, None).register;
                if reg.kind == register_type::SAMPLER
                    && let (Ok(slot), Some(dim)) = (
                        u8::try_from(reg.number),
                        sampler_dim((usage_tok >> 27) & 0xf),
                    )
                {
                    samplers.insert(slot, dim);
                }
            }
            continue;
        }
        if let Some(dst) = inst.params().first().copied() {
            match dst.register.kind {
                register_type::COLOROUT if dst.token & 0x8000_0000 != 0 => {
                    if !colors.contains(&dst.register.number) {
                        colors.push(dst.register.number);
                    }
                }
                register_type::DEPTHOUT => depth = true,
                _ => {}
            }
        }
    }
    colors.sort_unstable();
    (samplers, colors, depth)
}

const fn sampler_dim(tex_type: u32) -> Option<SpkgTextureDimension> {
    match tex_type {
        1 => Some(SpkgTextureDimension::D1),
        2 => Some(SpkgTextureDimension::D2),
        3 => Some(SpkgTextureDimension::Cube),
        4 => Some(SpkgTextureDimension::D3),
        _ => None,
    }
}

fn text_of(text: &Text) -> String {
    String::from_utf8_lossy(text.as_bytes()).into_owned()
}
