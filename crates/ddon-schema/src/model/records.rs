//! rModel's records (`rModel.h`): the joints, parts, material names, primitives with their bit
//! fields and boundaries, the model info and the recalculated-normal data.

use crate::core::model;
use crate::core::{
    Bits, Computed, FieldRows, FieldTable, FieldType, Ps4Zeros, ReadContext, Word, bit_field,
    count, pack_bits, position, refused,
};
use crate::{Error, FieldRow, Layout, Text};
use binrw::{BinRead, BinResult, BinWrite, Endian, binrw};
use std::io::{Read, Seek, Write};

/// `MATERIAL_NAME::name`'s length.
const NAME: usize = 128;

/// `rModel::JOINT_INFO`, with the joint's two matrices, which the file holds after every
/// joint's `JOINT_INFO`.
#[derive(FieldTable)]
#[field_table(record = "JOINT_INFO")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Joint {
    #[field(bits = "no:8, parent:8, symmetry:8, reserved:8", member_offset = 0)]
    #[br(temp)]
    #[bw(try_calc = pack_bits(&[
        Bits { name: "no", value: (*no).into(), width: 8 },
        Bits { name: "parent", value: (*parent).into(), width: 8 },
        Bits { name: "symmetry", value: (*symmetry).into(), width: 8 },
        Bits { name: "reserved", value: (*reserved).into(), width: 8 },
    ]))]
    packed: u32,
    #[field(skip)]
    #[br(calc = bit_field(packed, 0, 8))]
    #[bw(ignore)]
    pub no: u8,
    #[field(skip)]
    #[br(calc = bit_field(packed, 8, 8))]
    #[bw(ignore)]
    pub parent: u8,
    #[field(skip)]
    #[br(calc = bit_field(packed, 16, 8))]
    #[bw(ignore)]
    pub symmetry: u8,
    #[field(skip)]
    #[br(calc = bit_field(packed, 24, 8))]
    #[bw(ignore)]
    pub reserved: u8,
    #[field(member_offset = 4)]
    #[serde(with = "crate::float")]
    pub radius: f32,
    #[field(member_offset = 8)]
    #[serde(with = "crate::float")]
    pub length: f32,
    #[field(kind = "MtFloat3", member_offset = 0xc)]
    #[serde(with = "crate::float::array")]
    pub offset: [f32; 3],
    /// The local matrix (`mLmat`).
    #[field(skip)]
    #[br(default)]
    #[bw(ignore)]
    #[serde(with = "crate::float::array")]
    pub local: [f32; 16],
    /// The inverse bind matrix (`mImat`).
    #[field(skip)]
    #[br(default)]
    #[bw(ignore)]
    #[serde(with = "crate::float::array")]
    pub inverse: [f32; 16],
}

/// `count` joints: their `JOINT_INFO`s, then their local matrices, then their inverse ones.
#[binrw::parser(reader, endian)]
pub(super) fn read_joints(count: u16) -> BinResult<Vec<Joint>> {
    let mut joints = (0..count)
        .map(|_| Joint::read_options(reader, endian, ()))
        .collect::<BinResult<Vec<_>>>()?;
    for joint in &mut joints {
        joint.local = <[f32; 16]>::read_options(reader, endian, ())?;
    }
    for joint in &mut joints {
        joint.inverse = <[f32; 16]>::read_options(reader, endian, ())?;
    }
    Ok(joints)
}

#[binrw::writer(writer, endian)]
pub(super) fn write_joints(joints: &Vec<Joint>) -> BinResult<()> {
    for joint in joints {
        joint.write_options(writer, endian, ())?;
    }
    for joint in joints {
        joint.local.write_options(writer, endian, ())?;
    }
    for joint in joints {
        joint.inverse.write_options(writer, endian, ())?;
    }
    Ok(())
}

/// `rModel::PARTS_INFO`.
#[derive(FieldTable)]
#[field_table(record = "PARTS_INFO")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    #[field(member_offset = 0)]
    pub no: u32,
    #[field(kind = "u32[3]", member_offset = 4)]
    pub reserved: [u32; 3],
    /// `boundary`: `MtSphere`.
    #[field(kind = "MtSphere", member_offset = 0x10)]
    #[serde(with = "crate::float::array")]
    pub boundary: [f32; 4],
}

/// `rModel::MATERIAL_NAME`: a name, its NUL and zeros to 128 bytes.
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
#[serde(transparent)]
pub struct MaterialName(pub Text);

