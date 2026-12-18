//! `SHADER::playout` input-layout decoding into co-packed per-channel vertex stream slots.

use super::{
    SpkgTextureDimension, SpkgVertexAttr, SpkgVertexAttrKind, sampler_dim, set_reason, text_of,
};
use ddon_client::model::vertex::Format;
use ddon_client::shader::{Effect, InputElement, InputLayout, ObjectBody};
use ddon_client::shader_package::sm3::{Instruction, opcode, register_type};
use ddon_client::shader_package::{Package, Shader as PackageShader};
use std::collections::BTreeMap;

const VS_INPUT_SEMANTICS: [&str; 10] = [
    "POSITION0",
    "NORMAL0",
    "TANGENT0",
    "BINORMAL0",
    "TEXCOORD0",
    "TEXCOORD1",
    "TEXCOORD2",
    "TEXCOORD3",
    "TEXCOORD4",
    "TEXCOORD5",
];

const D3D_USAGES: [&str; 14] = [
    "POSITION",
    "BLENDWEIGHT",
    "BLENDINDICES",
    "NORMAL",
    "PSIZE",
    "TEXCOORD",
    "TANGENT",
    "BINORMAL",
    "TESSFACTOR",
    "POSITIONT",
    "COLOR",
    "FOG",
    "DEPTH",
    "SAMPLE",
];

/// Single scalar channel extracted from a scene vertex or skin influence for co-packed
/// native `.spkg` vertex streams.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpkgVertexChannel {
    /// World/model-space X position.
    PositionX,
    /// World/model-space Y position.
    PositionY,
    /// World/model-space Z position.
    PositionZ,
    /// Surface normal X.
    NormalX,
    /// Surface normal Y.
    NormalY,
    /// Surface normal Z.
    NormalZ,
    /// Surface tangent X.
    TangentX,
    /// Surface tangent Y.
    TangentY,
    /// Surface tangent Z.
    TangentZ,
    /// Bitangent handedness (`+1.0` or `-1.0`).
    TangentW,
    /// Computed binormal X.
    BinormalX,
    /// Computed binormal Y.
    BinormalY,
    /// Computed binormal Z.
    BinormalZ,
    /// Primary texture coordinate U.
    Uv0U,
    /// Primary texture coordinate V.
    Uv0V,
    /// Secondary texture coordinate U.
    Uv1U,
    /// Secondary texture coordinate V.
    Uv1V,
    /// Vertex color red channel.
    ColorR,
    /// Vertex color green channel.
    ColorG,
    /// Vertex color blue channel.
    ColorB,
    /// Vertex color alpha channel.
    ColorA,
    /// Skin joint index `k` (`0..=3`).
    JointIndex(u8),
    /// Skin blend weight `k` (`0..=3`).
    JointWeight(u8),
    /// Baked ambient occlusion (`1.0` default).
    Occlusion,
    /// Constant `0.0`.
    ConstZero,
    /// Constant `1.0`.
    ConstOne,
}

/// Scalar encoding transform applied when packing a [`SpkgVertexChannel`] into `f32`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpkgChannelTransform {
    /// Emit the channel value unchanged.
    Identity,
    /// Map signed `[-1.0, 1.0]` into `[0.0, 1.0]` (`v.clamp(-1.0, 1.0) * 0.5 + 0.5`) for
    /// packed inputs decoded by `* 2.0 - 1.0` in the vertex shader (`Format::S8N`, `Format::Scmp3N`).
    SignedNormToUnorm,
    /// Pre-bias `Format::U16` (`v - 32768.0`) for inputs decoded by `+ 32768.0` in the vertex shader.
    U16Bias,
    /// Pre-bias `Format::S8` (`v + 128.0`) for inputs decoded by `- 128.0` in the vertex shader.
    S8Bias,
    /// Inverse of `Format::U8NL` (`(1.001 * v) / (1.0 + v)`) for inputs decoded by `v / (1.001 - v)`.
    U8nlCurve,
}

