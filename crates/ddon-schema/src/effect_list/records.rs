//! rEffectList's generator, joint and unit records and the parameter structs they name
//! (`rEffectList.h`), each at its size in memory. A record's offsets are kept as the file holds
//! them, from the record's start; [`REFS`](Generator::REFS) states what each names.

use super::index::{KeyKind, Kind, Ref, Target};
use crate::core::model;
use crate::effect_buffer::{Path64, RangeF, RangeU16, bit_word};
use crate::tbl2::types::{Array, F32};
use binrw::binrw;

bit_word! {
    /// `EFL_GENERATOR`'s word at 0xc: `ParticleNum`, `UnitEndType` and `RandomNoNum`.
    pub struct GeneratorWord0c {
        /// `ParticleNum`.
        particle_num: u16 = 16,
        /// `UnitEndType`.
        unit_end_type: u8 = 8,
        /// `RandomNoNum`.
        random_no_num: u8 = 8,
    }
}

bit_word! {
    /// `EFL_GENERATOR`'s word at 0x30: `AxisType`, `LODType`, `VibReqType`, `VibPad` and `VibCamera`.
    pub struct GeneratorWord30 {
        /// `AxisType`.
        axis_type: u8 = 4,
        /// `LODType`.
        lod_type: u8 = 4,
        /// `VibReqType`.
        vib_req_type: u8 = 8,
        /// `VibPad`.
        vib_pad: u8 = 8,
        /// `VibCamera`.
        vib_camera: u8 = 8,
    }
}

bit_word! {
    /// `EFL_GENERATOR`'s word at 0x38: `VibListNo` and `VibOptionFlag`.
    pub struct GeneratorWord38 {
        /// `VibListNo`.
        vib_list_no: u16 = 16,
        /// `VibOptionFlag`.
        vib_option_flag: u16 = 16,
    }
}

bit_word! {
    /// `EFL_GENERATOR`'s word at 0x3c: `SeReqNo` and `SeOptionFlag`.
    pub struct GeneratorWord3c {
        /// `SeReqNo`.
        se_req_no: u16 = 16,
        /// `SeOptionFlag`.
        se_option_flag: u16 = 16,
    }
}

bit_word! {
    /// `EFL_GENERATOR`'s word at 0x78: `RangeType`, `RangeDirType`, `RangeOptionFlag` and `RangeDisperseType`.
    pub struct GeneratorWord78 {
        /// `RangeType`.
        range_type: u8 = 8,
        /// `RangeDirType`.
        range_dir_type: u8 = 8,
        /// `RangeOptionFlag`.
        range_option_flag: u8 = 8,
        /// `RangeDisperseType`.
        range_disperse_type: u8 = 8,
    }
}

bit_word! {
    /// `EFL_GENERATOR`'s word at 0x7c: `RangeStripType`, `RangeStripFlag` and `RangeStripPartsNo`.
    pub struct GeneratorWord7c {
        /// `RangeStripType`.
        range_strip_type: u8 = 8,
        /// `RangeStripFlag`.
        range_strip_flag: u8 = 8,
        /// `RangeStripPartsNo`.
        range_strip_parts_no: u16 = 16,
    }
}

bit_word! {
    /// `EFL_GENERATOR`'s word at 0xa0: `RangeDivideNum`, `BoundaryFlag`, `Generator04a2` and `Generator08a3`.
    pub struct GeneratorWorda0 {
        /// `RangeDivideNum`.
        range_divide_num: u16 = 16,
        /// `BoundaryFlag`.
        boundary_flag: u8 = 4,
        /// `Generator04a2`.
        generator_04a_2: u8 = 4,
        /// `Generator08a3`.
        generator_08a_3: u8 = 8,
    }
}

bit_word! {
    /// `EFL_GENERATOR`'s word at 0xb4: `KeyframeSetNumParamOffset` and `KeyframeRangeParamOffset`.
    pub struct GeneratorWordb4 {
        /// `KeyframeSetNumParamOffset`.
        keyframe_set_num_param_offset: u16 = 16,
        /// `KeyframeRangeParamOffset`.
        keyframe_range_param_offset: u16 = 16,
    }
}