impl BinRead for MaterialName {
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(reader: &mut R, _: Endian, (): ()) -> BinResult<Self> {
        let pos = position(reader)?;
        let mut bytes = [0; NAME];
        reader.read_exact(&mut bytes).map_err(binrw::Error::Io)?;
        let length = bytes.iter().position(|byte| *byte == 0).ok_or_else(|| {
            refused(
                pos,
                Error::Invalid {
                    what: "MATERIAL_NAME",
                    why: "it has no NUL in its 128 bytes",
                },
            )
        })?;
        if let Some(index) = bytes[length..].iter().position(|byte| *byte != 0) {
            let at = usize::try_from(pos).unwrap_or(usize::MAX);
            return Err(refused(
                pos,
                Error::NonZero {
                    what: "MATERIAL_NAME after its NUL",
                    at: at.saturating_add(length + index),
                },
            ));
        }
        Ok(Self(Text::from(&bytes[..length])))
    }
}

impl BinWrite for MaterialName {
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(&self, writer: &mut W, _: Endian, (): ()) -> BinResult<()> {
        let pos = position(writer)?;
        let name = self.0.as_bytes();
        if name.contains(&0) {
            return Err(refused(
                pos,
                Error::Invalid {
                    what: "MATERIAL_NAME",
                    why: "it holds a NUL before its end",
                },
            ));
        }
        if name.len() >= NAME {
            return Err(refused(
                pos,
                Error::Overflow {
                    what: "MATERIAL_NAME",
                },
            ));
        }
        let mut bytes = [0; NAME];
        bytes[..name.len()].copy_from_slice(name);
        writer.write_all(&bytes).map_err(binrw::Error::Io)
    }
}

impl FieldTable for MaterialName {
    fn field_table(layout: Layout) -> Vec<FieldRow> {
        let mut rows = FieldRows::new(layout, "MATERIAL_NAME");
        rows.push("name", "char[128]", Some(NAME), Some(0));
        rows.finish()
    }
}

/// `rModel::MODEL_INFO`.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelInfo {
    pub middist: i32,
    pub lowdist: i32,
    pub light_group: u32,
    pub memory: u16,
    pub reserved: u16,
}

impl FieldType for ModelInfo {
    fn kind(_: ReadContext) -> &'static str {
        "MODEL_INFO"
    }

    fn width(_: ReadContext) -> Option<usize> {
        Some(0x10)
    }
}

