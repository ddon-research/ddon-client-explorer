//! rModel (`.mod`): a model's skeleton, parts, material names, primitives, bounding volumes,
//! vertex and index buffers.
//!
//! `rModel::load` (its types in `rModel.h`) reads, through an `MtDataReader`:
//!
//! 1. `MODEL_HDR`: `magic` (`MOD\0`) and `version` (`DATA_VERSION`, 210), which the load
//!    compares as one 48-bit word, the counts, then the seven section offsets (`size_t`),
//!    `bounding_sphere`, `bounding_box` and `modelinfo`; 0xa0 bytes on the PS4 (`padding1` at
//!    0x24 and offsets of 8 bytes) and 0x80 on the PC (no `padding1`, offsets of 4 bytes);
//! 2. the boundaries' count (`u32`);
//! 3. with joints, at `joint_info`: `jnt_num` `JOINT_INFO`s (0x18 bytes), as many local and as
//!    many inverse matrices (`MtMatrix`, 0x40 bytes each) and `mJointTable` (256 bytes);
//! 4. with parts, at `parts_info`: `parts_num` `PARTS_INFO`s (0x20 bytes);
//! 5. at `material_info`, `material_num` `MATERIAL_NAME`s (128 characters each);
//! 6. at `primitive_info`, `primitive_num` `PRIMITIVE_INFO`s (0x38 bytes on the PS4, with the
//!    `boundary` pointer at 0x30; 0x30 on the PC, the pointer at 0x2c), then the boundaries
//!    (`BOUNDARY_INFO`, 0x90 bytes), each primitive's `boundary_num` of them in turn;
//! 7. with a vertex buffer, at `vertex_data`, `vertexbuf_size` bytes; at `index_data`,
//!    `index_num` `u16` indices; at `rcn_data`, the recalculated-normal data: a triangle count
//!    and, when it is not 0, a width and height (`u16`), one `u32` per primitive and two sized
//!    buffers.
//!
//! The sections follow one another with no gap except before `rcn_data`, which is aligned to 4
//! bytes; a missing section's offset is 0. The reader checks each offset against where its
//! section lies and the writer computes them, with every count that sizes a list the model
//! holds. `mJointTable` maps a joint's number to its index: the reader checks it against the
//! joints and the writer computes it from them. The vertex and index buffers and the recalculated-normal buffers are kept as bytes
//! (their formats are the input layouts' and the shaders').

mod records;
pub mod vertex;

pub use records::{Boundary, Joint, MaterialName, ModelInfo, Part, Primitive, Rcn};

use crate::core::model;
use crate::core::{
    Align, Computed, FieldTable, Place, Placed, Ps4Route, Ps4Zeros, ReadContext, Rest, Word, count,
    derived, resource,
};
use crate::{Error, Layout};
use binrw::binrw;
use records::{read_joints, read_primitives, write_joints, write_primitives};

/// `mJointTable`'s length.
const JOINT_TABLE: usize = 256;
/// `mJointTable`'s entry for a number no joint has.
const NO_JOINT: u8 = 0xff;
/// `JOINT_INFO` and its two matrices.
const JOINT: usize = 0x18 + 2 * 0x40;
const PARTS_INFO: usize = 0x20;
const MATERIAL_NAME: usize = 0x80;
const BOUNDARY_INFO: usize = 0x90;
/// The section offsets' names, in `MODEL_HDR`'s order.
const SECTIONS: [&str; 7] = [
    "joint_info",
    "parts_info",
    "material_info",
    "primitive_info",
    "vertex_data",
    "index_data",
    "rcn_data",
];

/// The refusal of a joint table that is not the one the joints give.
pub const JOINT_TABLE_NOT_DERIVED: Error = Error::Invalid {
    what: "mJointTable",
    why: "it is not each joint's index at its number, 0xff elsewhere",
};

/// The refusal of an index buffer that is not whole `u16`s.
pub const ODD_INDICES: Error = Error::Invalid {
    what: "the index buffer",
    why: "its bytes are not whole u16s",
};

