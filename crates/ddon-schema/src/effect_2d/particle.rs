//! rEffect2D's particle records (`rEffect2D.h`): `E2D_PARTICLE_SPRITE` and
//! `E2D_PARTICLE_MODEL`, each `E2D_PARTICLE_COMMON` and its own fields, then the blocks its
//! offsets name.
//!
//! Every offset of a particle record, those of its `E2D_PARAM_LEVEL_CORRECTION` and
//! `E2D_PARAM_TEX_SCROLL` too, counts from the record's start
//! (`cParticle2DGenerator::updateLevelCorrection`, `initParticleModelTexScroll`). The blocks
//! follow the record in the order of the offsets that name them: `E2D_PARTICLE_COMMON`'s
//! intensity, colour, scale and pattern keys and its level correction, the level correction's
//! range keys, then the sprite's scale and angle keys, or the model's rotation and scale keys
//! and its texture scroll with the scroll's U and V keys.

use crate::Error;
use crate::core::model;
use crate::core::{Bits, pack_bits, position, refused};
use crate::effect_buffer::{
    Block, Color, ColorKey, F32Key, Keyframes, Named, Path64, Point, RangeF, Vector2Key,
    Vector3Key, bit_word, blocks_width, nth, parse_block, place, put_block, read_block,
    read_block_with, take, width_of, write_block, write_block_with,
};
use crate::tbl2::types::{Array, F32};
use binrw::{BinRead, BinResult, BinWrite, Endian, binrw};
use std::io::{Read, Seek, Write};

/// `E2D_PARAM_DRAW`: a draw target's options.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ParamDraw {
    /// `ParticleOptionFlag`, `PARTICLE_OPTION_FLAG` bits.
    pub particle_option_flag: u32,
    /// `BlendState`.
    pub blend_state: u32,
}

bit_word! {
    /// `E2D_PARTICLE_COMMON`'s word at 0x18.
    pub struct ParticleModes {
        /// `ColorFlag`.
        color_flag: u8 = 8,
        /// `ColorCorrectType`.
        color_correct_type: u8 = 4,
        /// `ShaderType`.
        shader_type: u8 = 4,
        /// `KeyframePatSpeedParamFlag`.
        keyframe_pat_speed_param_flag: u8 = 1,
        /// `ExtractLinePosFlag`.
        extract_line_pos_flag: u8 = 1,
        /// `PScaleAdaptedFlag`.
        p_scale_adapted_flag: u8 = 1,
        /// `PCommon051a`.
        p_common_051a: u8 = 5,
        /// `PCommon081b`.
        p_common_081b: u8 = 8,
    }
}

/// `E2D_PARTICLE_COMMON` up to its offsets.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParticleCommon {
    /// `DrawTargetParam`.
    pub draw_target_param: Array<ParamDraw, 3>,
    /// `ColorFlag` to `PCommon081b`.
    pub modes: ParticleModes,
    /// `ScaleAddCoef`.
    pub scale_add_coef: F32,
    /// `Color`.
    pub color: Array<Color, 2>,
    /// `Intensity`.
    pub intensity: RangeF,
    /// `Scale`.
    pub scale: RangeF,
    /// `ScaleAdd`.
    pub scale_add: RangeF,
}

/// `E2D_PARTICLE_COMMON`'s keys and level correction.
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CommonKeys {
    /// `KeyframeIntensityParamOffset`'s block, read by `calcKeyframeF32`
    /// (`cParticle2DGenerator::initIntensity`).
    pub intensity: Option<Keyframes<F32Key>>,
    /// `KeyframeColorParamOffset`'s block, read by `calcKeyframeColor`
    /// (`cParticle2DGenerator::initParticleSprite`).
    pub color: Option<Keyframes<ColorKey>>,
    /// `KeyframeScaleParamOffset`'s block, read by `calcKeyframeF32`
    /// (`cParticle2DGenerator::initBaseScale`).
    pub scale: Option<Keyframes<F32Key>>,
    /// `KeyframePatNoParamOffset`'s block, read by `calcKeyframeF32`
    /// (`cParticle2DGenerator::initAnim`).
    pub pat_no: Option<Keyframes<F32Key>>,
    /// `LevelCorrectionParamOffset`'s block.
    pub level_correction: Option<LevelCorrection>,
    /// `PCommon164a`, beside `LevelCorrectionParamOffset`.
    pub p_common_164a: u16,
    /// `PCommon324c`.
    pub p_common_324c: u32,
}

