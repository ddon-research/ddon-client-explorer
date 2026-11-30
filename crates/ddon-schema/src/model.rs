//! rModel (`.mod`): a model's skeleton, parts, material names, primitives, bounding volumes,
//! vertex and index buffers, 14,048 loose files on the PC client.
//!
//! `rModel::load` (`recompilation/src/XFramework/rModel.cpp:81`, its types in `rModel.h` from
//! DWARF) reads, through an `MtDataReader`:
//!
//! 1. `MODEL_HDR`: `magic` (`MOD\0`), `version` (`DATA_VERSION`, 210), the counts, then the
//!    seven section offsets (`size_t`), `bounding_sphere`, `bounding_box` and `modelinfo`; 0xa0
//!    bytes on the PS4 (`padding1` at 0x24 and offsets of 8 bytes) and 0x80 on the PC (no
//!    `padding1`, offsets of 4 bytes: every PC file's joint offset, or first section, is 0x84);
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
//!    and, when it is not zero, a width and height (`u16`), one `u32` per primitive and two
//!    sized buffers.
//!
//! In every PC file the sections follow one another with no gap except before `rcn_data`,
//! which is aligned to 4 bytes; a missing section's offset is 0 (the joints in 10,686 files;
//! no file lacks parts or vertices); the pointers in the primitives are 0 (14,048 of 14,048).
//! The writer lays the sections out by that rule, and the reader refuses a file it does not
//! give back. The vertex and index buffers and the recalculated-normal buffers are kept as
//! bytes (their formats are the input layouts' and the shaders').

use crate::core::{Ctx, FieldTable, Parsed, Ps4Route, Resource, version16};
use crate::stream::{Reader, Writer};
use crate::{Error, FieldRow, Layout, Text, expect, wide};
use serde::{Deserialize, Serialize};

/// `magic`, `MOD\0`.
pub const MAGIC: u32 = 0x0044_4f4d;
/// `rModel::DATA_VERSION`.
pub const VERSION: u16 = 210;
/// `MATERIAL_NAME::name`'s length.
const NAME: usize = 128;
/// `mJointTable`'s length.
const JOINT_TABLE: usize = 256;
const JOINT_INFO: usize = 0x18;
const MATRIX: usize = 0x40;
const PARTS_INFO: usize = 0x20;
const BOUNDARY_INFO: usize = 0x90;

/// A model file (`Model` is the catalog's name for any read file).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModelFile {
    /// `vertex_num`.
    pub vertex_num: u32,
    /// `polygon_num`.
    pub polygon_num: u32,
    /// `texture_num`.
    pub texture_num: u32,
    /// `bounding_sphere`: `MtSphere`, a centre and a radius.
    #[serde(with = "crate::float::array")]
    pub bounding_sphere: [f32; 4],
    /// `bounding_box`: `MtAABB`, its minimum and maximum, four floats each.
    #[serde(with = "crate::float::array")]
    pub bounding_box: [f32; 8],
    pub model_info: ModelInfo,
    pub joints: Vec<Joint>,
    /// `mJointTable`: 256 bytes when the model has joints, none otherwise.
    #[serde(with = "crate::bytes")]
    pub joint_table: Vec<u8>,
    pub parts: Vec<Part>,
    /// `MATERIAL_NAME::name`s, each to its NUL (the rest of its 128 bytes is zero).
    pub materials: Vec<Text>,
    pub primitives: Vec<Primitive>,
    /// The vertex buffer, `vertexbuf_size` bytes.
    #[serde(with = "crate::bytes")]
    pub vertices: Vec<u8>,
    /// The index buffer, `index_num` `u16`s.
    #[serde(with = "crate::bytes")]
    pub indices: Vec<u8>,
    /// The recalculated-normal data, `None` where its triangle count is 0.
    pub rcn: Option<Rcn>,
}

/// `rModel::MODEL_INFO`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelInfo {
    pub middist: i32,
    pub lowdist: i32,
    pub light_group: u32,
    pub memory: u16,
    pub reserved: u16,
}

/// A joint: its `JOINT_INFO` and its two matrices.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Joint {
    pub no: u8,
    pub parent: u8,
    pub symmetry: u8,
    pub reserved: u8,
    #[serde(with = "crate::float")]
    pub radius: f32,
    #[serde(with = "crate::float")]
    pub length: f32,
    #[serde(with = "crate::float::array")]
    pub offset: [f32; 3],
    /// The local matrix (`mLmat`).
    #[serde(with = "crate::float::array")]
    pub local: [f32; 16],
    /// The inverse bind matrix (`mImat`).
    #[serde(with = "crate::float::array")]
    pub inverse: [f32; 16],
}

