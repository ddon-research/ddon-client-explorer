//! rRigidBody (`.rbd`): a model's rigid bodies and the collision geometry each one carries.
//!
//! `rRigidBody::loadCore` (`rRigidBody.h`) reads `HEADER`, refuses a `Magic` other than `RBD\0`
//! or a `Version` other than 0x77de39d8, then reads `NumRigidBody` `RIGID_BODY`s,
//! `NumGeometry` `GEOMETRY`s and `NumParameter` `f32` parameters as one block, and points each
//! rigid body's `Geometry` and each geometry's `Parameter` into it by their counts (the
//! parameters a geometry takes follow from its `Type`). `HEADER` is 0x30 bytes on both sides;
//! `RIGID_BODY` is 0xb0 bytes on the PC (0xb8 on the PS4, with `padding` and an 8-byte
//! `Geometry` at 0x64) and `GEOMETRY` 0x10 (0x18, with `padding` and an 8-byte `Parameter` at
//! 4).
//!
//! The parameters are kept by geometry, in the geometries' order, as `loadCore` hands them
//! out: 4 `f32`s for `Type` 5, 7 for 6 and 9, 15 for 8, and for 10 three `f32`s, then a path to
//! its NUL padded to a whole `f32`; none for another type. `NumParameter` is their number.
//! `Geometry` and `Parameter` are kept as the file holds them: the load sets both, and
//! `rRigidBody::saveCore` writes them as 0. The PS4 layout is the PC image widened by
//! `crate::pc32`'s rRigidBody rules, and a PS4 file is read through the PC image it narrows
//! to.

use crate::core::model;
use crate::core::{
    Bits, FieldTable, Ps4Route, ReadContext, Rest, Word, bit_field, count, pack_bits, position,
    refused, resource,
};
use crate::pc32::tables::RIGID_BODY;
use crate::tbl2::types::F32;
use crate::{Error, Text};
use binrw::{BinRead, BinResult, BinWrite, binrw};
use std::io::{Read, Seek};

/// A rigid body file: `Magic`, then the version that selects its layout.
#[resource(
    class = "rRigidBody",
    ext = "rbd",
    magic = 0x0044_4252_u32,
    ps4 = Ps4Route::ViaPc(&RIGID_BODY),
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "HEADER", layout = "pc", magic = "Magic", version = "Version")]
pub enum RigidBody {
    /// The version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 0x77de_39d8_u32)]
    V77de39d8(#[brw(args_raw = ctx)] RigidBodies),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

impl RigidBody {
    /// The rigid bodies, `None` for a version with no layout.
    pub const fn bodies(&self) -> Option<&RigidBodies> {
        match self {
            Self::V77de39d8(bodies) => Some(bodies),
            Self::Unknown { .. } => None,
        }
    }
}

/// `HEADER` after `Version`, the records, and the parameters after them.
#[derive(FieldTable)]
#[field_table(record = "HEADER", layout = "pc")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct RigidBodies {
    #[field(bits = "NumLevel:8, NumRigidBody:24", member_offset = 8)]
    #[br(temp)]
    #[bw(try_calc = counts(*num_level, rigid_bodies.len()))]
    word: u32,
    /// `NumLevel`, 8 bits.
    #[field(skip)]
    #[br(calc = bit_field(word, 0, 8))]
    #[bw(ignore)]
    pub num_level: u8,
    #[field(name = "NumGeometry", member_offset = 0xc)]
    #[br(temp)]
    #[bw(try_calc = count(geometries.len(), "NumGeometry"))]
    num_geometry: u32,
    #[field(name = "ModelScale", kind = "MtFloat3A", member_offset = 0x10)]
    #[serde(with = "crate::float::array")]
    pub model_scale: [f32; 3],
    /// `NumParameter`: the `f32`s [`RigidBodies::parameters`] take.
    #[field(name = "NumParameter", member_offset = 0x1c)]
    #[br(temp)]
    #[bw(try_calc = parameter_words(geometries, parameters))]
    num_parameter: u32,
    #[field(name = "StartShowBit", kind = "u32[4]", member_offset = 0x20)]
    pub start_show_bit: [u32; 4],
    #[field(name = "RIGID_BODY", kind = "RIGID_BODY[NumRigidBody]", elements)]
    #[br(count = bit_field::<u32>(word, 8, 24), args { inner: ctx })]
    #[bw(args_raw = ctx)]
    pub rigid_bodies: Vec<RigidBodyRecord>,
    #[field(name = "GEOMETRY", kind = "GEOMETRY[NumGeometry]", elements)]
    #[br(count = num_geometry, args { inner: ctx })]
    #[bw(args_raw = ctx)]
    pub geometries: Vec<Geometry>,
    /// The parameters after the geometries: each geometry's, in their order.
    #[field(name = "Parameter", kind = "f32[NumParameter]")]
    #[br(parse_with = read_parameters, args(&geometries))]
    #[br(assert(words(&parameters) == Some(u64::from(num_parameter)), NUM_PARAMETER))]
    #[bw(write_with = write_parameters)]
    pub parameters: Vec<GeometryParameters>,
}

/// The parameters one geometry takes, by its `Type`.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct GeometryParameters {
    /// Its `f32`s: 4 for `Type` 5, 7 for 6 and 9, 15 for 8, 3 for 10, none for another type.
    pub values: Vec<F32>,
    /// `Type` 10's path, written to its NUL and padded with zeros to a whole `f32`; `None` for
    /// another type.
    pub path: Option<Text>,
}

