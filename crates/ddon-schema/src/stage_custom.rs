//! The stage-custom classes: rStageCustomParts (`.scp`) and rStageCustomPartsEx (`.scpx`), a
//! stage's customizable parts (each area's model, collision, light, navigation mesh, effect
//! provider, occluder and zones, and its filters), and rStageCustom (`.sca`), which names a
//! parts file and picks an area, filter and group for each of its areas.
//!
//! `rStageCustomParts::load` (`rStageCustomParts.cpp`) reads, through an `MtDataReader`: the
//! magic `scp\0` and the version (`u32` each; the season 2 build loads version 17 and refuses
//! another), `mParam` by `Param::load` ([`Param`]), a `u32` count of `rStageCustomParts::Info`
//! by `Info::load` ([`Info`]) and a `u32` count of `rStageCustomParts::Filter` by
//! `Filter::load` ([`Filter`]).
//!
//! `rStageCustomPartsEx::load` (`rStageCustomPartsEx.cpp`), the class derived from
//! rStageCustomParts, reads the magic `scpx` and the version (5), `mParam` as its base does, a
//! `u32` count of `InfoEx` (each the base's `Info::load`, then `mAreaParamList` by
//! `nDDOIO::readMtArray`: [`InfoEx`]), a `u32` count of `FilterEx` (the base's `Filter::load`),
//! then a `u32` count of each of `ColorFog`, `HemiSphLight`, `InfiLight` and `Pattern`
//! (`rStageCustomPartsEx.h`), each by its own `load`.
//!
//! `rStageCustom::load` (`rStageCustom.cpp`) reads the magic `sca\0` and the version (9), the
//! parts file as a `res_ptr` (a class name to its NUL and, when it is not empty, the path to
//! its NUL) and a `u32` count of `rStageCustom::Area` ([`Area`], `rStageCustom.h`).
//!
//! Each class's `save` writes the same values in the same order; a string is read to its NUL
//! into a 64-byte buffer (`readString`; `mComment` through a 256-byte one) and written to its
//! NUL. The writers compute every count from the records they hold. No value is a pointer, so
//! the PC and PS4 layouts are the same bytes.

use crate::Text;
use crate::core::model;
use crate::core::{FieldTable, FieldType, Ps4Route, ReadContext, Rest, resource};
use crate::dti::ResPathId;
use crate::layout_group::AreaHitShape;
use crate::tbl2::types::{Array, Bool, F32, List, ResPtr};
use binrw::binrw;

/// A stage-custom file: the magic, then the version that selects its layout.
#[resource(
    class = "rStageCustom",
    ext = "sca",
    magic = 0x0061_6373_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rStageCustom")]
pub enum StageCustom {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 9u32)]
    V9(Custom),
    /// `DATA_VERSION`, the version the season 1 build loads (`rStageCustom::load`).
    #[field(skip)]
    #[builds(from = 01010004, to = 01020003)]
    #[brw(magic = 7u32)]
    V7(CustomV7),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 7's members: the parts file, its float parameter, and the areas.
#[derive(FieldTable)]
#[field_table(record = "rStageCustom")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CustomV7 {
    #[field(name = "mprParts")]
    pub parts: ResPtr,
    #[field(name = "field_70")]
    pub param: F32,
    #[field(name = "mpArrayArea", kind = "Area[count]", elements)]
    pub areas: List<AreaV7>,
}

/// `rStageCustom::Area` in version 7: an area of the parts file and its filter, without
/// `mGroupNo`.
#[derive(FieldTable)]
#[field_table(record = "rStageCustom::Area")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AreaV7 {
    #[field(name = "mAreaNo")]
    pub area_no: i8,
    #[field(name = "mFilterNo")]
    pub filter_no: u8,
}

/// Version 9's members: the parts file and the areas.
#[derive(FieldTable)]
#[field_table(record = "rStageCustom")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Custom {
    #[field(name = "mprParts", member_offset = 0x70)]
    pub parts: ResPtr,
    #[field(
        name = "mpArrayArea",
        kind = "Area[count]",
        member_offset = 0x78,
        elements
    )]
    pub areas: List<Area>,
}