/// The refusal of recalculated-normal data without one vertex base per primitive.
pub const MAP_VERTEX_BASES: Error = Error::Invalid {
    what: "map_vertex_base",
    why: "there is not one per primitive",
};

/// A model file: `magic`, then the version that selects its layout.
#[expect(
    clippy::large_enum_variant,
    reason = "a file holds one model, read and written whole"
)]
#[resource(
    class = "rModel",
    ext = "mod",
    magic = 0x0044_4f4d_u32,
    ps4 = Ps4Route::Direct,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "MODEL_HDR")]
pub enum ModelFile {
    /// `rModel::DATA_VERSION`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 210u16)]
    V210(#[brw(args_raw = ctx)] Model),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u16, bytes: Rest },
}

/// Version 210's header after `version`, and its sections.
#[derive(FieldTable)]
#[field_table(record = "MODEL_HDR")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    #[field(member_offset = 6)]
    #[br(temp)]
    #[bw(try_calc = count(joints.len(), "jnt_num"))]
    jnt_num: u16,
    #[field(member_offset = 8)]
    #[br(temp)]
    #[bw(try_calc = count(primitives.len(), "primitive_num"))]
    primitive_num: u16,
    #[field(member_offset = 0xa)]
    #[br(temp)]
    #[bw(try_calc = count(materials.len(), "material_num"))]
    material_num: u16,
    #[field(name = "vertex_num", member_offset = 0xc)]
    #[br(temp)]
    #[bw(try_calc = total("vertex_num", *vertex_num, vertex_total(primitives)))]
    vertex_num_total: u32,
    /// `vertex_num`: the primitives' vertices together. Left out, the writer computes it.
    #[field(skip)]
    #[br(calc = Some(vertex_num_total))]
    #[bw(ignore)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vertex_num: Option<u32>,
    #[field(member_offset = 0x10)]
    #[br(temp)]
    #[bw(try_calc = index_count(indices))]
    index_num: u32,
    #[field(name = "polygon_num", member_offset = 0x14)]
    #[br(temp)]
    #[bw(try_calc = total("polygon_num", *polygon_num, polygon_total(primitives)))]
    polygon_num_total: u32,
    /// `polygon_num`: the primitives' indices together, three to a polygon. Left out, the
    /// writer computes it.
    #[field(skip)]
    #[br(calc = Some(polygon_num_total))]
    #[bw(ignore)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub polygon_num: Option<u32>,
    #[field(member_offset = 0x18)]
    #[br(temp)]
    #[bw(try_calc = count(vertices.len(), "vertexbuf_size"))]
    vertexbuf_size: u32,
    /// `texture_num`, the file's value kept.
    #[field(member_offset = 0x1c)]
    pub texture_num: u32,
    #[field(member_offset = 0x20)]
    #[br(temp)]
    #[bw(try_calc = count(parts.len(), "parts_num"))]
    parts_num: u32,
    #[field(kind = "u32", member_offset = 0x24)]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(Ps4Zeros, ctx))]
    padding1: Computed<Ps4Zeros<4>>,
    #[field(member_offset = 0x28)]
    #[br(temp, args_raw = ctx, assert(jnt_num != 0 || joint_info.value.0 == 0, absent(ctx, 0, joint_info)))]
    #[bw(try_calc = offset(ctx, self, 0))]
    joint_info: Computed<Word>,
    #[field(member_offset = 0x30)]
    #[br(temp, args_raw = ctx, assert(parts_num != 0 || parts_info.value.0 == 0, absent(ctx, 1, parts_info)))]
    #[bw(try_calc = offset(ctx, self, 1))]
    parts_info: Computed<Word>,
    #[field(member_offset = 0x38)]
    #[br(temp, args_raw = ctx)]
    #[bw(try_calc = offset(ctx, self, 2))]
    material_info: Computed<Word>,
    #[field(member_offset = 0x40)]
    #[br(temp, args_raw = ctx)]
    #[bw(try_calc = offset(ctx, self, 3))]
    primitive_info: Computed<Word>,
    #[field(member_offset = 0x48)]
    #[br(temp, args_raw = ctx, assert(vertexbuf_size != 0 || vertex_data.value.0 == 0, absent(ctx, 4, vertex_data)))]
    #[bw(try_calc = offset(ctx, self, 4))]
    vertex_data: Computed<Word>,
    #[field(member_offset = 0x50)]
    #[br(temp, args_raw = ctx)]
    #[bw(try_calc = offset(ctx, self, 5))]
    index_data: Computed<Word>,
    #[field(member_offset = 0x58)]
    #[br(temp, args_raw = ctx)]
    #[bw(try_calc = offset(ctx, self, 6))]
    rcn_data: Computed<Word>,
    /// `bounding_sphere`: `MtSphere`, a centre and a radius; the file's value kept.
    #[field(kind = "MtSphere", member_offset = 0x60)]
    #[serde(with = "crate::float::array")]
    pub bounding_sphere: [f32; 4],
    /// `bounding_box`: `MtAABB`, its minimum and maximum, four floats each; the file's value
    /// kept.
    #[field(kind = "MtAABB", member_offset = 0x70)]
    #[serde(with = "crate::float::array")]
    pub bounding_box: [f32; 8],
    #[field(name = "modelinfo", kind = "MODEL_INFO", member_offset = 0x90)]
    pub model_info: ModelInfo,
    /// The boundaries of every primitive, after the header.
    #[field(skip)]
    #[br(temp)]
    #[bw(try_calc = count(boundary_count(primitives), "the boundaries' count"))]
    boundary_num: u32,
    #[field(skip)]
    #[br(temp, if(jnt_num != 0), args_raw = place(ctx, 0, joint_info))]
    #[bw(calc = Placed)]
    joints_at: Placed,
    /// The joints, each with its two matrices.
    #[field(skip, elements)]
    #[br(parse_with = read_joints, args(jnt_num))]
    #[bw(write_with = write_joints)]
    pub joints: Vec<Joint>,
    /// `mJointTable`: with joints, 256 bytes, each joint's index at its number and 0xff at a
    /// number no joint has; none without. The writer computes it from the joints.
    #[field(skip)]
    #[br(
        temp,
        count = if jnt_num == 0 { 0 } else { JOINT_TABLE },
        assert(derive_joint_table(&joints).is_ok_and(|derived| derived == joint_table), JOINT_TABLE_NOT_DERIVED)
    )]
    #[bw(try_calc = derive_joint_table(joints))]
    joint_table: Vec<u8>,
    #[field(skip)]
    #[br(temp, if(parts_num != 0), args_raw = place(ctx, 1, parts_info))]
    #[bw(calc = Placed)]
    parts_at: Placed,
    #[field(skip, elements)]
    #[br(count = parts_num)]
    pub parts: Vec<Part>,
    #[field(skip)]
    #[br(temp, args_raw = place(ctx, 2, material_info))]
    #[bw(calc = Placed)]
    materials_at: Placed,
    /// `MATERIAL_NAME::name`s.
    #[field(skip, elements)]
    #[br(count = material_num)]
    pub materials: Vec<MaterialName>,
    #[field(skip)]
    #[br(temp, args_raw = place(ctx, 3, primitive_info))]
    #[bw(calc = Placed)]
    primitives_at: Placed,
    /// The primitives, each with its boundaries.
    #[field(skip, elements = "Boundary, Primitive")]
    #[br(parse_with = read_primitives, args(ctx, primitive_num, boundary_num))]
    #[bw(write_with = write_primitives, args(ctx))]
    pub primitives: Vec<Primitive>,
    #[field(skip)]
    #[br(temp, if(vertexbuf_size != 0), args_raw = place(ctx, 4, vertex_data))]
    #[bw(calc = Placed)]
    vertices_at: Placed,
    /// The vertex buffer, `vertexbuf_size` bytes.
    #[field(skip)]
    #[br(count = vertexbuf_size)]
    #[serde(with = "crate::bytes")]
    #[schemars(extend("x-edit" = {"kind": "payload", "route": "model import"}))]
    pub vertices: Vec<u8>,
    #[field(skip)]
    #[br(temp, args_raw = place(ctx, 5, index_data))]
    #[bw(calc = Placed)]
    indices_at: Placed,
    /// The index buffer, `index_num` `u16`s.
    #[field(skip)]
    #[br(count = index_bytes(index_num))]
    #[serde(with = "crate::bytes")]
    #[schemars(extend("x-edit" = {"kind": "payload", "route": "model import"}))]
    pub indices: Vec<u8>,
    #[field(skip)]
    #[br(temp)]
    #[bw(calc = Align)]
    rcn_align: Align<4>,
    #[field(skip)]
    #[br(temp, args_raw = place(ctx, 6, rcn_data))]
    #[bw(calc = Placed)]
    rcn_at: Placed,
    /// `RECALCNORMAL_INFO::triangle_num`, 0 for no recalculated-normal data.
    #[field(skip)]
    #[br(temp)]
    #[bw(try_calc = Rcn::triangles(rcn.as_ref()))]
    rcn_triangle_num: u32,
    /// The recalculated-normal data, `None` where its triangle count is 0.
    #[field(skip)]
    #[br(if(rcn_triangle_num != 0), args(rcn_triangle_num, primitive_num))]
    #[bw(assert(
        rcn.as_ref().is_none_or(|rcn| rcn.map_vertex_base.len() == primitives.len()),
        MAP_VERTEX_BASES
    ))]
    pub rcn: Option<Rcn>,
}