impl CommonKeys {
    fn widths(&self) -> [Option<usize>; 5] {
        [
            width_of(self.intensity.as_ref()),
            width_of(self.color.as_ref()),
            width_of(self.scale.as_ref()),
            width_of(self.pat_no.as_ref()),
            width_of(self.level_correction.as_ref()),
        ]
    }

    /// The three offset words at 0x40 and the word after them, for blocks from `offsets`.
    fn write_words<W: Write + Seek>(
        &self,
        offsets: &[u32],
        writer: &mut W,
        endian: Endian,
    ) -> BinResult<()> {
        let pos = position(writer)?;
        let fail = |error: Error| refused(pos, error);
        let half = |name, n| -> Result<Bits, Error> {
            Ok(Bits {
                name,
                value: nth(offsets, n)?,
                width: 16,
            })
        };
        let words = [
            pack_bits(&[
                half("KeyframeIntensityParamOffset", 0).map_err(fail)?,
                half("KeyframeColorParamOffset", 1).map_err(fail)?,
            ]),
            pack_bits(&[
                half("KeyframeScaleParamOffset", 2).map_err(fail)?,
                half("KeyframePatNoParamOffset", 3).map_err(fail)?,
            ]),
            pack_bits(&[
                half("LevelCorrectionParamOffset", 4).map_err(fail)?,
                Bits {
                    name: "PCommon164a",
                    value: self.p_common_164a.into(),
                    width: 16,
                },
            ]),
        ];
        for word in words {
            word.map_err(fail)?.write_options(writer, endian, ())?;
        }
        self.p_common_324c.write_options(writer, endian, ())
    }

    /// The blocks, their offsets from `offsets`.
    fn write_blocks<W: Write + Seek>(
        &self,
        offsets: &[u32],
        writer: &mut W,
        endian: Endian,
    ) -> BinResult<()> {
        let pos = position(writer)?;
        let level = nth(offsets, 4).map_err(|error| refused(pos, error))?;
        write_block(self.intensity.as_ref(), writer, endian)?;
        write_block(self.color.as_ref(), writer, endian)?;
        write_block(self.scale.as_ref(), writer, endian)?;
        write_block(self.pat_no.as_ref(), writer, endian)?;
        write_block_with(self.level_correction.as_ref(), writer, endian, level)
    }
}

/// The offsets `E2D_PARTICLE_COMMON` holds, as read.
struct CommonOffsets {
    words: [u32; 5],
    p_common_164a: u16,
    p_common_324c: u32,
}

impl CommonOffsets {
    fn read<R: Read + Seek>(reader: &mut R, endian: Endian) -> BinResult<Self> {
        let mut words = [0u32; 5];
        let mut p_common_164a = 0;
        for pair in 0..3 {
            let mut rest = u32::read_options(reader, endian, ())?;
            words[2 * pair] = take(&mut rest, 16);
            if pair < 2 {
                words[2 * pair + 1] = take(&mut rest, 16);
            } else {
                p_common_164a = take(&mut rest, 16);
            }
        }
        let p_common_324c = u32::read_options(reader, endian, ())?;
        Ok(Self {
            words,
            p_common_164a,
            p_common_324c,
        })
    }

    /// The blocks the offsets name, from the record at `record`.
    fn read_blocks<R: Read + Seek>(
        &self,
        reader: &mut R,
        endian: Endian,
        record: u64,
    ) -> BinResult<CommonKeys> {
        let [intensity, color, scale, pat_no, level] = self.words;
        Ok(CommonKeys {
            intensity: read_block(
                reader,
                endian,
                record,
                intensity,
                "KeyframeIntensityParamOffset",
            )?,
            color: read_block(reader, endian, record, color, "KeyframeColorParamOffset")?,
            scale: read_block(reader, endian, record, scale, "KeyframeScaleParamOffset")?,
            pat_no: read_block(reader, endian, record, pat_no, "KeyframePatNoParamOffset")?,
            level_correction: read_block_with(
                reader,
                endian,
                Named {
                    record,
                    offset: level,
                    what: "LevelCorrectionParamOffset",
                },
                record,
            )?,
            p_common_164a: self.p_common_164a,
            p_common_324c: self.p_common_324c,
        })
    }
}