/// `rModel::PARTS_INFO`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub no: u32,
    pub reserved: [u32; 3],
    /// `boundary`: `MtSphere`.
    #[serde(with = "crate::float::array")]
    pub boundary: [f32; 4],
}

/// `rModel::PRIMITIVE_INFO`, its bit fields apart and its boundaries with it.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the one-bit fields of PRIMITIVE_INFO, as DWARF declares them"
)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Primitive {
    pub draw_mode: u16,
    pub vertex_num: u16,
    /// 12 bits.
    pub parts_no: u16,
    /// 12 bits.
    pub material_no: u16,
    pub lod: u8,
    pub disp: bool,
    pub shape: bool,
    pub sort: bool,
    /// 5 bits.
    pub weight_num: u8,
    pub alphapri: u8,
    pub vertex_stride: u8,
    /// 6 bits.
    pub topology: u8,
    pub binormal_flip: bool,
    pub bridge: bool,
    pub vertex_ofs: u32,
    pub vertex_base: u32,
    pub inputlayout: u32,
    pub index_ofs: u32,
    pub index_num: u32,
    pub index_base: u32,
    pub envelope: u8,
    /// `connect_id`, which the load computes again; kept as the file holds it.
    pub connect_id: u16,
    pub min_index: u16,
    pub max_index: u16,
    /// Its `boundary_num` `BOUNDARY_INFO`s.
    pub boundaries: Vec<Boundary>,
}

/// `rModel::BOUNDARY_INFO`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Boundary {
    pub joint: u32,
    pub reserved: [u32; 3],
    /// `MtSphere`.
    #[serde(with = "crate::float::array")]
    pub sphere: [f32; 4],
    /// `MtAABB`.
    #[serde(with = "crate::float::array")]
    pub aabb: [f32; 8],
    /// `MtOBB`: its matrix and its extent (four floats).
    #[serde(with = "crate::float::array")]
    pub obb: [f32; 20],
}

/// The recalculated-normal data (`RECALCNORMAL_INFO`'s file part).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rcn {
    /// `triangle_num`, not 0.
    pub triangle_num: u32,
    pub width: u16,
    pub height: u16,
    /// `map_vertex_base`, one per primitive.
    pub map_vertex_base: Vec<u32>,
    #[serde(with = "crate::bytes")]
    pub triangles: Vec<u8>,
    #[serde(with = "crate::bytes")]
    pub vertex_to_index: Vec<u8>,
}

/// The header's size in `layout`.
const fn header_size(layout: Layout) -> usize {
    match layout {
        Layout::Pc => 0x80,
        Layout::Ps4 => 0xa0,
    }
}

/// `PRIMITIVE_INFO`'s size in `layout`.
const fn primitive_size(layout: Layout) -> usize {
    match layout {
        Layout::Pc => 0x30,
        Layout::Ps4 => 0x38,
    }
}

/// The seven section offsets, in `MODEL_HDR`'s order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
struct Sections {
    joint: usize,
    parts: usize,
    material: usize,
    primitive: usize,
    vertex: usize,
    index: usize,
    rcn: usize,
}

impl Sections {
    const NAMES: [&'static str; 7] = [
        "joint_info",
        "parts_info",
        "material_info",
        "primitive_info",
        "vertex_data",
        "index_data",
        "rcn_data",
    ];

    const fn values(self) -> [usize; 7] {
        [
            self.joint,
            self.parts,
            self.material,
            self.primitive,
            self.vertex,
            self.index,
            self.rcn,
        ]
    }
}