/// `rModel::PRIMITIVE_INFO`, its words of bit fields apart, with its boundaries, which the file
/// holds after every primitive.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the one-bit fields of PRIMITIVE_INFO"
)]
#[derive(FieldTable)]
#[field_table(record = "PRIMITIVE_INFO")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Primitive {
    #[field(bits = "draw_mode:16, vertex_num:16", member_offset = 0)]
    #[br(temp)]
    #[bw(try_calc = pack_bits(&[
        Bits { name: "draw_mode", value: (*draw_mode).into(), width: 16 },
        Bits { name: "vertex_num", value: (*vertex_num).into(), width: 16 },
    ]))]
    modes: u32,
    #[field(skip)]
    #[br(calc = bit_field(modes, 0, 16))]
    #[bw(ignore)]
    pub draw_mode: u16,
    #[field(skip)]
    #[br(calc = bit_field(modes, 16, 16))]
    #[bw(ignore)]
    pub vertex_num: u16,
    #[field(bits = "parts_no:12, material_no:12, lod:8", member_offset = 4)]
    #[br(temp)]
    #[bw(try_calc = pack_bits(&[
        Bits { name: "parts_no", value: (*parts_no).into(), width: 12 },
        Bits { name: "material_no", value: (*material_no).into(), width: 12 },
        Bits { name: "lod", value: (*lod).into(), width: 8 },
    ]))]
    parts: u32,
    /// 12 bits.
    #[field(skip)]
    #[br(calc = bit_field(parts, 0, 12))]
    #[bw(ignore)]
    pub parts_no: u16,
    /// 12 bits.
    #[field(skip)]
    #[br(calc = bit_field(parts, 12, 12))]
    #[bw(ignore)]
    pub material_no: u16,
    #[field(skip)]
    #[br(calc = bit_field(parts, 24, 8))]
    #[bw(ignore)]
    pub lod: u8,
    #[field(
        bits = "disp:1, shape:1, sort:1, weight_num:5, alphapri:8, vertex_stride:8, topology:6, binormal_flip:1, bridge:1",
        member_offset = 8
    )]
    #[br(temp)]
    #[bw(try_calc = pack_bits(&[
        Bits { name: "disp", value: (*disp).into(), width: 1 },
        Bits { name: "shape", value: (*shape).into(), width: 1 },
        Bits { name: "sort", value: (*sort).into(), width: 1 },
        Bits { name: "weight_num", value: (*weight_num).into(), width: 5 },
        Bits { name: "alphapri", value: (*alphapri).into(), width: 8 },
        Bits { name: "vertex_stride", value: (*vertex_stride).into(), width: 8 },
        Bits { name: "topology", value: (*topology).into(), width: 6 },
        Bits { name: "binormal_flip", value: (*binormal_flip).into(), width: 1 },
        Bits { name: "bridge", value: (*bridge).into(), width: 1 },
    ]))]
    flags: u32,
    #[field(skip)]
    #[br(calc = bit_field::<u8>(flags, 0, 1) != 0)]
    #[bw(ignore)]
    pub disp: bool,
    #[field(skip)]
    #[br(calc = bit_field::<u8>(flags, 1, 1) != 0)]
    #[bw(ignore)]
    pub shape: bool,
    #[field(skip)]
    #[br(calc = bit_field::<u8>(flags, 2, 1) != 0)]
    #[bw(ignore)]
    pub sort: bool,
    /// 5 bits.
    #[field(skip)]
    #[br(calc = bit_field(flags, 3, 5))]
    #[bw(ignore)]
    pub weight_num: u8,
    #[field(skip)]
    #[br(calc = bit_field(flags, 8, 8))]
    #[bw(ignore)]
    pub alphapri: u8,
    #[field(skip)]
    #[br(calc = bit_field(flags, 16, 8))]
    #[bw(ignore)]
    pub vertex_stride: u8,
    /// 6 bits.
    #[field(skip)]
    #[br(calc = bit_field(flags, 24, 6))]
    #[bw(ignore)]
    pub topology: u8,
    #[field(skip)]
    #[br(calc = bit_field::<u8>(flags, 30, 1) != 0)]
    #[bw(ignore)]
    pub binormal_flip: bool,
    #[field(skip)]
    #[br(calc = bit_field::<u8>(flags, 31, 1) != 0)]
    #[bw(ignore)]
    pub bridge: bool,
    /// The primitive's first vertex, the file's value kept.
    #[field(member_offset = 0xc)]
    pub vertex_ofs: u32,
    #[field(member_offset = 0x10)]
    pub vertex_base: u32,
    #[field(kind = "SO_HANDLE", member_offset = 0x14)]
    pub inputlayout: u32,
    /// The primitive's first index, the file's value kept.
    #[field(member_offset = 0x18)]
    pub index_ofs: u32,
    /// The primitive's index count, the file's value kept.
    #[field(member_offset = 0x1c)]
    pub index_num: u32,
    #[field(member_offset = 0x20)]
    pub index_base: u32,
    #[field(
        bits = "envelope:8, boundary_num:8, connect_id:16",
        member_offset = 0x24
    )]
    #[br(temp)]
    #[bw(try_calc = pack_bits(&[
        Bits { name: "envelope", value: (*envelope).into(), width: 8 },
        Bits {
            name: "boundary_num",
            value: u32::try_from(boundaries.len()).unwrap_or(u32::MAX),
            width: 8,
        },
        Bits { name: "connect_id", value: (*connect_id).into(), width: 16 },
    ]))]
    envelopes: u32,
    #[field(skip)]
    #[br(calc = bit_field(envelopes, 0, 8))]
    #[bw(ignore)]
    pub envelope: u8,
    /// `connect_id`, which the load computes again; kept as the file holds it.
    #[field(skip)]
    #[br(calc = bit_field(envelopes, 16, 16))]
    #[bw(ignore)]
    pub connect_id: u16,
    #[field(bits = "min_index:16, max_index:16", member_offset = 0x28)]
    #[br(temp)]
    #[bw(try_calc = pack_bits(&[
        Bits { name: "min_index", value: (*min_index).into(), width: 16 },
        Bits { name: "max_index", value: (*max_index).into(), width: 16 },
    ]))]
    range: u32,
    /// The lowest index used, the file's value kept.
    #[field(skip)]
    #[br(calc = bit_field(range, 0, 16))]
    #[bw(ignore)]
    pub min_index: u16,
    /// The highest index used, the file's value kept.
    #[field(skip)]
    #[br(calc = bit_field(range, 16, 16))]
    #[bw(ignore)]
    pub max_index: u16,
    #[field(name = "padding")]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(Ps4Zeros, ctx))]
    padding: Computed<Ps4Zeros<4>>,
    /// `boundary`, a run-time slot the load sets to the primitive's first boundary.
    #[field(member_offset = 0x30)]
    #[brw(args_raw = ctx)]
    pub boundary: Word,
    /// Its `boundary_num` `BOUNDARY_INFO`s: a `PRIMITIVE_INFO` reads as that many default
    /// boundaries, which `read_primitives` replaces with the file's.
    #[field(skip)]
    #[br(calc = vec![Boundary::default(); usize::from(bit_field::<u8>(envelopes, 8, 8))])]
    #[bw(ignore)]
    pub boundaries: Vec<Boundary>,
}