bit_word! {
    /// `EFL_GENERATOR`'s word at 0xb8: `RangeStripPathOffset` and `ExtVibrationPathOffset`.
    pub struct GeneratorWordb8 {
        /// `RangeStripPathOffset`.
        range_strip_path_offset: u16 = 16,
        /// `ExtVibrationPathOffset`.
        ext_vibration_path_offset: u16 = 16,
    }
}

bit_word! {
    /// `EFL_GENERATOR`'s word at 0xbc: `SoundRequestPathOffset` and `BoundaryParamOffset`.
    pub struct GeneratorWordbc {
        /// `SoundRequestPathOffset`.
        sound_request_path_offset: u16 = 16,
        /// `BoundaryParamOffset`.
        boundary_param_offset: u16 = 16,
    }
}

/// `EFL_GENERATOR`, 0xc0 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Generator {
    /// `GroupFlag`.
    pub group_flag: u32,
    /// `MaterialFlag`.
    pub material_flag: u32,
    /// `GeneratorOptionFlag`.
    pub generator_option_flag: u32,
    /// `ParticleNum`, `UnitEndType` and `RandomNoNum`.
    pub word_0c: GeneratorWord0c,
    /// `RandomNo`.
    pub random_no: Array<i32, 8>,
    /// `AxisType`, `LODType`, `VibReqType`, `VibPad` and `VibCamera`.
    pub word_30: GeneratorWord30,
    /// `VibPriority`.
    pub vib_priority: u32,
    /// `VibListNo` and `VibOptionFlag`.
    pub word_38: GeneratorWord38,
    /// `SeReqNo` and `SeOptionFlag`.
    pub word_3c: GeneratorWord3c,
    /// `ParticleScale`.
    pub particle_scale: RangeF,
    /// `SetNum`.
    pub set_num: RangeU16,
    /// `LoopNum`.
    pub loop_num: RangeU16,
    /// `SetFrame`.
    pub set_frame: RangeU16,
    /// `IntervalFrame`.
    pub interval_frame: RangeU16,
    /// `SetFrameDist`.
    pub set_frame_dist: F32,
    /// `IntervalFrameDist`.
    pub interval_frame_dist: F32,
    /// `Range`.
    pub range: Array<RangeF, 3>,
    /// `RangeType`, `RangeDirType`, `RangeOptionFlag` and `RangeDisperseType`.
    pub word_78: GeneratorWord78,
    /// `RangeStripType`, `RangeStripFlag` and `RangeStripPartsNo`.
    pub word_7c: GeneratorWord7c,
    /// `RangeDirBlendRate`.
    pub range_dir_blend_rate: RangeF,
    /// `RangeScaleX`.
    pub range_scale_x: RangeF,
    /// `RangeScaleY`.
    pub range_scale_y: RangeF,
    /// `RangeScaleZ`.
    pub range_scale_z: RangeF,
    /// `RangeDivideNum`, `BoundaryFlag`, `Generator04a2` and `Generator08a3`.
    pub word_a0: GeneratorWorda0,
    /// `RangeCollisionDist`.
    pub range_collision_dist: F32,
    /// `RangeCollCorrectDist`.
    pub range_coll_correct_dist: F32,
    /// `RevivalFrame`.
    pub revival_frame: RangeU16,
    /// `SetNumCorrectCoef`.
    pub set_num_correct_coef: F32,
    /// `KeyframeSetNumParamOffset` and `KeyframeRangeParamOffset`.
    pub word_b4: GeneratorWordb4,
    /// `RangeStripPathOffset` and `ExtVibrationPathOffset`.
    pub word_b8: GeneratorWordb8,
    /// `SoundRequestPathOffset` and `BoundaryParamOffset`.
    pub word_bc: GeneratorWordbc,
}

impl Generator {
    /// The struct's width.
    pub const WIDTH: usize = 0xc0;

