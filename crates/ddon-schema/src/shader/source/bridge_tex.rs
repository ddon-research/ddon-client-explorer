//! Texture fetch decoding (`texture_crc` low byte) for Direct3D 9 shader bridge programs.

use crate::shader::{Effect, ObjectBody};
use crate::shader_package::key::States;
use std::collections::BTreeSet;
use std::fmt::Write as _;

/// Returns the constant `float4(...)` fallback for an unbound texture (`States::crc == 0`).
pub(super) fn unbound_texture_literal(effect: &Effect, texture_index: u16) -> Option<String> {
    let object = effect.object(usize::from(texture_index))?;
    let ObjectBody::Texture(texture) = &object.body else {
        return None;
    };
    let fmt = |value: f32| {
        if value.is_finite() {
            format!("{value:?}")
        } else {
            format!("asfloat(0x{:08x})", value.to_bits())
        }
    };
    Some(format!(
        "float4({}, {}, {}, {})",
        fmt(texture.values[0]),
        fmt(texture.values[1]),
        fmt(texture.values[2]),
        fmt(texture.values[3]),
    ))
}

/// Returns the supported texture decode mode (`crc & 0xff`) for `texture_index`, if any.
pub(super) fn decode_mode_of(states: Option<&States>, texture_index: u16) -> Option<u8> {
    let crc = states?.crc(usize::from(texture_index)).ok()?;
    let mode = u8::try_from(crc & 0xff).ok()?;
    is_supported_decode_mode(mode).then_some(mode)
}

const fn is_supported_decode_mode(mode: u8) -> bool {
    matches!(
        mode,
        0x03 | 0x05 | 0x08 | 0x0a | 0x15 | 0x16 | 0x80 | 0x85 | 0x88
    )
}

/// Wraps a `tex*` call expression with its mode helper and records the mode as used.
pub(super) fn wrap_texture_sample(expr: &str, mode: u8, decode_modes: &mut BTreeSet<u8>) -> String {
    decode_modes.insert(mode);
    format!("__ddon_decode_tex_{mode:02x}({expr})")
}

/// Emits helper functions only for the texture decode modes actually used by the program.
pub(super) fn emit_decode_helpers(out: &mut String, modes: &BTreeSet<u8>) {
    for &mode in modes {
        match mode {
            0x03 => out.push_str(
                "float4 __ddon_decode_tex_03(float4 s)\n\
                 {\n\
                     s.xy = (s.wy - (127.0 / 255.0)) * 2.0;\n\
                     float zz = 1.0 - s.x * s.x - s.y * s.y;\n\
                     s.z = (zz < 0.0001) ? 0.01 : sqrt(zz);\n\
                     return s;\n\
                 }\n",
            ),
            0x05 => out.push_str(
                "float4 __ddon_decode_tex_05(float4 s)\n\
                 {\n\
                     return s.yyyy;\n\
                 }\n",
            ),
            0x08 => out.push_str(
                "float4 __ddon_decode_tex_08(float4 s)\n\
                 {\n\
                     s.xyz = s.xyz / s.w;\n\
                     return s;\n\
                 }\n",
            ),
            0x0a => out.push_str(
                "float4 __ddon_decode_tex_0a(float4 s)\n\
                 {\n\
                     float d = dot(s.xyz, float3(1.0, 1.0 / 255.0, 1.0 / 65025.0));\n\
                     return float4(d, d, d, d);\n\
                 }\n",
            ),
            0x15 | 0x16 => {
                let rgb_expr = if mode == 0x16 { "pow(rgb, 2.2)" } else { "rgb" };
                let _ = writeln!(
                    out,
                    "float4 __ddon_decode_tex_{mode:02x}(float4 s)\n\
                     {{\n\
                         float Cr = s.x - (123.0 / 255.0);\n\
                         float Cb = s.z - (123.0 / 255.0);\n\
                         float Y = s.w;\n\
                         float A = s.y;\n\
                         float3 rgb = saturate(float3(\n\
                             Y + 1.402 * Cr,\n\
                             Y - 0.34414 * Cb - 0.71414 * Cr,\n\
                             Y + 1.772 * Cb\n\
                         ));\n\
                         return float4({rgb_expr}, A);\n\
                     }}"
                );
            }
            0x80 => out.push_str(
                "float4 __ddon_decode_tex_80(float4 s)\n\
                 {\n\
                     s.xyz = s.xyz * s.xyz;\n\
                     return s;\n\
                 }\n",
            ),
            0x85 => out.push_str(
                "float4 __ddon_decode_tex_85(float4 s)\n\
                 {\n\
                     s = s.yyyy;\n\
                     s.xyz = s.xyz * s.xyz;\n\
                     return s;\n\
                 }\n",
            ),
            0x88 => out.push_str(
                "float4 __ddon_decode_tex_88(float4 s)\n\
                 {\n\
                     s.xyz = (s.xyz * s.xyz) / s.w;\n\
                     return s;\n\
                 }\n",
            ),
            _ => {}
        }
    }
}