/// `rStageCustom::Area`: an area of the parts file and the filter and group it takes.
#[derive(FieldTable)]
#[field_table(record = "rStageCustom::Area")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    #[field(name = "mAreaNo", member_offset = 0x8)]
    pub area_no: i8,
    #[field(name = "mFilterNo", member_offset = 0x9)]
    pub filter_no: u8,
    #[field(name = "mGroupNo", member_offset = 0xc)]
    pub group_no: i32,
}

/// A stage parts file: the magic, then the version that selects its layout.
#[resource(
    class = "rStageCustomParts",
    ext = "scp",
    magic = 0x0070_6373_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rStageCustomParts")]
pub enum StageCustomParts {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 17u32)]
    V17(Parts),
    /// `DATA_VERSION`, the version the season 1 build loads (`rStageCustomParts::load`).
    #[field(skip)]
    #[builds(from = 01010004, to = 01020003)]
    #[brw(magic = 16u32)]
    V16(Parts),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 17's members: the parameters, the areas and the filters.
#[derive(FieldTable)]
#[field_table(record = "rStageCustomParts")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Parts {
    #[field(record)]
    pub param: Param,
    #[field(
        name = "mpArrayInfo",
        kind = "Info[count]",
        member_offset = 0x80,
        elements
    )]
    pub infos: List<Info>,
    #[field(
        name = "mpArrayFilter",
        kind = "Filter[count]",
        member_offset = 0x90,
        elements
    )]
    pub filters: List<Filter>,
}

/// `rStageCustomParts::Param`, the class's `mParam`.
#[derive(FieldTable)]
#[field_table(record = "rStageCustomParts::Param")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    #[field(name = "mDelta", member_offset = 0x8)]
    pub delta: F32,
    #[field(name = "mOffsetY", member_offset = 0xc)]
    pub offset_y: F32,
}

/// `rStageCustomParts::Info`: one area's resources and placement.
#[derive(FieldTable)]
#[field_table(record = "rStageCustomParts::Info")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Info {
    #[field(name = "mModel", member_offset = 0x8)]
    pub model: Text,
    /// `mScrSbc[i]` and `mEffSbc[i]`, read in turn for each `i`.
    #[field(name = "mScrSbc, mEffSbc", member_offset = 0x48, elements = "Sbc")]
    pub sbc: Array<Sbc, 3>,
    #[field(name = "mLight", member_offset = 0x1c8)]
    pub light: Text,
    #[field(name = "mNaviMesh", member_offset = 0x208)]
    pub navi_mesh: Text,
    #[field(name = "mEpv", member_offset = 0x248)]
    pub epv: Text,
    #[field(name = "mOccluder", member_offset = 0x288)]
    pub occluder: Text,
    #[field(name = "mAreaNo", member_offset = 0x2c8)]
    pub area_no: u16,
    #[field(name = "mType", member_offset = 0x2ca)]
    pub kind: u16,
    #[field(name = "mSize", member_offset = 0x2cc)]
    pub size: u32,
    #[field(name = "mOffsetZ", member_offset = 0x2d0)]
    pub offset_z: F32,
    #[field(name = "mEpvIndexAlways", member_offset = 0x2d4)]
    pub epv_index_always: i32,
    #[field(name = "mEpvIndexDay", member_offset = 0x2d8)]
    pub epv_index_day: i32,
    #[field(name = "mEpvIndexNight", member_offset = 0x2dc)]
    pub epv_index_night: i32,
    /// `mColor.rgba`.
    #[field(name = "mColor", member_offset = 0x2e0)]
    pub color: u32,
    #[field(name = "mEfcColorZone", member_offset = 0x2f0)]
    pub efc_color_zone: ResPathId,
    #[field(name = "mEfcCtrlZone", member_offset = 0x2f8)]
    pub efc_ctrl_zone: ResPathId,
    #[field(name = "mIndoorZoneScr", member_offset = 0x300)]
    pub indoor_zone_scr: ResPathId,
    #[field(name = "mIndoorZoneEfc", member_offset = 0x308)]
    pub indoor_zone_efc: ResPathId,
    #[field(name = "mLightAndFogZone", member_offset = 0x310)]
    pub light_and_fog_zone: ResPathId,
    #[field(name = "mSoundAreaInfo", member_offset = 0x318)]
    pub sound_area_info: ResPathId,
    #[field(name = "mZoneUnitCtrl", kind = "cResPathEx[3]", member_offset = 0x320)]
    pub zone_unit_ctrl: Array<ResPathId, 3>,
    #[field(name = "mZoneStatus", member_offset = 0x338)]
    pub zone_status: ResPathId,
    #[field(name = "mComment", member_offset = 0x2e8)]
    pub comment: Text,
}