impl ModelFile {
    /// The sections' offsets the writer lays out for the model in `layout`.
    fn sections(&self, layout: Layout) -> Result<Sections, Error> {
        let mut at = header_size(layout) + 4;
        let mut sections = Sections::default();
        let grow = |at: usize, bytes: Option<usize>, what| {
            bytes
                .and_then(|bytes| at.checked_add(bytes))
                .ok_or(Error::Overflow { what })
        };
        if !self.joints.is_empty() {
            sections.joint = at;
            let size = self.joints.len().checked_mul(JOINT_INFO + 2 * MATRIX);
            at = grow(at, size.map(|size| size + JOINT_TABLE), "the joints")?;
        }
        if !self.parts.is_empty() {
            sections.parts = at;
            at = grow(at, self.parts.len().checked_mul(PARTS_INFO), "the parts")?;
        }
        sections.material = at;
        at = grow(at, self.materials.len().checked_mul(NAME), "the materials")?;
        sections.primitive = at;
        let primitives = self.primitives.len().checked_mul(primitive_size(layout));
        at = grow(at, primitives, "the primitives")?;
        let boundaries = self.boundary_num().checked_mul(BOUNDARY_INFO);
        at = grow(at, boundaries, "the boundaries")?;
        if !self.vertices.is_empty() {
            sections.vertex = at;
            at = grow(at, Some(self.vertices.len()), "the vertices")?;
        }
        sections.index = at;
        at = grow(at, Some(self.indices.len()), "the indices")?;
        sections.rcn = at.next_multiple_of(4);
        Ok(sections)
    }

    /// The boundaries of every primitive.
    pub fn boundary_num(&self) -> usize {
        self.primitives.iter().map(|p| p.boundaries.len()).sum()
    }

    /// Reads a `.mod` file in `layout`.
    fn read_file(bytes: &[u8], layout: Layout) -> Result<Self, Error> {
        let mut reader = Reader::new(bytes);
        let magic = reader.u32("magic")?;
        expect("magic", 0, magic.into(), MAGIC.into())?;
        let version = reader.u16("version")?;
        expect("version", 4, version.into(), VERSION.into())?;
        let jnt_num = reader.u16("jnt_num")?;
        let primitive_num = reader.u16("primitive_num")?;
        let material_num = reader.u16("material_num")?;
        let vertex_num = reader.u32("vertex_num")?;
        let index_num = reader.u32("index_num")?;
        let polygon_num = reader.u32("polygon_num")?;
        let vertexbuf_size = reader.u32("vertexbuf_size")?;
        let texture_num = reader.u32("texture_num")?;
        let parts_num = reader.u32("parts_num")?;
        if layout == Layout::Ps4 {
            reader.zeros(4, "padding1")?;
        }
        let mut stored = [0; 7];
        let offsets_at = reader.at();
        for (slot, name) in stored.iter_mut().zip(Sections::NAMES) {
            *slot = usize::try_from(reader.word(layout, name)?).unwrap_or(usize::MAX);
        }
        let bounding_sphere = reader.f32s("bounding_sphere")?;
        let bounding_box = reader.f32s("bounding_box")?;
        let model_info = ModelInfo {
            middist: i32::from_le_bytes(reader.u32("middist")?.to_le_bytes()),
            lowdist: i32::from_le_bytes(reader.u32("lowdist")?.to_le_bytes()),
            light_group: reader.u32("light_group")?,
            memory: reader.u16("memory")?,
            reserved: reader.u16("reserved")?,
        };
        let boundary_num = reader.u32("the boundaries' count")?;
        let (joints, joint_table) = read_joints(&mut reader, jnt_num)?;
        let parts = (0..parts_num)
            .map(|_| read_part(&mut reader))
            .collect::<Result<_, _>>()?;
        let mut materials = Vec::new();
        for _ in 0..material_num {
            materials.push(read_name(&mut reader)?);
        }
        let primitives = read_primitives(&mut reader, primitive_num, boundary_num, layout)?;
        let vertices = reader
            .take(to_usize(vertexbuf_size), "the vertex buffer")?
            .to_vec();
        let index_bytes = to_usize(index_num)
            .checked_mul(2)
            .ok_or(Error::Overflow { what: "index_num" })?;
        let indices = reader.take(index_bytes, "the index buffer")?.to_vec();
        reader.zeros(
            reader.at().next_multiple_of(4) - reader.at(),
            "rcn_data's alignment",
        )?;
        let rcn = read_rcn(&mut reader, primitives.len())?;
        reader.finish()?;
        let model = Self {
            vertex_num,
            polygon_num,
            texture_num,
            bounding_sphere,
            bounding_box,
            model_info,
            joints,
            joint_table,
            parts,
            materials,
            primitives,
            vertices,
            indices,
            rcn,
        };
        let sections = model.sections(layout)?;
        let width = layout.pointer_width();
        for (index, (found, expected)) in stored.into_iter().zip(sections.values()).enumerate() {
            let at = offsets_at + index * width;
            expect(Sections::NAMES[index], at, wide(found), wide(expected))?;
        }
        Ok(model)
    }