    /// The offsets it holds, from its start.
    pub(super) const REFS: &[Ref] = &[
        Ref::new(
            "KeyframeSetNumParamOffset",
            0xb4,
            0,
            16,
            Target::Keyframes(KeyKind::U32),
        ),
        Ref::new(
            "KeyframeRangeParamOffset",
            0xb4,
            16,
            16,
            Target::Keyframes(KeyKind::Vector3),
        ),
        Ref::new(
            "RangeStripPathOffset",
            0xb8,
            0,
            16,
            Target::Record(Kind::Path),
        ),
        Ref::new(
            "ExtVibrationPathOffset",
            0xb8,
            16,
            16,
            Target::Record(Kind::Path),
        ),
        Ref::new(
            "SoundRequestPathOffset",
            0xbc,
            0,
            16,
            Target::Record(Kind::Path),
        ),
        Ref::new(
            "BoundaryParamOffset",
            0xbc,
            16,
            16,
            Target::Record(Kind::Boundary),
        ),
    ];
}

/// `EFL_PARAM_BOUNDARY`, 0x30 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Boundary {
    /// `BoundingBox`.
    pub bounding_box: Array<F32, 8>,
    /// `BoundingRadius`.
    pub bounding_radius: F32,
    /// `BoundingDistanceSQ`.
    pub bounding_distance_sq: F32,
    /// `Boundary`.
    pub boundary: F32,
    /// `ParamBoundary322c`.
    pub param_boundary_322c: u32,
}

impl Boundary {
    /// The struct's width.
    pub const WIDTH: usize = 0x30;

    /// The offsets it holds, from its start.
    pub(super) const REFS: &[Ref] = &[];
}

bit_word! {
    /// `EFL_PARAM_CULLING`'s word at 0x0: `CullingFlag`, `CullingRotAxisType`, `CullingRotOrder` and `CullingOptionFlag`.
    pub struct CullingWord00 {
        /// `CullingFlag`.
        culling_flag: u8 = 8,
        /// `CullingRotAxisType`.
        culling_rot_axis_type: u8 = 4,
        /// `CullingRotOrder`.
        culling_rot_order: u8 = 4,
        /// `CullingOptionFlag`.
        culling_option_flag: u16 = 16,
    }
}

/// `EFL_PARAM_CULLING`, 0x30 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Culling {
    /// `CullingFlag`, `CullingRotAxisType`, `CullingRotOrder` and `CullingOptionFlag`.
    pub word_00: CullingWord00,
    /// `CullingRot`.
    pub culling_rot: Array<F32, 3>,
    /// `CullingDistNearStart`.
    pub culling_dist_near_start: F32,
    /// `CullingDistNearEnd`.
    pub culling_dist_near_end: F32,
    /// `CullingDistFarStart`.
    pub culling_dist_far_start: F32,
    /// `CullingDistFarEnd`.
    pub culling_dist_far_end: F32,
    /// `CullingAngleStart`.
    pub culling_angle_start: F32,
    /// `CullingAngleEnd`.
    pub culling_angle_end: F32,
    /// `CullingRate`.
    pub culling_rate: F32,
    /// `OcclusionRadius`.
    pub occlusion_radius: F32,
}

impl Culling {
    /// The struct's width.
    pub const WIDTH: usize = 0x30;

    /// The offsets it holds, from its start.
    pub(super) const REFS: &[Ref] = &[];
}

/// `EFL_PARAM_LEVEL_CORRECTION`, 0x20 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct LevelCorrection {
    /// `Type`.
    pub correction_type: u32,
    /// `Attenuation`.
    pub attenuation: i32,
    /// `LevelMin`.
    pub level_min: F32,
    /// `LevelMax`.
    pub level_max: F32,
    /// `Color`.
    pub color: Array<F32, 3>,
    /// `KeyframeRangeParamOffset`.
    pub keyframe_range_param_offset: u32,
}

impl LevelCorrection {
    /// The struct's width.
    pub const WIDTH: usize = 0x20;

