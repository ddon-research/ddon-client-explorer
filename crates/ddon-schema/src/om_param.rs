//! rOmParam (`.omp`): each object unit's parameters, its model and the other resources it
//! loads, keyed by its unit id.
//!
//! `rOmParam::loadData(MtDataReader&)` (`rOmParam.cpp`) reads `rTable`'s magic `TBL\0` (`u32`),
//! the version `cOmParam::DATA_VERSION` (56) as a `u16`, a `u16` it ignores (`dmy`, which
//! `rOmParam::save` writes as zero) and a `u32` count, then each record by
//! `rOmParam::loadData(MtDataReader&, cOmParam*)`: every member by `nDDOIO::readData` or
//! `MtDataReader` in the order [`OmParam`] holds them, not the members' order in memory. A
//! `cResPath<T>` is one `u64` ([`ResPathId`]), a `bool` one byte, an `MtVector3` three `f32`s
//! (`readV3`). `mOmComment` and `mJointNum` are not in the file. No value is a pointer, so the
//! PC and PS4 layouts are the same bytes.

use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, Zeros, resource};
use crate::dti::ResPathId;
use crate::tbl2::types::{Array, Bool, F32, List};
use binrw::binrw;

/// An object parameter table: `rTable`'s magic, then the version that selects its layout.
#[resource(
    class = "rOmParam",
    ext = "omp",
    magic = 0x004c_4254_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rOmParam")]
pub enum OmParamTable {
    /// `cOmParam::DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 56u16)]
    V56(Table),
    /// The version the season 1 build loads (`rOmParam::loadData`).
    #[field(skip)]
    #[builds(from = 01010004, to = 01020003)]
    #[brw(magic = 54u16)]
    V54(TableV54),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u16, bytes: Rest },
}

impl OmParamTable {
    /// Projects any known table version into the canonical [`Table`] model, returning `None` for
    /// [`Self::Unknown`].
    pub fn to_table(self) -> Option<Table> {
        match self {
            Self::V56(table) => Some(table),
            Self::V54(table) => Some(table.to_v56()),
            Self::Unknown { .. } => None,
        }
    }
}

/// Version 56's records after the ignored `u16`.
#[derive(FieldTable)]
#[field_table(record = "rOmParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    #[field(name = "dmy")]
    #[br(temp)]
    #[bw(calc = Zeros)]
    dmy: Zeros<2>,
    #[field(name = "mArray", elements)]
    pub records: List<OmParam>,
}

impl Table {
    /// The record of the object unit `om_id` (`mOmID`), the first when two share it.
    pub fn by_om_id(&self, om_id: i32) -> Option<&OmParam> {
        self.records.0.iter().find(|record| record.om_id == om_id)
    }
}