    /// Writes the file in `layout`, its counts and offsets computed.
    fn write_file(&self, layout: Layout) -> Result<Vec<u8>, Error> {
        let short = |count: usize, what| u16::try_from(count).map_err(|_| Error::Overflow { what });
        if self.joint_table.len()
            != if self.joints.is_empty() {
                0
            } else {
                JOINT_TABLE
            }
        {
            return Err(Error::Invalid {
                what: "mJointTable",
                why: "it is not 256 bytes with joints and empty without",
            });
        }
        if !self.indices.len().is_multiple_of(2) {
            return Err(Error::Invalid {
                what: "the index buffer",
                why: "its bytes are not whole u16s",
            });
        }
        let sections = self.sections(layout)?;
        let mut writer = Writer::default();
        writer.u32(MAGIC);
        writer.u16(VERSION);
        writer.u16(short(self.joints.len(), "jnt_num")?);
        writer.u16(short(self.primitives.len(), "primitive_num")?);
        writer.u16(short(self.materials.len(), "material_num")?);
        writer.u32(self.vertex_num);
        writer.u32(Writer::len32(self.indices.len() / 2, "index_num")?);
        writer.u32(self.polygon_num);
        writer.u32(Writer::len32(self.vertices.len(), "vertexbuf_size")?);
        writer.u32(self.texture_num);
        writer.u32(Writer::len32(self.parts.len(), "parts_num")?);
        if layout == Layout::Ps4 {
            writer.zeros(4);
        }
        for (offset, name) in sections.values().into_iter().zip(Sections::NAMES) {
            writer.word(wide(offset), layout, name)?;
        }
        writer.f32s(&self.bounding_sphere);
        writer.f32s(&self.bounding_box);
        let info = self.model_info;
        writer.bytes.extend_from_slice(&info.middist.to_le_bytes());
        writer.bytes.extend_from_slice(&info.lowdist.to_le_bytes());
        writer.u32(info.light_group);
        writer.u16(info.memory);
        writer.u16(info.reserved);
        writer.u32(Writer::len32(self.boundary_num(), "the boundaries' count")?);
        write_joints(&mut writer, &self.joints);
        writer.bytes.extend_from_slice(&self.joint_table);
        for part in &self.parts {
            writer.u32(part.no);
            part.reserved.iter().for_each(|word| writer.u32(*word));
            writer.f32s(&part.boundary);
        }
        for name in &self.materials {
            write_name(&mut writer, name)?;
        }
        for primitive in &self.primitives {
            write_primitive(&mut writer, primitive, layout)?;
        }
        for boundary in self.primitives.iter().flat_map(|p| &p.boundaries) {
            writer.u32(boundary.joint);
            boundary.reserved.iter().for_each(|word| writer.u32(*word));
            writer.f32s(&boundary.sphere);
            writer.f32s(&boundary.aabb);
            writer.f32s(&boundary.obb);
        }
        writer.bytes.extend_from_slice(&self.vertices);
        writer.bytes.extend_from_slice(&self.indices);
        writer.zeros(sections.rcn - writer.bytes.len());
        write_rcn(&mut writer, self.rcn.as_ref(), self.primitives.len())?;
        Ok(writer.bytes)
    }

    /// The field table of `MODEL_HDR` and `PRIMITIVE_INFO` in `layout`, and the fixed records.
    fn fields(layout: Layout) -> Vec<FieldRow> {
        let mut rows = header_rows(layout);
        for (record, name, kind, at, width) in RECORDS {
            rows.push(row(record, name, kind, at, width, at));
        }
        let primitive = [
            ("draw_mode:vertex_num", "u32", 0, 4),
            ("parts_no:material_no:lod", "u32", 4, 4),
            ("disp:…:bridge", "u32", 8, 4),
            ("vertex_ofs", "u32", 0xc, 4),
            ("vertex_base", "u32", 0x10, 4),
            ("inputlayout", "SO_HANDLE", 0x14, 4),
            ("index_ofs", "u32", 0x18, 4),
            ("index_num", "u32", 0x1c, 4),
            ("index_base", "u32", 0x20, 4),
            ("envelope:boundary_num:connect_id", "u32", 0x24, 4),
            ("min_index:max_index", "u32", 0x28, 4),
        ];
        for (name, kind, at, width) in primitive {
            rows.push(row("PRIMITIVE_INFO", name, kind, at, width, at));
        }
        let word = layout.pointer_width();
        let size = if word == 4 { "u32" } else { "u64" };
        let boundary_at = primitive_size(layout) - word;
        rows.push(row(
            "PRIMITIVE_INFO",
            "boundary",
            size,
            boundary_at,
            word,
            0x30,
        ));
        rows
    }
}

