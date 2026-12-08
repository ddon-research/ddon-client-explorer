//! rEffectList's parameter buffer: the index, the joint index and the records they name, each
//! at the offset the file gives it.
//!
//! The buffer opens with `ListNum` `EFL_INDEX` entries (16 bytes each), then `JointNum`
//! `EFL_JOINT_INDEX` words, zeros to the 16-byte line, then the records. A joint index word
//! is a `JointParamOffset` from the buffer's start naming an `EFL_JOINT`; an entry's
//! `JointIndex` selects one (`uEffect::allocGeneratorBuff` hands it to
//! `cEffectJoint::constructParam`, which reads the word at `mJointIndexOffset`, `ListNum` × 16,
//! plus four times the index).
//!
//! A record two references name lies in the buffer once, and the writer does not always share
//! one: the same bytes may sit at a second offset. So the layout is the file's, and the model
//! keeps it: [`Params::records`] lists the regions after the joint index in buffer order, each
//! at its offset, a typed record or bytes; every offset stays the integer the file holds. The
//! writer refuses a region that does not start where the one before it ends, and an offset
//! that names no region's start or a region of another struct, so a buffer that reads writes
//! back byte for byte.
//!
//! The regions are found from the index, the joint index and the header's four head offsets,
//! each record followed by the offsets it holds ([`Ref`]). A place is typed only where every
//! reference to it names the same struct, the struct fits there without overlapping another or
//! holding another reference inside it, its offsets name places inside the records, and its
//! bytes read and write back through its type. Every other byte stays as read: the particles,
//! the keyframe blocks and the bytes after a record that no struct here reaches.

use super::life::{LifeCurveframe, LifeFrame, LifeHideframe, LifeKeyframe};
use super::moves::{
    MoveAdd, MoveCommon, MoveMul, MovePathChain, MovePathKeyframe, MovePathLine, MovePathStrip,
    MoveSpin,
};
use super::records::{
    AngleRange, Boundary, Coll, Culling, Generator, Joint, LevelCorrection, SubEffect, Unit,
};
use crate::Error;
use crate::core::{FieldType, ReadContext, model, position, refused};
use crate::effect_buffer::{Path64, bit_word, padded};
use binrw::{BinRead, BinResult, BinWrite, Endian, binrw};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read, Seek, Write};

bit_word! {
    /// `EFL_INDEX`'s first word.
    pub struct IndexGenerator {
        /// `JointIndex`: the joint index word of the entry's joint.
        joint_index: u8 = 8,
        /// `GeneratorParamOffset`.
        offset: u32 = 24,
    }
}

bit_word! {
    /// `EFL_INDEX`'s second word.
    pub struct IndexParticle {
        /// `ParticleType`, a `PARTICLE_TYPE`.
        particle_type: u8 = 8,
        /// `ParticleParamOffset`.
        offset: u32 = 24,
    }
}

bit_word! {
    /// `EFL_INDEX`'s third word.
    pub struct IndexLife {
        /// `GeneratorType`, a `GENERATOR_TYPE`; `GENERATOR_TYPE_NONE` (0) has no generator.
        generator_type: u8 = 4,
        /// `LifeType`, a `LIFE_TYPE`.
        life_type: u8 = 4,
        /// `LifeParamOffset`.
        offset: u32 = 24,
    }
}

bit_word! {
    /// `EFL_INDEX`'s fourth word.
    pub struct IndexMove {
        /// `MoveType`, a `MOVE_TYPE`.
        move_type: u8 = 4,
        /// `ParticleAlternativeFlag`.
        particle_alternative_flag: u8 = 4,
        /// `MoveParamOffset`.
        offset: u32 = 24,
    }
}

/// `EFL_INDEX`: a unit's joint and its four records, each offset from the buffer's start, zero
/// for a record that is absent.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Index {
    /// `JointIndex` and `GeneratorParamOffset`.
    pub generator: IndexGenerator,
    /// `ParticleType` and `ParticleParamOffset`.
    pub particle: IndexParticle,
    /// `GeneratorType`, `LifeType` and `LifeParamOffset`.
    pub life: IndexLife,
    /// `MoveType`, `ParticleAlternativeFlag` and `MoveParamOffset`.
    pub moves: IndexMove,
}