/// The header's size in `ctx`'s layout.
const fn header_size(ctx: ReadContext) -> usize {
    match ctx.layout() {
        Layout::Pc => 0x80,
        Layout::Ps4 => 0xa0,
    }
}

/// Where the header's section offsets start in `ctx`'s layout.
const fn offsets_at(ctx: ReadContext) -> u64 {
    match ctx.layout() {
        Layout::Pc => 0x24,
        Layout::Ps4 => 0x28,
    }
}

/// `PRIMITIVE_INFO`'s size in `ctx`'s layout.
const fn primitive_size(ctx: ReadContext) -> usize {
    match ctx.layout() {
        Layout::Pc => 0x30,
        Layout::Ps4 => 0x38,
    }
}

/// The boundaries of every primitive.
fn boundary_count(primitives: &[Primitive]) -> usize {
    primitives.iter().map(|p| p.boundaries.len()).sum()
}

/// `mJointTable` for `joints`: each joint's index at its number, [`NO_JOINT`] at a number no
/// joint has; empty without joints. Two joints of one number are refused, as is a joint past
/// the index a byte holds.
fn derive_joint_table(joints: &[Joint]) -> Result<Vec<u8>, Error> {
    if joints.is_empty() {
        return Ok(Vec::new());
    }
    let mut table = vec![NO_JOINT; JOINT_TABLE];
    let mut taken = [false; JOINT_TABLE];
    for (at, joint) in joints.iter().enumerate() {
        let index = u8::try_from(at).map_err(|_| Error::Overflow { what: "jnt_num" })?;
        let number = usize::from(joint.no);
        if taken.get(number).copied().unwrap_or(true) {
            return Err(Error::Field {
                record: format!("JOINT_INFO {at}"),
                field: "no",
                why: format!("is {}, the number of an earlier joint", joint.no),
            });
        }
        if let (Some(slot), Some(seen)) = (table.get_mut(number), taken.get_mut(number)) {
            *slot = index;
            *seen = true;
        }
    }
    Ok(table)
}