/// One turn of an `Info::load`'s loop over the collision meshes (`rStageCustomParts::Info`,
/// `rStageJoint::Info`): `mScrSbc[i]`, then `mEffSbc[i]`.
#[derive(FieldTable)]
#[field_table(record = "mScrSbc, mEffSbc")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sbc {
    #[field(name = "mScrSbc")]
    pub scr: Text,
    #[field(name = "mEffSbc")]
    pub eff: Text,
}

/// `rStageCustomParts::Filter`: a filter's name.
#[derive(FieldTable)]
#[field_table(record = "rStageCustomParts::Filter")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Filter {
    #[field(name = "mFilter", member_offset = 0x8)]
    pub filter: Text,
}

/// A stage parts file of the derived class: the magic, then the version that selects its
/// layout.
#[resource(
    class = "rStageCustomPartsEx",
    ext = "scpx",
    magic = 0x7870_6373_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rStageCustomPartsEx")]
pub enum StageCustomPartsEx {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 5u32)]
    V5(PartsEx),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 5's members: the base's parameters, areas and filters, then the fogs, the lights
/// and the patterns that pick them.
#[derive(FieldTable)]
#[field_table(record = "rStageCustomPartsEx")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct PartsEx {
    #[field(record)]
    pub param: Param,
    #[field(
        name = "mpArrayInfo",
        kind = "InfoEx[count]",
        member_offset = 0x80,
        elements
    )]
    pub infos: List<InfoEx>,
    #[field(
        name = "mpArrayFilter",
        kind = "FilterEx[count]",
        member_offset = 0x90,
        elements
    )]
    pub filters: List<Filter>,
    #[field(
        name = "mpArrayColorFog",
        kind = "ColorFog[count]",
        member_offset = 0xb0,
        elements
    )]
    pub color_fogs: List<ColorFog>,
    #[field(
        name = "mpArrayHemiSphLight",
        kind = "HemiSphLight[count]",
        member_offset = 0xc0,
        elements
    )]
    pub hemi_sph_lights: List<HemiSphLight>,
    #[field(
        name = "mpArrayInfiLight",
        kind = "InfiLight[count]",
        member_offset = 0xd0,
        elements
    )]
    pub infi_lights: List<InfiLight>,
    #[field(
        name = "mpArrayPattern",
        kind = "Pattern[count]",
        member_offset = 0xa0,
        elements
    )]
    pub patterns: List<Pattern>,
}

/// `rStageCustomPartsEx::InfoEx`: the base's area, then its area parameters.
#[derive(FieldTable)]
#[field_table(record = "rStageCustomPartsEx::InfoEx")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct InfoEx {
    #[field(record)]
    pub info: Info,
    #[field(
        name = "mAreaParamList",
        kind = "AreaParam[count]",
        member_offset = 0x348,
        elements
    )]
    pub area_params: List<AreaParam>,
}

