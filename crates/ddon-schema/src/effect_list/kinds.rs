//! rEffectList's record kinds: every struct a region of the parameter buffer may hold, its
//! width and the offsets it holds.

use super::index::Ref;
use super::life::{LifeCurveframe, LifeFrame, LifeHideframe, LifeKeyframe};
use super::moves::Chain;
use super::moves::{
    MoveAdd, MoveCommon, MoveMul, MovePathChain, MovePathKeyframe, MovePathLine, MovePathStrip,
    MoveSpin,
};
use super::params::{
    LensFlareParam, LineFix, LineFixEnd, LineLength, LineZigzag, PatAnim, ShadeLight, TexScroll,
    TexScrollBase,
};
use super::particles::billboards::{
    ParticleBillboard, ParticleBillboardStrip, ParticleCustom, ParticleMassBillboard,
    ParticleNodeBillboard, ParticlePoint, ParticleSizeBillboard, ParticleTrail,
};
use super::particles::lines::{ParticleLine, ParticlePolyline, ParticleTexline};
use super::particles::models::{
    ParticleLensFlare, ParticleLightShaft, ParticleModel, ParticlePrimModel,
};
use super::particles::polygons::{
    ParticleAdhesion, ParticleAxisPolygon, ParticleClothPolygon, ParticlePolygon,
    ParticlePolygonStrip,
};
use super::particles::screen::{
    ParticleBloomFilter, ParticleColorCorrectFilter, ParticleForce, ParticleGodRaysFilter,
    ParticleHit, ParticleLight, ParticleRadialBlurFilter, ParticleSpotLight,
};
use super::records::{
    AngleRange, Boundary, Coll, Culling, Generator, Joint, LevelCorrection, SubEffect, Unit,
};
use crate::core::model;
use crate::effect_buffer::Path64;
use crate::tbl2::types::{Array, F32};
use binrw::{BinRead, BinResult, BinWrite};
use std::io::Cursor;