/// `E2D_PARAM_LEVEL_CORRECTION`, 0x20 bytes, and the range keys after it.
#[binrw]
#[brw(little)]
#[br(import_raw(record: u64))]
#[bw(import_raw(at: u32))]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LevelCorrection {
    /// `Type`.
    pub kind: u32,
    /// `Attenuation`.
    pub attenuation: i32,
    /// `LevelMin`.
    pub level_min: F32,
    /// `LevelMax`.
    pub level_max: F32,
    /// `Color`.
    pub color: Array<F32, 3>,
    #[br(temp)]
    #[bw(try_calc = after(at, LEVEL_CORRECTION_WIDTH, range_keys.is_some()))]
    keyframe_range_param_offset: u32,
    /// `KeyframeRangeParamOffset`'s block, read by `calcKeyframeF32`
    /// (`cParticle2DGenerator::updateLevelCorrection`).
    #[br(parse_with = parse_block, args_raw = Named { record, offset: keyframe_range_param_offset, what: "KeyframeRangeParamOffset" })]
    #[bw(write_with = put_block)]
    pub range_keys: Option<Keyframes<F32Key>>,
}

/// `E2D_PARAM_LEVEL_CORRECTION`'s width.
const LEVEL_CORRECTION_WIDTH: usize = 0x20;

/// The offset of a block right after a struct of `width` at `at`, zero when it is absent.
fn after(at: u32, width: usize, present: bool) -> Result<u32, Error> {
    if !present {
        return Ok(0);
    }
    u32::try_from(width)
        .ok()
        .and_then(|width| at.checked_add(width))
        .ok_or(Error::Overflow { what: "an offset" })
}

impl Block for LevelCorrection {
    fn width(&self) -> usize {
        LEVEL_CORRECTION_WIDTH + blocks_width(&[width_of(self.range_keys.as_ref())])
    }
}

/// `E2D_PARAM_TEX_SCROLL`, 0x40 bytes, and the U and V keys after it.
#[binrw]
#[brw(little)]
#[br(import_raw(record: u64))]
#[bw(import_raw(at: u32))]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TexScroll {
    /// `TexScrollOffsetU`.
    pub tex_scroll_offset_u: RangeF,
    /// `TexScrollOffsetV`.
    pub tex_scroll_offset_v: RangeF,
    /// `TexScrollSpeedU`.
    pub tex_scroll_speed_u: RangeF,
    /// `TexScrollSpeedV`.
    pub tex_scroll_speed_v: RangeF,
    /// `TexScrollSpeedCoef`.
    pub tex_scroll_speed_coef: F32,
    /// `ParamTexScroll3224`, `ParamTexScroll3228` and `ParamTexScroll322c`.
    pub param_tex_scroll_3224: Array<F32, 3>,
    #[br(temp)]
    #[bw(try_calc = after(at, TEX_SCROLL_WIDTH, u_keys.is_some()))]
    keyframe_tex_scroll_u_param_offset: u32,
    #[br(temp)]
    #[bw(try_calc = after(
        at,
        TEX_SCROLL_WIDTH + blocks_width(&[width_of(u_keys.as_ref())]),
        v_keys.is_some()
    ))]
    keyframe_tex_scroll_v_param_offset: u32,
    /// `KeyframeTexScrollSpeedUParamFlag`.
    pub keyframe_tex_scroll_speed_u_param_flag: u32,
    /// `KeyframeTexScrollSpeedVParamFlag`.
    pub keyframe_tex_scroll_speed_v_param_flag: u32,
    /// `KeyframeTexScrollUParamOffset`'s block, read by `calcKeyframeF32`
    /// (`cParticle2DGenerator::initParticleModelTexScroll`).
    #[br(parse_with = parse_block, args_raw = Named { record, offset: keyframe_tex_scroll_u_param_offset, what: "KeyframeTexScrollUParamOffset" })]
    #[bw(write_with = put_block)]
    pub u_keys: Option<Keyframes<F32Key>>,
    /// `KeyframeTexScrollVParamOffset`'s block, read by `calcKeyframeF32`.
    #[br(parse_with = parse_block, args_raw = Named { record, offset: keyframe_tex_scroll_v_param_offset, what: "KeyframeTexScrollVParamOffset" })]
    #[bw(write_with = put_block)]
    pub v_keys: Option<Keyframes<F32Key>>,
}