/// The refusal of a `NumParameter` other than the parameters the geometries take.
pub const NUM_PARAMETER: Error = Error::Invalid {
    what: "NumParameter",
    why: "it is not the number of f32s the geometries' types take",
};

/// The refusal of parameters other than their geometry's `Type` takes.
pub const PARAMETER_SHAPE: Error = Error::Invalid {
    what: "Parameter",
    why: "a geometry's parameters are not the ones its Type takes",
};

/// `Type` 10, whose parameters end with a path.
const PATH_TYPE: i16 = 10;

/// The `f32`s a geometry of `Type` `kind` takes before a path.
const fn values_of(kind: i16) -> usize {
    match kind {
        5 => 4,
        6 | 9 => 7,
        8 => 15,
        PATH_TYPE => 3,
        _ => 0,
    }
}

/// The `f32`s `parameters` take, path included; `None` past `u64`.
fn words(parameters: &[GeometryParameters]) -> Option<u64> {
    parameters.iter().try_fold(0u64, |sum, parameters| {
        let path = parameters.path.as_ref().map_or(0, path_words);
        sum.checked_add(crate::wide(parameters.values.len()))?
            .checked_add(path)
    })
}

/// The `f32`s a path takes with its NUL.
fn path_words(path: &Text) -> u64 {
    crate::wide(path.as_bytes().len()).saturating_add(4) / 4
}

/// `NumParameter` for `parameters`, refused when they are not the ones `geometries` take.
fn parameter_words(
    geometries: &[Geometry],
    parameters: &[GeometryParameters],
) -> Result<u32, Error> {
    let shaped = geometries.len() == parameters.len()
        && geometries
            .iter()
            .zip(parameters)
            .all(|(geometry, parameters)| {
                parameters.values.len() == values_of(geometry.kind)
                    && match &parameters.path {
                        Some(path) => geometry.kind == PATH_TYPE && !path.as_bytes().contains(&0),
                        None => geometry.kind != PATH_TYPE,
                    }
            });
    if !shaped {
        return Err(PARAMETER_SHAPE);
    }
    words(parameters)
        .and_then(|words| u32::try_from(words).ok())
        .ok_or(Error::Overflow {
            what: "NumParameter",
        })
}

#[binrw::parser(reader, endian)]
fn read_parameters(geometries: &[Geometry]) -> BinResult<Vec<GeometryParameters>> {
    geometries
        .iter()
        .map(|geometry| {
            let values = (0..values_of(geometry.kind))
                .map(|_| F32::read_options(reader, endian, ()))
                .collect::<BinResult<Vec<_>>>()?;
            let path = if geometry.kind == PATH_TYPE {
                Some(read_path(reader)?)
            } else {
                None
            };
            Ok(GeometryParameters { values, path })
        })
        .collect()
}

/// A path to its NUL, then the zeros that pad it to a whole `f32`.
fn read_path<R: Read + Seek>(reader: &mut R) -> BinResult<Text> {
    let pos = position(reader)?;
    let mut bytes = Vec::new();
    loop {
        let mut word = [0u8; 4];
        reader.read_exact(&mut word).map_err(binrw::Error::Io)?;
        if let Some(nul) = word.iter().position(|byte| *byte == 0) {
            if word[nul..].iter().any(|byte| *byte != 0) {
                return Err(refused(
                    pos,
                    Error::Invalid {
                        what: "Parameter",
                        why: "a byte after a path's NUL is not 0",
                    },
                ));
            }
            bytes.extend_from_slice(&word[..nul]);
            return Ok(Text::from(bytes.as_slice()));
        }
        bytes.extend_from_slice(&word);
    }
}

#[binrw::writer(writer, endian)]
fn write_parameters(parameters: &Vec<GeometryParameters>) -> BinResult<()> {
    for parameters in parameters {
        for value in &parameters.values {
            value.write_options(writer, endian, ())?;
        }
        if let Some(path) = &parameters.path {
            let length = path_words(path).saturating_mul(4);
            let mut bytes = path.as_bytes().to_vec();
            bytes.resize(usize::try_from(length).unwrap_or(usize::MAX), 0);
            writer.write_all(&bytes).map_err(binrw::Error::Io)?;
        }
    }
    Ok(())
}