    /// The offsets it holds, from the start of the particle that names it
    /// (`cParticleManager::updateLevelCorrection` adds `KeyframeRangeParamOffset` to
    /// `mpParticleParam`).
    pub(super) const REFS: &[Ref] = &[Ref::new(
        "KeyframeRangeParamOffset",
        0x1c,
        0,
        32,
        Target::Keyframes(KeyKind::F32),
    )
    .on_particle()];
}

bit_word! {
    /// `EFL_PARAM_COLL`'s word at 0x0: `CollType`, `CollFlag`, `CollCancelFrame`, `BounceReactionType` and `FinishReactionType`.
    pub struct CollWord00 {
        /// `CollType`.
        coll_type: u8 = 8,
        /// `CollFlag`.
        coll_flag: u8 = 8,
        /// `CollCancelFrame`.
        coll_cancel_frame: u8 = 8,
        /// `BounceReactionType`.
        bounce_reaction_type: u8 = 4,
        /// `FinishReactionType`.
        finish_reaction_type: u8 = 4,
    }
}

bit_word! {
    /// `EFL_PARAM_COLL`'s word at 0x1c: `BounceEffectParamOffset` and `FinishEffectParamOffset`.
    pub struct CollWord1c {
        /// `BounceEffectParamOffset`.
        bounce_effect_param_offset: u16 = 16,
        /// `FinishEffectParamOffset`.
        finish_effect_param_offset: u16 = 16,
    }
}

/// `EFL_PARAM_COLL`, 0x30 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Coll {
    /// `CollType`, `CollFlag`, `CollCancelFrame`, `BounceReactionType` and `FinishReactionType`.
    pub word_00: CollWord00,
    /// `CollRadiusAdd`.
    pub coll_radius_add: F32,
    /// `CollRadius`.
    pub coll_radius: RangeF,
    /// `BounceRate`.
    pub bounce_rate: RangeF,
    /// `BounceNum`.
    pub bounce_num: RangeU16,
    /// `BounceEffectParamOffset` and `FinishEffectParamOffset`.
    pub word_1c: CollWord1c,
    /// `HeightOffset`.
    pub height_offset: F32,
    /// `ParamColl3224`.
    pub param_coll_3224: u32,
    /// `ParamColl3228`.
    pub param_coll_3228: u32,
    /// `ParamColl322c`.
    pub param_coll_322c: u32,
}

impl Coll {
    /// The struct's width.
    pub const WIDTH: usize = 0x30;

    /// The offsets it holds, from its start.
    pub(super) const REFS: &[Ref] = &[
        Ref::new(
            "BounceEffectParamOffset",
            0x1c,
            0,
            16,
            Target::Record(Kind::SubEffect),
        ),
        Ref::new(
            "FinishEffectParamOffset",
            0x1c,
            16,
            16,
            Target::Record(Kind::SubEffect),
        ),
    ];
}

bit_word! {
    /// `EFL_PARAM_SUB_EFFECT`'s word at 0x48: `AxisType`, `Order`, `SerialEffectType`, `SerialEffectOptionFlag` and `SerialEffectWaitFrame`.
    pub struct SubEffectWord48 {
        /// `AxisType`.
        axis_type: u8 = 4,
        /// `Order`.
        order: u8 = 4,
        /// `SerialEffectType`.
        serial_effect_type: u8 = 4,
        /// `SerialEffectOptionFlag`.
        serial_effect_option_flag: u8 = 4,
        /// `SerialEffectWaitFrame`.
        serial_effect_wait_frame: u16 = 16,
    }
}

/// `EFL_PARAM_SUB_EFFECT`, 0x50 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct SubEffect {
    /// `EffectPath`.
    pub effect_path: Path64,
    /// `GroupFlag`.
    pub group_flag: u32,
    /// `MaterialFlag`.
    pub material_flag: u32,
    /// `AxisType`, `Order`, `SerialEffectType`, `SerialEffectOptionFlag` and `SerialEffectWaitFrame`.
    pub word_48: SubEffectWord48,
    /// `SerialEffectParentListNo`.
    pub serial_effect_parent_list_no: i32,
}

impl SubEffect {
    /// The struct's width.
    pub const WIDTH: usize = 0x50;