/// `E2D_PARAM_TEX_SCROLL`'s width.
const TEX_SCROLL_WIDTH: usize = 0x40;

impl Block for TexScroll {
    fn width(&self) -> usize {
        TEX_SCROLL_WIDTH
            + blocks_width(&[
                width_of(self.u_keys.as_ref()),
                width_of(self.v_keys.as_ref()),
            ])
    }
}

bit_word! {
    /// `E2D_PARTICLE_PAT_COMMON`'s word at 0x50.
    pub struct PatRanges {
        /// `SeqNoMin`.
        seq_no_min: u8 = 8,
        /// `SeqNoRange`.
        seq_no_range: u8 = 8,
        /// `PatNoMin`.
        pat_no_min: u8 = 8,
        /// `PatNoRange`.
        pat_no_range: u8 = 8,
    }
}

bit_word! {
    /// `E2D_PARTICLE_PAT_COMMON`'s word at 0x54.
    pub struct PatAnim {
        /// `AnimFlag`.
        anim_flag: u16 = 16,
        /// `PPatCommon1656`.
        p_pat_common_1656: u16 = 16,
    }
}

/// `E2D_PARTICLE_SPRITE` after `E2D_PARTICLE_COMMON`, up to its offsets: the pattern
/// (`E2D_PARTICLE_PAT_COMMON`), the textures (`E2D_PARTICLE_PRIM_COMMON`) and the scale and
/// angle.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpriteFields {
    /// `SeqNoMin`, `SeqNoRange`, `PatNoMin` and `PatNoRange`.
    pub pat_ranges: PatRanges,
    /// `AnimFlag` and `PPatCommon1656`.
    pub pat_anim: PatAnim,
    /// `PatSpeed`.
    pub pat_speed: F32,
    /// `PatNoMax`.
    pub pat_no_max: F32,
    /// `PatCenter`.
    pub pat_center: Point,
    /// `PPrimCommon3268` and `PPrimCommon326c`.
    pub p_prim_common_3268: Array<F32, 2>,
    /// `TexturePath`.
    pub texture_path: [Path64; 3],
    /// `AnimPath`.
    pub anim_path: Path64,
    /// `ScaleX`.
    pub scale_x: RangeF,
    /// `ScaleAddX`.
    pub scale_add_x: RangeF,
    /// `ScaleY`.
    pub scale_y: RangeF,
    /// `ScaleAddY`.
    pub scale_add_y: RangeF,
    /// `Angle`.
    pub angle: RangeF,
    /// `AngleAdd`.
    pub angle_add: RangeF,
    /// `AngleAddCoef`.
    pub angle_add_coef: F32,
    /// `AngleAddRandomReverse`.
    pub angle_add_random_reverse: u32,
}

/// `E2D_PARTICLE_SPRITE`: a sprite particle, 0x1b0 bytes and its blocks.
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sprite {
    /// `E2D_PARTICLE_COMMON`'s fields.
    pub common: ParticleCommon,
    /// `E2D_PARTICLE_COMMON`'s blocks.
    pub common_keys: CommonKeys,
    /// The sprite's own fields.
    pub fields: SpriteFields,
    /// `KeyframeScaleXYParamOffset`'s block, read by `calcKeyframeVector2`
    /// (`cParticle2DGenerator::initParticleSprite`).
    pub scale_xy_keys: Option<Keyframes<Vector2Key>>,
    /// `KeyframeAngleParamOffset`'s block, read by `calcKeyframeF32`.
    pub angle_keys: Option<Keyframes<F32Key>>,
}

/// `E2D_PARTICLE_SPRITE`'s width.
const SPRITE_WIDTH: usize = 0x1b0;

impl Sprite {
    fn widths(&self) -> Vec<Option<usize>> {
        let mut widths = self.common_keys.widths().to_vec();
        widths.push(width_of(self.scale_xy_keys.as_ref()));
        widths.push(width_of(self.angle_keys.as_ref()));
        widths
    }
}

