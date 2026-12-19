//! Parsing `ddon` and `draw` glTF material `extras` into pure [`Material`] render-state fields.

use super::super::{
    Alpha, BlendEquation, BlendFactor, BlendMode, BlendOp, DepthState, ExtendedMaterialParams,
    ExtendedSurfaceKind, MaterialRole, TechniqueFamily, TechniqueKind, WaterParams,
};
use ddon_render_api::MaterialTextureSlot;
use gltf::json::Value;
use std::collections::BTreeMap;

/// Parsed render-state, technique, and extended slot metadata from a glTF material's `extras`.
pub(super) struct ParsedMaterialExtras {
    pub(super) technique: Option<String>,
    pub(super) technique_kind: TechniqueKind,
    pub(super) technique_family: TechniqueFamily,
    pub(super) blend_mode: BlendMode,
    pub(super) blend_equation: Option<BlendEquation>,
    pub(super) alpha_blend_equation: Option<BlendEquation>,
    pub(super) depth: DepthState,
    pub(super) draw_pass: Option<u8>,
    pub(super) role: MaterialRole,
    pub(super) is_helper: bool,
    pub(super) extended: ExtendedMaterialParams,
    /// Slot identifier -> `(gltf_texture_index, tex_coord)`.
    pub(super) slot_textures: BTreeMap<MaterialTextureSlot, (usize, u32)>,
}

/// Parses `material.extras()` together with glTF's `base_color` and `alpha` mode.
pub(super) fn parse_material_extras(
    material: &gltf::Material<'_>,
    base_color: [f32; 4],
    alpha: Alpha,
) -> ParsedMaterialExtras {
    let default_blend = match alpha {
        Alpha::Opaque => BlendMode::Opaque,
        Alpha::Mask(_) => BlendMode::Mask,
        Alpha::Blend => BlendMode::AlphaBlend,
    };
    let mut parsed = ParsedMaterialExtras {
        technique: None,
        technique_kind: TechniqueKind::Unknown,
        technique_family: TechniqueFamily::Unknown,
        blend_mode: default_blend,
        blend_equation: None,
        alpha_blend_equation: None,
        depth: DepthState::default(),
        draw_pass: None,
        role: MaterialRole::Standard,
        is_helper: base_color[3] < 0.001,
        extended: ExtendedMaterialParams::default(),
        slot_textures: BTreeMap::new(),
    };

    let mut color_write = None;
    if let Some(raw) = material.extras()
        && let Ok(extras) = gltf::json::deserialize::from_str::<Value>(raw.get())
    {
        if let Some(draw) = extras.get("draw") {
            color_write = parse_draw_extras(draw, alpha, &mut parsed);
        }
        if let Some(ddon) = extras.get("ddon") {
            parse_ddon_extras(ddon, &mut parsed);
        }
    }

    parsed.extended.surface_kind = match parsed.technique_kind {
        TechniqueKind::TerrainVertexAlphaBlend => ExtendedSurfaceKind::VertexAlphaBlend,
        TechniqueKind::Grass => ExtendedSurfaceKind::Foliage,
        TechniqueKind::Tattoo => ExtendedSurfaceKind::Tattoo,
        _ => ExtendedSurfaceKind::Standard,
    };
    if parsed.technique_kind == TechniqueKind::Water && parsed.extended.water.is_none() {
        parsed.extended.water = Some(WaterParams::default());
    }

    parsed.role = classify_role(
        base_color,
        color_write,
        parsed.technique_kind,
        parsed.draw_pass,
    );
    parsed.is_helper = parsed.role.is_helper();
    parsed
}

fn parse_draw_extras(
    draw: &Value,
    alpha: Alpha,
    parsed: &mut ParsedMaterialExtras,
) -> Option<bool> {
    let mut color_write = None;
    parsed.draw_pass = draw
        .get("draw_pass")
        .and_then(Value::as_u64)
        .and_then(|v| u8::try_from(v).ok());
    if let Some(blend) = draw.get("blend") {
        color_write = blend.get("color_write").and_then(Value::as_bool);
        if let Some(atc) = blend.get("alpha_to_coverage").and_then(Value::as_bool) {
            parsed.extended.alpha_to_coverage = atc;
        }
        parsed.blend_equation = parse_blend_equation(blend.get("color"));
        parsed.alpha_blend_equation = parse_blend_equation(blend.get("alpha"));
        if let Some(eq) = parsed.blend_equation {
            let resolved = BlendMode::from_equation(eq);
            parsed.blend_mode = match (resolved, alpha) {
                (BlendMode::Opaque, Alpha::Mask(_)) => BlendMode::Mask,
                (mode, _) => mode,
            };
        }
    }
    if let Some(depth) = draw.get("depth") {
        parsed.depth.test = depth.get("test").is_some_and(|v| !v.is_null());
        if let Some(write) = depth.get("write").and_then(Value::as_bool) {
            parsed.depth.write = write;
        }
    }
    color_write
}

