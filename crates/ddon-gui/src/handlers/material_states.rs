//! Decoded render-state summaries (`BlendDesc`, `Rasterizer`, `DepthStencilDesc`) for
//! `rMaterial` inspector display.

use super::material::{DecodedBlend, DecodedDepthStencil, DecodedRasterizer};
use ddon_client::Layout;
use ddon_client::shader::{
    BlendDesc, BlendFactor, BlendOp, ComparisonFunc, DepthStencilDesc, Effect, Object, ObjectBody,
    ObjectHandle, Rasterizer,
};

pub(super) fn decode_blend(handle: u32, effect: Option<&Effect>) -> DecodedBlend {
    let fallback = DecodedBlend {
        name: format!("handle 0x{handle:08x}"),
        summary: "unresolved (no effect file or non-blend handle)".to_owned(),
    };
    let Some(obj) = effect.and_then(|e| resolve_state_object(e, handle)) else {
        return fallback;
    };
    let name = obj_name(obj, handle);
    let summary = match &obj.body {
        ObjectBody::Blend(desc) => format_blend(desc),
        ObjectBody::Kept(kept) => BlendDesc::read(&kept.bytes, Layout::Pc).map_or_else(
            || format!("kept ({} B)", kept.bytes.len()),
            |d| format_blend(&d),
        ),
        _ => format!("object kind {}", obj.kind),
    };
    DecodedBlend { name, summary }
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
    let fallback = DecodedRasterizer {
        name: format!("handle 0x{handle:08x}"),
        summary: "unresolved (no effect file or non-rasterizer handle)".to_owned(),
    };
    let Some(obj) = effect.and_then(|e| resolve_state_object(e, handle)) else {
        return fallback;
    };
    let name = obj_name(obj, handle);
    let summary = match &obj.body {
        ObjectBody::Rasterizer(rast) => format_rasterizer(rast),
        ObjectBody::Kept(kept) => format!("kept ({} B)", kept.bytes.len()),
        _ => format!("object kind {}", obj.kind),
    };
    DecodedRasterizer { name, summary }
}

fn format_rasterizer(r: &Rasterizer) -> String {
    let fill = match r.fill_mode {
        0 | 3 => "Solid",
        2 => "Wireframe",
        1 => "Point",
        other => return format!("fill={other} cull={}", cull_name(r.cull_mode)),
    };
    format!(
        "fill={fill} cull={} front_ccw={} scissor={} msaa={} dbias={} slope={:.3}",
        cull_name(r.cull_mode),
        r.switches.front_counter,
        r.switches.scissor_enable,
        r.switches.msaa_enable,
        r.dbias,
        r.dbias_slope
    )
}

const fn cull_name(mode: u8) -> &'static str {
    match mode {
        0 | 1 => "None",
        2 => "Front",
        3 => "Back",
        _ => "Other",
    }
}

pub(super) fn decode_depth_stencil(handle: u32, effect: Option<&Effect>) -> DecodedDepthStencil {
    let fallback = DecodedDepthStencil {
        name: format!("handle 0x{handle:08x}"),
        summary: "unresolved (no effect file or non-depth-stencil handle)".to_owned(),
    };
    let Some(obj) = effect.and_then(|e| resolve_state_object(e, handle)) else {
        return fallback;
    };
    let name = obj_name(obj, handle);
    let summary = match &obj.body {
        ObjectBody::DepthStencil(ds) => format_depth_stencil(ds),
        ObjectBody::Kept(kept) => DepthStencilDesc::read(&kept.bytes).map_or_else(
            || format!("kept ({} B)", kept.bytes.len()),
            |d| format_depth_stencil(&d),
        ),
        _ => format!("object kind {}", obj.kind),
    };
    DecodedDepthStencil { name, summary }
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

fn resolve_state_object(effect: &Effect, handle: u32) -> Option<&Object> {
    effect
        .object_by_handle(handle)
        .ok()
        .or_else(|| effect.object(ObjectHandle(handle).index_usize()))
}

fn obj_name(obj: &Object, handle: u32) -> String {
    obj.name.as_ref().map_or_else(
        || format!("handle 0x{handle:08x}"),
        |t| String::from_utf8_lossy(t.as_bytes()).into_owned(),
    )
}
