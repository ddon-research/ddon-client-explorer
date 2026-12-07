//! rEffect2D's head, its generator, life and move records (`rEffect2D.h`).

use crate::Error;
use crate::core::model;
use crate::core::{position, refused};
use crate::effect_buffer::{
    Block, Color, F32Key, Keyframes, Named, Path64, RangeF, RangeU16, U32Key, Vector2Key, bit_word,
    blocks_width, nth, parse_block, place, put_block, read_block, take, width_of, write_block,
};
use crate::tbl2::types::{Array, F32};
use binrw::{BinRead, BinResult, BinWrite, Endian, binrw};
use std::io::{Read, Seek, Write};

bit_word! {
    /// `E2D_UNIT`'s first word.
    pub struct UnitModes {
        /// `DrawMode`.
        draw_mode: u8 = 8,
        /// `EntryType`.
        entry_type: u8 = 8,
        /// `UnitOptionFlag`, `UNIT_OPTION_FLAG` bits.
        unit_option_flag: u16 = 16,
    }
}

bit_word! {
    /// `E2D_UNIT`'s `SceneW` and `SceneH`.
    pub struct SceneSize {
        /// `SceneW`.
        scene_w: u16 = 16,
        /// `SceneH`.
        scene_h: u16 = 16,
    }
}

bit_word! {
    /// `E2D_UNIT`'s word at 0x1c.
    pub struct UnitView {
        /// `RTNormalMapConvert`, an `RT_NM_CONVERT`.
        rt_normal_map_convert: u8 = 8,
        /// `RTMaskMapAlpha`.
        rt_mask_map_alpha: u8 = 8,
        /// `DrawView`.
        draw_view: u16 = 16,
    }
}

bit_word! {
    /// `E2D_UNIT`'s word at 0x20.
    pub struct UnitColor {
        /// `ColorBlendRate`.
        color_blend_rate: u16 = 16,
        /// `ColorID`.
        color_id: u8 = 8,
        /// `UScreenAdaptedFlag`.
        u_screen_adapted_flag: u8 = 1,
        /// `Unit0723`.
        unit_0723: u8 = 7,
    }
}

bit_word! {
    /// Two of `E2D_UNIT`'s path offsets, which no reader reads: the load and the resource
    /// set-up read the paths themselves. Kept as the file holds them, zero in every unit of
    /// the client.
    pub struct PathOffsets {
        /// The first offset.
        first: u16 = 16,
        /// The second offset.
        second: u16 = 16,
    }
}

/// `E2D_UNIT`: the effect's render targets and back textures, 448 bytes at the buffer's start.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Unit {
    /// `DrawMode`, `EntryType` and `UnitOptionFlag`.
    pub modes: UnitModes,
    /// `DrawPriority`.
    pub draw_priority: u32,
    /// `RTBaseMapColor`.
    pub rt_base_map_color: Color,
    /// `RTNormalMapColor`.
    pub rt_normal_map_color: Color,
    /// `RTNormalSlope`.
    pub rt_normal_slope: F32,
    /// `RTNormalMipMapScale`.
    pub rt_normal_mip_map_scale: F32,
    /// `SceneW` and `SceneH`.
    pub scene: SceneSize,
    /// `RTNormalMapConvert`, `RTMaskMapAlpha` and `DrawView`.
    pub view: UnitView,
    /// `ColorBlendRate`, `ColorID`, `UScreenAdaptedFlag` and `Unit0723`.
    pub color: UnitColor,
    /// `RTBaseMapPathOffset` and `RTNormalMapPathOffset`, `RTMaskMapPathOffset` and
    /// `BackBaseMapPathOffset`, `BackNormalMapPathOffset` and `BackMaskMapPathOffset`.
    pub path_offsets: Array<PathOffsets, 3>,
    /// `CullingDistNearStart`, `CullingDistNearEnd`, `CullingDistFarStart` and
    /// `CullingDistFarEnd`.
    pub culling: Array<F32, 4>,
    /// `RTBaseMapPath`, `RTNormalMapPath` and `RTMaskMapPath`: the render targets'.
    pub rt_paths: [Path64; 3],
    /// `BackBaseMapPath`, `BackNormalMapPath` and `BackMaskMapPath`: the back textures'.
    pub back_paths: [Path64; 3],
}

/// `E2D_UNIT`'s width.
pub(super) const UNIT_WIDTH: usize = 0x1c0;

bit_word! {
    /// `E2D_GENERATOR`'s word at 0x50.
    pub struct RangeModes {
        /// `RangeType`, a `RANGE_TYPE`.
        range_type: u8 = 8,
        /// `RangeDirType`, a `RANGE_DIR_TYPE`.
        range_dir_type: u8 = 8,
        /// `RangeOptionFlag`.
        range_option_flag: u8 = 8,
        /// `Generator0853`.
        generator_0853: u8 = 8,
    }
}