/// One `vec4<f32>` `@location(location)` input slot in a co-packed native `.spkg` vertex buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SpkgVertexSlot {
    /// WGSL `@location(N)` index in `vs_main` (DX9 input register number `vN`).
    pub location: u32,
    /// Four channel sources and encoding transforms packed into `(x, y, z, w)`.
    pub channels: [(SpkgVertexChannel, SpkgChannelTransform); 4],
}

/// Complete co-packed vertex buffer layout required by a native `.spkg` vertex shader.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct SpkgVertexLayout {
    /// Ordered `@location(N)` `vec4<f32>` slots; vertex stride is `slots.len() * 16` bytes.
    pub slots: Vec<SpkgVertexSlot>,
}

/// Resolved hardware vertex-input slots keyed by canonical SM3 semantic (`POSITION0`, `NORMAL0`, ...).
pub(super) struct PlayoutTable {
    slots_by_semantic: BTreeMap<String, [(SpkgVertexChannel, SpkgChannelTransform); 4]>,
}

impl PlayoutTable {
    /// Builds packed hardware input slots from `shader.playout` (`package.inputs` -> `effect`
    /// `InputLayout` objects); returns `None` when `playout` or any layout fails to resolve.
    pub(super) fn build(
        effect: &Effect,
        package: &Package,
        shader: &PackageShader,
    ) -> Option<Self> {
        let playout_idx = usize::try_from(shader.playout.0).ok()?;
        let shader_input = package.inputs.get(playout_idx)?;
        let mut resolved: Vec<(usize, &InputLayout)> = Vec::new();
        for (stream, handle) in shader_input.layouts.into_iter().enumerate() {
            if handle == 0 {
                continue;
            }
            let Ok(obj) = effect.object_by_handle(handle) else {
                continue;
            };
            let ObjectBody::InputLayout(layout) = &obj.body else {
                continue;
            };
            resolved.push((stream, layout));
        }
        if resolved.is_empty() {
            return None;
        }

        let mut slots: Vec<HwSlot> = Vec::new();
        for (stream, layout) in resolved {
            pack_stream_elements(stream, layout, &mut slots);
        }
        if slots.is_empty() {
            return None;
        }

        let mut slots_by_semantic = BTreeMap::new();
        for slot in slots {
            let channels = slot.lanes.map(|lane| {
                lane.unwrap_or((SpkgVertexChannel::ConstZero, SpkgChannelTransform::Identity))
            });
            slots_by_semantic.insert(slot.semantic, channels);
        }
        Some(Self { slots_by_semantic })
    }

    pub(super) fn slot_for(
        &self,
        usage: u32,
        index: u32,
    ) -> Option<[(SpkgVertexChannel, SpkgChannelTransform); 4]> {
        let sem = canonical_sm3_semantic(usage, index)?;
        self.slots_by_semantic.get(&sem).copied()
    }
}

pub(super) fn scan_vs_declarations(
    instructions: &[Instruction],
    playout: Option<&PlayoutTable>,
    fallback_reason: &mut Option<String>,
) -> (
    Vec<SpkgVertexAttr>,
    Option<SpkgVertexLayout>,
    BTreeMap<u8, SpkgTextureDimension>,
) {
    let mut attrs = Vec::new();
    let mut inputs = Vec::new();
    let mut samplers = BTreeMap::new();
    for inst in instructions {
        if inst.opcode != opcode::DCL {
            continue;
        }
        let (Some(&usage_tok), Some(&reg_tok)) = (inst.tokens.first(), inst.tokens.get(1)) else {
            continue;
        };
        let reg = ddon_client::shader_package::sm3::Param::read(reg_tok, None).register;
        match reg.kind {
            register_type::INPUT => {
                let usage = usage_tok & 0x1f;
                let index = (usage_tok >> 16) & 0xf;
                inputs.push((reg.number, usage, index));
                if let Some(kind) = map_vertex_attr(usage, index) {
                    attrs.push(SpkgVertexAttr {
                        location: reg.number,
                        kind,
                    });
                }
            }
            register_type::SAMPLER => {
                if let (Ok(slot), Some(dim)) = (
                    u8::try_from(reg.number),
                    sampler_dim((usage_tok >> 27) & 0xf),
                ) {
                    samplers.insert(slot, dim);
                }
            }
            _ => {}
        }
    }

    let layout = resolve_inputs_from_playout(playout, &inputs);
    if layout.is_none() {
        for &(_, usage, index) in &inputs {
            if map_vertex_attr(usage, index).is_none() {
                set_reason(
                    fallback_reason,
                    format!(
                        "vertex shader requires unmapped input attribute (usage {usage}, index {index})"
                    ),
                );
            }
        }
    }
    (attrs, layout, samplers)
}