/// `cOmParam`, in the load's order; each member's offset is its offset in the class in memory.
#[derive(FieldTable)]
#[field_table(record = "cOmParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct OmParam {
    #[field(name = "mOmID", member_offset = 0x8)]
    pub om_id: i32,
    #[field(name = "mrModel", member_offset = 0xe0)]
    pub model: ResPathId,
    #[field(name = "mrObjCollision", member_offset = 0xe8)]
    pub obj_collision: ResPathId,
    #[field(name = "mrMotionList", member_offset = 0xf0)]
    pub motion_list: ResPathId,
    #[field(name = "mrSoundMotionSe", member_offset = 0xf8)]
    pub sound_motion_se: ResPathId,
    #[field(name = "mUnitDTIID", member_offset = 0xc)]
    pub unit_dti_id: u32,
    #[field(name = "mUseComponent", member_offset = 0x10)]
    pub use_component: u32,
    #[field(name = "mOmSetType", member_offset = 0x14)]
    pub om_set_type: u32,
    #[field(name = "mrEffectProvider", member_offset = 0x108)]
    pub effect_provider: ResPathId,
    #[field(name = "mrSoundRequest", member_offset = 0x100)]
    pub sound_request: ResPathId,
    #[field(name = "mReqSeFlag", member_offset = 0x1c)]
    pub req_se_flag: u32,
    /// `mFxIndex[i]` and `mSeIndex[i]`, read in turn for each `i`.
    #[field(name = "mFxIndex, mSeIndex", kind = "s32[8]", member_offset = 0x180)]
    pub fx_se_index: Array<FxSe, 4>,
    #[field(name = "mrSwingModel", member_offset = 0x110)]
    pub swing_model: ResPathId,
    #[field(name = "mrSoftBody", member_offset = 0x118)]
    pub soft_body: ResPathId,
    #[field(name = "mrRigidBody", member_offset = 0x120)]
    pub rigid_body: ResPathId,
    #[field(name = "mrBrRigidBody", member_offset = 0x130)]
    pub br_rigid_body: ResPathId,
    #[field(name = "mrBrModel", member_offset = 0x128)]
    pub br_model: ResPathId,
    #[field(name = "mrBrSoftBody", member_offset = 0x138)]
    pub br_soft_body: ResPathId,
    #[field(name = "mrCaught", member_offset = 0x160)]
    pub caught: ResPathId,
    #[field(name = "mrZone", member_offset = 0x168)]
    pub zone: ResPathId,
    #[field(name = "mrOmZone", member_offset = 0x170)]
    pub om_zone: ResPathId,
    #[field(name = "mrJointInfo", member_offset = 0x178)]
    pub joint_info: ResPathId,
    #[field(name = "mDetailBehavior", member_offset = 0x18)]
    pub detail_behavior: u32,
    #[field(name = "mMapIcon", member_offset = 0x50)]
    pub map_icon: u32,
    #[field(name = "mKillLength", member_offset = 0x54)]
    pub kill_length: F32,
    #[field(name = "mbUseNightColor", member_offset = 0x5c)]
    pub use_night_color: Bool,
    #[field(name = "mNightColor", kind = "vector3", member_offset = 0x60)]
    pub night_color: Array<F32, 3>,
    #[field(name = "mRigidTime", member_offset = 0x70)]
    pub rigid_time: F32,
    #[field(name = "mRigidForce", member_offset = 0x74)]
    pub rigid_force: F32,
    #[field(name = "mRigidOfsY", member_offset = 0x78)]
    pub rigid_ofs_y: F32,
    #[field(name = "mRigidVelocity", member_offset = 0x7c)]
    pub rigid_velocity: F32,
    #[field(name = "mRigidWorldOfsY", member_offset = 0x88)]
    pub rigid_world_ofs_y: F32,
    #[field(name = "mRigid1Frame", member_offset = 0x8c)]
    pub rigid_1_frame: F32,
    #[field(name = "mOffSeLength", member_offset = 0x98)]
    pub off_se_length: F32,
    #[field(name = "mKeyOfs", kind = "vector3", member_offset = 0xa0)]
    pub key_ofs: Array<F32, 3>,
    #[field(name = "mbNav", member_offset = 0xbc)]
    pub nav: Bool,
    #[field(name = "mNavOBBPos", kind = "vector3", member_offset = 0xc0)]
    pub nav_obb_pos: Array<F32, 3>,
    #[field(name = "mNavOBBExtent", kind = "vector3", member_offset = 0xd0)]
    pub nav_obb_extent: Array<F32, 3>,
    #[field(name = "mbAtk", member_offset = 0xb0)]
    pub atk: Bool,
    #[field(name = "mShotGroup", member_offset = 0xb4)]
    pub shot_group: u32,
    #[field(name = "mWepType", member_offset = 0xb8)]
    pub wep_type: i32,
    #[field(name = "mThrowVelocity", member_offset = 0x80)]
    pub throw_velocity: F32,
    #[field(name = "mThrowVectorY", member_offset = 0x84)]
    pub throw_vector_y: F32,
    #[field(name = "mArcTagID", member_offset = 0x94)]
    pub arc_tag_id: u32,
    #[field(name = "mTargetJntNo", member_offset = 0x30)]
    pub target_jnt_no: i32,
    #[field(name = "mTargetOfs", kind = "vector3", member_offset = 0x40)]
    pub target_ofs: Array<F32, 3>,
    #[field(name = "mColliOffFrame", member_offset = 0x28)]
    pub colli_off_frame: u32,
    #[field(name = "mBlinkType", member_offset = 0x90)]
    pub blink_type: u32,
    /// `mrCollision[0][0]`, `[0][1]`, `[1][0]` and `[1][1]`.
    #[field(name = "mrCollision", kind = "cResPath[2][2]", member_offset = 0x140)]
    pub collision: Array<ResPathId, 4>,
    #[field(name = "mVersion", member_offset = 0x58)]
    pub version: u32,
}

/// Version 54's records after the ignored `u16`.
#[derive(FieldTable)]
#[field_table(record = "rOmParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct TableV54 {
    #[field(name = "dmy")]
    #[br(temp)]
    #[bw(calc = Zeros)]
    dmy: Zeros<2>,
    #[field(name = "mArray", elements)]
    pub records: List<OmParamV54>,
}