    /// The offsets it holds, from its start.
    pub(super) const REFS: &[Ref] = &[];
}

bit_word! {
    /// `EFL_JOINT`'s word at 0x0: `JointIndex`, `Order`, `RelationType`, `RelationScaleType`, `SubOrder`, `SubRelationType` and `SubRelationScaleType`.
    pub struct JointWord00 {
        /// `JointIndex`.
        joint_index: u8 = 8,
        /// `Order`.
        order: u8 = 4,
        /// `RelationType`.
        relation_type: u8 = 4,
        /// `RelationScaleType`.
        relation_scale_type: u8 = 4,
        /// `SubOrder`.
        sub_order: u8 = 4,
        /// `SubRelationType`.
        sub_relation_type: u8 = 4,
        /// `SubRelationScaleType`.
        sub_relation_scale_type: u8 = 4,
    }
}

bit_word! {
    /// `EFL_JOINT`'s word at 0x4: `ParentSymmetry`, `ParentSymmetryScale`, `ConstUpdateFlag`, `MoveConstUpdateFlag`, `SubWmatFlag`, `OfsScaleFlag`, `Joint0204`, `Joint0805` and `JointOptionFlag`.
    pub struct JointWord04 {
        /// `ParentSymmetry`.
        parent_symmetry: u8 = 1,
        /// `ParentSymmetryScale`.
        parent_symmetry_scale: u8 = 1,
        /// `ConstUpdateFlag`.
        const_update_flag: u8 = 1,
        /// `MoveConstUpdateFlag`.
        move_const_update_flag: u8 = 1,
        /// `SubWmatFlag`.
        sub_wmat_flag: u8 = 1,
        /// `OfsScaleFlag`.
        ofs_scale_flag: u8 = 1,
        /// `Joint0204`.
        joint_0204: u8 = 2,
        /// `Joint0805`.
        joint_0805: u8 = 8,
        /// `JointOptionFlag`.
        joint_option_flag: u16 = 16,
    }
}

bit_word! {
    /// `EFL_JOINT`'s word at 0x68: `KeyframeScaleParamOffset` and `KeyframeOfsParamOffset`.
    pub struct JointWord68 {
        /// `KeyframeScaleParamOffset`.
        keyframe_scale_param_offset: u16 = 16,
        /// `KeyframeOfsParamOffset`.
        keyframe_ofs_param_offset: u16 = 16,
    }
}

bit_word! {
    /// `EFL_JOINT`'s word at 0x6c: `KeyframeAngleParamOffset` and `AngleRangeParamOffset`.
    pub struct JointWord6c {
        /// `KeyframeAngleParamOffset`.
        keyframe_angle_param_offset: u16 = 16,
        /// `AngleRangeParamOffset`.
        angle_range_param_offset: u16 = 16,
    }
}

/// `EFL_JOINT`, 0x70 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Joint {
    /// `JointIndex`, `Order`, `RelationType`, `RelationScaleType`, `SubOrder`, `SubRelationType` and `SubRelationScaleType`.
    pub word_00: JointWord00,
    /// `ParentSymmetry`, `ParentSymmetryScale`, `ConstUpdateFlag`, `MoveConstUpdateFlag`, `SubWmatFlag`, `OfsScaleFlag`, `Joint0204`, `Joint0805` and `JointOptionFlag`.
    pub word_04: JointWord04,
    /// `Scale`.
    pub scale: Array<RangeF, 3>,
    /// `Ofs`.
    pub ofs: Array<F32, 3>,
    /// `ParentNo`.
    pub parent_no: i32,
    /// `Quat`.
    pub quat: Array<F32, 4>,
    /// `SubOfs`.
    pub sub_ofs: Array<F32, 3>,
    /// `SubParentNo`.
    pub sub_parent_no: i32,
    /// `SubQuat`.
    pub sub_quat: Array<F32, 4>,
    /// `RandomNo`.
    pub random_no: i32,
    /// `WaitFrame`.
    pub wait_frame: RangeU16,
    /// `KeyframeScaleParamOffset` and `KeyframeOfsParamOffset`.
    pub word_68: JointWord68,
    /// `KeyframeAngleParamOffset` and `AngleRangeParamOffset`.
    pub word_6c: JointWord6c,
}