fn resolve_inputs_from_playout(
    playout: Option<&PlayoutTable>,
    inputs: &[(u32, u32, u32)],
) -> Option<SpkgVertexLayout> {
    let table = playout?;
    if inputs.is_empty() {
        return None;
    }
    let mut slots = Vec::with_capacity(inputs.len());
    for &(location, usage, index) in inputs {
        let channels = table.slot_for(usage, index)?;
        slots.push(SpkgVertexSlot { location, channels });
    }
    slots.sort_by_key(|s| s.location);
    slots.dedup_by_key(|s| s.location);
    Some(SpkgVertexLayout { slots })
}

const fn map_vertex_attr(usage: u32, index: u32) -> Option<SpkgVertexAttrKind> {
    match (usage, index) {
        (0, 0) => Some(SpkgVertexAttrKind::Position),
        (3, 0) => Some(SpkgVertexAttrKind::Normal),
        (6, 0) => Some(SpkgVertexAttrKind::Tangent),
        (5, 0) => Some(SpkgVertexAttrKind::Uv0),
        (5, 1) => Some(SpkgVertexAttrKind::Uv1),
        (10, 0) => Some(SpkgVertexAttrKind::Color),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HwKind {
    Float32,
    Float16,
    Short,
    ShortN,
    UShortN,
    UByte,
    UByteN,
    Packed3N,
    Color4N,
}

impl HwKind {
    const fn of(format: Format) -> Self {
        match format {
            Format::F32 => Self::Float32,
            Format::F16 => Self::Float16,
            Format::S16 | Format::U16 => Self::Short,
            Format::S16N => Self::ShortN,
            Format::U16N => Self::UShortN,
            Format::S8 | Format::U8 => Self::UByte,
            Format::S8N | Format::U8N | Format::U8NL => Self::UByteN,
            Format::Scmp3N | Format::Ucmp3N => Self::Packed3N,
            Format::Color4N => Self::Color4N,
        }
    }

    const fn can_copack(self) -> bool {
        !matches!(self, Self::Packed3N | Self::Color4N)
    }
}

#[derive(Clone, Debug)]
struct HwSlot {
    semantic: String,
    kind: HwKind,
    used_lanes: usize,
    end_offset: usize,
    stream: usize,
    lanes: [Option<(SpkgVertexChannel, SpkgChannelTransform)>; 4],
}

#[derive(Clone, Copy, Debug)]
struct SliceRef {
    slot: usize,
    lane_start: usize,
    lane_count: usize,
}

fn pack_stream_elements(stream: usize, layout: &InputLayout, slots: &mut Vec<HwSlot>) {
    let mut elems: Vec<&InputElement> = layout.elements.iter().collect();
    elems.sort_by_key(|e| e.offset);
    let mut offset_map: BTreeMap<u16, (usize, usize, usize)> = BTreeMap::new();

    for elem in elems {
        let Some(fmt) = Format::from_ief(elem.format) else {
            continue;
        };
        let kind = HwKind::of(fmt);
        let transform = channel_transform(fmt);
        let total_values = usize::from(elem.count) * fmt.values();
        let byte_size = usize::from(elem.count) * fmt.size();
        if total_values == 0 {
            continue;
        }
        let is_identity_short = fmt == Format::S16;

        let slices = if let Some(&(slot, lane_start, lane_count)) = offset_map.get(&elem.offset) {
            vec![SliceRef {
                slot,
                lane_start,
                lane_count: lane_count.min(total_values),
            }]
        } else {
            let allocated = allocate_slices(
                slots,
                stream,
                usize::from(elem.offset),
                byte_size,
                total_values,
                kind,
                is_identity_short,
            );
            if let Some(first) = allocated.first() {
                offset_map.insert(
                    elem.offset,
                    (first.slot, first.lane_start, first.lane_count),
                );
            }
            allocated
        };

        let Some(sname) = elem.sname.as_ref().map(text_of) else {
            continue;
        };
        let start_comp = usize::from(elem.start) * fmt.values();
        let mut comp_cursor = 0usize;
        for slice in slices {
            let Some(hw_slot) = slots.get_mut(slice.slot) else {
                continue;
            };
            for lane_off in 0..slice.lane_count {
                let comp = start_comp + comp_cursor;
                comp_cursor += 1;
                if let Some(dst) = hw_slot.lanes.get_mut(slice.lane_start + lane_off)
                    && dst.is_none()
                    && let Some(ch) = map_element_channel(&sname, elem.sindex, comp)
                {
                    let tr = if matches!(
                        ch,
                        SpkgVertexChannel::ConstZero | SpkgVertexChannel::ConstOne
                    ) {
                        SpkgChannelTransform::Identity
                    } else {
                        transform
                    };
                    *dst = Some((ch, tr));
                }
            }
        }
    }
}

fn allocate_slices(
    slots: &mut Vec<HwSlot>,
    stream: usize,
    elem_offset: usize,
    byte_size: usize,
    total_values: usize,
    kind: HwKind,
    is_identity_short: bool,
) -> Vec<SliceRef> {
    let mut slices = Vec::new();
    let mut remaining = total_values;
    let mut cur_offset = elem_offset;
    let bytes_per_val = byte_size.checked_div(total_values).unwrap_or(4);

    while remaining > 0 {
        let merge_short_joint = slots.last().is_some_and(|last| {
            last.stream == stream
                && last.kind == HwKind::ShortN
                && kind == HwKind::Short
                && is_identity_short
                && last.end_offset == cur_offset
                && last.used_lanes < 4
                && last.used_lanes + remaining <= 4
        });
        let can_merge = merge_short_joint
            || slots.last().is_some_and(|last| {
                last.stream == stream
                    && kind.can_copack()
                    && last.kind == kind
                    && last.end_offset == cur_offset
                    && last.used_lanes < 4
                    && (kind == HwKind::Float32 || last.used_lanes + remaining <= 4)
            });

        let slot_idx_prev = slots.len().saturating_sub(1);
        if can_merge && let Some(last) = slots.last_mut() {
            let take = remaining.min(4 - last.used_lanes);
            let lane_start = last.used_lanes;
            last.used_lanes += take;
            last.end_offset += take * bytes_per_val;
            slices.push(SliceRef {
                slot: slot_idx_prev,
                lane_start,
                lane_count: take,
            });
            remaining -= take;
            cur_offset += take * bytes_per_val;
            continue;
        }

        let take = remaining.min(4);
        let slot_idx = slots.len();
        let semantic = sequential_semantic(slot_idx);
        let step_bytes = if kind == HwKind::Packed3N || kind == HwKind::Color4N {
            byte_size
        } else {
            take * bytes_per_val
        };
        slots.push(HwSlot {
            semantic,
            kind,
            used_lanes: take,
            end_offset: cur_offset + step_bytes,
            stream,
            lanes: [None; 4],
        });
        slices.push(SliceRef {
            slot: slot_idx,
            lane_start: 0,
            lane_count: take,
        });
        remaining -= take;
        cur_offset += step_bytes;
    }
    slices
}

const fn channel_transform(format: Format) -> SpkgChannelTransform {
    match format {
        Format::S8N | Format::Scmp3N => SpkgChannelTransform::SignedNormToUnorm,
        Format::U16 => SpkgChannelTransform::U16Bias,
        Format::S8 => SpkgChannelTransform::S8Bias,
        Format::U8NL => SpkgChannelTransform::U8nlCurve,
        _ => SpkgChannelTransform::Identity,
    }
}

fn sequential_semantic(slot: usize) -> String {
    VS_INPUT_SEMANTICS.get(slot).map_or_else(
        || format!("TEXCOORD{}", slot.saturating_sub(4)),
        |s| (*s).to_owned(),
    )
}

fn canonical_sm3_semantic(usage: u32, index: u32) -> Option<String> {
    let base = D3D_USAGES.get(usize::try_from(usage).ok()?)?;
    Some(format!("{base}{index}"))
}

fn map_element_channel(sname: &str, sindex: u8, comp: usize) -> Option<SpkgVertexChannel> {
    let upper = sname.to_ascii_uppercase();
    match upper.as_str() {
        "POSITION" | "OS_POSITION" | "VTXPOSITION" if sindex == 0 => [
            SpkgVertexChannel::PositionX,
            SpkgVertexChannel::PositionY,
            SpkgVertexChannel::PositionZ,
            SpkgVertexChannel::ConstOne,
        ]
        .get(comp)
        .copied(),
        "NORMAL" if sindex == 0 => [
            SpkgVertexChannel::NormalX,
            SpkgVertexChannel::NormalY,
            SpkgVertexChannel::NormalZ,
            SpkgVertexChannel::ConstZero,
        ]
        .get(comp)
        .copied(),
        "TANGENT" if sindex == 0 => [
            SpkgVertexChannel::TangentX,
            SpkgVertexChannel::TangentY,
            SpkgVertexChannel::TangentZ,
            SpkgVertexChannel::TangentW,
        ]
        .get(comp)
        .copied(),
        "BINORMAL" if sindex == 0 => [
            SpkgVertexChannel::BinormalX,
            SpkgVertexChannel::BinormalY,
            SpkgVertexChannel::BinormalZ,
            SpkgVertexChannel::ConstZero,
        ]
        .get(comp)
        .copied(),
        "UV_PRIMARY" | "UV_BASEMAP" if sindex == 0 => Some(uv_comp(0, comp)),
        "UV_SECONDARY" | "UV_NORMALMAP" if sindex == 0 => Some(uv_comp(1, comp)),
        "UV_UNIQUE" | "UV_EXTEND" | "UV_ALPHAMAP" if sindex == 0 => {
            Some(SpkgVertexChannel::ConstZero)
        }
        "TEXCOORD" => Some(uv_comp(sindex, comp)),
        "LIGHTMAP" => Some(uv_comp(1, comp)),
        "COLOR" | "VERTEXCOLOR" | "COLOR_BLEND" if sindex == 0 => [
            SpkgVertexChannel::ColorR,
            SpkgVertexChannel::ColorG,
            SpkgVertexChannel::ColorB,
            SpkgVertexChannel::ColorA,
        ]
        .get(comp)
        .copied(),
        "VERTEXALPHA" if sindex == 0 => Some(first_or_one(comp, SpkgVertexChannel::ColorA)),
        "COLOR" if sindex == 1 => Some(first_or_one(comp, SpkgVertexChannel::ColorA)),
        "OCCLUSION" | "AMBOCC" if sindex == 0 => {
            Some(first_or_one(comp, SpkgVertexChannel::Occlusion))
        }
        "JOINT" | "BLENDINDICES" => Some(skin_comp(sindex, comp, SpkgVertexChannel::JointIndex)),
        "WEIGHT" | "BLENDWEIGHT" => Some(skin_comp(sindex, comp, SpkgVertexChannel::JointWeight)),
        "INSTANCE_COLOR" if sindex == 0 => Some(SpkgVertexChannel::ConstOne),
        _ => None,
    }
}

const fn uv_comp(set: u8, comp: usize) -> SpkgVertexChannel {
    match (set, comp) {
        (0, 0) => SpkgVertexChannel::Uv0U,
        (0, 1) => SpkgVertexChannel::Uv0V,
        (1, 0) => SpkgVertexChannel::Uv1U,
        (1, 1) => SpkgVertexChannel::Uv1V,
        _ => SpkgVertexChannel::ConstZero,
    }
}

const fn first_or_one(comp: usize, first: SpkgVertexChannel) -> SpkgVertexChannel {
    if comp == 0 {
        first
    } else {
        SpkgVertexChannel::ConstOne
    }
}

fn skin_comp(sindex: u8, comp: usize, build: fn(u8) -> SpkgVertexChannel) -> SpkgVertexChannel {
    if sindex == 0 && comp < 4 {
        u8::try_from(comp).map_or(SpkgVertexChannel::ConstZero, build)
    } else {
        SpkgVertexChannel::ConstZero
    }
}
