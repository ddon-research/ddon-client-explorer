//! Render-target output encoding helpers (`FOutputEncode*`, `encode_targets`).

use super::direct3d9::{Owner, packed_slot_vector_type};
use super::{Global, text_of};
use crate::shader::{CBUFFER, Effect, Variable};
use std::collections::BTreeSet;
use std::fmt::Write as _;

const PACKED_ATTR: u32 = 0x8000;

/// Ensures `CBScreen`'s `fScreenHalfPixelOffset` global (packed or unpacked) is present for VS
/// bridge wrappers and returns `(x_expr, y_expr)`.
pub(super) fn ensure_half_pixel_global(
    effect: &Effect,
    globals: &mut Vec<Global>,
) -> (String, String) {
    resolve_cbuffer_vec(effect, "fScreenHalfPixelOffset", "float2", 2, globals).map_or_else(
        || {
            (
                "fScreenHalfPixelOffset.x".to_owned(),
                "fScreenHalfPixelOffset.y".to_owned(),
            )
        },
        |lanes| {
            let x = lanes
                .first()
                .cloned()
                .unwrap_or_else(|| "fScreenHalfPixelOffset.x".to_owned());
            let y = lanes
                .get(1)
                .cloned()
                .unwrap_or_else(|| "fScreenHalfPixelOffset.y".to_owned());
            (x, y)
        },
    )
}

pub(super) fn resolve_cbuffer_scalar(
    effect: &Effect,
    var_name: &str,
    globals: &mut Vec<Global>,
) -> String {
    resolve_cbuffer_vec(effect, var_name, "float", 1, globals)
        .and_then(|mut lanes| lanes.drain(..).next())
        .unwrap_or_else(|| var_name.to_owned())
}

fn resolve_cbuffer_vec(
    effect: &Effect,
    var_name: &str,
    fallback_ty: &str,
    width: usize,
    globals: &mut Vec<Global>,
) -> Option<Vec<String>> {
    let Some((cb_idx, var)) = find_cbuffer_var(effect, var_name) else {
        let decl = format!("{fallback_ty} {var_name};");
        if !globals.iter().any(|g| g.declaration == decl) {
            globals.push(Global {
                owner: Owner::ConstantBuffer,
                object: u16::MAX,
                offset: 0,
                declaration: decl,
            });
        }
        return None;
    };
    let elements = var.type_info >> 20;
    if var.attr & PACKED_ATTR == 0 || !matches!(var.ctype, 2 | 3) || elements > 1 {
        let global = Global {
            owner: Owner::ConstantBuffer,
            object: cb_idx,
            offset: var.offset,
            declaration: format!("{};", effect.declaration(var)),
        };
        if !globals.contains(&global) {
            globals.push(global);
        }
        return None;
    }
    let first = usize::from(var.offset % 4);
    let reg = var.offset / 4;
    let packed = format!(
        "{}__packed{reg}",
        effect.object_name(cb_idx).trim_start_matches('$'),
    );
    let slot_ty = packed_slot_vector_type(effect, cb_idx, reg);
    let global = Global {
        owner: Owner::ConstantBuffer,
        object: cb_idx,
        offset: reg * 4,
        declaration: format!("{slot_ty} {packed};"),
    };
    if !globals.contains(&global) {
        globals.push(global);
    }
    let lanes = ["x", "y", "z", "w"];
    Some(
        (0..width)
            .map(|i| {
                let ch = lanes.get(first + i).copied().unwrap_or("x");
                format!("{packed}.{ch}")
            })
            .collect(),
    )
}

fn find_cbuffer_var<'e>(effect: &'e Effect, name: &str) -> Option<(u16, &'e Variable)> {
    for (idx, obj_opt) in effect.objects.iter().enumerate() {
        let Some(obj) = obj_opt.as_ref().filter(|o| o.kind == CBUFFER) else {
            continue;
        };
        let Some(cb) = obj.constant_buffer() else {
            continue;
        };
        for var in &cb.variables {
            if var.name.as_ref().is_some_and(|n| text_of(n) == name) {
                let cb_idx = u16::try_from(idx).ok()?;
                return Some((cb_idx, var));
            }
        }
    }
    None
}

/// Extracts the 4-bit `FOutputEncode*` mode nibble for render target `rt`.
pub(super) fn encode_mode(encode_targets: u32, rt: u8) -> u8 {
    let shift = u32::from(rt) * 4;
    if shift >= 32 {
        return 0;
    }
    u8::try_from((encode_targets >> shift) & 0xf).unwrap_or(0)
}

/// Returns `true` if any render-target nibble in `encode_targets` selects `FOutputEncodeDepth24` (`0xa`).
pub(super) fn has_depth24(encode_targets: u32) -> bool {
    (0..8).any(|rt| encode_mode(encode_targets, rt) == 0xa)
}