/// An `EFL_INDEX`'s width.
const INDEX_WIDTH: usize = 16;

/// An `EFL_JOINT_INDEX`'s width.
const JOINT_WIDTH: usize = 4;

/// A region of the buffer at its offset.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    /// The region's offset from the buffer's start.
    pub offset: u32,
    /// What it holds.
    pub record: Record,
}

/// What a reference names: a struct, or bytes with no struct here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Target {
    /// A record of the kind.
    Record(Kind),
    /// A keyframe block (`nEffect::KEYFRAME_INDEX` and its keys).
    Keyframes,
}

/// An offset a struct holds: its member, its word's place in the struct, its bit field and what
/// it names.
#[derive(Clone, Copy, Debug)]
pub(super) struct Ref {
    field: &'static str,
    at: usize,
    shift: u32,
    bits: u32,
    target: Target,
}

impl Ref {
    /// The offset `field` at bits `shift..shift + bits` of the word at `at`.
    pub(super) const fn new(
        field: &'static str,
        at: usize,
        shift: u32,
        bits: u32,
        target: Target,
    ) -> Self {
        Self {
            field,
            at,
            shift,
            bits,
            target,
        }
    }

    /// The offset in `bytes`, the struct's.
    fn value(&self, bytes: &[u8]) -> Option<u32> {
        let word = u32::from_le_bytes(bytes.get(self.at..self.at + 4)?.try_into().ok()?);
        let mask = 1u32.checked_shl(self.bits).map_or(u32::MAX, |bit| bit - 1);
        Some(word.checked_shr(self.shift).unwrap_or(0) & mask)
    }
}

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
            fn width(self) -> usize {
                match self {
                    $( Self::$variant => $width, )+
                }
            }

            /// The offsets the struct holds.
            fn refs(self) -> &'static [Ref] {
                match self {
                    $( Self::$variant => $refs, )+
                }
            }

            /// The record in `bytes`, `None` when they do not read and write back through the
            /// struct.
            fn parse(self, bytes: &[u8]) -> Option<Record> {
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
            fn kind(&self) -> Option<Kind> {
                match self {
                    $( Self::$variant(_) => Some(Kind::$variant), )+
                    Self::Bytes { .. } => None,
                }
            }

            /// The record's bytes.
            fn to_bytes(&self) -> BinResult<Vec<u8>> {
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
}

/// The struct a `LIFE_TYPE` names.
fn life(code: u8) -> Option<Kind> {
    Some(match code {
        1 | 2 => Kind::LifeFrame,
        3 | 4 => Kind::LifeKeyframe,
        5 | 6 => Kind::LifeHideframe,
        7 | 8 => Kind::LifeCurveframe,
        _ => return None,
    })
}

/// The struct a `MOVE_TYPE` names.
fn movement(code: u8) -> Option<Kind> {
    Some(match code {
        0 => Kind::MoveCommon,
        1 => Kind::MoveAdd,
        2 => Kind::MoveMul,
        3 => Kind::MovePathStrip,
        4 => Kind::MovePathChain,
        5 => Kind::MovePathKeyframe,
        6 => Kind::MovePathLine,
        8 => Kind::MoveSpin,
        _ => return None,
    })
}

/// What the header says of the buffer: `UnitMoveType` and the four head offsets,
/// `UnitGeneratorParamOffset`, `UnitMoveParamOffset`, `UnitJointParamOffset` and
/// `UnitParamOffset`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Heads {
    /// `UnitMoveType`.
    pub unit_move_type: u8,
    /// The four head offsets, from the buffer's start.
    pub offsets: [u32; 4],
}

/// What the buffer's read takes from the header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParamsArgs {
    /// `ListNum`.
    pub list_num: u16,
    /// `JointNum`.
    pub joint_num: u16,
    /// `ParamBuffSize`.
    pub buff_size: u32,
    /// The header's heads.
    pub heads: Heads,
}