/// `E2D_GENERATOR`: when and where a unit sets its particles, 0x70 bytes.
#[binrw]
#[brw(little)]
#[br(import_raw(record: u64))]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Generator {
    /// `GroupFlag`.
    pub group_flag: u32,
    /// `MaterialFlag`.
    pub material_flag: u32,
    /// `ParticleNum`.
    pub particle_num: u32,
    /// `RandomNo`.
    pub random_no: i32,
    /// `Ofs`.
    pub ofs: Array<F32, 3>,
    /// `WaitFrame`.
    pub wait_frame: RangeU16,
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
    /// `GeneratorOptionFlag`.
    pub generator_option_flag: u32,
    /// `ParentNo`.
    pub parent_no: i32,
    /// `Range`.
    pub range: Array<RangeF, 2>,
    /// `RangeType`, `RangeDirType`, `RangeOptionFlag` and `Generator0853`.
    pub range_modes: RangeModes,
    /// `RangeDivideNum`.
    pub range_divide_num: u32,
    /// `RangeDirBlendRate`.
    pub range_dir_blend_rate: RangeF,
    #[br(temp)]
    #[bw(try_calc = generator_offsets(set_num_keys.as_ref()))]
    keyframe_set_num_param_offset: u32,
    /// `KeyframeRangeParamOffset`, which no reader of the 2D effect reads; kept as the file
    /// holds it, zero in every generator of the client.
    pub keyframe_range_param_offset: u32,
    /// `Angle`.
    pub angle: RangeF,
    /// The block `KeyframeSetNumParamOffset` names, read by `calcKeyframeU32`
    /// (`cParticle2DGenerator::updateGenerator`).
    #[br(parse_with = parse_block, args_raw = Named { record, offset: keyframe_set_num_param_offset, what: "KeyframeSetNumParamOffset" })]
    #[bw(write_with = put_block)]
    pub set_num_keys: Option<Keyframes<U32Key>>,
}

/// `E2D_GENERATOR`'s width.
const GENERATOR_WIDTH: usize = 0x70;

fn generator_offsets(set_num: Option<&Keyframes<U32Key>>) -> Result<u32, Error> {
    nth(&place(GENERATOR_WIDTH, &[width_of(set_num)])?, 0)
}

impl Block for Generator {
    fn width(&self) -> usize {
        GENERATOR_WIDTH + blocks_width(&[width_of(self.set_num_keys.as_ref())])
    }
}

/// `E2D_LIFE_FRAME`: a particle's appear, keep and vanish frames, 16 bytes.
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LifeFrame {
    /// `AppearFrame`.
    pub appear_frame: RangeU16,
    /// `KeepFrame`.
    pub keep_frame: RangeU16,
    /// `VanishFrame`.
    pub vanish_frame: RangeU16,
    /// `KeepHoldFlag`, a bit.
    pub keep_hold_flag: u8,
    /// `KeepHoldFrame`.
    pub keep_hold_frame: u16,
    /// The block `KeyframeKeepFrameParamOffset` names, read by `calcKeyframeU32`
    /// (`cParticle2DGenerator::initParticleLifeFrame`).
    pub keep_frame_keys: Option<Keyframes<U32Key>>,
}

/// `E2D_LIFE_FRAME`'s width.
const LIFE_FRAME_WIDTH: usize = 0x10;

impl Block for LifeFrame {
    fn width(&self) -> usize {
        LIFE_FRAME_WIDTH + blocks_width(&[width_of(self.keep_frame_keys.as_ref())])
    }
}

impl BinRead for LifeFrame {
    type Args<'a> = u64;

    fn read_options<R: Read + Seek>(
        reader: &mut R,
        endian: Endian,
        record: u64,
    ) -> BinResult<Self> {
        let appear_frame = RangeU16::read_options(reader, endian, ())?;
        let keep_frame = RangeU16::read_options(reader, endian, ())?;
        let vanish_frame = RangeU16::read_options(reader, endian, ())?;
        let mut rest = u32::read_options(reader, endian, ())?;
        let keep_hold_flag = take(&mut rest, 1);
        let offset: u32 = take(&mut rest, 15);
        let keep_hold_frame = take(&mut rest, 16);
        let keep_frame_keys = read_block(
            reader,
            endian,
            record,
            offset,
            "KeyframeKeepFrameParamOffset",
        )?;
        Ok(Self {
            appear_frame,
            keep_frame,
            vanish_frame,
            keep_hold_flag,
            keep_hold_frame,
            keep_frame_keys,
        })
    }
}

impl BinWrite for LifeFrame {
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        (): (),
    ) -> BinResult<()> {
        let pos = position(writer)?;
        let fail = |error: Error| refused(pos, error);
        let widths = [width_of(self.keep_frame_keys.as_ref())];
        let offset = nth(&place(LIFE_FRAME_WIDTH, &widths).map_err(fail)?, 0).map_err(fail)?;
        let word = crate::core::pack_bits(&[
            crate::core::Bits {
                name: "KeepHoldFlag",
                value: self.keep_hold_flag.into(),
                width: 1,
            },
            crate::core::Bits {
                name: "KeyframeKeepFrameParamOffset",
                value: offset,
                width: 15,
            },
            crate::core::Bits {
                name: "KeepHoldFrame",
                value: self.keep_hold_frame.into(),
                width: 16,
            },
        ])
        .map_err(fail)?;
        self.appear_frame.write_options(writer, endian, ())?;
        self.keep_frame.write_options(writer, endian, ())?;
        self.vanish_frame.write_options(writer, endian, ())?;
        word.write_options(writer, endian, ())?;
        write_block(self.keep_frame_keys.as_ref(), writer, endian)
    }
}