fn index_count(indices: &[u8]) -> Result<u32, Error> {
    if !indices.len().is_multiple_of(2) {
        return Err(ODD_INDICES);
    }
    count(indices.len() / 2, "index_num")
}

fn index_bytes(index_num: u32) -> usize {
    usize::try_from(index_num)
        .unwrap_or(usize::MAX)
        .saturating_mul(2)
}

/// The sections' offsets the writer lays out for `model` in `ctx`'s layout, in `SECTIONS`'
/// order; 0 for a missing one.
fn sections(ctx: ReadContext, model: &Model) -> Result<[usize; 7], Error> {
    let mut at = header_size(ctx) + 4;
    let mut offsets = [0; 7];
    let grow = |at: usize, bytes: Option<usize>, what| {
        bytes
            .and_then(|bytes| at.checked_add(bytes))
            .ok_or(Error::Overflow { what })
    };
    if !model.joints.is_empty() {
        offsets[0] = at;
        let size = model.joints.len().checked_mul(JOINT);
        at = grow(at, size.map(|size| size + JOINT_TABLE), "the joints")?;
    }
    if !model.parts.is_empty() {
        offsets[1] = at;
        at = grow(at, model.parts.len().checked_mul(PARTS_INFO), "the parts")?;
    }
    offsets[2] = at;
    let materials = model.materials.len().checked_mul(MATERIAL_NAME);
    at = grow(at, materials, "the materials")?;
    offsets[3] = at;
    let primitives = model.primitives.len().checked_mul(primitive_size(ctx));
    at = grow(at, primitives, "the primitives")?;
    let boundaries = boundary_count(&model.primitives).checked_mul(BOUNDARY_INFO);
    at = grow(at, boundaries, "the boundaries")?;
    if !model.vertices.is_empty() {
        offsets[4] = at;
        at = grow(at, Some(model.vertices.len()), "the vertices")?;
    }
    offsets[5] = at;
    at = grow(at, Some(model.indices.len()), "the indices")?;
    offsets[6] = at.next_multiple_of(4);
    Ok(offsets)
}