/// `rRigidBody::RIGID_BODY`.
#[derive(FieldTable)]
#[field_table(record = "RIGID_BODY", layout = "pc")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RigidBodyRecord {
    #[field(name = "JointNo", member_offset = 0)]
    pub joint_no: i32,
    #[field(name = "StateBit", member_offset = 4)]
    pub state_bit: u32,
    #[field(name = "CollisionID", member_offset = 8)]
    pub collision_id: u32,
    #[field(name = "CollisionBit", member_offset = 0xc)]
    pub collision_bit: u32,
    #[field(name = "PartBit", kind = "u32[4]", member_offset = 0x10)]
    pub part_bit: [u32; 4],
    #[field(name = "CenterOffset", kind = "MtFloat3A", member_offset = 0x20)]
    #[serde(with = "crate::float::array")]
    pub center_offset: [f32; 3],
    #[field(name = "Restitution", member_offset = 0x2c)]
    #[serde(with = "crate::float")]
    pub restitution: f32,
    #[field(name = "StaticFriction", member_offset = 0x30)]
    #[serde(with = "crate::float")]
    pub static_friction: f32,
    #[field(name = "KineticFriction", member_offset = 0x34)]
    #[serde(with = "crate::float")]
    pub kinetic_friction: f32,
    #[field(name = "LinearDamping", member_offset = 0x38)]
    #[serde(with = "crate::float")]
    pub linear_damping: f32,
    #[field(name = "AngularDamping", member_offset = 0x3c)]
    #[serde(with = "crate::float")]
    pub angular_damping: f32,
    #[field(name = "InertiaTensor", kind = "MtFloat3x3", member_offset = 0x40)]
    #[serde(with = "crate::float::array")]
    pub inertia_tensor: [f32; 9],
    /// `Geometry` as the file holds it.
    #[field(name = "Geometry", member_offset = 0x68)]
    #[brw(args_raw = ctx)]
    pub geometry: Word,
    #[field(name = "NumGeometry", member_offset = 0x70)]
    pub num_geometry: u32,
    #[field(name = "Mass", member_offset = 0x74)]
    #[serde(with = "crate::float")]
    pub mass: f32,
    #[field(name = "LinearVelocity", kind = "MtFloat3A", member_offset = 0x78)]
    #[serde(with = "crate::float::array")]
    pub linear_velocity: [f32; 3],
    #[field(name = "MaxLinearVelocity", member_offset = 0x84)]
    #[serde(with = "crate::float")]
    pub max_linear_velocity: f32,
    #[field(name = "AngularVelocity", kind = "MtFloat3A", member_offset = 0x88)]
    #[serde(with = "crate::float::array")]
    pub angular_velocity: [f32; 3],
    #[field(name = "MaxAngularVelocity", member_offset = 0x94)]
    #[serde(with = "crate::float")]
    pub max_angular_velocity: f32,
    #[field(member_offset = 0x98)]
    pub reserve: u32,
    #[field(name = "LevelBit", member_offset = 0x9c)]
    pub level_bit: u32,
    #[field(name = "PrimaryFilter", member_offset = 0xa0)]
    pub primary_filter: u32,
    #[field(name = "PrimaryAttribute", member_offset = 0xa4)]
    pub primary_attribute: u32,
    #[field(name = "SecondaryFilter", member_offset = 0xa8)]
    pub secondary_filter: u32,
    #[field(name = "SecondaryAttribute", member_offset = 0xac)]
    pub secondary_attribute: u32,
    #[field(name = "ScrollType", member_offset = 0xb0)]
    pub scroll_type: u32,
    #[field(name = "ScrollFilter", member_offset = 0xb4)]
    pub scroll_filter: u32,
}

/// `rRigidBody::GEOMETRY`.
#[derive(FieldTable)]
#[field_table(record = "GEOMETRY", layout = "pc")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geometry {
    #[field(bits = "Type:16, MaterialNo:16", member_offset = 0)]
    #[br(temp)]
    #[bw(try_calc = pack_bits(&[
        Bits { name: "Type", value: u32::from(kind.cast_unsigned()), width: 16 },
        Bits { name: "MaterialNo", value: u32::from(material_no.cast_unsigned()), width: 16 },
    ]))]
    word: u32,
    /// `Type`, a signed 16-bit field.
    #[field(skip)]
    #[br(calc = bit_field::<u16>(word, 0, 16).cast_signed())]
    #[bw(ignore)]
    pub kind: i16,
    /// `MaterialNo`, a signed 16-bit field.
    #[field(skip)]
    #[br(calc = bit_field::<u16>(word, 16, 16).cast_signed())]
    #[bw(ignore)]
    pub material_no: i16,
    /// `Parameter` as the file holds it.
    #[field(name = "Parameter", member_offset = 8)]
    #[brw(args_raw = ctx)]
    pub parameter: Word,
    #[field(name = "UseBit", member_offset = 0x10)]
    pub use_bit: u32,
    #[field(name = "Density", member_offset = 0x14)]
    #[serde(with = "crate::float")]
    pub density: f32,
}

/// `HEADER`'s third word: `NumLevel` and `NumRigidBody`.
fn counts(num_level: u8, rigid_bodies: usize) -> Result<u32, Error> {
    pack_bits(&[
        Bits {
            name: "NumLevel",
            value: num_level.into(),
            width: 8,
        },
        Bits {
            name: "NumRigidBody",
            value: count(rigid_bodies, "NumRigidBody")?,
            width: 24,
        },
    ])
}
