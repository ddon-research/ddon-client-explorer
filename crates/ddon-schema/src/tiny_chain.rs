//! rCnsTinyChain (`.ctc`): a model's chain physics (hair, cloth, tails): the chain groups, each
//! a run of nodes with its gravity, damping, spring and collision parameters, and the nodes,
//! each a joint with its rotation limits, mass and elasticity.
//!
//! `rCnsTinyChain::load` (`rCnsTinyChain.cpp`) reads, through an `MtDataReader`, each part as
//! its bytes in memory (`rCnsTinyChain.h`): `Header` (the magic `CTC\0` and the version,
//! `DATA_VERSION` 22; another is refused), the base class rConstraint's `mID` and `mPri`
//! (`u32` each), `mData` (`ChainData`, 0x2c bytes), then `ChainGroupNum` `ChainGroup`s (0x50
//! bytes each) and `ChainNodeAllNum` `ChainNode`s (0x60 bytes each). A record's bytes between
//! its members, which align its `MtVector3` and `MtMatrix` members to 16 bytes, hold MSVC's
//! fill 0xCD in every file of the client; the writer writes it and a file with another byte is
//! refused. `rCnsTinyChain::save` writes nothing; the writer writes the load's
//! reads in their order and computes both counts from the records it holds.
//!
//! No value is a pointer, so the PC and PS4 layouts are the same bytes.

use crate::core::model;
use crate::core::{FieldTable, Fill, Ps4Route, Rest, Zeros, count, resource};
use crate::sky::Vector3;
use crate::tbl2::types::{Array, F32};
use binrw::binrw;

/// A tiny chain file: the magic, then the version that selects its layout.
#[resource(
    class = "rCnsTinyChain",
    ext = "ctc",
    magic = 0x0043_5443_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rCnsTinyChain::Header", magic = "magic", version = "version")]
pub enum TinyChain {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 22u32)]
    V22(Chain),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

impl TinyChain {
    /// The chain, for a file of the version with a layout.
    pub const fn chain(&self) -> Option<&Chain> {
        match self {
            Self::V22(chain) => Some(chain),
            Self::Unknown { .. } => None,
        }
    }
}

/// Version 22's members after the header: rConstraint's `mID` and `mPri`, `mData`
/// (`rCnsTinyChain::ChainData` at 0x80, its members' offsets here the class's), the groups
/// and the nodes.
#[derive(FieldTable)]
#[field_table(record = "rCnsTinyChain")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Chain {
    #[field(name = "mID", member_offset = 0x70)]
    pub id: u32,
    #[field(name = "mPri", member_offset = 0x74)]
    pub pri: u32,
    #[field(name = "ChainGroupNum", member_offset = 0x80)]
    #[br(temp)]
    #[bw(try_calc = count(groups.len(), "ChainGroupNum"))]
    chain_group_num: u32,
    #[field(name = "ChainNodeAllNum", member_offset = 0x84)]
    #[br(temp)]
    #[bw(try_calc = count(nodes.len(), "ChainNodeAllNum"))]
    chain_node_all_num: u32,
    #[field(name = "Attr", member_offset = 0x88)]
    pub attr: u32,
    #[field(name = "StepTime", member_offset = 0x8c)]
    pub step_time: F32,
    #[field(name = "GravityScaling", member_offset = 0x90)]
    pub gravity_scaling: F32,
    #[field(name = "GlobalDamping", member_offset = 0x94)]
    pub global_damping: F32,
    #[field(name = "GlobalTransForceCoef", member_offset = 0x98)]
    pub global_trans_force_coef: F32,
    #[field(name = "SpringScaling", member_offset = 0x9c)]
    pub spring_scaling: F32,
    #[field(name = "WindScaling", member_offset = 0xa0)]
    pub wind_scaling: F32,
    #[field(name = "SolveStrNum", member_offset = 0xa4)]
    pub solve_str_num: u8,
    #[field(name = "SolveAngNum", member_offset = 0xa5)]
    pub solve_ang_num: u8,
    #[field(name = "SolveMdlColNum", member_offset = 0xa6)]
    pub solve_mdl_col_num: u8,
    #[field(name = "SolveSelColNum", member_offset = 0xa7)]
    pub solve_sel_col_num: u8,
    #[field(name = "SolveScrColNum", member_offset = 0xa8)]
    pub solve_scr_col_num: u8,
    #[field(name = "SolveChnColNum", member_offset = 0xa9)]
    pub solve_chn_col_num: u8,
    /// `Reserved`: zero in all 94 files of the client (47 loose, 47 archive entries), written as
    /// zeros; a file that sets a byte is refused.
    #[field(name = "Reserved", member_offset = 0xaa)]
    #[br(temp)]
    #[bw(calc = Zeros)]
    reserved: Zeros<2>,
    #[field(
        name = "mpChainGroup",
        kind = "ChainGroup[ChainGroupNum]",
        member_offset = 0xb0,
        elements
    )]
    #[br(count = chain_group_num)]
    pub groups: Vec<ChainGroup>,
    #[field(
        name = "mpChainNode",
        kind = "ChainNode[ChainNodeAllNum]",
        member_offset = 0xb8,
        elements
    )]
    #[br(count = chain_node_all_num)]
    pub nodes: Vec<ChainNode>,
}

