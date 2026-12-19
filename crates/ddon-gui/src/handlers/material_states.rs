//! Decoded render-state summaries (`BlendDesc`, `Rasterizer`, `DepthStencilDesc`) for
//! `rMaterial` inspector display.

use super::material::{DecodedBlend, DecodedDepthStencil, DecodedRasterizer};
use ddon_client::shader::{
    BlendDesc, BlendFactor, BlendOp, ComparisonFunc, DepthStencilDesc, Effect, Object, Rasterizer,
    ResolvedState,
};

pub(super) fn decode_blend(handle: u32, effect: Option<&Effect>) -> DecodedBlend {
    let Some((obj, state)) = effect.and_then(|e| e.resolve_blend(handle)) else {
        return DecodedBlend {
            name: format!("handle 0x{handle:08x}"),
            summary: "unresolved (no effect file or non-blend handle)".to_owned(),
        };
    };
    DecodedBlend {
        name: obj_name(obj, handle),
        summary: format_resolved(&state, format_blend),
    }
}

fn format_blend(desc: &BlendDesc) -> String {
    let enabled = desc.blends(0);
    let color = format!(
        "{:?} {:?} {:?}",
        BlendFactor::of(desc.blend_src),
        BlendOp::of(desc.blend_op),
        BlendFactor::of(desc.blend_dest)
    );
    let alpha = format!(
        "{:?} {:?} {:?}",
        BlendFactor::of(desc.blend_asrc),
        BlendOp::of(desc.blend_aop),
        BlendFactor::of(desc.blend_adest)
    );
    format!(
        "blend={} atc={} color=({color}) alpha=({alpha}) rt_mask={:#04x}",
        if enabled { "on" } else { "off" },
        if desc.atc_enable { "on" } else { "off" },
        desc.blend_enable
    )
}

pub(super) fn decode_rasterizer(handle: u32, effect: Option<&Effect>) -> DecodedRasterizer {
    let Some((obj, state)) = effect.and_then(|e| e.resolve_rasterizer(handle)) else {
        return DecodedRasterizer {
            name: format!("handle 0x{handle:08x}"),
            summary: "unresolved (no effect file or non-rasterizer handle)".to_owned(),
        };
    };
    DecodedRasterizer {
        name: obj_name(obj, handle),
        summary: format_resolved(&state, format_rasterizer),
    }
}

fn format_rasterizer(r: &Rasterizer) -> String {
    let fill = r.fill();
    let cull = r.cull();
    format!(
        "fill={fill} cull={cull} front_ccw={} scissor={} msaa={} dbias={} slope={:.3}",
        r.switches.front_counter,
        r.switches.scissor_enable,
        r.switches.msaa_enable,
        r.dbias,
        r.dbias_slope
    )
}

pub(super) fn decode_depth_stencil(handle: u32, effect: Option<&Effect>) -> DecodedDepthStencil {
    let Some((obj, state)) = effect.and_then(|e| e.resolve_depth_stencil(handle)) else {
        return DecodedDepthStencil {
            name: format!("handle 0x{handle:08x}"),
            summary: "unresolved (no effect file or non-depth-stencil handle)".to_owned(),
        };
    };
    DecodedDepthStencil {
        name: obj_name(obj, handle),
        summary: format_resolved(&state, format_depth_stencil),
    }
}

fn format_depth_stencil(ds: &DepthStencilDesc) -> String {
    format!(
        "depth_test={} depth_write={} func={} stencil={} rmask={:#04x} wmask={:#04x}",
        if ds.depth_enable { "on" } else { "off" },
        if ds.depth_wmask { "on" } else { "off" },
        cmp_name(ds.depth_func),
        if ds.stencil_enable { "on" } else { "off" },
        ds.stencil_rmask,
        ds.stencil_wmask
    )
}

pub(super) fn cmp_name(value: u8) -> String {
    format!("{:?}", ComparisonFunc::of(value))
}

fn format_resolved<T: Clone>(
    state: &ResolvedState<'_, T>,
    format_desc: fn(&T) -> String,
) -> String {
    match state {
        ResolvedState::Decoded(desc) => format_desc(desc.as_ref()),
        ResolvedState::Kept(len) => format!("kept ({len} B)"),
        ResolvedState::OtherKind(kind) => format!("object kind {kind}"),
    }
}

fn obj_name(obj: &Object, handle: u32) -> String {
    obj.name.as_ref().map_or_else(
        || format!("handle 0x{handle:08x}"),
        |t| String::from_utf8_lossy(t.as_bytes()).into_owned(),
    )
}