impl TableV54 {
    /// The record of the object unit `om_id` (`mOmID`), the first when two share it.
    pub fn by_om_id(&self, om_id: i32) -> Option<&OmParamV54> {
        self.records.0.iter().find(|record| record.om_id == om_id)
    }

    /// Widens this version 54 table into [`Table`] (version 56), zero-filling `om_zone` and
    /// `joint_info`.
    pub fn to_v56(self) -> Table {
        Table {
            records: List(self.records.0.into_iter().map(OmParamV54::to_v56).collect()),
        }
    }
}

/// `cOmParam` in version 54, in the load's order: [`OmParam`] without `mrOmZone` and
/// `mrJointInfo`; each member's offset is its offset in the class in memory.
#[derive(FieldTable)]
#[field_table(record = "cOmParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct OmParamV54 {
    #[field(name = "mOmID", member_offset = 0x4)]
    pub om_id: i32,
    #[field(name = "mrModel", member_offset = 0xd0)]
    pub model: ResPathId,
    #[field(name = "mrObjCollision", member_offset = 0xd8)]
    pub obj_collision: ResPathId,
    #[field(name = "mrMotionList", member_offset = 0xe0)]
    pub motion_list: ResPathId,
    #[field(name = "mrSoundMotionSe", member_offset = 0xe8)]
    pub sound_motion_se: ResPathId,
    #[field(name = "mUnitDTIID", member_offset = 0x8)]
    pub unit_dti_id: u32,
    #[field(name = "mUseComponent", member_offset = 0xc)]
    pub use_component: u32,
    #[field(name = "mOmSetType", member_offset = 0x10)]
    pub om_set_type: u32,
    #[field(name = "mrEffectProvider", member_offset = 0xf8)]
    pub effect_provider: ResPathId,
    #[field(name = "mrSoundRequest", member_offset = 0xf0)]
    pub sound_request: ResPathId,
    #[field(name = "mReqSeFlag", member_offset = 0x18)]
    pub req_se_flag: u32,
    /// `mFxIndex[i]` and `mSeIndex[i]`, read in turn for each `i`.
    #[field(name = "mFxIndex, mSeIndex", kind = "s32[8]", member_offset = 0x160)]
    pub fx_se_index: Array<FxSe, 4>,
    #[field(name = "mrSwingModel", member_offset = 0x100)]
    pub swing_model: ResPathId,
    #[field(name = "mrSoftBody", member_offset = 0x108)]
    pub soft_body: ResPathId,
    #[field(name = "mrRigidBody", member_offset = 0x110)]
    pub rigid_body: ResPathId,
    #[field(name = "mrBrRigidBody", member_offset = 0x120)]
    pub br_rigid_body: ResPathId,
    #[field(name = "mrBrModel", member_offset = 0x118)]
    pub br_model: ResPathId,
    #[field(name = "mrBrSoftBody", member_offset = 0x128)]
    pub br_soft_body: ResPathId,
    #[field(name = "mrCaught", member_offset = 0x150)]
    pub caught: ResPathId,
    #[field(name = "mrZone", member_offset = 0x158)]
    pub zone: ResPathId,
    #[field(name = "mDetailBehavior", member_offset = 0x14)]
    pub detail_behavior: u32,
    #[field(name = "mMapIcon", member_offset = 0x40)]
    pub map_icon: u32,
    #[field(name = "mKillLength", member_offset = 0x44)]
    pub kill_length: F32,
    #[field(name = "mbUseNightColor", member_offset = 0x4c)]
    pub use_night_color: Bool,
    #[field(name = "mNightColor", kind = "vector3", member_offset = 0x50)]
    pub night_color: Array<F32, 3>,
    #[field(name = "mRigidTime", member_offset = 0x60)]
    pub rigid_time: F32,
    #[field(name = "mRigidForce", member_offset = 0x64)]
    pub rigid_force: F32,
    #[field(name = "mRigidOfsY", member_offset = 0x68)]
    pub rigid_ofs_y: F32,
    #[field(name = "mRigidVelocity", member_offset = 0x6c)]
    pub rigid_velocity: F32,
    #[field(name = "mRigidWorldOfsY", member_offset = 0x78)]
    pub rigid_world_ofs_y: F32,
    #[field(name = "mRigid1Frame", member_offset = 0x7c)]
    pub rigid_1_frame: F32,
    #[field(name = "mOffSeLength", member_offset = 0x88)]
    pub off_se_length: F32,
    #[field(name = "mKeyOfs", kind = "vector3", member_offset = 0x90)]
    pub key_ofs: Array<F32, 3>,
    #[field(name = "mbNav", member_offset = 0xac)]
    pub nav: Bool,
    #[field(name = "mNavOBBPos", kind = "vector3", member_offset = 0xb0)]
    pub nav_obb_pos: Array<F32, 3>,
    #[field(name = "mNavOBBExtent", kind = "vector3", member_offset = 0xc0)]
    pub nav_obb_extent: Array<F32, 3>,
    #[field(name = "mbAtk", member_offset = 0xa0)]
    pub atk: Bool,
    #[field(name = "mShotGroup", member_offset = 0xa4)]
    pub shot_group: u32,
    #[field(name = "mWepType", member_offset = 0xa8)]
    pub wep_type: i32,
    #[field(name = "mThrowVelocity", member_offset = 0x70)]
    pub throw_velocity: F32,
    #[field(name = "mThrowVectorY", member_offset = 0x74)]
    pub throw_vector_y: F32,
    #[field(name = "mArcTagID", member_offset = 0x84)]
    pub arc_tag_id: u32,
    #[field(name = "mTargetJntNo", member_offset = 0x28)]
    pub target_jnt_no: i32,
    #[field(name = "mTargetOfs", kind = "vector3", member_offset = 0x30)]
    pub target_ofs: Array<F32, 3>,
    #[field(name = "mColliOffFrame", member_offset = 0x20)]
    pub colli_off_frame: u32,
    #[field(name = "mBlinkType", member_offset = 0x80)]
    pub blink_type: u32,
    /// `mrCollision[0][0]`, `[0][1]`, `[1][0]` and `[1][1]`.
    #[field(name = "mrCollision", kind = "cResPath[2][2]", member_offset = 0x130)]
    pub collision: Array<ResPathId, 4>,
    #[field(name = "mVersion", member_offset = 0x48)]
    pub version: u32,
}

