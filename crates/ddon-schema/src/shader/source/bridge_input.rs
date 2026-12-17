//! Vertex input stream co-packing (`RequestHead::layouts`) and `IEF_*` prologue
//! decompression for Direct3D 9 shader bridge vertex shaders.

use super::direct3d9::vertex_input_semantic;
use super::text_of;
use super::wrapper::{entry_default, scalar_cols, struct_slot};
use crate::model::vertex::Format;
use crate::shader::{Effect, FunctionBody, InputLayout, ObjectBody, Variable};
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// Sequential D3D9 vertex-input semantic table used by `vs_3_0` in the client package.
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DecodeKind {
    Identity,
    SignedNorm,
    U16Bias,
    S8Bias,
    U8nlCurve,
    ShortNToInt,
}

impl DecodeKind {
    const fn of(format: Format) -> Self {
        match format {
            Format::S8N | Format::Scmp3N => Self::SignedNorm,
            Format::U16 => Self::U16Bias,
            Format::S8 => Self::S8Bias,
            Format::U8NL => Self::U8nlCurve,
            _ => Self::Identity,
        }
    }

    fn apply(self, expr: &str, _count: usize) -> String {
        match self {
            Self::Identity => expr.to_owned(),
            Self::SignedNorm => format!("({expr} * 2.0 - 1.0)"),
            Self::U16Bias => format!("({expr} + 32768.0)"),
            Self::S8Bias => format!("({expr} - 128.0)"),
            Self::U8nlCurve => format!("({expr} / (1.001 - {expr}))"),
            Self::ShortNToInt => format!("floor({expr} * 32768.0)"),
        }
    }
}

/// One hardware vertex input register (`v0..vN`).
#[derive(Clone, Debug)]
struct HwSlot {
    semantic: String,
    kind: HwKind,
    used_lanes: usize,
    end_offset: usize,
    stream: usize,
}

/// A contiguous slice of components within one hardware `v#` register feeding a semantic.
#[derive(Clone, Debug)]
struct ElementSlice {
    slot: usize,
    lane_start: usize,
    lane_count: usize,
    decode: DecodeKind,
}

/// All packed hardware slots and semantic-to-slice bindings built from `RequestHead::layouts`.
pub(super) struct PackedVertexInputs {
    slots: Vec<HwSlot>,
    /// Keyed by canonical `vertex_input_semantic(sname, sindex)`.
    by_semantic: BTreeMap<String, Vec<SemanticRange>>,
}

#[derive(Clone, Debug)]
struct SemanticRange {
    start: usize,
    slices: Vec<ElementSlice>,
}