/// `mpParamBuff`: the index, the joint index and the records' regions.
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Params {
    /// The units' `EFL_INDEX`, `ListNum` of them.
    pub index: Vec<Index>,
    /// `EFL_JOINT_INDEX`: each joint's `JointParamOffset`, `JointNum` of them.
    pub joints: Vec<u32>,
    /// The regions after the joint index's line, in buffer order.
    pub records: Vec<Placed>,
}

/// What a reference names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Names {
    /// A record of the struct.
    Record(Kind),
    /// A particle (`PARTICLE_TYPE`), kept as bytes; its `EFL_PARTICLE_COMMON` offsets are
    /// followed.
    Particle,
    /// Bytes with no struct here.
    Bytes,
}

impl Names {
    /// The record `kind` names, bytes for `None`.
    fn of(kind: Option<Kind>) -> Self {
        kind.map_or(Self::Bytes, Self::Record)
    }
}

/// A reference to a place in the buffer: the offset from the buffer's start, its name and what
/// it names.
#[derive(Clone, Copy, Debug)]
struct Claim {
    at: u64,
    what: &'static str,
    names: Names,
}

/// `EFL_PARTICLE_COMMON`, the struct every particle extends: its width and its offsets.
const PARTICLE_COMMON: (usize, &[Ref]) = (
    0x40,
    &[
        Ref::new(
            "KeyframeIntensityParamOffset",
            0x38,
            0,
            16,
            Target::Keyframes,
        ),
        Ref::new("KeyframeScaleParamOffset", 0x38, 16, 16, Target::Keyframes),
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
    ],
);

/// The refusal of an offset that names no place of the records.
fn misplaced(what: &'static str) -> Error {
    Error::Invalid {
        what,
        why: "it names no region's start, or a region of another struct",
    }
}

impl Params {
    /// The joint index's end with its fill: where the records start.
    fn records_start(&self) -> usize {
        padded(INDEX_WIDTH * self.index.len() + JOINT_WIDTH * self.joints.len())
    }

    /// The references of the index, the joint index and the heads.
    fn head_claims(&self, heads: &Heads) -> Vec<Claim> {
        let mut claims = Vec::new();
        let mut claim = |at: u32, what, names| {
            if at != 0 {
                claims.push(Claim {
                    at: at.into(),
                    what,
                    names,
                });
            }
        };
        for entry in &self.index {
            let generator = (entry.life.generator_type != 0).then_some(Kind::Generator);
            claim(
                entry.generator.offset,
                "GeneratorParamOffset",
                Names::of(generator),
            );
            claim(
                entry.particle.offset,
                "ParticleParamOffset",
                Names::Particle,
            );
            let life = life(entry.life.life_type);
            claim(entry.life.offset, "LifeParamOffset", Names::of(life));
            let moves = movement(entry.moves.move_type);
            claim(entry.moves.offset, "MoveParamOffset", Names::of(moves));
        }
        for joint in &self.joints {
            claim(*joint, "JointParamOffset", Names::Record(Kind::Joint));
        }
        let [generator, moves, joint, unit] = heads.offsets;
        claim(
            generator,
            "UnitGeneratorParamOffset",
            Names::Record(Kind::Generator),
        );
        let unit_move = movement(heads.unit_move_type);
        claim(moves, "UnitMoveParamOffset", Names::of(unit_move));
        claim(joint, "UnitJointParamOffset", Names::Record(Kind::Joint));
        claim(unit, "UnitParamOffset", Names::Record(Kind::Unit));
        claims
    }

