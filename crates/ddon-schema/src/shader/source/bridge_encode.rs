//! Render-target output encoding helpers (`FOutputEncode*`, `encode_targets`).

use super::Global;
use super::bridge::resolve_cbuffer_scalar;
use crate::shader::Effect;
use std::fmt::Write as _;

/// Emits any `FOutputEncode*` helper required by `encode_targets` and returns its name.
pub(super) fn emit_encode_helper(
    out: &mut String,
    effect: &Effect,
    encode_targets: u32,
    globals: &mut Vec<Global>,
) -> Option<&'static str> {
    match encode_targets {
        0x4 => {
            out.push_str(
                "float4 __ddon_encode_04(float4 color)\n\
                 {\n\
                     float y = max(1.0 / max(max(max(color.x, color.y), color.z), 1.0), 0.01);\n\
                     return float4(color.xyz * y, y);\n\
                 }\n",
            );
            Some("__ddon_encode_04")
        }
        0x5 => {
            out.push_str(
                "float4 __ddon_encode_05(float4 color)\n\
                 {\n\
                     color.xyz = sqrt(color.xyz);\n\
                     return color;\n\
                 }\n",
            );
            Some("__ddon_encode_05")
        }
        0x6 => {
            let hdr = resolve_cbuffer_scalar(effect, "fHDRCompressEncode", globals);
            let _ = writeln!(
                out,
                "float4 __ddon_encode_06(float4 color)\n\
                 {{\n\
                     color.xyz *= {hdr};\n\
                     color.xyz = sqrt(color.xyz);\n\
                     return color;\n\
                 }}"
            );
            Some("__ddon_encode_06")
        }
        0x9 => {
            out.push_str(
                "float4 __ddon_encode_09(float4 color)\n\
                 {\n\
                     float y = max(1.0 / max(max(max(color.x, color.y), color.z), 1.0), 0.01);\n\
                     color.xyz = sqrt(color.xyz * y);\n\
                     return float4(color.xyz, y);\n\
                 }\n",
            );
            Some("__ddon_encode_09")
        }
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
            Some("__ddon_encode_0a")
        }
        0xc => {
            out.push_str(
                "float4 __ddon_encode_0c(float4 color)\n\
                 {\n\
                     return float4(color.xy, 0.0, 1.0);\n\
                 }\n",
            );
            Some("__ddon_encode_0c")
        }
        _ => None,
    }
}