const fn encode_helper_name(mode: u8) -> Option<&'static str> {
    match mode {
        0x1 => Some("__ddon_encode_01"),
        0x2 => Some("__ddon_encode_02"),
        0x3 => Some("__ddon_encode_03"),
        0x4 => Some("__ddon_encode_04"),
        0x5 => Some("__ddon_encode_05"),
        0x6 => Some("__ddon_encode_06"),
        0x7 => Some("__ddon_encode_07"),
        0x8 => Some("__ddon_encode_08"),
        0x9 => Some("__ddon_encode_09"),
        0xa => Some("__ddon_encode_0a"),
        0xb => Some("__ddon_encode_0b"),
        0xc => Some("__ddon_encode_0c"),
        0xd => Some("__ddon_encode_0d"),
        _ => None,
    }
}

/// Emits the `FOutputEncode*` helper for `mode` at most once per program and returns its name.
pub(super) fn emit_encode_helper(
    out: &mut String,
    effect: &Effect,
    mode: u8,
    emitted: &mut BTreeSet<u8>,
    globals: &mut Vec<Global>,
) -> Option<&'static str> {
    let name = encode_helper_name(mode)?;
    if !emitted.insert(mode) {
        return Some(name);
    }
    match mode {
        0x1..=0x9 => emit_color_encode(out, effect, name, mode, globals),
        0xa => {
            let stencil_ref = resolve_cbuffer_scalar(effect, "fStencilRef", globals);
            let _ = writeln!(
                out,
                "float4 __ddon_encode_0a(float2 svpos_zw)\n\
                 {{\n\
                     float depth = svpos_zw.x / svpos_zw.y;\n\
                     float3 enc = frac(float3(1.0, 255.0, 65025.0) * depth);\n\
                     enc -= enc.yzz * float3(1.0 / 255.0, 1.0 / 255.0, 0.0);\n\
                     return float4(enc, {stencil_ref});\n\
                 }}"
            );
        }
        0xb => out.push_str(
            "float4 __ddon_encode_0b(float4 color)\n\
             {\n\
                 color.xyz = normalize(color.xyz) * 0.5 + 128.0 / 255.0;\n\
                 return color;\n\
             }\n",
        ),
        0xc => out.push_str(
            "float4 __ddon_encode_0c(float4 color)\n\
             {\n\
                 return float4(color.xy, 0.0, 1.0);\n\
             }\n",
        ),
        0xd => out.push_str(
            "float4 __ddon_encode_0d(float4 color)\n\
             {\n\
                 return float4(0.0, 0.0, 0.0, 0.0);\n\
             }\n",
        ),
        _ => return None,
    }
    Some(name)
}

pub(super) fn color_rt_index(var: &Variable) -> Option<u8> {
    let sname = var.sname.as_ref()?;
    let upper = text_of(sname).to_ascii_uppercase();
    if matches!(upper.as_str(), "COLOR" | "SV_TARGET") {
        return Some(var.sindex);
    }
    let suffix = upper
        .strip_prefix("COLOR")
        .or_else(|| upper.strip_prefix("SV_TARGET"))?;
    suffix.parse::<u8>().ok()
}

pub(super) fn find_out_color_params(body: &crate::shader::FunctionBody) -> Vec<(u8, String)> {
    let mut out = Vec::new();
    for arg in body.locals.iter().take(usize::from(body.arguments)) {
        let is_out = arg.attr & 0x400 != 0 && arg.attr & 0x800 == 0;
        if is_out
            && let Some(rt) = color_rt_index(arg)
            && let Some(name) = arg.name.as_ref().map(text_of)
        {
            out.push((rt, name));
        }
    }
    out
}

pub(super) fn find_color_members(members: &[Variable]) -> Vec<(u8, String)> {
    members
        .iter()
        .filter_map(|m| {
            let rt = color_rt_index(m)?;
            let name = m.name.as_ref().map(text_of)?;
            Some((rt, name))
        })
        .collect()
}

fn emit_color_encode(
    out: &mut String,
    effect: &Effect,
    name: &str,
    mode: u8,
    globals: &mut Vec<Global>,
) {
    let (scale_var, rgbi, srgb) = match mode {
        0x1 => (Some("fHDRCompressEncode"), false, false),
        0x2 => (Some("fHDRRelativeEncode"), true, false),
        0x3 => (Some("fHDRRelativeEncode"), false, false),
        0x4 => (None, true, false),
        0x5 => (None, false, true),
        0x6 => (Some("fHDRCompressEncode"), false, true),
        0x7 => (Some("fHDRRelativeEncode"), true, true),
        0x8 => (Some("fHDRRelativeEncode"), false, true),
        0x9 => (None, true, true),
        _ => return,
    };
    let _ = writeln!(out, "float4 {name}(float4 color)\n{{");
    if let Some(var_name) = scale_var {
        let scale = resolve_cbuffer_scalar(effect, var_name, globals);
        let _ = writeln!(out, "    color.xyz *= {scale};");
    }
    if rgbi {
        out.push_str(
            "    float y = max(1.0 / max(max(max(color.x, color.y), color.z), 1.0), 0.01);\n",
        );
        if srgb {
            out.push_str(
                "    color.xyz = sqrt(color.xyz * y);\n    return float4(color.xyz, y);\n",
            );
        } else {
            out.push_str("    return float4(color.xyz * y, y);\n");
        }
    } else {
        if srgb {
            out.push_str("    color.xyz = sqrt(color.xyz);\n");
        }
        out.push_str("    return color;\n");
    }
    out.push_str("}\n");
}