/// `nEffect::SimpleCurve`: a curve through four points.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SimpleCurve {
    /// `mX`: the inner points' x.
    pub x: Array<F32, 3>,
    /// `mLoopFlag`.
    pub loop_flag: u32,
    /// `mY`.
    pub y: Array<F32, 4>,
}

/// `E2D_LIFE_CURVEFRAME`: a particle's life rate along a curve, 0x30 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LifeCurveframe {
    /// `LifeRateCurve`.
    pub life_rate_curve: SimpleCurve,
    /// `LifeRateFrame`.
    pub life_rate_frame: RangeU16,
    /// `VanishFrame`.
    pub vanish_frame: RangeU16,
    /// `LCurveFrame3228`.
    pub l_curve_frame_3228: u32,
    /// `LCurveFrame322c`.
    pub l_curve_frame_322c: u32,
}

impl Block for LifeCurveframe {
    fn width(&self) -> usize {
        0x30
    }
}

/// `E2D_MOVE_COMMON` with `E2D_MOVE_ADD`'s `Acceleration` or `E2D_MOVE_MUL`'s `SpeedCoef`,
/// 0x40 bytes.
#[binrw]
#[brw(little)]
#[br(import_raw(record: u64))]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Move {
    /// `Rot`.
    pub rot: RangeF,
    /// `Speed`.
    pub speed: RangeF,
    /// `GravityX`.
    pub gravity_x: RangeF,
    /// `GravityY`.
    pub gravity_y: RangeF,
    #[br(temp)]
    #[bw(try_calc = move_offset(0, rot_keys.as_ref(), speed_keys.as_ref(), fall_speed_keys.as_ref()))]
    keyframe_rot_param_offset: u32,
    #[br(temp)]
    #[bw(try_calc = move_offset(1, rot_keys.as_ref(), speed_keys.as_ref(), fall_speed_keys.as_ref()))]
    keyframe_speed_param_offset: u32,
    #[br(temp)]
    #[bw(try_calc = move_offset(2, rot_keys.as_ref(), speed_keys.as_ref(), fall_speed_keys.as_ref()))]
    keyframe_fall_speed_param_offset: u32,
    /// `MCommon322c`.
    pub m_common_322c: u32,
    /// `Acceleration` (`MOVE_TYPE_ADD`) or `SpeedCoef` (`MOVE_TYPE_MUL`).
    pub rate: RangeF,
    /// `MoveAdd3238` or `MoveMul3238`.
    pub move_3238: u32,
    /// `MoveAdd323c` or `MoveMul323c`.
    pub move_323c: u32,
    /// The block `KeyframeRotParamOffset` names, read by `calcKeyframeF32`
    /// (`cParticle2DGenerator::initParticleMoveAdd`).
    #[br(parse_with = parse_block, args_raw = Named { record, offset: keyframe_rot_param_offset, what: "KeyframeRotParamOffset" })]
    #[bw(write_with = put_block)]
    pub rot_keys: Option<Keyframes<F32Key>>,
    /// The block `KeyframeSpeedParamOffset` names, read by `calcKeyframeF32`.
    #[br(parse_with = parse_block, args_raw = Named { record, offset: keyframe_speed_param_offset, what: "KeyframeSpeedParamOffset" })]
    #[bw(write_with = put_block)]
    pub speed_keys: Option<Keyframes<F32Key>>,
    /// The block `KeyframeFallSpeedParamOffset` names, read by `calcKeyframeVector2`.
    #[br(parse_with = parse_block, args_raw = Named { record, offset: keyframe_fall_speed_param_offset, what: "KeyframeFallSpeedParamOffset" })]
    #[bw(write_with = put_block)]
    pub fall_speed_keys: Option<Keyframes<Vector2Key>>,
}

/// `E2D_MOVE_ADD`'s and `E2D_MOVE_MUL`'s width.
const MOVE_WIDTH: usize = 0x40;

fn move_widths(
    rot: Option<&Keyframes<F32Key>>,
    speed: Option<&Keyframes<F32Key>>,
    fall: Option<&Keyframes<Vector2Key>>,
) -> [Option<usize>; 3] {
    [width_of(rot), width_of(speed), width_of(fall)]
}

fn move_offset(
    n: usize,
    rot: Option<&Keyframes<F32Key>>,
    speed: Option<&Keyframes<F32Key>>,
    fall: Option<&Keyframes<Vector2Key>>,
) -> Result<u32, Error> {
    nth(&place(MOVE_WIDTH, &move_widths(rot, speed, fall))?, n)
}

impl Block for Move {
    fn width(&self) -> usize {
        MOVE_WIDTH
            + blocks_width(&move_widths(
                self.rot_keys.as_ref(),
                self.speed_keys.as_ref(),
                self.fall_speed_keys.as_ref(),
            ))
    }
}