impl Block for Sprite {
    fn width(&self) -> usize {
        SPRITE_WIDTH + blocks_width(&self.widths())
    }
}

impl BinRead for Sprite {
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(reader: &mut R, endian: Endian, (): ()) -> BinResult<Self> {
        let record = position(reader)?;
        let common = ParticleCommon::read_options(reader, endian, ())?;
        let offsets = CommonOffsets::read(reader, endian)?;
        let fields = SpriteFields::read_options(reader, endian, ())?;
        let scale_xy = u32::read_options(reader, endian, ())?;
        let angle = u32::read_options(reader, endian, ())?;
        let common_keys = offsets.read_blocks(reader, endian, record)?;
        Ok(Self {
            common,
            common_keys,
            fields,
            scale_xy_keys: read_block(
                reader,
                endian,
                record,
                scale_xy,
                "KeyframeScaleXYParamOffset",
            )?,
            angle_keys: read_block(reader, endian, record, angle, "KeyframeAngleParamOffset")?,
        })
    }
}

impl BinWrite for Sprite {
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        (): (),
    ) -> BinResult<()> {
        let pos = position(writer)?;
        let fail = |error: Error| refused(pos, error);
        let offsets = place(SPRITE_WIDTH, &self.widths()).map_err(fail)?;
        self.common.write_options(writer, endian, ())?;
        self.common_keys.write_words(&offsets, writer, endian)?;
        self.fields.write_options(writer, endian, ())?;
        nth(&offsets, 5)
            .map_err(fail)?
            .write_options(writer, endian, ())?;
        nth(&offsets, 6)
            .map_err(fail)?
            .write_options(writer, endian, ())?;
        self.common_keys.write_blocks(&offsets, writer, endian)?;
        write_block(self.scale_xy_keys.as_ref(), writer, endian)?;
        write_block(self.angle_keys.as_ref(), writer, endian)
    }
}

bit_word! {
    /// `E2D_PARTICLE_MODEL`'s word at 0xf0.
    pub struct ModelModes {
        /// `RotOrder`.
        rot_order: u8 = 4,
        /// `ZClearFlag`.
        z_clear_flag: u8 = 1,
        /// `RotAddEnable`.
        rot_add_enable: u8 = 1,
        /// `RotAddRandomReverse`.
        rot_add_random_reverse: u8 = 1,
        /// `PModel01f0`.
        p_model_01f0: u8 = 1,
        /// `PModel08f1`.
        p_model_08f1: u8 = 8,
        /// `AnimFlag`.
        anim_flag: u16 = 16,
    }
}

bit_word! {
    /// `E2D_PARTICLE_MODEL`'s `PartsNoMin` and `PartsNoRange`.
    pub struct PartsNo {
        /// `PartsNoMin`.
        parts_no_min: u16 = 16,
        /// `PartsNoRange`.
        parts_no_range: u16 = 16,
    }
}

/// `E2D_PARTICLE_MODEL` after `E2D_PARTICLE_COMMON`, up to its rotation offset.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModelFields {
    /// `ModelPath`.
    pub model_path: Path64,
    /// `ModelScale`.
    pub model_scale: Array<RangeF, 3>,
    /// `ModelScaleAdd`.
    pub model_scale_add: Array<RangeF, 3>,
    /// `Rot`.
    pub rot: Array<RangeF, 3>,
    /// `RotAdd`.
    pub rot_add: Array<RangeF, 3>,
    /// `RotOrder` to `AnimFlag`.
    pub modes: ModelModes,
    /// `AnimSpeed`.
    pub anim_speed: F32,
    /// `PartsNoMax`.
    pub parts_no_max: F32,
    /// `PartsNoMin` and `PartsNoRange`.
    pub parts_no: PartsNo,
    /// `LightGroupFlag`.
    pub light_group_flag: u32,
    /// `EnvMapPower`.
    pub env_map_power: F32,
}

/// `E2D_PARTICLE_MODEL`'s fields after its scale offset.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ModelTail {
    /// `DrawRectSize`.
    pub draw_rect_size: i32,
    /// `RotAddCoef`.
    pub rot_add_coef: F32,
}