impl Joint {
    /// The struct's width.
    pub const WIDTH: usize = 0x70;

    /// The offsets it holds, from its start.
    pub(super) const REFS: &[Ref] = &[
        Ref::new(
            "KeyframeScaleParamOffset",
            0x68,
            0,
            16,
            Target::Keyframes(KeyKind::Vector3),
        ),
        Ref::new(
            "KeyframeOfsParamOffset",
            0x68,
            16,
            16,
            Target::Keyframes(KeyKind::Vector3),
        ),
        Ref::new(
            "KeyframeAngleParamOffset",
            0x6c,
            0,
            16,
            Target::Keyframes(KeyKind::Vector3),
        ),
        Ref::new(
            "AngleRangeParamOffset",
            0x6c,
            16,
            16,
            Target::Record(Kind::AngleRange),
        ),
    ];
}

/// `EFL_PARAM_ANGLE_RANGE`, 0x40 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct AngleRange {
    /// `Angle`.
    pub angle: Array<RangeF, 3>,
    /// `AngleAdd`.
    pub angle_add: Array<RangeF, 3>,
    /// `AngleAddCoef`.
    pub angle_add_coef: F32,
    /// `AngleRandomNo`.
    pub angle_random_no: i32,
    /// `ParamAngle3238`.
    pub param_angle_3238: u32,
    /// `ParamAngle323c`.
    pub param_angle_323c: u32,
}

impl AngleRange {
    /// The struct's width.
    pub const WIDTH: usize = 0x40;

    /// The offsets it holds, from its start.
    pub(super) const REFS: &[Ref] = &[];
}

bit_word! {
    /// `EFL_UNIT`'s word at 0x4: `DrawView`, `BoundaryType`, `BoundaryFlag` and `Unit0807`.
    pub struct UnitWord04 {
        /// `DrawView`.
        draw_view: u16 = 16,
        /// `BoundaryType`.
        boundary_type: u8 = 4,
        /// `BoundaryFlag`.
        boundary_flag: u8 = 4,
        /// `Unit0807`.
        unit_0807: u8 = 8,
    }
}

bit_word! {
    /// `EFL_UNIT`'s word at 0x8: `BoundaryParamOffset` and `SerialEffectParamOffset`.
    pub struct UnitWord08 {
        /// `BoundaryParamOffset`.
        boundary_param_offset: u16 = 16,
        /// `SerialEffectParamOffset`.
        serial_effect_param_offset: u16 = 16,
    }
}

bit_word! {
    /// `EFL_UNIT`'s word at 0xc: `ColorBlendRate`, `ColorID` and `Unit080f`.
    pub struct UnitWord0c {
        /// `ColorBlendRate`.
        color_blend_rate: u16 = 16,
        /// `ColorID`.
        color_id: u8 = 8,
        /// `Unit080f`.
        unit_080f: u8 = 8,
    }
}

/// `EFL_UNIT`, 0x10 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
    /// `UnitOptionFlag`.
    pub unit_option_flag: u32,
    /// `DrawView`, `BoundaryType`, `BoundaryFlag` and `Unit0807`.
    pub word_04: UnitWord04,
    /// `BoundaryParamOffset` and `SerialEffectParamOffset`.
    pub word_08: UnitWord08,
    /// `ColorBlendRate`, `ColorID` and `Unit080f`.
    pub word_0c: UnitWord0c,
}

impl Unit {
    /// The struct's width.
    pub const WIDTH: usize = 0x10;

    /// The offsets it holds, from its start.
    pub(super) const REFS: &[Ref] = &[
        Ref::new(
            "BoundaryParamOffset",
            0x8,
            0,
            16,
            Target::Record(Kind::Boundary),
        ),
        Ref::new(
            "SerialEffectParamOffset",
            0x8,
            16,
            16,
            Target::Record(Kind::SubEffect),
        ),
    ];
}