fn parse_ddon_extras(ddon: &Value, parsed: &mut ParsedMaterialExtras) {
    if let Some(states) = ddon.get("states") {
        parsed.technique = states
            .pointer("/class/named/technique")
            .and_then(Value::as_str)
            .map(str::to_owned);
        if let Some(name) = &parsed.technique {
            parsed.technique_kind = TechniqueKind::of(name);
            parsed.technique_family = parsed.technique_kind.family();
        }
        if let Some(constants) = states.get("constants") {
            apply_constants(constants, parsed.technique_kind, &mut parsed.extended);
        }
    }
    if let Some(ctrl) = ddon.get("material_ctrl") {
        apply_material_ctrl(ctrl, &mut parsed.extended);
    }
    if let Some(slots) = ddon.get("slot_textures").and_then(Value::as_object) {
        for (slot, entry) in slots {
            let Some(slot) = MaterialTextureSlot::parse(slot) else {
                continue;
            };
            let Some(index) = entry
                .get("index")
                .and_then(Value::as_u64)
                .and_then(|v| usize::try_from(v).ok())
            else {
                continue;
            };
            let tex_coord = entry
                .get("tex_coord")
                .and_then(Value::as_u64)
                .and_then(|v| u32::try_from(v).ok())
                .unwrap_or(0);
            parsed.slot_textures.insert(slot, (index, tex_coord));
        }
    }
}

fn classify_role(
    base_color: [f32; 4],
    color_write: Option<bool>,
    technique_kind: TechniqueKind,
    draw_pass: Option<u8>,
) -> MaterialRole {
    if base_color[3] < 0.001 || color_write == Some(false) {
        return MaterialRole::Helper;
    }
    match technique_kind {
        TechniqueKind::Null | TechniqueKind::Dummy => return MaterialRole::Helper,
        TechniqueKind::OcclusionQuery => return MaterialRole::OcclusionProxy,
        TechniqueKind::ShadowCast | TechniqueKind::GrassShadowDummy => {
            return MaterialRole::ShadowProxy;
        }
        TechniqueKind::Collision => return MaterialRole::Collision,
        TechniqueKind::DeferredLighting
        | TechniqueKind::ShadowReceive
        | TechniqueKind::AmbientShadow
        | TechniqueKind::PostFilter
        | TechniqueKind::Velocity => return MaterialRole::DeferredPass,
        TechniqueKind::Debug => return MaterialRole::DebugOverlay,
        _ => {}
    }
    match draw_pass {
        // PASS_BACKFACE_ZPASS (2), PASS_ZPREPASS (3)
        Some(2 | 3) => MaterialRole::ShadowProxy,
        // PASS_LIGHT_MASK (6), PASS_LIGHTING (7), PASS_AMBIENT_MASK (10),
        // PASS_TANGENT (11), PASS_FILTER (22), PASS_SCREEN (23)
        Some(6 | 7 | 10 | 11 | 22 | 23) => MaterialRole::DeferredPass,
        _ => MaterialRole::Standard,
    }
}

fn parse_blend_equation(value: Option<&Value>) -> Option<BlendEquation> {
    let obj = value?.as_object()?;
    let src = BlendFactor::parse(obj.get("src")?.as_str()?)?;
    let dest = BlendFactor::parse(obj.get("dest")?.as_str()?)?;
    let op = BlendOp::parse(obj.get("op")?.as_str()?)?;
    Some(BlendEquation { src, dest, op })
}