    /// The buffer's bytes, refused where a region or an offset does not hold.
    pub fn to_bytes(&self, heads: &Heads) -> Result<Vec<u8>, Error> {
        let mut out = Cursor::new(Vec::new());
        let io = |_| Error::Overflow {
            what: "mpParamBuff",
        };
        self.index.write_le(&mut out).map_err(io)?;
        self.joints.write_le(&mut out).map_err(io)?;
        let mut bytes = out.into_inner();
        bytes.resize(self.records_start(), 0);
        let mut starts = BTreeMap::new();
        for placed in &self.records {
            let at =
                u32::try_from(bytes.len()).map_err(|_| Error::Overflow { what: "an offset" })?;
            if placed.offset != at {
                return Err(Error::Invalid {
                    what: "a region's offset",
                    why: "it does not start where the region before it ends",
                });
            }
            let record = placed.record.to_bytes().map_err(io)?;
            if record.is_empty() {
                return Err(Error::Invalid {
                    what: "a region",
                    why: "it holds no byte",
                });
            }
            starts.insert(u64::from(at), placed.record.kind());
            bytes.extend_from_slice(&record);
        }
        let mut claims = self.head_claims(heads);
        for placed in &self.records {
            if let Some(kind) = placed.record.kind() {
                let start = usize::try_from(placed.offset).unwrap_or(usize::MAX);
                claims.extend(record_claims(kind.width(), kind.refs(), start, &bytes));
            }
        }
        for claim in claims {
            match starts.get(&claim.at) {
                Some(None) => {}
                Some(Some(kind)) if claim.names == Names::Record(*kind) => {}
                _ => return Err(misplaced(claim.what)),
            }
        }
        Ok(bytes)
    }

    /// The buffer in `bytes`.
    pub fn parse(bytes: &[u8], args: &ParamsArgs) -> Result<Self, Error> {
        let short = |what| Error::Truncated { what, at: 0 };
        let mut reader = Cursor::new(bytes);
        let index = (0..args.list_num)
            .map(|_| Index::read_le(&mut reader))
            .collect::<BinResult<Vec<_>>>()
            .map_err(|_| short("EFL_INDEX"))?;
        let joints = (0..args.joint_num)
            .map(|_| u32::read_le(&mut reader))
            .collect::<BinResult<Vec<_>>>()
            .map_err(|_| short("EFL_JOINT_INDEX"))?;
        let mut params = Self {
            index,
            joints,
            records: Vec::new(),
        };
        let start = params.records_start();
        let joints_end = INDEX_WIDTH * params.index.len() + JOINT_WIDTH * params.joints.len();
        let fill = bytes
            .get(joints_end..start)
            .ok_or(short("EFL_JOINT_INDEX"))?;
        if let Some(index) = fill.iter().position(|byte| *byte != 0) {
            return Err(Error::Unexpected {
                what: "the joint index's fill",
                at: joints_end + index,
                found: fill[index].into(),
                expected: 0,
            });
        }
        let claims = params.head_claims(&args.heads);
        if let Some(claim) = claims
            .iter()
            .find(|claim| claim.at < start as u64 || claim.at >= bytes.len() as u64)
        {
            return Err(misplaced(claim.what));
        }
        params.records = Placement::find(bytes, start, claims).regions(bytes, start);
        Ok(params)
    }
}

/// The references `refs` of a struct of `width` bytes at `start` holds, each from the buffer's
/// start.
fn record_claims(width: usize, refs: &[Ref], start: usize, bytes: &[u8]) -> Vec<Claim> {
    let Some(record) = bytes.get(start..start + width) else {
        return Vec::new();
    };
    refs.iter()
        .filter_map(|r| {
            let value = r.value(record).filter(|value| *value != 0)?;
            Some(Claim {
                at: start as u64 + u64::from(value),
                what: r.field,
                names: match r.target {
                    Target::Record(kind) => Names::Record(kind),
                    Target::Keyframes => Names::Bytes,
                },
            })
        })
        .collect()
}

/// The places the references name and the records typed at them.
struct Placement {
    /// Each named place and the structs its references name there.
    claims: BTreeMap<usize, BTreeSet<Names>>,
    /// The places typed, by their struct.
    typed: BTreeMap<usize, Kind>,
}

