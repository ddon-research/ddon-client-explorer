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
//! The parameters are kept as bytes. `Geometry` and `Parameter` are kept as the file holds
//! them: the load sets both, and `rRigidBody::saveCore` writes them as 0. The PS4 layout is the
//! PC image widened by [`crate::pc32`]'s rRigidBody rules, and a PS4 file is read through the
//! PC image it narrows to.

use crate::Error;
use crate::core::model;
use crate::core::{
    Bits, Ctx, FieldTable, Ps4Route, Rest, Word, bit_field, count, pack_bits, resource,
};
use crate::pc32::tables::RIGID_BODY;
use binrw::binrw;

/// A rigid body file: `Magic`, then the version that selects its layout.
#[resource(
    class = "rRigidBody",
    ext = "rbd",
    magic = 0x0044_4252_u32,
    ps4 = Ps4Route::ViaPc(&RIGID_BODY),
    season2 = V77de39d8,
    region = V77de39d8.parameters
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "HEADER", layout = "pc", magic = "Magic", version = "Version")]
pub enum RigidBody {
    /// The version the season 2 build loads.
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
#[brw(little, import_raw(ctx: Ctx))]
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
    /// `NumParameter`: the `f32`s in [`RigidBodies::parameters`] the load reads.
    #[field(name = "NumParameter", member_offset = 0x1c)]
    pub num_parameter: u32,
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
    /// The parameters after the geometries, to the end of the file.
    #[field(skip)]
    pub parameters: Rest,
}

/// `rRigidBody::RIGID_BODY`.
#[derive(FieldTable)]
#[field_table(record = "RIGID_BODY", layout = "pc")]
#[binrw]
#[brw(little, import_raw(ctx: Ctx))]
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
#[brw(little, import_raw(ctx: Ctx))]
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