/// The fixed records' fields: record, name, type, offset and width (the same in both layouts).
const RECORDS: [(&str, &str, &str, usize, usize); 13] = [
    ("JOINT_INFO", "no:parent:symmetry:reserved", "u8[4]", 0, 4),
    ("JOINT_INFO", "radius", "f32", 4, 4),
    ("JOINT_INFO", "length", "f32", 8, 4),
    ("JOINT_INFO", "offset", "MtFloat3", 0xc, 0xc),
    ("PARTS_INFO", "no", "u32", 0, 4),
    ("PARTS_INFO", "reserved", "u32[3]", 4, 0xc),
    ("PARTS_INFO", "boundary", "MtSphere", 0x10, 0x10),
    ("MATERIAL_NAME", "name", "char[128]", 0, NAME),
    ("BOUNDARY_INFO", "joint", "u32", 0, 4),
    ("BOUNDARY_INFO", "reserved", "u32[3]", 4, 0xc),
    ("BOUNDARY_INFO", "sphere", "MtSphere", 0x10, 0x10),
    ("BOUNDARY_INFO", "aabb", "MtAABB", 0x20, 0x20),
    ("BOUNDARY_INFO", "obb", "MtOBB", 0x40, 0x50),
];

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

/// `MODEL_HDR`'s rows in `layout`.
fn header_rows(layout: Layout) -> Vec<FieldRow> {
    let mut rows = Vec::new();
    let counts = [
        ("magic", "u32", 0, 4),
        ("version", "u16", 4, 2),
        ("jnt_num", "u16", 6, 2),
        ("primitive_num", "u16", 8, 2),
        ("material_num", "u16", 0xa, 2),
        ("vertex_num", "u32", 0xc, 4),
        ("index_num", "u32", 0x10, 4),
        ("polygon_num", "u32", 0x14, 4),
        ("vertexbuf_size", "u32", 0x18, 4),
        ("texture_num", "u32", 0x1c, 4),
        ("parts_num", "u32", 0x20, 4),
    ];
    for (name, kind, at, width) in counts {
        rows.push(row("MODEL_HDR", name, kind, at, width, at));
    }
    let word = layout.pointer_width();
    let mut at = 0x24;
    if layout == Layout::Ps4 {
        rows.push(row("MODEL_HDR", "padding1", "u32", at, 4, 0x24));
        at += 4;
    }
    let size = if word == 4 { "u32" } else { "u64" };
    for (index, name) in Sections::NAMES.into_iter().enumerate() {
        rows.push(row("MODEL_HDR", name, size, at, word, 0x28 + 8 * index));
        at += word;
    }
    for (name, kind, width, member) in [
        ("bounding_sphere", "MtSphere", 0x10, 0x60),
        ("bounding_box", "MtAABB", 0x20, 0x70),
        ("modelinfo", "MODEL_INFO", 0x10, 0x90),
    ] {
        rows.push(row("MODEL_HDR", name, kind, at, width, member));
        at += width;
    }
    rows
}

mod records;

use records::{
    read_joints, read_name, read_part, read_primitives, read_rcn, to_usize, write_joints,
    write_name, write_primitive, write_rcn,
};

#[cfg(test)]
mod tests;

impl Resource for ModelFile {
    const CLASS: &'static str = "rModel";
    const EXTENSION: &'static str = "mod";
    const PS4: Ps4Route = Ps4Route::Direct;
    const SEASON2_VERSION: Option<u32> = Some(version16(VERSION));

    fn parse(bytes: &[u8], ctx: Ctx) -> Result<Parsed<Self>, Error> {
        Ok(Parsed::whole(Self::read_file(bytes, ctx.layout)?, bytes))
    }

    fn emit(&self, ctx: Ctx) -> Result<Vec<u8>, Error> {
        self.write_file(ctx.layout)
    }
}

impl FieldTable for ModelFile {
    fn field_table(layout: Layout) -> Vec<FieldRow> {
        Self::fields(layout)
    }
}
