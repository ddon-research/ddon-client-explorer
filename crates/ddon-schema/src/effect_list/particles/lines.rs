//! rEffectList's line particles (`rEffectList.h`), each at its size in memory; a line's
//! `LineType` selects the parameters after it ([`super::tails`]).

use crate::core::model;
use crate::effect_buffer::{Color, RangeF, bit_word};
use crate::effect_list::index::{KeyKind, Kind, Ref, Target};
use crate::effect_list::particles::common::{ParticleDrawCommon, ParticlePrimCommon};
use crate::tbl2::types::Array;
use binrw::binrw;

bit_word! {
    /// `EFL_PARTICLE_POLYLINE`'s word at 0x170: `LineType`, `LineOfsNum`, `ColorPlaceNo` and `SizePlaceNo`.
    pub struct ParticlePolylineWord170 {
        /// `LineType`.
        line_type: u8 = 8,
        /// `LineOfsNum`.
        line_ofs_num: u8 = 8,
        /// `ColorPlaceNo`.
        color_place_no: u8 = 8,
        /// `SizePlaceNo`.
        size_place_no: u8 = 8,
    }
}

bit_word! {
    /// `EFL_PARTICLE_POLYLINE`'s word at 0x174: `ColorPlaceType`, `SizePlaceType`, `ClothType`, `LineDivideNum` and `PPolyline16176`.
    pub struct ParticlePolylineWord174 {
        /// `ColorPlaceType`.
        color_place_type: u8 = 4,
        /// `SizePlaceType`.
        size_place_type: u8 = 4,
        /// `ClothType`.
        cloth_type: u8 = 4,
        /// `LineDivideNum`.
        line_divide_num: u8 = 4,
        /// `PPolyline16176`.
        p_polyline_16176: u16 = 16,
    }
}

bit_word! {
    /// `EFL_PARTICLE_POLYLINE`'s word at 0x1a8: `KeyframePlaceColorParamOffset` and `KeyframeHeadSizeParamOffset`.
    pub struct ParticlePolylineWord1a8 {
        /// `KeyframePlaceColorParamOffset`.
        keyframe_place_color_param_offset: u16 = 16,
        /// `KeyframeHeadSizeParamOffset`.
        keyframe_head_size_param_offset: u16 = 16,
    }
}

bit_word! {
    /// `EFL_PARTICLE_POLYLINE`'s word at 0x1ac: `KeyframePlaceSizeParamOffset` and `TexScrollParamOffset`.
    pub struct ParticlePolylineWord1ac {
        /// `KeyframePlaceSizeParamOffset`.
        keyframe_place_size_param_offset: u16 = 16,
        /// `TexScrollParamOffset`.
        tex_scroll_param_offset: u16 = 16,
    }
}

/// `EFL_PARTICLE_POLYLINE`, 0x1b0 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticlePolyline {
    /// `EFL_PARTICLE_PRIM_COMMON`, the struct this one extends.
    pub base: ParticlePrimCommon,
    /// `LineType`, `LineOfsNum`, `ColorPlaceNo` and `SizePlaceNo`.
    pub word_170: ParticlePolylineWord170,
    /// `ColorPlaceType`, `SizePlaceType`, `ClothType`, `LineDivideNum` and `PPolyline16176`.
    pub word_174: ParticlePolylineWord174,
    /// `PlaceColor`.
    pub place_color: Array<Color, 2>,
    /// `HeadSize`.
    pub head_size: RangeF,
    /// `HeadSizeAdd`.
    pub head_size_add: RangeF,
    /// `PlaceSize`.
    pub place_size: RangeF,
    /// `PlaceSizeAdd`.
    pub place_size_add: RangeF,
    /// `PatRepeatCoef`.
    pub pat_repeat_coef: RangeF,
    /// `KeyframePlaceColorParamOffset` and `KeyframeHeadSizeParamOffset`.
    pub word_1a8: ParticlePolylineWord1a8,
    /// `KeyframePlaceSizeParamOffset` and `TexScrollParamOffset`.
    pub word_1ac: ParticlePolylineWord1ac,
}

impl ParticlePolyline {
    /// The struct's width.
    pub const WIDTH: usize = 0x1b0;

    /// The offsets it holds, from the particle's start.
    pub(in crate::effect_list) const REFS: &[Ref] = &[
        Ref::new(
            "KeyframeIntensityParamOffset",
            0x38,
            0,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeScaleParamOffset",
            0x38,
            16,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "LevelCorrectionParamOffset",
            0x3c,
            0,
            16,
            Target::Record(Kind::LevelCorrection),
        ),
        Ref::new(
            "CullingParamOffset",
            0x3c,
            16,
            16,
            Target::Record(Kind::Culling),
        ),
        Ref::new(
            "KeyframeColorParamOffset",
            0x40,
            16,
            16,
            Target::Keyframes(KeyKind::Color),
        ),
        Ref::new(
            "KeyframePatNoParamOffset",
            0x44,
            0,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframePlaceColorParamOffset",
            0x1a8,
            0,
            16,
            Target::Keyframes(KeyKind::Color),
        ),
        Ref::new(
            "KeyframeHeadSizeParamOffset",
            0x1a8,
            16,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframePlaceSizeParamOffset",
            0x1ac,
            0,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "TexScrollParamOffset",
            0x1ac,
            16,
            16,
            Target::Record(Kind::TexScroll),
        ),
    ];
}