impl Placement {
    /// The places `claims` name and the records they reach, from `start` in `bytes`.
    fn find(bytes: &[u8], start: usize, claims: Vec<Claim>) -> Self {
        let len = bytes.len();
        let mut named: BTreeMap<usize, BTreeSet<Names>> = BTreeMap::new();
        let mut work: Vec<Claim> = claims;
        let mut walked = BTreeSet::new();
        // Each named place, and the references of each struct a reference names there.
        while let Some(claim) = work.pop() {
            let Ok(at) = usize::try_from(claim.at) else {
                continue;
            };
            named.entry(at).or_default().insert(claim.names);
            if at >= start && walked.insert((at, claim.names)) {
                let (width, refs) = match claim.names {
                    Names::Record(kind) => (kind.width(), kind.refs()),
                    Names::Particle => PARTICLE_COMMON,
                    Names::Bytes => continue,
                };
                work.extend(record_claims(width, refs, at, bytes));
            }
        }
        // A place every reference names as one struct, inside the records.
        let mut typed: BTreeMap<usize, Kind> = named
            .iter()
            .filter_map(|(at, kinds)| match kinds.iter().collect::<Vec<_>>()[..] {
                [Names::Record(kind)] if *at >= start && at + kind.width() <= len => {
                    Some((*at, *kind))
                }
                _ => None,
            })
            .collect();
        // Records that overlap another, or hold a named place inside them, or whose offsets
        // name a place outside the records, stay bytes.
        let spans: Vec<(usize, usize)> =
            typed.iter().map(|(at, k)| (*at, at + k.width())).collect();
        let dropped: BTreeSet<usize> = typed
            .iter()
            .filter(|&(&at, &kind)| {
                let end = at + kind.width();
                let overlaps = spans
                    .iter()
                    .any(|&(other, other_end)| other != at && other < end && at < other_end);
                let inside = named.range(at + 1..end).next().is_some();
                let outside = record_claims(kind.width(), kind.refs(), at, bytes)
                    .iter()
                    .any(|claim| claim.at < start as u64 || claim.at >= len as u64);
                let parsed = kind.parse(&bytes[at..end]).is_none();
                overlaps || inside || outside || parsed
            })
            .map(|(at, _)| *at)
            .collect();
        typed.retain(|at, _| !dropped.contains(at));
        Self {
            claims: named,
            typed,
        }
    }

    /// The regions from `start` to the buffer's end.
    fn regions(&self, bytes: &[u8], start: usize) -> Vec<Placed> {
        let len = bytes.len();
        let mut points: BTreeSet<usize> = self
            .claims
            .keys()
            .copied()
            .filter(|at| (start..len).contains(at))
            .collect();
        for (at, kind) in &self.typed {
            points.insert(*at);
            points.insert(at + kind.width());
        }
        points.insert(start);
        points.insert(len);
        let points: Vec<usize> = points
            .into_iter()
            .filter(|at| *at >= start && *at <= len)
            .collect();
        points
            .windows(2)
            .filter_map(|pair| {
                let [from, to] = [pair[0], pair[1]];
                let record = self
                    .typed
                    .get(&from)
                    .and_then(|kind| kind.parse(&bytes[from..to]))
                    .unwrap_or_else(|| Record::Bytes {
                        bytes: bytes[from..to].to_vec(),
                    });
                Some(Placed {
                    offset: u32::try_from(from).ok()?,
                    record,
                })
            })
            .collect()
    }
}

impl BinRead for Params {
    type Args<'a> = ParamsArgs;

    fn read_options<R: Read + Seek>(
        reader: &mut R,
        _: Endian,
        args: ParamsArgs,
    ) -> BinResult<Self> {
        let pos = position(reader)?;
        let size = usize::try_from(args.buff_size).map_err(|_| {
            refused(
                pos,
                Error::Overflow {
                    what: "ParamBuffSize",
                },
            )
        })?;
        let mut bytes = vec![0u8; size];
        reader.read_exact(&mut bytes).map_err(binrw::Error::Io)?;
        Self::parse(&bytes, &args).map_err(|error| refused(pos, error))
    }
}

impl BinWrite for Params {
    type Args<'a> = Heads;

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        _: Endian,
        heads: Heads,
    ) -> BinResult<()> {
        let pos = position(writer)?;
        let bytes = self.to_bytes(&heads).map_err(|error| refused(pos, error))?;
        writer.write_all(&bytes).map_err(binrw::Error::Io)
    }
}

impl FieldType for Params {
    fn kind(_: ReadContext) -> &'static str {
        "EFL_INDEX[ListNum], EFL_JOINT_INDEX[JointNum], records"
    }

    fn width(_: ReadContext) -> Option<usize> {
        None
    }
}
