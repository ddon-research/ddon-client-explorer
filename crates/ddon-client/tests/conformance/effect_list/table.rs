//! The `EFL_*` structs of `rEffectList.h`: each one's DWARF size and the offsets it holds
//! to blocks of its own, read once from the header's DWARF member offsets by the census's
//! table script (`specs/037-client-explorer/research/scripts/efl-reach-1/efl_table.py` in
//! the reconstructor's repository).

use super::reach::{Offset, Struct, Target};

/// The structs, by name.
pub(crate) const STRUCTS: &[Struct] = &[
    Struct {
        name: "EFL_GENERATOR",
        size: 0xc0,
        offsets: &[
            Offset { field: "KeyframeSetNumParamOffset", at: 0xb4, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeRangeParamOffset", at: 0xb4, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "RangeStripPathOffset", at: 0xb8, shift: 0, bits: 16, target: Target::Path, by_name: false },
            Offset { field: "ExtVibrationPathOffset", at: 0xb8, shift: 16, bits: 16, target: Target::Path, by_name: false },
            Offset { field: "SoundRequestPathOffset", at: 0xbc, shift: 0, bits: 16, target: Target::Path, by_name: false },
            Offset { field: "BoundaryParamOffset", at: 0xbc, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_BOUNDARY"), by_name: false },
        ],
    },
    Struct {
        name: "EFL_JOINT",
        size: 0x70,
        offsets: &[
            Offset { field: "KeyframeScaleParamOffset", at: 0x68, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeOfsParamOffset", at: 0x68, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeAngleParamOffset", at: 0x6c, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "AngleRangeParamOffset", at: 0x6c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_ANGLE_RANGE"), by_name: false },
        ],
    },
    Struct {
        name: "EFL_LIFE_CURVEFRAME",
        size: 0x30,
        offsets: &[
        ],
    },
    Struct {
        name: "EFL_LIFE_FRAME",
        size: 0x10,
        offsets: &[
            Offset { field: "KeyframeKeepFrameParamOffset", at: 0xc, shift: 1, bits: 15, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_LIFE_HIDEFRAME",
        size: 0x20,
        offsets: &[
            Offset { field: "KeyframeKeepFrameParamOffset", at: 0xc, shift: 1, bits: 15, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_LIFE_KEYFRAME",
        size: 0x10,
        offsets: &[
            Offset { field: "KeyframeLifeRateParamOffset", at: 0x4, shift: 0, bits: 32, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_MOVE_ADD",
        size: 0x50,
        offsets: &[
            Offset { field: "CollParamOffset", at: 0x4, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_COLL"), by_name: false },
            Offset { field: "KeyframeRotParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeSpeedParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeFallSpeedParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_MOVE_BASE",
        size: 0x40,
        offsets: &[
            Offset { field: "CollParamOffset", at: 0x4, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_COLL"), by_name: false },
            Offset { field: "KeyframeRotParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeSpeedParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeFallSpeedParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_MOVE_COMMON",
        size: 0x10,
        offsets: &[
            Offset { field: "CollParamOffset", at: 0x4, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_COLL"), by_name: false },
        ],
    },
    Struct {
        name: "EFL_MOVE_MUL",
        size: 0x50,
        offsets: &[
            Offset { field: "CollParamOffset", at: 0x4, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_COLL"), by_name: false },
            Offset { field: "KeyframeRotParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeSpeedParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeFallSpeedParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_MOVE_PATH_CHAIN",
        size: 0x110,
        offsets: &[
            Offset { field: "CollParamOffset", at: 0x4, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_COLL"), by_name: false },
            Offset { field: "KeyframeRotParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeSpeedParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeFallSpeedParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeReleaseFrameParamOffset", at: 0x40, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_MOVE_PATH_COMMON",
        size: 0x70,
        offsets: &[
            Offset { field: "CollParamOffset", at: 0x4, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_COLL"), by_name: false },
            Offset { field: "KeyframeRotParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeSpeedParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeFallSpeedParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeReleaseFrameParamOffset", at: 0x40, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_MOVE_PATH_KEYFRAME",
        size: 0x80,
        offsets: &[
            Offset { field: "CollParamOffset", at: 0x4, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_COLL"), by_name: false },
            Offset { field: "KeyframeRotParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeSpeedParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeFallSpeedParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeReleaseFrameParamOffset", at: 0x40, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeOfsParamOffset", at: 0x70, shift: 0, bits: 32, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_MOVE_PATH_LINE",
        size: 0x80,
        offsets: &[
            Offset { field: "CollParamOffset", at: 0x4, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_COLL"), by_name: false },
            Offset { field: "KeyframeRotParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeSpeedParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeFallSpeedParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeReleaseFrameParamOffset", at: 0x40, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_MOVE_PATH_STRIP",
        size: 0xd0,
        offsets: &[
            Offset { field: "CollParamOffset", at: 0x4, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_COLL"), by_name: false },
            Offset { field: "KeyframeRotParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeSpeedParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeFallSpeedParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeReleaseFrameParamOffset", at: 0x40, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_MOVE_SPIN",
        size: 0xc0,
        offsets: &[
            Offset { field: "CollParamOffset", at: 0x4, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_COLL"), by_name: false },
            Offset { field: "KeyframeRotParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeSpeedParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeFallSpeedParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARAM_ANGLE_RANGE",
        size: 0x40,
        offsets: &[
        ],
    },
    Struct {
        name: "EFL_PARAM_BOUNDARY",
        size: 0x30,
        offsets: &[
        ],
    },
    Struct {
        name: "EFL_PARAM_CHAIN",
        size: 0x90,
        offsets: &[
            Offset { field: "KeyframeLengthParamOffset", at: 0x84, shift: 0, bits: 16, target: Target::Keyframes, by_name: true },
            Offset { field: "KeyframeBlendRateParamOffset", at: 0x84, shift: 16, bits: 16, target: Target::Keyframes, by_name: true },
            Offset { field: "KeyframeRotParamOffset", at: 0x88, shift: 0, bits: 32, target: Target::Keyframes, by_name: true },
            Offset { field: "KeyframeBlendRotParamOffset", at: 0x8c, shift: 0, bits: 32, target: Target::Keyframes, by_name: true },
        ],
    },
    Struct {
        name: "EFL_PARAM_CLOTH_CHAIN",
        size: 0xc0,
        offsets: &[
            Offset { field: "KeyframeLengthParamOffset", at: 0x84, shift: 0, bits: 16, target: Target::Keyframes, by_name: true },
            Offset { field: "KeyframeBlendRateParamOffset", at: 0x84, shift: 16, bits: 16, target: Target::Keyframes, by_name: true },
            Offset { field: "KeyframeRotParamOffset", at: 0x88, shift: 0, bits: 32, target: Target::Keyframes, by_name: true },
            Offset { field: "KeyframeBlendRotParamOffset", at: 0x8c, shift: 0, bits: 32, target: Target::Keyframes, by_name: true },
        ],
    },
    Struct {
        name: "EFL_PARAM_CLOTH_CURVE",
        size: 0x70,
        offsets: &[
            Offset { field: "KeyframeRotParamOffset", at: 0x54, shift: 0, bits: 32, target: Target::Keyframes, by_name: true },
        ],
    },
    Struct {
        name: "EFL_PARAM_CLOTH_STRAIGHT",
        size: 0x20,
        offsets: &[
        ],
    },
    Struct {
        name: "EFL_PARAM_CLOTH_ZIGZAG",
        size: 0xc0,
        offsets: &[
            Offset { field: "KeyframeRotParamOffset", at: 0x54, shift: 0, bits: 32, target: Target::Keyframes, by_name: true },
            Offset { field: "KeyframeModelScaleParamOffset", at: 0x8c, shift: 0, bits: 32, target: Target::Keyframes, by_name: true },
        ],
    },
    Struct {
        name: "EFL_PARAM_COLL",
        size: 0x30,
        offsets: &[
            Offset { field: "BounceEffectParamOffset", at: 0x1c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_SUB_EFFECT"), by_name: false },
            Offset { field: "FinishEffectParamOffset", at: 0x1c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_SUB_EFFECT"), by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARAM_CULLING",
        size: 0x30,
        offsets: &[
        ],
    },
    Struct {
        name: "EFL_PARAM_LENS_FLARE",
        size: 0x20,
        offsets: &[
        ],
    },
    Struct {
        name: "EFL_PARAM_LEVEL_CORRECTION",
        size: 0x20,
        offsets: &[
            Offset { field: "KeyframeRangeParamOffset", at: 0x1c, shift: 0, bits: 32, target: Target::Keyframes, by_name: true },
        ],
    },
    Struct {
        name: "EFL_PARAM_LINE_FIX",
        size: 0x70,
        offsets: &[
            Offset { field: "KeyframeModelScaleParamOffset", at: 0x68, shift: 0, bits: 32, target: Target::Keyframes, by_name: true },
            Offset { field: "KeyframeRotParamOffset", at: 0x6c, shift: 0, bits: 32, target: Target::Keyframes, by_name: true },
        ],
    },
    Struct {
        name: "EFL_PARAM_LINE_FIX_END",
        size: 0x10,
        offsets: &[
        ],
    },
    Struct {
        name: "EFL_PARAM_LINE_LENGTH",
        size: 0x50,
        offsets: &[
            Offset { field: "KeyframeLengthParamOffset", at: 0x30, shift: 16, bits: 16, target: Target::Keyframes, by_name: true },
            Offset { field: "KeyframeRotParamOffset", at: 0x4c, shift: 0, bits: 32, target: Target::Keyframes, by_name: true },
        ],
    },
    Struct {
        name: "EFL_PARAM_LINE_ZIGZAG",
        size: 0xb0,
        offsets: &[
            Offset { field: "KeyframeLengthParamOffset", at: 0x30, shift: 16, bits: 16, target: Target::Keyframes, by_name: true },
            Offset { field: "KeyframeRotParamOffset", at: 0x4c, shift: 0, bits: 32, target: Target::Keyframes, by_name: true },
            Offset { field: "KeyframeModelScaleParamOffset", at: 0x6c, shift: 0, bits: 32, target: Target::Keyframes, by_name: true },
        ],
    },
    Struct {
        name: "EFL_PARAM_PAT_ANIM",
        size: 0x50,
        offsets: &[
        ],
    },
    Struct {
        name: "EFL_PARAM_RPATH",
        size: 0x40,
        offsets: &[
        ],
    },
    Struct {
        name: "EFL_PARAM_SHADE_LIGHT",
        size: 0x20,
        offsets: &[
            Offset { field: "KeyframeOfsParamOffset", at: 0x18, shift: 0, bits: 32, target: Target::Keyframes, by_name: true },
            Offset { field: "KeyframeColorParamOffset", at: 0x1c, shift: 0, bits: 16, target: Target::Keyframes, by_name: true },
            Offset { field: "KeyframeRangeParamOffset", at: 0x1c, shift: 16, bits: 16, target: Target::Keyframes, by_name: true },
        ],
    },
    Struct {
        name: "EFL_PARAM_SUB_EFFECT",
        size: 0x50,
        offsets: &[
        ],
    },
    Struct {
        name: "EFL_PARAM_TEX_SCROLL",
        size: 0x40,
        offsets: &[
            Offset { field: "KeyframeTexScrollUParamOffset", at: 0x30, shift: 0, bits: 32, target: Target::Keyframes, by_name: true },
            Offset { field: "KeyframeTexScrollVParamOffset", at: 0x34, shift: 0, bits: 32, target: Target::Keyframes, by_name: true },
        ],
    },
    Struct {
        name: "EFL_PARAM_TEX_SCROLL_BASE",
        size: 0x30,
        offsets: &[
        ],
    },
    Struct {
        name: "EFL_PARTICLE_ADHESION",
        size: 0x200,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x40, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframePatNoParamOffset", at: 0x44, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "TexScrollParamOffset", at: 0x1a8, shift: 0, bits: 32, target: Target::Struct("EFL_PARAM_TEX_SCROLL"), by_name: false },
            Offset { field: "KeyframeRotParamOffset", at: 0x1ac, shift: 0, bits: 32, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeWidthParamOffset", at: 0x1b0, shift: 0, bits: 32, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeHeightParamOffset", at: 0x1b4, shift: 0, bits: 32, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeModelScaleParamOffset", at: 0x1bc, shift: 0, bits: 32, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_AXIS_POLYGON",
        size: 0x220,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x40, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframePatNoParamOffset", at: 0x44, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "TexScrollParamOffset", at: 0x1a8, shift: 0, bits: 32, target: Target::Struct("EFL_PARAM_TEX_SCROLL"), by_name: false },
            Offset { field: "KeyframeRotParamOffset", at: 0x1ac, shift: 0, bits: 32, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeWidthParamOffset", at: 0x1b0, shift: 0, bits: 32, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeHeightParamOffset", at: 0x1b4, shift: 0, bits: 32, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeModelScaleParamOffset", at: 0x1bc, shift: 0, bits: 32, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_BILLBOARD",
        size: 0x1a0,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x40, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframePatNoParamOffset", at: 0x44, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeAngleParamOffset", at: 0x198, shift: 0, bits: 32, target: Target::Keyframes, by_name: false },
            Offset { field: "ShadeLightParamOffset", at: 0x19c, shift: 0, bits: 32, target: Target::Struct("EFL_PARAM_SHADE_LIGHT"), by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_BILLBOARD_STRIP",
        size: 0x1c0,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x40, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframePatNoParamOffset", at: 0x44, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeAngleParamOffset", at: 0x198, shift: 0, bits: 32, target: Target::Keyframes, by_name: false },
            Offset { field: "ShadeLightParamOffset", at: 0x19c, shift: 0, bits: 32, target: Target::Struct("EFL_PARAM_SHADE_LIGHT"), by_name: false },
            Offset { field: "KeyframePlaceColorParamOffset", at: 0x1a4, shift: 0, bits: 32, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_BLOOM_FILTER",
        size: 0x80,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x44, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_CLOTH_POLYGON",
        size: 0x280,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x40, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframePatNoParamOffset", at: 0x44, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeRotParamOffset", at: 0x1d8, shift: 0, bits: 32, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeWidthParamOffset", at: 0x1dc, shift: 0, bits: 32, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_COLOR_CORRECT_FILTER",
        size: 0x90,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x44, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_COMMON",
        size: 0x40,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_CUSTOM",
        size: 0x200,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x40, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframePatNoParamOffset", at: 0x44, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_DIR_FORCE",
        size: 0xc0,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeRotParamOffset", at: 0x8c, shift: 0, bits: 32, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_DRAW_COMMON",
        size: 0x50,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x40, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframePatNoParamOffset", at: 0x44, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_FILTER",
        size: 0x60,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x44, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_FORCE",
        size: 0x90,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_FORCE_COMMON",
        size: 0x88,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_GOD_RAYS_FILTER",
        size: 0xb0,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x44, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_HIT",
        size: 0x50,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_LENS_FLARE",
        size: 0x120,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeRotParamOffset", at: 0x44, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_LIGHT",
        size: 0x80,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x44, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeRotParamOffset", at: 0x7c, shift: 16, bits: 16, target: Target::Keyframes, by_name: true },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_LIGHT_SHAFT",
        size: 0x1d0,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x40, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframePatNoParamOffset", at: 0x44, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeRotParamOffset", at: 0x1a8, shift: 0, bits: 32, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_LINE",
        size: 0x60,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x40, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframePatNoParamOffset", at: 0x44, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframePlaceColorParamOffset", at: 0x54, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_MASS_BILLBOARD",
        size: 0xe0,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x40, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframePatNoParamOffset", at: 0x44, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_MODEL",
        size: 0x140,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x40, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframePatNoParamOffset", at: 0x44, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeRotParamOffset", at: 0x130, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeModelScaleParamOffset", at: 0x130, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "TexScrollParamOffset", at: 0x134, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_TEX_SCROLL"), by_name: false },
            Offset { field: "SubTexScrollParamOffset", at: 0x134, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_TEX_SCROLL_BASE"), by_name: false },
            Offset { field: "PatAnimParamOffset", at: 0x138, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_PAT_ANIM"), by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_NODE_BILLBOARD",
        size: 0x200,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x40, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframePatNoParamOffset", at: 0x44, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_PAT_COMMON",
        size: 0x60,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x40, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframePatNoParamOffset", at: 0x44, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_POINT",
        size: 0x50,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x40, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframePatNoParamOffset", at: 0x44, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_POLYGON",
        size: 0x1f0,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x40, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframePatNoParamOffset", at: 0x44, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "TexScrollParamOffset", at: 0x1a8, shift: 0, bits: 32, target: Target::Struct("EFL_PARAM_TEX_SCROLL"), by_name: false },
            Offset { field: "KeyframeRotParamOffset", at: 0x1ac, shift: 0, bits: 32, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeWidthParamOffset", at: 0x1b0, shift: 0, bits: 32, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeHeightParamOffset", at: 0x1b4, shift: 0, bits: 32, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeModelScaleParamOffset", at: 0x1bc, shift: 0, bits: 32, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_POLYGON_STRIP",
        size: 0x1d0,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x40, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframePatNoParamOffset", at: 0x44, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframePlaceColorParamOffset", at: 0x174, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeRotParamOffset", at: 0x178, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeWidthParamOffset", at: 0x178, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_POLYLINE",
        size: 0x1b0,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x40, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframePatNoParamOffset", at: 0x44, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframePlaceColorParamOffset", at: 0x1a8, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeHeadSizeParamOffset", at: 0x1a8, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframePlaceSizeParamOffset", at: 0x1ac, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "TexScrollParamOffset", at: 0x1ac, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_TEX_SCROLL"), by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_PRIM_COMMON",
        size: 0x170,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x40, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframePatNoParamOffset", at: 0x44, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_PRIM_MODEL",
        size: 0x260,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x40, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframePatNoParamOffset", at: 0x44, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "TexScrollParamOffset", at: 0x240, shift: 0, bits: 32, target: Target::Struct("EFL_PARAM_TEX_SCROLL"), by_name: false },
            Offset { field: "KeyframePlaceColorParamOffset", at: 0x244, shift: 0, bits: 32, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeRotParamOffset", at: 0x248, shift: 0, bits: 32, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeModelScaleParamOffset", at: 0x24c, shift: 0, bits: 32, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeUpperRadiusParamOffset", at: 0x250, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeLowerRadiusParamOffset", at: 0x250, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeUpperHeightParamOffset", at: 0x254, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeLowerHeightParamOffset", at: 0x254, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_RADIAL_BLUR_FILTER",
        size: 0xe0,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x44, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_SIZE_BILLBOARD",
        size: 0x1c0,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x40, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframePatNoParamOffset", at: 0x44, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "ShadeLightParamOffset", at: 0x1b0, shift: 0, bits: 32, target: Target::Struct("EFL_PARAM_SHADE_LIGHT"), by_name: false },
            Offset { field: "KeyframeAngleParamOffset", at: 0x1b4, shift: 0, bits: 32, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeWidthParamOffset", at: 0x1b8, shift: 0, bits: 32, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeHeightParamOffset", at: 0x1bc, shift: 0, bits: 32, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_SPOT_LIGHT",
        size: 0xd0,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x44, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeRotParamOffset", at: 0x7c, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_TEXLINE",
        size: 0x180,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x40, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframePatNoParamOffset", at: 0x44, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframePlaceColorParamOffset", at: 0x174, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
        ],
    },
    Struct {
        name: "EFL_PARTICLE_TRAIL",
        size: 0x1b0,
        offsets: &[
            Offset { field: "KeyframeIntensityParamOffset", at: 0x38, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframeScaleParamOffset", at: 0x38, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "LevelCorrectionParamOffset", at: 0x3c, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_LEVEL_CORRECTION"), by_name: false },
            Offset { field: "CullingParamOffset", at: 0x3c, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_CULLING"), by_name: false },
            Offset { field: "KeyframeColorParamOffset", at: 0x40, shift: 16, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "KeyframePatNoParamOffset", at: 0x44, shift: 0, bits: 16, target: Target::Keyframes, by_name: false },
            Offset { field: "TexScrollParamOffset", at: 0x174, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_TEX_SCROLL"), by_name: false },
        ],
    },
    Struct {
        name: "EFL_UNIT",
        size: 0x10,
        offsets: &[
            Offset { field: "BoundaryParamOffset", at: 0x8, shift: 0, bits: 16, target: Target::Struct("EFL_PARAM_BOUNDARY"), by_name: false },
            Offset { field: "SerialEffectParamOffset", at: 0x8, shift: 16, bits: 16, target: Target::Struct("EFL_PARAM_SUB_EFFECT"), by_name: false },
        ],
    },
];
