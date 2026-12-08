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

use super::particles::{particle, tails};
use crate::Error;
use crate::core::{FieldType, ReadContext, model, position, refused};
use crate::effect_buffer::{bit_word, padded};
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

/// A keyframe evaluator's key type (`nEffect::calcKeyframe*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum KeyKind {
    /// `calcKeyframeU32`.
    U32,
    /// `calcKeyframeF32`.
    F32,
    /// `calcKeyframeColor`.
    Color,
    /// `calcKeyframeVector3`.
    Vector3,
    /// `calcKeyframeFixAngleVector3` when `MoveCommon::move_option_flag` has `FixAngleFlag` (bit 8),
    /// else `calcKeyframeVector3`.
    MoveRot,
}

impl KeyKind {
    /// The keyframe record kind for this reference on `record`.
    fn record(self, record: &[u8]) -> Kind {
        match self {
            Self::U32 => Kind::KeyframesU32,
            Self::F32 => Kind::KeyframesF32,
            Self::Color => Kind::KeyframesColor,
            Self::Vector3 => Kind::KeyframesVector3,
            Self::MoveRot => {
                if record.get(1).is_some_and(|byte| byte & 1 != 0) {
                    Kind::KeyframesFixAngleVector3
                } else {
                    Kind::KeyframesVector3
                }
            }
        }
    }
}

/// What a reference names: a struct, or bytes with no struct here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Target {
    /// A record of the kind.
    Record(Kind),
    /// A keyframe block (`nEffect::KEYFRAME_INDEX` and its keys).
    Keyframes(KeyKind),
}

/// Where an offset counts from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Base {
    /// The start of the struct that holds it.
    Record,
    /// The start of the particle that names the struct that holds it.
    Particle,
}

/// An offset a struct holds: its member, its word's place in the struct, its bit field, what
/// it names and where it counts from.
#[derive(Clone, Copy, Debug)]
pub(super) struct Ref {
    field: &'static str,
    at: usize,
    shift: u32,
    bits: u32,
    target: Target,
    base: Base,
}

impl Ref {
    /// The offset `field` at bits `shift..shift + bits` of the word at `at`, from the struct's
    /// start.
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
            base: Base::Record,
        }
    }

    /// The same offset, counted from the start of the particle that names the struct.
    pub(super) const fn on_particle(self) -> Self {
        Self {
            base: Base::Particle,
            ..self
        }
    }

    /// The offset in `bytes`, the struct's.
    fn value(&self, bytes: &[u8]) -> Option<u32> {
        let word = u32::from_le_bytes(bytes.get(self.at..self.at + 4)?.try_into().ok()?);
        let mask = 1u32.checked_shl(self.bits).map_or(u32::MAX, |bit| bit - 1);
        Some(word.checked_shr(self.shift).unwrap_or(0) & mask)
    }
}

pub(super) use super::kinds::Kind;
pub use super::kinds::Record;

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
pub(super) enum Names {
    /// A record of the struct.
    Record(Kind),
    /// A particle of a type with no struct here (`PARTICLE_TYPE`), kept as bytes; its
    /// `EFL_PARTICLE_COMMON` offsets are followed.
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

/// A reference to a place in the buffer: the offset from the buffer's start, its name, what it
/// names, and the start of the particle the struct there counts its particle offsets from (its
/// own start where no particle names it).
#[derive(Clone, Copy, Debug)]
pub(super) struct Claim {
    pub(super) at: u64,
    pub(super) what: &'static str,
    pub(super) names: Names,
    pub(super) origin: u64,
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