/// `rStageCustomPartsEx::AreaParam`: a filter and pattern an area takes inside its shapes.
#[derive(FieldTable)]
#[field_table(record = "rStageCustomPartsEx::AreaParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct AreaParam {
    #[field(name = "mUseAllFilter", member_offset = 0x8)]
    pub use_all_filter: Bool,
    #[field(name = "mFilterNo", member_offset = 0xc)]
    pub filter_no: i32,
    #[field(name = "mPatternNo", member_offset = 0x10)]
    pub pattern_no: i32,
    #[field(
        name = "mAreaHitShapeList",
        kind = "AreaHitShape[count]",
        member_offset = 0x18
    )]
    pub area_hit_shapes: List<AreaHitShape>,
}

/// `rStageCustomPartsEx::ColorFog`: a fog by day (`mBase`) and by night (`mNight`).
#[derive(FieldTable)]
#[field_table(record = "rStageCustomPartsEx::ColorFog")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ColorFog {
    /// `mBase`, at the member offset 0x10.
    #[field(record)]
    pub base: FogParam,
    /// `mNight`, at the member offset 0x80.
    #[field(record)]
    pub night: FogParam,
}

/// `cDayNightColorFogParam`'s members as `ColorFog::load` reads them.
#[derive(FieldTable)]
#[field_table(record = "cDayNightColorFogParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct FogParam {
    #[field(name = "mHeightStart")]
    pub height_start: F32,
    #[field(name = "mHeightEnd")]
    pub height_end: F32,
    #[field(name = "mHeightDensity")]
    pub height_density: F32,
    #[field(name = "mHeightColor", kind = "vector3")]
    pub height_color: Array<F32, 3>,
    #[field(name = "mStart")]
    pub start: F32,
    #[field(name = "mEnd")]
    pub end: F32,
    #[field(name = "mDensity")]
    pub density: F32,
    #[field(name = "mColor", kind = "vector3")]
    pub color: Array<F32, 3>,
    #[field(name = "mDiffuseBlendFactor")]
    pub diffuse_blend_factor: F32,
}

/// `rStageCustomPartsEx::HemiSphLight`: a hemisphere light's colours by day and by night.
#[derive(FieldTable)]
#[field_table(record = "rStageCustomPartsEx::HemiSphLight")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct HemiSphLight {
    #[field(name = "mLightColor", kind = "vector3", member_offset = 0x10)]
    pub light_color: Array<F32, 3>,
    #[field(name = "mRevColor", kind = "vector3", member_offset = 0x20)]
    pub rev_color: Array<F32, 3>,
    #[field(name = "mNightColor", kind = "vector3", member_offset = 0x30)]
    pub night_color: Array<F32, 3>,
    #[field(name = "mNightRevColor", kind = "vector3", member_offset = 0x40)]
    pub night_rev_color: Array<F32, 3>,
}

/// `rStageCustomPartsEx::InfiLight`: an infinite light's colour by day and by night.
#[derive(FieldTable)]
#[field_table(record = "rStageCustomPartsEx::InfiLight")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct InfiLight {
    #[field(name = "mLightColor", kind = "vector3", member_offset = 0x10)]
    pub light_color: Array<F32, 3>,
    #[field(name = "mNightColor", kind = "vector3", member_offset = 0x20)]
    pub night_color: Array<F32, 3>,
}

/// `rStageCustomPartsEx::Pattern`: the fog and lights a pattern picks, by index.
#[derive(FieldTable)]
#[field_table(record = "rStageCustomPartsEx::Pattern")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Pattern {
    #[field(name = "mColorFogNo", member_offset = 0x8)]
    pub color_fog_no: i32,
    #[field(name = "mHemiSphLightNo", member_offset = 0xc)]
    pub hemi_sph_light_no: i32,
    #[field(name = "mInfiLightNo", member_offset = 0x10)]
    pub infi_light_no: i32,
}

impl FieldType for Sbc {
    fn kind(_: ReadContext) -> &'static str {
        "string pair"
    }

    fn width(_: ReadContext) -> Option<usize> {
        None
    }
}