/// The records a region may hold, each by its struct, and their kinds.
macro_rules! records {
    ($( $(#[$meta:meta])* $variant:ident($ty:ty) = $width:expr, $refs:expr; )+) => {
        /// A region of the buffer.
        #[model]
        #[derive(Clone, Debug, PartialEq)]
        pub enum Record {
            $( $(#[$meta])* $variant(Box<$ty>), )+
            /// Bytes no struct here reaches, kept as read.
            Bytes {
                /// The bytes.
                #[serde(with = "crate::bytes")]
                bytes: Vec<u8>,
            },
        }

        /// A record's struct.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        pub(super) enum Kind {
            $( $variant, )+
        }

        impl Kind {
            /// The struct's width.
            pub(super) fn width(self) -> usize {
                match self {
                    $( Self::$variant => $width, )+
                }
            }

            /// The offsets the struct holds.
            pub(super) fn refs(self) -> &'static [Ref] {
                match self {
                    $( Self::$variant => $refs, )+
                }
            }

            /// The record in `bytes`, `None` when they do not read and write back through the
            /// struct.
            pub(super) fn parse(self, bytes: &[u8]) -> Option<Record> {
                match self {
                    $( Self::$variant => {
                        let read = <$ty>::read_le(&mut Cursor::new(bytes)).ok()?;
                        let mut back = Cursor::new(Vec::new());
                        read.write_le(&mut back).ok()?;
                        (back.into_inner() == bytes).then(|| Record::$variant(Box::new(read)))
                    } )+
                }
            }
        }

        impl Record {
            /// The record's struct, `None` for bytes.
            pub(super) fn kind(&self) -> Option<Kind> {
                match self {
                    $( Self::$variant(_) => Some(Kind::$variant), )+
                    Self::Bytes { .. } => None,
                }
            }

            /// The record's bytes.
            pub(super) fn to_bytes(&self) -> BinResult<Vec<u8>> {
                let mut out = Cursor::new(Vec::new());
                match self {
                    $( Self::$variant(record) => record.write_le(&mut out)?, )+
                    Self::Bytes { bytes } => return Ok(bytes.clone()),
                }
                Ok(out.into_inner())
            }
        }
    };
}

records! {
    /// `EFL_GENERATOR`.
    Generator(Generator) = Generator::WIDTH, Generator::REFS;
    /// `EFL_LIFE_FRAME`: `LIFE_TYPE` 1 and 2.
    LifeFrame(LifeFrame) = LifeFrame::WIDTH, LifeFrame::REFS;
    /// `EFL_LIFE_KEYFRAME`: `LIFE_TYPE` 3 and 4.
    LifeKeyframe(LifeKeyframe) = LifeKeyframe::WIDTH, LifeKeyframe::REFS;
    /// `EFL_LIFE_HIDEFRAME`: `LIFE_TYPE` 5 and 6.
    LifeHideframe(LifeHideframe) = LifeHideframe::WIDTH, LifeHideframe::REFS;
    /// `EFL_LIFE_CURVEFRAME`: `LIFE_TYPE` 7 and 8.
    LifeCurveframe(LifeCurveframe) = LifeCurveframe::WIDTH, LifeCurveframe::REFS;
    /// `EFL_MOVE_COMMON`: `MOVE_TYPE_NONE` with an offset.
    MoveCommon(MoveCommon) = MoveCommon::WIDTH, MoveCommon::REFS;
    /// `EFL_MOVE_ADD`.
    MoveAdd(MoveAdd) = MoveAdd::WIDTH, MoveAdd::REFS;
    /// `EFL_MOVE_MUL`.
    MoveMul(MoveMul) = MoveMul::WIDTH, MoveMul::REFS;
    /// `EFL_MOVE_PATH_STRIP`.
    MovePathStrip(MovePathStrip) = MovePathStrip::WIDTH, MovePathStrip::REFS;
    /// `EFL_MOVE_PATH_CHAIN`.
    MovePathChain(MovePathChain) = MovePathChain::WIDTH, MovePathChain::REFS;
    /// `EFL_MOVE_PATH_KEYFRAME`.
    MovePathKeyframe(MovePathKeyframe) = MovePathKeyframe::WIDTH, MovePathKeyframe::REFS;
    /// `EFL_MOVE_PATH_LINE`.
    MovePathLine(MovePathLine) = MovePathLine::WIDTH, MovePathLine::REFS;
    /// `EFL_MOVE_SPIN`.
    MoveSpin(MoveSpin) = MoveSpin::WIDTH, MoveSpin::REFS;
    /// `EFL_JOINT`.
    Joint(Joint) = Joint::WIDTH, Joint::REFS;
    /// `EFL_UNIT`.
    Unit(Unit) = Unit::WIDTH, Unit::REFS;
    /// `EFL_PARAM_BOUNDARY`.
    Boundary(Boundary) = Boundary::WIDTH, Boundary::REFS;
    /// `EFL_PARAM_CULLING`.
    Culling(Culling) = Culling::WIDTH, Culling::REFS;
    /// `EFL_PARAM_LEVEL_CORRECTION`.
    LevelCorrection(LevelCorrection) = LevelCorrection::WIDTH, LevelCorrection::REFS;
    /// `EFL_PARAM_COLL`.
    Coll(Coll) = Coll::WIDTH, Coll::REFS;
    /// `EFL_PARAM_SUB_EFFECT`.
    SubEffect(SubEffect) = SubEffect::WIDTH, SubEffect::REFS;
    /// `EFL_PARAM_ANGLE_RANGE`.
    AngleRange(AngleRange) = AngleRange::WIDTH, AngleRange::REFS;
    /// `EFL_PARAM_RPATH`: a resource path.
    Path(Path64) = 64, &[];
    /// `EFL_PARTICLE_BILLBOARD`: `PARTICLE_TYPE_BILLBOARD`.
    ParticleBillboard(ParticleBillboard) = ParticleBillboard::WIDTH, ParticleBillboard::REFS;
    /// `EFL_PARTICLE_POLYLINE`: `PARTICLE_TYPE_POLYLINE` and `PARTICLE_TYPE_CLOTH_POLYLINE`.
    ParticlePolyline(ParticlePolyline) = ParticlePolyline::WIDTH, ParticlePolyline::REFS;
    /// `EFL_PARTICLE_POLYGON`: `PARTICLE_TYPE_POLYGON`.
    ParticlePolygon(ParticlePolygon) = ParticlePolygon::WIDTH, ParticlePolygon::REFS;
    /// `EFL_PARTICLE_TEXLINE`: `PARTICLE_TYPE_TEXLINE` and `PARTICLE_TYPE_CLOTH_TEXLINE`.
    ParticleTexline(ParticleTexline) = ParticleTexline::WIDTH, ParticleTexline::REFS;
    /// `EFL_PARTICLE_LINE`: `PARTICLE_TYPE_LINE` and `PARTICLE_TYPE_CLOTH_LINE`.
    ParticleLine(ParticleLine) = ParticleLine::WIDTH, ParticleLine::REFS;
    /// `EFL_PARTICLE_MODEL`: `PARTICLE_TYPE_MODEL`.
    ParticleModel(ParticleModel) = ParticleModel::WIDTH, ParticleModel::REFS;
    /// `EFL_PARTICLE_PRIM_MODEL`.
    ParticlePrimModel(ParticlePrimModel) = ParticlePrimModel::WIDTH, ParticlePrimModel::REFS;
    /// `EFL_PARTICLE_LENS_FLARE`.
    ParticleLensFlare(ParticleLensFlare) = ParticleLensFlare::WIDTH, ParticleLensFlare::REFS;
    /// `EFL_PARTICLE_MASS_BILLBOARD`.
    ParticleMassBillboard(ParticleMassBillboard) =
        ParticleMassBillboard::WIDTH, ParticleMassBillboard::REFS;
    /// `EFL_PARTICLE_RADIAL_BLUR_FILTER`: `FilterType` 0.
    ParticleRadialBlurFilter(ParticleRadialBlurFilter) =
        ParticleRadialBlurFilter::WIDTH, ParticleRadialBlurFilter::REFS;
    /// `EFL_PARTICLE_COLOR_CORRECT_FILTER`: `FilterType` 1.
    ParticleColorCorrectFilter(ParticleColorCorrectFilter) =
        ParticleColorCorrectFilter::WIDTH, ParticleColorCorrectFilter::REFS;
    /// `EFL_PARTICLE_GOD_RAYS_FILTER`: `FilterType` 2.
    ParticleGodRaysFilter(ParticleGodRaysFilter) =
        ParticleGodRaysFilter::WIDTH, ParticleGodRaysFilter::REFS;
    /// `EFL_PARTICLE_BLOOM_FILTER`: `FilterType` 3.
    ParticleBloomFilter(ParticleBloomFilter) =
        ParticleBloomFilter::WIDTH, ParticleBloomFilter::REFS;
    /// `EFL_PARTICLE_LIGHT`: `LIGHT_TYPE_POINT`.
    ParticleLight(ParticleLight) = ParticleLight::WIDTH, ParticleLight::REFS;
    /// `EFL_PARTICLE_SPOT_LIGHT`: `LIGHT_TYPE_SPOT`.
    ParticleSpotLight(ParticleSpotLight) = ParticleSpotLight::WIDTH, ParticleSpotLight::REFS;
    /// `EFL_PARTICLE_HIT`.
    ParticleHit(ParticleHit) = ParticleHit::WIDTH, ParticleHit::REFS;
    /// `EFL_PARTICLE_POLYGON_STRIP`.
    ParticlePolygonStrip(ParticlePolygonStrip) =
        ParticlePolygonStrip::WIDTH, ParticlePolygonStrip::REFS;
    /// `EFL_PARTICLE_CUSTOM`.
    ParticleCustom(ParticleCustom) = ParticleCustom::WIDTH, ParticleCustom::REFS;
    /// `EFL_PARTICLE_CLOTH_POLYGON`.
    ParticleClothPolygon(ParticleClothPolygon) =
        ParticleClothPolygon::WIDTH, ParticleClothPolygon::REFS;
    /// `EFL_PARTICLE_ADHESION`.
    ParticleAdhesion(ParticleAdhesion) = ParticleAdhesion::WIDTH, ParticleAdhesion::REFS;
    /// `EFL_PARTICLE_BILLBOARD_STRIP`.
    ParticleBillboardStrip(ParticleBillboardStrip) =
        ParticleBillboardStrip::WIDTH, ParticleBillboardStrip::REFS;
    /// `EFL_PARTICLE_SIZE_BILLBOARD`.
    ParticleSizeBillboard(ParticleSizeBillboard) =
        ParticleSizeBillboard::WIDTH, ParticleSizeBillboard::REFS;
    /// `EFL_PARTICLE_LIGHT_SHAFT`.
    ParticleLightShaft(ParticleLightShaft) = ParticleLightShaft::WIDTH, ParticleLightShaft::REFS;
    /// `EFL_PARTICLE_POINT`.
    ParticlePoint(ParticlePoint) = ParticlePoint::WIDTH, ParticlePoint::REFS;
    /// `EFL_PARTICLE_AXIS_POLYGON`.
    ParticleAxisPolygon(ParticleAxisPolygon) =
        ParticleAxisPolygon::WIDTH, ParticleAxisPolygon::REFS;
    /// `EFL_PARTICLE_FORCE`.
    ParticleForce(ParticleForce) = ParticleForce::WIDTH, ParticleForce::REFS;
    /// `EFL_PARTICLE_NODE_BILLBOARD`.
    ParticleNodeBillboard(ParticleNodeBillboard) =
        ParticleNodeBillboard::WIDTH, ParticleNodeBillboard::REFS;
    /// `EFL_PARTICLE_TRAIL`.
    ParticleTrail(ParticleTrail) = ParticleTrail::WIDTH, ParticleTrail::REFS;
    /// `EFL_PARAM_TEX_SCROLL`.
    TexScroll(TexScroll) = TexScroll::WIDTH, TexScroll::REFS;
    /// `EFL_PARAM_TEX_SCROLL_BASE`: a model's `SubTexScrollParamOffset`.
    TexScrollBase(TexScrollBase) = TexScrollBase::WIDTH, &[];
    /// `EFL_PARAM_PAT_ANIM`.
    PatAnim(PatAnim) = PatAnim::WIDTH, PatAnim::REFS;
    /// `EFL_PARAM_SHADE_LIGHT`.
    ShadeLight(ShadeLight) = ShadeLight::WIDTH, ShadeLight::REFS;
    /// `EFL_PARAM_LENS_FLARE`: one of a lens flare's `LensFlareNum` elements.
    LensFlareParam(LensFlareParam) = LensFlareParam::WIDTH, LensFlareParam::REFS;
    /// `EFL_PARAM_LINE_FIX`: `LINE_TYPE_FIX`'s parameters.
    LineFix(LineFix) = LineFix::WIDTH, LineFix::REFS;
    /// `MtVector3`: one of `EFL_PARAM_LINE_FIX`'s `LineOfsNum` offsets (`getLineOfs`).
    LineOfs(Array<F32, 4>) = 16, &[];
    /// `EFL_PARAM_LINE_FIX_END`: `LINE_TYPE_FIX_END`'s parameters.
    LineFixEnd(LineFixEnd) = LineFixEnd::WIDTH, LineFixEnd::REFS;
    /// `EFL_PARAM_CHAIN`: `LINE_TYPE_CHAIN`'s parameters.
    Chain(Chain) = Chain::WIDTH, &[];
    /// `EFL_PARAM_LINE_LENGTH`: `LINE_TYPE_LENGTH`'s parameters.
    LineLength(LineLength) = LineLength::WIDTH, LineLength::REFS;
    /// `EFL_PARAM_LINE_ZIGZAG`: `LINE_TYPE_ZIGZAG`'s parameters.
    LineZigzag(LineZigzag) = LineZigzag::WIDTH, LineZigzag::REFS;
}