    /// The references of the index, the joint index and the heads; a particle's struct is read
    /// from `bytes`.
    fn head_claims(&self, heads: &Heads, bytes: &[u8]) -> Vec<Claim> {
        let mut claims = Vec::new();
        let mut claim = |at: u32, what, names| {
            if at != 0 {
                claims.push(Claim {
                    at: at.into(),
                    what,
                    names,
                    origin: at.into(),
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
            let at = usize::try_from(entry.particle.offset).unwrap_or(usize::MAX);
            claim(
                entry.particle.offset,
                "ParticleParamOffset",
                particle(entry.particle.particle_type, bytes, at)
                    .map_or(Names::Particle, Names::Record),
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
        // The references of each typed record the heads reach, through typed records.
        let claims = walk(self.head_claims(heads, &bytes), &bytes, |claim| {
            matches!(
                (starts.get(&claim.at), claim.names),
                (Some(Some(kind)), Names::Record(named)) if *kind == named
            )
        });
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
        let claims = params.head_claims(&args.heads, bytes);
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
/// start; `origin` is the start of the particle its particle offsets count from.
fn record_claims(
    (width, refs): (usize, &[Ref]),
    start: usize,
    origin: u64,
    bytes: &[u8],
) -> Vec<Claim> {
    if refs.is_empty() {
        return Vec::new();
    }
    let Some(record) = bytes.get(start..start + width) else {
        return Vec::new();
    };
    refs.iter()
        .filter_map(|r| {
            let value = r.value(record).filter(|value| *value != 0)?;
            let base = match r.base {
                Base::Record => start as u64,
                Base::Particle => origin,
            };
            Some(Claim {
                at: base + u64::from(value),
                what: r.field,
                names: match r.target {
                    Target::Record(kind) => Names::Record(kind),
                    Target::Keyframes(key) => Names::Record(key.record(record)),
                },
                origin,
            })
        })
        .collect()
}

/// The references the struct a claim names holds: its offsets and, for a particle, the places
/// its selectors name after it.
fn claims_of(claim: &Claim, bytes: &[u8]) -> Vec<Claim> {
    let Ok(at) = usize::try_from(claim.at) else {
        return Vec::new();
    };
    match claim.names {
        Names::Record(kind) if kind.is_particle() => {
            let mut claims = record_claims((kind.width(), kind.refs()), at, claim.at, bytes);
            claims.extend(tails(kind, at, bytes));
            claims
        }
        Names::Record(kind) => record_claims((kind.width(), kind.refs()), at, claim.origin, bytes),
        Names::Particle => record_claims(PARTICLE_COMMON, at, claim.at, bytes),
        Names::Bytes => Vec::new(),
    }
}

/// `claims` and the references of each struct they name that `follow` admits, transitively.
fn walk(claims: Vec<Claim>, bytes: &[u8], follow: impl Fn(&Claim) -> bool) -> Vec<Claim> {
    let mut seen = Vec::new();
    let mut work = claims;
    let mut walked = BTreeSet::new();
    while let Some(claim) = work.pop() {
        if follow(&claim) && walked.insert((claim.at, claim.names, claim.origin)) {
            work.extend(claims_of(&claim, bytes));
        }
        seen.push(claim);
    }
    seen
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
        // Each named place with the references of each struct a reference names there, and
        // the origins each struct is named with.
        let mut origins: BTreeMap<usize, BTreeSet<u64>> = BTreeMap::new();
        for claim in walk(claims, bytes, |claim| claim.at >= start as u64) {
            let Ok(at) = usize::try_from(claim.at) else {
                continue;
            };
            named.entry(at).or_default().insert(claim.names);
            origins.entry(at).or_default().insert(claim.origin);
        }
        // A place every reference names as one struct, inside the records.
        let mut typed: BTreeMap<usize, Kind> = named
            .iter()
            .filter_map(|(&at, kinds)| match kinds.iter().collect::<Vec<_>>()[..] {
                [Names::Record(kind)] if at >= start => bytes
                    .get(at..)
                    .and_then(|rest| kind.span(rest))
                    .map(|_| (at, *kind)),
                _ => None,
            })
            .collect();
        // Records that overlap another, or hold a named place inside them, or whose offsets
        // name a place outside the records, stay bytes.
        let spans: Vec<(usize, usize)> = typed
            .iter()
            .filter_map(|(&at, &kind)| kind.span(&bytes[at..]).map(|width| (at, at + width)))
            .collect();
        let dropped: BTreeSet<usize> = typed
            .iter()
            .filter(|&(&at, &kind)| {
                let Some(width) = kind.span(&bytes[at..]) else {
                    return true;
                };
                let end = at + width;
                let overlaps = spans
                    .iter()
                    .any(|&(other, other_end)| other != at && other < end && at < other_end);
                let inside = named.range(at + 1..end).next().is_some();
                let outside = origins.get(&at).into_iter().flatten().any(|&origin| {
                    let claim = Claim {
                        at: at as u64,
                        what: "",
                        names: Names::Record(kind),
                        origin,
                    };
                    claims_of(&claim, bytes)
                        .iter()
                        .any(|claim| claim.at < start as u64 || claim.at >= len as u64)
                });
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
        for (&at, &kind) in &self.typed {
            if let Some(width) = kind.span(&bytes[at..]) {
                points.insert(at);
                points.insert(at + width);
            }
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
                    .unwrap_or_else(|| Record::Unknown {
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