bit_word! {
    /// `EFL_PARTICLE_TEXLINE`'s word at 0x170: `LineType`, `LineOfsNum`, `ColorPlaceNo`, `ColorPlaceType` and `ClothType`.
    pub struct ParticleTexlineWord170 {
        /// `LineType`.
        line_type: u8 = 8,
        /// `LineOfsNum`.
        line_ofs_num: u8 = 8,
        /// `ColorPlaceNo`.
        color_place_no: u8 = 8,
        /// `ColorPlaceType`.
        color_place_type: u8 = 4,
        /// `ClothType`.
        cloth_type: u8 = 4,
    }
}

bit_word! {
    /// `EFL_PARTICLE_TEXLINE`'s word at 0x174: `LineDivideNum`, `PTexline04174`, `PTexline08175` and `KeyframePlaceColorParamOffset`.
    pub struct ParticleTexlineWord174 {
        /// `LineDivideNum`.
        line_divide_num: u8 = 4,
        /// `PTexline04174`.
        p_texline_04174: u8 = 4,
        /// `PTexline08175`.
        p_texline_08175: u8 = 8,
        /// `KeyframePlaceColorParamOffset`.
        keyframe_place_color_param_offset: u16 = 16,
    }
}

/// `EFL_PARTICLE_TEXLINE`, 0x180 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleTexline {
    /// `EFL_PARTICLE_PRIM_COMMON`, the struct this one extends.
    pub base: ParticlePrimCommon,
    /// `LineType`, `LineOfsNum`, `ColorPlaceNo`, `ColorPlaceType` and `ClothType`.
    pub word_170: ParticleTexlineWord170,
    /// `LineDivideNum`, `PTexline04174`, `PTexline08175` and `KeyframePlaceColorParamOffset`.
    pub word_174: ParticleTexlineWord174,
    /// `PlaceColor`.
    pub place_color: Array<Color, 2>,
}

impl ParticleTexline {
    /// The struct's width.
    pub const WIDTH: usize = 0x180;

    /// The offsets it holds, from the particle's start.
    pub(in crate::effect_list) const REFS: &[Ref] = &[
        Ref::new(
            "KeyframeIntensityParamOffset",
            0x38,
            0,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeScaleParamOffset",
            0x38,
            16,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "LevelCorrectionParamOffset",
            0x3c,
            0,
            16,
            Target::Record(Kind::LevelCorrection),
        ),
        Ref::new(
            "CullingParamOffset",
            0x3c,
            16,
            16,
            Target::Record(Kind::Culling),
        ),
        Ref::new(
            "KeyframeColorParamOffset",
            0x40,
            16,
            16,
            Target::Keyframes(KeyKind::Color),
        ),
        Ref::new(
            "KeyframePatNoParamOffset",
            0x44,
            0,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframePlaceColorParamOffset",
            0x174,
            16,
            16,
            Target::Keyframes(KeyKind::Color),
        ),
    ];
}

bit_word! {
    /// `EFL_PARTICLE_LINE`'s word at 0x50: `LineType`, `LineOfsNum`, `ColorPlaceNo`, `ColorPlaceType` and `ClothType`.
    pub struct ParticleLineWord50 {
        /// `LineType`.
        line_type: u8 = 8,
        /// `LineOfsNum`.
        line_ofs_num: u8 = 8,
        /// `ColorPlaceNo`.
        color_place_no: u8 = 8,
        /// `ColorPlaceType`.
        color_place_type: u8 = 4,
        /// `ClothType`.
        cloth_type: u8 = 4,
    }
}

bit_word! {
    /// `EFL_PARTICLE_LINE`'s word at 0x54: `LineDivideNum`, `PLine0454`, `PLine0855` and `KeyframePlaceColorParamOffset`.
    pub struct ParticleLineWord54 {
        /// `LineDivideNum`.
        line_divide_num: u8 = 4,
        /// `PLine0454`.
        p_line_0454: u8 = 4,
        /// `PLine0855`.
        p_line_0855: u8 = 8,
        /// `KeyframePlaceColorParamOffset`.
        keyframe_place_color_param_offset: u16 = 16,
    }
}

/// `EFL_PARTICLE_LINE`, 0x60 bytes.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleLine {
    /// `EFL_PARTICLE_DRAW_COMMON`, the struct this one extends.
    pub base: ParticleDrawCommon,
    /// `LineType`, `LineOfsNum`, `ColorPlaceNo`, `ColorPlaceType` and `ClothType`.
    pub word_50: ParticleLineWord50,
    /// `LineDivideNum`, `PLine0454`, `PLine0855` and `KeyframePlaceColorParamOffset`.
    pub word_54: ParticleLineWord54,
    /// `PlaceColor`.
    pub place_color: Array<Color, 2>,
}

impl ParticleLine {
    /// The struct's width.
    pub const WIDTH: usize = 0x60;

    /// The offsets it holds, from the particle's start.
    pub(in crate::effect_list) const REFS: &[Ref] = &[
        Ref::new(
            "KeyframeIntensityParamOffset",
            0x38,
            0,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframeScaleParamOffset",
            0x38,
            16,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "LevelCorrectionParamOffset",
            0x3c,
            0,
            16,
            Target::Record(Kind::LevelCorrection),
        ),
        Ref::new(
            "CullingParamOffset",
            0x3c,
            16,
            16,
            Target::Record(Kind::Culling),
        ),
        Ref::new(
            "KeyframeColorParamOffset",
            0x40,
            16,
            16,
            Target::Keyframes(KeyKind::Color),
        ),
        Ref::new(
            "KeyframePatNoParamOffset",
            0x44,
            0,
            16,
            Target::Keyframes(KeyKind::F32),
        ),
        Ref::new(
            "KeyframePlaceColorParamOffset",
            0x54,
            16,
            16,
            Target::Keyframes(KeyKind::Color),
        ),
    ];
}