fn apply_constants(
    constants: &Value,
    technique_kind: TechniqueKind,
    extended: &mut ExtendedMaterialParams,
) {
    if let Some(sss) = first_f32(constants, &["$Globals.fSSSFactor", "CBMaterial.fSSSFactor"]) {
        extended.sss_factor = sss;
    }
    if let Some(sss_color) = first_vec3(constants, &["$Globals.fSSSColor", "CBMaterial.fSSSColor"])
    {
        extended.sss_color = sss_color;
    }
    if let Some(tint) = first_vec4(
        constants,
        &["$Globals.fAlbedoBlendColor", "$Globals.fAlbedoColor"],
    ) {
        extended.tint_color = tint;
    }
    if let Some(factor) = first_vec4(constants, &["CBDDMaterialParam.fDDMaterialFactor"]) {
        extended.dd_material_factor = factor;
    }
    if let Some(scale) = first_vec2(constants, &["CBDDMaterialParam.fDDMaterialUVScale"]) {
        extended.dd_material_uv_scale = scale;
    }
    if let Some(offset) = first_vec2(constants, &["CBDDMaterialParam.fDDMaterialUVOffset"]) {
        extended.dd_material_uv_offset = offset;
    }
    if technique_kind == TechniqueKind::Water {
        let mut water = WaterParams::default();
        if let Some(tint) = first_vec4(
            constants,
            &["$Globals.fWaterColor", "$Globals.fAlbedoColor"],
        ) {
            water.tint = tint;
        }
        if let Some(fade) = first_f32(constants, &["$Globals.fDepthFade", "$Globals.fWaterDepth"]) {
            water.depth_fade = fade;
        }
        if let Some(fresnel) =
            first_f32(constants, &["$Globals.fFresnelPower", "$Globals.fFresnel"])
        {
            water.fresnel_power = fresnel;
        }
        if let Some(scroll) = first_vec4(constants, &["$Globals.fUVScroll", "$Globals.fWaterUV"]) {
            water.uv_scroll = scroll;
        }
        extended.water = Some(water);
    }
}

fn apply_material_ctrl(ctrl: &Value, extended: &mut ExtendedMaterialParams) {
    if let Some(dd) = ctrl.get("dd_material") {
        if let Some(factor) = as_f32_array::<4>(dd.get("factor")) {
            extended.dd_material_factor = factor;
        }
        if let Some(scale) = as_f32_array::<2>(dd.get("uv_scale")) {
            extended.dd_material_uv_scale = scale;
        }
        if let Some(offset) = as_f32_array::<2>(dd.get("uv_offset")) {
            extended.dd_material_uv_offset = offset;
        }
    }
    if let Some(burn) = ctrl.get("burn_common")
        && let Some(color) = as_f32_array::<3>(burn.get("blend_map_color"))
    {
        extended.tint_color = [color[0], color[1], color[2], extended.tint_color[3]];
    }
}

fn first_f32(constants: &Value, names: &[&str]) -> Option<f32> {
    names
        .iter()
        .find_map(|name| constants.get(*name).and_then(|v| as_f32_prefix(v, 1)))
        .map(|vals| vals[0])
}

fn first_vec2(constants: &Value, names: &[&str]) -> Option<[f32; 2]> {
    names
        .iter()
        .find_map(|name| constants.get(*name).and_then(|v| as_f32_prefix(v, 2)))
        .map(|vals| [vals[0], vals[1]])
}

fn first_vec3(constants: &Value, names: &[&str]) -> Option<[f32; 3]> {
    names
        .iter()
        .find_map(|name| constants.get(*name).and_then(|v| as_f32_prefix(v, 3)))
        .map(|vals| [vals[0], vals[1], vals[2]])
}

fn first_vec4(constants: &Value, names: &[&str]) -> Option<[f32; 4]> {
    names
        .iter()
        .find_map(|name| constants.get(*name).and_then(|v| as_f32_prefix(v, 4)))
        .map(|vals| [vals[0], vals[1], vals[2], vals[3]])
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "glTF JSON numbers hold serialized f32 shader constants"
)]
fn as_f32_prefix(value: &Value, min_len: usize) -> Option<Vec<f32>> {
    let arr = value.as_array()?;
    if arr.len() < min_len {
        return None;
    }
    arr.iter()
        .map(|item| item.as_f64().map(|n| n as f32))
        .collect()
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "glTF JSON numbers hold serialized f32 shader constants"
)]
fn as_f32_array<const N: usize>(value: Option<&Value>) -> Option<[f32; N]> {
    let arr = value?.as_array()?;
    if arr.len() < N {
        return None;
    }
    let mut out = [0.0_f32; N];
    for (slot, item) in out.iter_mut().zip(arr) {
        *slot = item.as_f64()? as f32;
    }
    Some(out)
}
