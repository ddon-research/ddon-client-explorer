//! The field tables of the effect file and the shader package: their headers' and fixed
//! records' fields in a layout, each with its offset in the file and in memory.

use crate::{FieldRow, Layout};

/// A fixed-width field at `offset` in its record, `member` in memory.
const fn row(
    record: &'static str,
    name: &'static str,
    kind: &'static str,
    offset: usize,
    width: usize,
    member: usize,
) -> FieldRow {
    FieldRow {
        record,
        name,
        kind,
        offset: Some(offset),
        width: Some(width),
        member_offset: Some(member),
    }
}

/// A pointer-wide field's type in `layout`.
const fn word(layout: Layout) -> &'static str {
    match layout {
        Layout::Pc => "u32",
        Layout::Ps4 => "u64",
    }
}

/// `rShader2::HEADER`, `nDraw::OBJECT` and `nDraw::INPUT_ELEMENT` in `layout`.
pub(crate) fn effect(layout: Layout) -> Vec<FieldRow> {
    let width = layout.pointer_width();
    let kind = word(layout);
    let mut rows = vec![
        row("HEADER", "magic", "u32", 0, 4, 0),
        row("HEADER", "major_version", "u16", 4, 2, 4),
        row("HEADER", "minor_version", "u16", 6, 2, 6),
        row("HEADER", "shader_version", "u32", 8, 4, 8),
        row("HEADER", "object_num", "u32", 0xc, 4, 0xc),
        row("HEADER", "string_pool", kind, 0x10, width, 0x10),
        FieldRow {
            record: "HEADER",
            name: "pobjects",
            kind: "offset[object_num]",
            offset: Some(0x10 + width),
            width: None,
            member_offset: Some(0x18),
        },
        row("OBJECT", "name", kind, 0, width, 0),
        row("OBJECT", "sname", kind, width, width, 8),
        row(
            "OBJECT",
            "type:attr:annotation_num",
            "u32",
            2 * width,
            4,
            0x10,
        ),
        row("OBJECT", "sindex:index", "u32", 2 * width + 4, 4, 0x14),
        row("OBJECT", "hash", "u32", 2 * width + 8, 4, 0x18),
    ];
    let mut annotations = 2 * width + 12;
    if layout == Layout::Ps4 {
        rows.push(row("OBJECT", "padding1", "u32", annotations, 4, 0x1c));
        annotations += 4;
    }
    rows.extend([
        row("OBJECT", "annotations", kind, annotations, width, 0x20),
        row("INPUT_ELEMENT", "sname", kind, 0, width, 0),
        row(
            "INPUT_ELEMENT",
            "sindex:format:count:start:offset:instance",
            "u32",
            width,
            4,
            8,
        ),
    ]);
    rows.extend(states(layout));
    rows
}

/// `nDraw::BLEND_DESC` and `nDraw::DEPTHSTENCIL_DESC` in `layout`.
fn states(layout: Layout) -> [FieldRow; 5] {
    [
        row(
            "BLEND_DESC",
            "atc_enable:blend_enable:blend_src:blend_dest:blend_op",
            "u32",
            0,
            4,
            0,
        ),
        row(
            "BLEND_DESC",
            "blend_asrc:blend_adest:blend_aop",
            "u32",
            4,
            4,
            4,
        ),
        row(
            "BLEND_DESC",
            "wmask",
            "u8[8]",
            match layout {
                Layout::Pc => 8,
                Layout::Ps4 => 7,
            },
            8,
            7,
        ),
        row(
            "DEPTHSTENCIL_DESC",
            "depth_enable:depth_wmask:depth_func:stencil_enable:stencil_rmask:stencil_wmask:\
             fface_op_fail:fface_op_dfail",
            "u32",
            0,
            4,
            0,
        ),
        row(
            "DEPTHSTENCIL_DESC",
            "fface_op_pass:fface_func:bface_op_fail:bface_op_dfail:bface_op_pass:bface_func",
            "u32",
            4,
            4,
            4,
        ),
    ]
}

/// `rShaderPackage::HEADER`, `nDraw::SHADER_CODE`, `SHADER_TABLE` and `nDraw::SHADER` in `layout`.
pub(crate) fn package(layout: Layout) -> Vec<FieldRow> {
    let width = layout.pointer_width();
    let kind = word(layout);
    let header = [
        ("magic", "u32", 0, 4),
        ("shader_version", "u32", 4, 4),
        ("version", "u16", 8, 2),
        ("shader_num", "u16", 0xa, 2),
        ("vs_num", "u16", 0xc, 2),
        ("ps_num", "u16", 0xe, 2),
        ("gs_num", "u16", 0x10, 2),
        ("ia_num", "u16", 0x12, 2),
        ("table_num", "u32", 0x14, 4),
        ("resource_num", "u32", 0x18, 4),
        ("body_size", "u32", 0x1c, 4),
    ];
    let mut rows: Vec<FieldRow> = header
        .into_iter()
        .map(|(name, kind, at, size)| row("HEADER", name, kind, at, size, at))
        .collect();
    rows.extend([
        row("HEADER", "body_offset", kind, 0x20, width, 0x20),
        row(
            "SHADER_CODE",
            "reserved:compiled:regcount:codesize",
            "u32",
            0,
            4,
            0,
        ),
        row("SHADER_CODE", "crc", "u32", 4, 4, 4),
        row("SHADER_CODE", "pcode", kind, 8, width, 8),
        row("SHADER_TABLE", "id", "u64", 0, 8, 0),
        row("SHADER_TABLE", "next", "u32", 8, 4, 8),
        row("SHADER_TABLE", "index:conflict", "u32", 0xc, 4, 0xc),
    ]);
    rows.extend(shader(layout));
    rows
}

/// `nDraw::SHADER` in `layout`: the PC layout has the vertex and pixel stages alone and no
/// padding.
fn shader(layout: Layout) -> Vec<FieldRow> {
    let kind = word(layout);
    let row = |name, kind, offset, width, member| row("SHADER", name, kind, offset, width, member);
    match layout {
        Layout::Pc => vec![
            row("desc", "u32", 0, 4, 0),
            row("params", kind, 4, 4, 8),
            row("param_info", "u32[2]", 8, 8, 0x10),
            row("pvs", kind, 0x10, 4, 0x28),
            row("pps", kind, 0x14, 4, 0x30),
            row("playout", kind, 0x18, 4, 0x58),
            row("resources", kind, 0x1c, 4, 0x60),
            row("resource_num", "u32", 0x20, 4, 0x68),
        ],
        Layout::Ps4 => vec![
            row("desc", "u32", 0, 4, 0),
            row("desc_padding", "u32", 4, 4, 4),
            row("params", kind, 8, 8, 8),
            row("param_info", "u32[2]", 0x10, 8, 0x10),
            row("stage_param_info", "u32[4]", 0x18, 0x10, 0x18),
            row("pvs", kind, 0x28, 8, 0x28),
            row("pps", kind, 0x30, 8, 0x30),
            row("stage_programs", "u64[4]", 0x38, 0x20, 0x38),
            row("playout", kind, 0x58, 8, 0x58),
            row("resources", kind, 0x60, 8, 0x60),
            row("resource_num", "u32", 0x68, 4, 0x68),
            row("padding", "u32", 0x6c, 4, 0x6c),
        ],
    }
}