/// Section `index`'s offset as the header holds it.
fn offset(ctx: ReadContext, model: &Model, index: usize) -> Result<Computed<Word>, Error> {
    let at = sections(ctx, model)?[index];
    Ok(Computed::new(Word(crate::wide(at)), ctx))
}

/// Where the header holds section `index`'s offset.
fn offset_at(ctx: ReadContext, index: u64) -> u64 {
    let width = u64::try_from(ctx.pointer_width()).unwrap_or(8);
    offsets_at(ctx) + index * width
}

/// Section `index`'s name.
fn section(index: u64) -> &'static str {
    usize::try_from(index)
        .ok()
        .and_then(|index| SECTIONS.get(index))
        .copied()
        .unwrap_or("a section offset")
}

/// Section `index`'s offset as a [`Place`].
fn place(ctx: ReadContext, index: u64, offset: Computed<Word>) -> Place {
    Place {
        offset: offset.value.0,
        at: offset_at(ctx, index),
        what: section(index),
    }
}

/// The refusal of a missing section's offset that is not 0.
fn absent(ctx: ReadContext, index: u64, offset: Computed<Word>) -> Error {
    Error::Unexpected {
        what: section(index),
        at: usize::try_from(offset_at(ctx, index)).unwrap_or(usize::MAX),
        found: offset.value.0,
        expected: 0,
    }
}

/// The primitives' vertices together.
fn vertex_total(primitives: &[Primitive]) -> u64 {
    primitives
        .iter()
        .map(|primitive| u64::from(primitive.vertex_num))
        .sum()
}

/// The primitives' indices together, three to a polygon.
fn polygon_total(primitives: &[Primitive]) -> u64 {
    primitives
        .iter()
        .map(|primitive| u64::from(primitive.index_num))
        .sum::<u64>()
        / 3
}

/// A header total: `given` checked against `computed`, or `computed` where nothing is given.
fn total(field: &'static str, given: Option<u32>, computed: u64) -> Result<u32, Error> {
    let computed = u32::try_from(computed).map_err(|_| Error::Overflow { what: field })?;
    derived(|| "MODEL_HDR".to_owned(), field, given, computed)
}