/// `count` primitives, then their boundaries, each primitive's in turn; their sum must be the
/// header's `boundary_num`.
#[binrw::parser(reader, endian)]
pub(super) fn read_primitives(
    ctx: ReadContext,
    count: u16,
    boundary_num: u32,
) -> BinResult<Vec<Primitive>> {
    let pos = position(reader)?;
    let mut primitives = (0..count)
        .map(|_| Primitive::read_options(reader, endian, ctx))
        .collect::<BinResult<Vec<_>>>()?;
    let sum: usize = primitives.iter().map(|p| p.boundaries.len()).sum();
    if usize::try_from(boundary_num).ok() != Some(sum) {
        return Err(refused(
            pos,
            Error::Invalid {
                what: "the boundaries' count",
                why: "it is not the sum of the primitives' boundary_num",
            },
        ));
    }
    for boundary in primitives.iter_mut().flat_map(|p| &mut p.boundaries) {
        *boundary = Boundary::read_options(reader, endian, ())?;
    }
    Ok(primitives)
}

#[binrw::writer(writer, endian)]
pub(super) fn write_primitives(primitives: &Vec<Primitive>, ctx: ReadContext) -> BinResult<()> {
    for primitive in primitives {
        primitive.write_options(writer, endian, ctx)?;
    }
    for boundary in primitives.iter().flat_map(|p| &p.boundaries) {
        boundary.write_options(writer, endian, ())?;
    }
    Ok(())
}

/// `rModel::BOUNDARY_INFO`.
#[derive(FieldTable)]
#[field_table(record = "BOUNDARY_INFO")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Boundary {
    #[field(member_offset = 0)]
    pub joint: u32,
    #[field(kind = "u32[3]", member_offset = 4)]
    pub reserved: [u32; 3],
    /// `MtSphere`.
    #[field(kind = "MtSphere", member_offset = 0x10)]
    #[serde(with = "crate::float::array")]
    pub sphere: [f32; 4],
    /// `MtAABB`.
    #[field(kind = "MtAABB", member_offset = 0x20)]
    #[serde(with = "crate::float::array")]
    pub aabb: [f32; 8],
    /// `MtOBB`: its matrix and its extent (four floats).
    #[field(kind = "MtOBB", member_offset = 0x40)]
    #[serde(with = "crate::float::array")]
    pub obb: [f32; 20],
}

/// The recalculated-normal data (`RECALCNORMAL_INFO`'s file part), after its triangle count.
#[binrw]
#[brw(little)]
#[br(import(recalculated: u32, primitives: u16))]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rcn {
    /// `triangle_num`, not 0.
    #[br(calc = recalculated)]
    #[bw(ignore)]
    pub triangle_num: u32,
    pub width: u16,
    pub height: u16,
    /// `map_vertex_base`, one per primitive.
    #[br(count = primitives)]
    pub map_vertex_base: Vec<u32>,
    #[br(temp)]
    #[bw(try_calc = count(triangles.len(), "RECALCNORMAL_INFO::triangle"))]
    triangle_size: u32,
    /// `triangle`: a vertex buffer in the shaders' format, which the model import writes back
    /// as read.
    #[br(count = triangle_size)]
    #[serde(with = "crate::bytes")]
    #[schemars(extend("x-edit" = {"kind": "payload", "route": "model import"}))]
    pub triangles: Vec<u8>,
    #[br(temp)]
    #[bw(try_calc = count(vertex_to_index.len(), "RECALCNORMAL_INFO::vertex_to_index"))]
    vertex_to_index_size: u32,
    /// `vertex_to_index`: a vertex buffer in the shaders' format, which the model import
    /// writes back as read.
    #[br(count = vertex_to_index_size)]
    #[serde(with = "crate::bytes")]
    #[schemars(extend("x-edit" = {"kind": "payload", "route": "model import"}))]
    pub vertex_to_index: Vec<u8>,
}

impl Rcn {
    /// The triangle count the file holds before `rcn`: 0 for none.
    pub(super) const fn triangles(rcn: Option<&Self>) -> Result<u32, Error> {
        match rcn {
            None => Ok(0),
            Some(Self {
                triangle_num: 0, ..
            }) => Err(Error::Invalid {
                what: "RECALCNORMAL_INFO::triangle_num",
                why: "0 reads back as no data",
            }),
            Some(rcn) => Ok(rcn.triangle_num),
        }
    }
}