/// `rCnsTinyChain::ChainGroup`: a run of `NodeNum` nodes and its parameters.
#[derive(FieldTable)]
#[field_table(record = "rCnsTinyChain::ChainGroup")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ChainGroup {
    #[field(name = "NodeNum", member_offset = 0)]
    pub node_num: u32,
    #[field(name = "Attr", member_offset = 4)]
    pub attr: u32,
    #[field(name = "ColAttribute", member_offset = 8)]
    pub col_attribute: u32,
    #[field(name = "ColGroup", member_offset = 0xc)]
    pub col_group: u32,
    #[field(name = "ColType", member_offset = 0x10)]
    pub col_type: u32,
    /// The bytes before `Gravity`: 0xCD in all 94 files of the client, written as 0xCD; a file
    /// with another byte is refused.
    #[field(name = "padding", member_offset = 0x14)]
    #[br(temp)]
    #[bw(calc = Fill)]
    padding: Fill<12, 0xCD>,
    #[field(name = "Gravity", kind = "MtVector3", member_offset = 0x20)]
    pub gravity: Vector3,
    #[field(name = "Damping", member_offset = 0x30)]
    pub damping: F32,
    #[field(name = "TransForceCoef", member_offset = 0x34)]
    pub trans_force_coef: F32,
    #[field(name = "SpringCoef", member_offset = 0x38)]
    pub spring_coef: F32,
    #[field(name = "WindCoef", member_offset = 0x3c)]
    pub wind_coef: F32,
    #[field(name = "LimitForce", member_offset = 0x40)]
    pub limit_force: F32,
    #[field(name = "FrictionCoef", member_offset = 0x44)]
    pub friction_coef: F32,
    #[field(name = "ReflectCoef", member_offset = 0x48)]
    pub reflect_coef: F32,
    /// The bytes after `ReflectCoef` to the record's 0x50: 0xCD in all 94 files of the client,
    /// written as 0xCD; a file with another byte is refused.
    #[field(name = "tail", member_offset = 0x4c)]
    #[br(temp)]
    #[bw(calc = Fill)]
    tail: Fill<4, 0xCD>,
}

/// `rCnsTinyChain::ChainNode`: one joint of a chain.
#[derive(FieldTable)]
#[field_table(record = "rCnsTinyChain::ChainNode")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ChainNode {
    #[field(name = "JointNo", member_offset = 0)]
    pub joint_no: u8,
    #[field(name = "Attr", member_offset = 1)]
    pub attr: u8,
    #[field(name = "Attach", member_offset = 2)]
    pub attach: u8,
    #[field(name = "RotMode", member_offset = 3)]
    pub rot_mode: u8,
    #[field(name = "AngleMode", member_offset = 4)]
    pub angle_mode: u8,
    #[field(name = "RefJntNo", member_offset = 5)]
    pub ref_jnt_no: u8,
    #[field(name = "ShapeObject", member_offset = 6)]
    pub shape_object: u8,
    #[field(name = "ShapeScroll", member_offset = 7)]
    pub shape_scroll: u8,
    #[field(name = "R", member_offset = 8)]
    pub r: F32,
    /// The bytes before `AngleAxis`: 0xCD in all 94 files of the client, written as 0xCD; a file
    /// with another byte is refused.
    #[field(name = "padding", member_offset = 0xc)]
    #[br(temp)]
    #[bw(calc = Fill)]
    padding: Fill<4, 0xCD>,
    #[field(name = "AngleAxis", kind = "MtMatrix", member_offset = 0x10)]
    pub angle_axis: Array<Vector3, 4>,
    #[field(name = "AngleLimit", member_offset = 0x50)]
    pub angle_limit: F32,
    #[field(name = "Mass", member_offset = 0x54)]
    pub mass: F32,
    #[field(name = "ElasticCoef", member_offset = 0x58)]
    pub elastic_coef: F32,
    /// The bytes after `ElasticCoef` to the record's 0x60: 0xCD in all 94 files of the client,
    /// written as 0xCD; a file with another byte is refused.
    #[field(name = "tail", member_offset = 0x5c)]
    #[br(temp)]
    #[bw(calc = Fill)]
    tail: Fill<4, 0xCD>,
}