impl OmParamV54 {
    /// Widens this version 54 record into [`OmParam`] (version 56), zero-filling `om_zone` and
    /// `joint_info`.
    pub fn to_v56(self) -> OmParam {
        OmParam {
            om_id: self.om_id,
            model: self.model,
            obj_collision: self.obj_collision,
            motion_list: self.motion_list,
            sound_motion_se: self.sound_motion_se,
            unit_dti_id: self.unit_dti_id,
            use_component: self.use_component,
            om_set_type: self.om_set_type,
            effect_provider: self.effect_provider,
            sound_request: self.sound_request,
            req_se_flag: self.req_se_flag,
            fx_se_index: self.fx_se_index,
            swing_model: self.swing_model,
            soft_body: self.soft_body,
            rigid_body: self.rigid_body,
            br_rigid_body: self.br_rigid_body,
            br_model: self.br_model,
            br_soft_body: self.br_soft_body,
            caught: self.caught,
            zone: self.zone,
            om_zone: ResPathId(0),
            joint_info: ResPathId(0),
            detail_behavior: self.detail_behavior,
            map_icon: self.map_icon,
            kill_length: self.kill_length,
            use_night_color: self.use_night_color,
            night_color: self.night_color,
            rigid_time: self.rigid_time,
            rigid_force: self.rigid_force,
            rigid_ofs_y: self.rigid_ofs_y,
            rigid_velocity: self.rigid_velocity,
            rigid_world_ofs_y: self.rigid_world_ofs_y,
            rigid_1_frame: self.rigid_1_frame,
            off_se_length: self.off_se_length,
            key_ofs: self.key_ofs,
            nav: self.nav,
            nav_obb_pos: self.nav_obb_pos,
            nav_obb_extent: self.nav_obb_extent,
            atk: self.atk,
            shot_group: self.shot_group,
            wep_type: self.wep_type,
            throw_velocity: self.throw_velocity,
            throw_vector_y: self.throw_vector_y,
            arc_tag_id: self.arc_tag_id,
            target_jnt_no: self.target_jnt_no,
            target_ofs: self.target_ofs,
            colli_off_frame: self.colli_off_frame,
            blink_type: self.blink_type,
            collision: self.collision,
            version: self.version,
        }
    }
}

/// One turn of the load's loop over the effect and sound indices: `mFxIndex[i]`, then
/// `mSeIndex[i]`.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FxSe {
    pub fx: i32,
    pub se: i32,
}

impl crate::core::FieldType for FxSe {
    fn kind(_: crate::core::ReadContext) -> &'static str {
        "s32[2]"
    }

    fn width(_: crate::core::ReadContext) -> Option<usize> {
        Some(8)
    }
}