/// `E2D_PARTICLE_MODEL`: a model particle, 0x120 bytes and its blocks.
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModelParticle {
    /// `E2D_PARTICLE_COMMON`'s fields.
    pub common: ParticleCommon,
    /// `E2D_PARTICLE_COMMON`'s blocks.
    pub common_keys: CommonKeys,
    /// The model's own fields up to its offsets.
    pub fields: ModelFields,
    /// `DrawRectSize` and `RotAddCoef`.
    pub tail: ModelTail,
    /// `PModel3211c`.
    pub p_model_3211c: u32,
    /// `KeyframeRotParamOffset`'s block, read by `calcKeyframeVector3`
    /// (`cParticle2DGenerator::initParticleModel`).
    pub rot_keys: Option<Keyframes<Vector3Key>>,
    /// `KeyframeModelScaleParamOffset`'s block, read by `calcKeyframeVector3`.
    pub model_scale_keys: Option<Keyframes<Vector3Key>>,
    /// `TexScrollParamOffset`'s block.
    pub tex_scroll: Option<TexScroll>,
}

/// `E2D_PARTICLE_MODEL`'s width.
const MODEL_WIDTH: usize = 0x120;

impl ModelParticle {
    fn widths(&self) -> Vec<Option<usize>> {
        let mut widths = self.common_keys.widths().to_vec();
        widths.push(width_of(self.rot_keys.as_ref()));
        widths.push(width_of(self.model_scale_keys.as_ref()));
        widths.push(width_of(self.tex_scroll.as_ref()));
        widths
    }
}

impl Block for ModelParticle {
    fn width(&self) -> usize {
        MODEL_WIDTH + blocks_width(&self.widths())
    }
}

impl BinRead for ModelParticle {
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(reader: &mut R, endian: Endian, (): ()) -> BinResult<Self> {
        let record = position(reader)?;
        let common = ParticleCommon::read_options(reader, endian, ())?;
        let offsets = CommonOffsets::read(reader, endian)?;
        let fields = ModelFields::read_options(reader, endian, ())?;
        let rot = u32::read_options(reader, endian, ())?;
        let scale = u32::read_options(reader, endian, ())?;
        let tail = ModelTail::read_options(reader, endian, ())?;
        let tex_scroll = u32::read_options(reader, endian, ())?;
        let p_model_3211c = u32::read_options(reader, endian, ())?;
        let common_keys = offsets.read_blocks(reader, endian, record)?;
        Ok(Self {
            common,
            common_keys,
            fields,
            tail,
            p_model_3211c,
            rot_keys: read_block(reader, endian, record, rot, "KeyframeRotParamOffset")?,
            model_scale_keys: read_block(
                reader,
                endian,
                record,
                scale,
                "KeyframeModelScaleParamOffset",
            )?,
            tex_scroll: read_block_with(
                reader,
                endian,
                Named {
                    record,
                    offset: tex_scroll,
                    what: "TexScrollParamOffset",
                },
                record,
            )?,
        })
    }
}

impl BinWrite for ModelParticle {
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        (): (),
    ) -> BinResult<()> {
        let pos = position(writer)?;
        let fail = |error: Error| refused(pos, error);
        let offsets = place(MODEL_WIDTH, &self.widths()).map_err(fail)?;
        self.common.write_options(writer, endian, ())?;
        self.common_keys.write_words(&offsets, writer, endian)?;
        self.fields.write_options(writer, endian, ())?;
        nth(&offsets, 5)
            .map_err(fail)?
            .write_options(writer, endian, ())?;
        nth(&offsets, 6)
            .map_err(fail)?
            .write_options(writer, endian, ())?;
        self.tail.write_options(writer, endian, ())?;
        let tex_scroll = nth(&offsets, 7).map_err(fail)?;
        tex_scroll.write_options(writer, endian, ())?;
        self.p_model_3211c.write_options(writer, endian, ())?;
        self.common_keys.write_blocks(&offsets, writer, endian)?;
        write_block(self.rot_keys.as_ref(), writer, endian)?;
        write_block(self.model_scale_keys.as_ref(), writer, endian)?;
        write_block_with(self.tex_scroll.as_ref(), writer, endian, tex_scroll)
    }
}