impl PackedVertexInputs {
    /// Builds packed hardware vertex input slots from `layouts`, returning `None` if no
    /// active `InputLayout` resolves from `effect`.
    pub(super) fn build(effect: &Effect, layouts: [u32; 4]) -> Option<Self> {
        let mut resolved: Vec<(usize, &InputLayout)> = Vec::new();
        for (stream, handle) in layouts.into_iter().enumerate() {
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
        let mut by_semantic: BTreeMap<String, Vec<SemanticRange>> = BTreeMap::new();

        for (stream, layout) in resolved {
            // Map `(offset)` within this stream for aliased elements that share the same bytes.
            let mut elems: Vec<_> = layout.elements.iter().collect();
            elems.sort_by_key(|e| e.offset);
            let mut offset_map: BTreeMap<u16, (usize, usize, usize)> = BTreeMap::new();
            for elem in elems {
                let Some(fmt) = Format::from_ief(elem.format) else {
                    continue;
                };
                let kind = HwKind::of(fmt);
                let decode = DecodeKind::of(fmt);
                let total_values = usize::from(elem.count) * fmt.values();
                let byte_size = usize::from(elem.count) * fmt.size();
                if total_values == 0 {
                    continue;
                }

                let slices =
                    if let Some(&(slot, lane_start, lane_count)) = offset_map.get(&elem.offset) {
                        let alias_decode = if kind == HwKind::Short
                            && decode == DecodeKind::Identity
                            && slots.get(slot).is_some_and(|s| s.kind == HwKind::ShortN)
                        {
                            DecodeKind::ShortNToInt
                        } else {
                            decode
                        };
                        vec![ElementSlice {
                            slot,
                            lane_start,
                            lane_count: lane_count.min(total_values),
                            decode: alias_decode,
                        }]
                    } else {
                        let allocated = allocate_slices(
                            &mut slots,
                            stream,
                            usize::from(elem.offset),
                            byte_size,
                            total_values,
                            kind,
                            decode,
                        );
                        if let Some(first) = allocated.first() {
                            offset_map.insert(
                                elem.offset,
                                (first.slot, first.lane_start, first.lane_count),
                            );
                        }
                        allocated
                    };

                if let Some(sname) = elem.sname.as_ref() {
                    let sem = vertex_input_semantic(&text_of(sname), elem.sindex);
                    let start = usize::from(elem.start) * fmt.values();
                    by_semantic
                        .entry(sem)
                        .or_default()
                        .push(SemanticRange { start, slices });
                }
            }
        }

        if slots.is_empty() {
            return None;
        }
        Some(Self { slots, by_semantic })
    }

    /// Emits `struct __BRIDGE_VS_IN` and returns `(param_decl, preamble_lines, call_args)`.
    pub(super) fn emit_wrapper_inputs(
        &self,
        out: &mut String,
        effect: &Effect,
        body: &FunctionBody,
        structs: &BTreeMap<usize, Vec<Variable>>,
    ) -> (Vec<String>, String, Vec<String>) {
        out.push_str("struct __BRIDGE_VS_IN\n{\n");
        for (idx, slot) in self.slots.iter().enumerate() {
            let ty = vec_type(slot.used_lanes.clamp(1, 4));
            let _ = writeln!(out, "    {ty} __v{idx} : {};", slot.semantic);
        }
        out.push_str("};\n");

        let params = vec!["__BRIDGE_VS_IN __in".to_owned()];
        let mut preamble = String::new();
        let mut call_args = Vec::new();

        for (idx, arg) in body
            .locals
            .iter()
            .take(usize::from(body.arguments))
            .enumerate()
        {
            let arg_name = arg
                .name
                .as_ref()
                .map_or_else(|| format!("__a{idx}"), text_of);
            let is_out = arg.attr & 0x400 != 0 && arg.attr & 0x800 == 0;
            if is_out {
                call_args.push(arg_name);
                continue;
            }
            if let Some(slot) = struct_slot(arg)
                && let Some(members) = structs.get(&slot)
            {
                let struct_name = effect.object_name(u16::try_from(slot).unwrap_or(0));
                let _ = writeln!(preamble, "    {struct_name} {arg_name} = ({struct_name})0;");
                for member in members {
                    let m_name = member.name.as_ref().map_or_else(String::new, text_of);
                    self.emit_variable_assign(
                        &mut preamble,
                        &format!("{arg_name}.{m_name}"),
                        member,
                    );
                }
            } else {
                let ty = effect.variable_type(arg);
                let default = entry_default(arg);
                if default.is_empty() {
                    let _ = writeln!(preamble, "    {ty} {arg_name} = ({ty})0;");
                } else {
                    let _ = writeln!(preamble, "    {ty} {arg_name}{default};");
                }
                self.emit_variable_assign(&mut preamble, &arg_name, arg);
            }
            call_args.push(arg_name);
        }
        (params, preamble, call_args)
    }

    fn emit_variable_assign(&self, out: &mut String, target: &str, var: &Variable) {
        let Some(sname) = var.sname.as_ref() else {
            return;
        };
        let sname_str = text_of(sname);
        let sem = vertex_input_semantic(&sname_str, var.sindex);
        let Some(ranges) = self.by_semantic.get(&sem) else {
            if let Some(default_expr) = unbound_input_default(&sname_str, scalar_cols(var)) {
                let _ = writeln!(out, "    {target} = {default_expr};");
            }
            return;
        };

        let elements = usize::try_from(var.type_info >> 20).unwrap_or(1).max(1);
        let cols = if var.ctype == 4 {
            usize::try_from((var.type_info >> 4) & 0xf)
                .unwrap_or(1)
                .max(1)
        } else {
            usize::from(scalar_cols(var)).max(1)
        };
        let rows = if var.ctype == 4 {
            usize::try_from((var.type_info >> 8) & 0xf)
                .unwrap_or(1)
                .max(1)
        } else {
            1
        };

        if elements > 1 {
            emit_array_assign(out, target, ranges, elements);
            return;
        }
        if rows > 1 {
            emit_matrix_assign(out, target, ranges, rows, cols);
            return;
        }
        emit_scalar_vec_assign(out, target, ranges, cols);
    }
}

fn emit_array_assign(out: &mut String, target: &str, ranges: &[SemanticRange], elements: usize) {
    for range in ranges {
        let mut cursor = range.start;
        for slice in &range.slices {
            for comp in 0..slice.lane_count {
                if cursor >= elements {
                    break;
                }
                let ch = lane_char(slice.lane_start + comp);
                let raw = format!("__in.__v{}.{ch}", slice.slot);
                let decoded = slice.decode.apply(&raw, 1);
                let _ = writeln!(out, "    {target}[{cursor}] = {decoded};");
                cursor += 1;
            }
        }
    }
}

fn emit_matrix_assign(
    out: &mut String,
    target: &str,
    ranges: &[SemanticRange],
    rows: usize,
    cols: usize,
) {
    let mut row = 0usize;
    let mut col = 0usize;
    for range in ranges {
        for slice in &range.slices {
            if row >= rows {
                return;
            }
            if cols > 1
                && col == 0
                && slice.lane_count >= cols
                && slice.lane_count < cols * (rows - row)
            {
                for c in 0..cols {
                    let ch = lane_char(slice.lane_start + c);
                    let raw = format!("__in.__v{}.{ch}", slice.slot);
                    let decoded = slice.decode.apply(&raw, 1);
                    let _ = writeln!(out, "    {target}._m{row}{c} = {decoded};");
                }
                row += 1;
                continue;
            }
            for comp in 0..slice.lane_count {
                if row >= rows {
                    return;
                }
                let ch = lane_char(slice.lane_start + comp);
                let raw = format!("__in.__v{}.{ch}", slice.slot);
                let decoded = slice.decode.apply(&raw, 1);
                let _ = writeln!(out, "    {target}._m{row}{col} = {decoded};");
                col += 1;
                if col >= cols {
                    col = 0;
                    row += 1;
                }
            }
        }
    }
}

fn emit_scalar_vec_assign(out: &mut String, target: &str, ranges: &[SemanticRange], cols: usize) {
    let mut comp_exprs: Vec<Option<String>> = vec![None; cols];
    for range in ranges {
        let mut cursor = range.start;
        for slice in &range.slices {
            if slice.lane_count > 1 && cursor == 0 && slice.lane_count >= cols {
                let expr = slice_expr(slice, cols);
                let _ = writeln!(out, "    {target} = {expr};");
                return;
            }
            for comp in 0..slice.lane_count {
                if cursor >= cols {
                    break;
                }
                let ch = lane_char(slice.lane_start + comp);
                let raw = format!("__in.__v{}.{ch}", slice.slot);
                comp_exprs[cursor] = Some(slice.decode.apply(&raw, 1));
                cursor += 1;
            }
        }
    }
    if comp_exprs.iter().all(Option::is_some) {
        let joined: Vec<String> = comp_exprs.into_iter().flatten().collect();
        if cols == 1 {
            let _ = writeln!(out, "    {target} = {};", joined[0]);
        } else {
            let ty = vec_type(cols);
            let _ = writeln!(out, "    {target} = {ty}({});", joined.join(", "));
        }
        return;
    }
    for (idx, expr_opt) in comp_exprs.into_iter().enumerate() {
        let Some(expr) = expr_opt else { continue };
        if cols == 1 {
            let _ = writeln!(out, "    {target} = {expr};");
        } else {
            let ch = lane_char(idx);
            let _ = writeln!(out, "    {target}.{ch} = {expr};");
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
    decode: DecodeKind,
) -> Vec<ElementSlice> {
    let mut slices = Vec::new();
    let mut remaining = total_values;
    let mut cur_offset = elem_offset;
    let bytes_per_val = byte_size.checked_div(total_values).unwrap_or(4);

    while remaining > 0 {
        let merge_short_joint = slots.last().is_some_and(|last| {
            last.stream == stream
                && last.kind == HwKind::ShortN
                && kind == HwKind::Short
                && decode == DecodeKind::Identity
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
            slices.push(ElementSlice {
                slot: slot_idx_prev,
                lane_start,
                lane_count: take,
                decode: if merge_short_joint {
                    DecodeKind::ShortNToInt
                } else {
                    decode
                },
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
        });
        slices.push(ElementSlice {
            slot: slot_idx,
            lane_start: 0,
            lane_count: take,
            decode,
        });
        remaining -= take;
        cur_offset += step_bytes;
    }
    slices
}

fn sequential_semantic(slot: usize) -> String {
    VS_INPUT_SEMANTICS.get(slot).map_or_else(
        || format!("TEXCOORD{}", slot.saturating_sub(4)),
        |s| (*s).to_owned(),
    )
}

fn slice_expr(slice: &ElementSlice, count: usize) -> String {
    let swiz: String = (0..count)
        .map(|i| lane_char(slice.lane_start + i))
        .collect();
    let raw = format!("__in.__v{}.{swiz}", slice.slot);
    slice.decode.apply(&raw, count)
}

const fn vec_type(count: usize) -> &'static str {
    match count {
        1 => "float",
        2 => "float2",
        3 => "float3",
        _ => "float4",
    }
}

const fn lane_char(idx: usize) -> char {
    match idx {
        0 => 'x',
        1 => 'y',
        2 => 'z',
        _ => 'w',
    }
}

fn unbound_input_default(sname: &str, cols: u8) -> Option<&'static str> {
    match sname.to_ascii_uppercase().as_str() {
        "NORMAL" => Some(match cols {
            4 => "float4(0.0, 1.0, 0.0, 0.0)",
            _ => "float3(0.0, 1.0, 0.0)",
        }),
        "TANGENT" => Some(match cols {
            3 => "float3(1.0, 0.0, 0.0)",
            _ => "float4(1.0, 0.0, 0.0, 1.0)",
        }),
        "BINORMAL" => Some("float3(0.0, 0.0, 1.0)"),
        "OCCLUSION" | "VERTEXALPHA" => Some("1.0"),
        "VERTEXCOLOR" => Some(match cols {
            4 => "float4(0.0, 0.0, 0.0, 1.0)",
            _ => "float3(0.0, 0.0, 0.0)",
        }),
        "INSTANCE_COLOR" => Some("float4(1.0, 1.0, 1.0, 1.0)"),
        _ => None,
    }
}
