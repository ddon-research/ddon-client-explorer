//! The motions after the `pmotion` table, as blocks in file order, each record's offsets kept as
//! the number of the block they point to.
//!
//! `rMotionList::load` follows these offsets (`nMotion.h`'s records, 4-byte offsets on the PC):
//!
//! - `pmotion[i]` to a `MOTION_INFO` (0x3c bytes): `param` at 0, `param_num` at 4, `frame_num`
//!   at 8, `loop_frame` at 0xc, `base_trans` at 0x10, `base_quat` at 0x20, `info` at 0x30
//!   (`attr:16 kf_num:5 seq_num:3 duplicate:3 reserved:5`), `seq_info` at 0x34, `kf_info` at
//!   0x38;
//! - `param` to `param_num` `MOTION_PARAM`s (0x24 bytes): `header` at 0
//!   (`type:8 usage:8 jnt_type:8 jnt_no:8`), `weight` at 4, `param_size` at 8, `pparam` at 0xc,
//!   `value` at 0x10, `pparamex` at 0x20;
//! - `pparam` to the track's `param_size` bytes of keys, and `pparamex`, for a type outside the
//!   load's mask ([`TrackType::has_ex`]), to a `MOTION_PARAM_EX` (0x20 bytes);
//! - `seq_info` to four `SEQUENCE_INFO`s (0x48 bytes): `work` (`u16[32]`) at 0, `seq_num` at
//!   0x40, `seq` at 0x44, which points to `seq_num` 8-byte entries;
//! - `kf_info` to `kf_num` `KEYFRAME_INFO`s (12 bytes): `info` at 0, `key_num` at 4, `key` at 8,
//!   which points to `key_num` `KEYINFO_U32`s (16 bytes).
//!
//! Each record or buffer an offset reaches is a block. Several offsets may point to one block
//! (a motion whose `duplicate` says it shares another's tracks, or tracks that share keys or a
//! `MOTION_PARAM_EX`); a `key` with a `key_num` of 0 points to an empty block where its keys
//! would start. The blocks lie in the order of their offsets, each from the next multiple of its
//! alignment after the one before (16 for a `MOTION_INFO` and a `MOTION_PARAM_EX`, 4 for the
//! others) with zeros between. Bytes no offset reaches are an [`MotionBlock::Unreferenced`]
//! block, kept as they are. The writer computes every offset and count from the blocks.

use super::codec::{ParamEx, TrackType};
use crate::Error;
use crate::core::{Bits, Payload, bit_field, model, pack_bits, position, refused};
use binrw::BinResult;
use std::collections::BTreeMap;

/// `sizeof` of each record on the PC.
const MOTION_INFO_SIZE: u64 = 0x3c;
const MOTION_PARAM_SIZE: u64 = 0x24;
const PARAM_EX_SIZE: u64 = 0x20;
const SEQUENCE_INFO_SIZE: u64 = 0x48;
const KEYFRAME_INFO_SIZE: u64 = 12;
/// A `seq` entry and a `KEYINFO_U32`.
const SEQUENCE_ENTRY: u64 = 8;
const KEYINFO_SIZE: u64 = 16;
/// The `SEQUENCE_INFO`s at a `seq_info`.
pub const SEQUENCES: usize = 4;

/// One block of the motions, in file order.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub enum MotionBlock {
    /// A `MOTION_INFO`, which `pmotion` points to.
    Motion(MotionInfo),
    /// A motion's `MOTION_PARAM`s, which its `param` points to.
    Params(Vec<MotionParam>),
    /// A `MOTION_PARAM_EX`, which a track's `pparamex` points to.
    ParamEx(ParamEx),
    /// A track's keys, which its `pparam` points to: `param_size` bytes.
    Keys(Payload),
    /// The four `SEQUENCE_INFO`s a motion's `seq_info` points to.
    Sequences(Vec<SequenceInfo>),
    /// The `seq_num` 8-byte entries a `SEQUENCE_INFO`'s `seq` points to.
    Sequence(Payload),
    /// The `KEYFRAME_INFO`s a motion's `kf_info` points to.
    Keyframes(Vec<KeyframeInfo>),
    /// The `key_num` `KEYINFO_U32`s a `KEYFRAME_INFO`'s `key` points to, 16 bytes each.
    KeyframeKeys(Payload),
    /// Bytes no offset reaches, kept as they are.
    Unreferenced(Payload),
}

/// `nMotion::MOTION_INFO`, its offsets as block numbers; `param_num` and `kf_num` are the
/// lengths of the blocks `param` and `kf_info` name.
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionInfo {
    /// `param`: the [`MotionBlock::Params`] block.
    pub param: Option<u32>,
    pub frame_num: u32,
    /// `loop_frame`, −1 for a motion that does not loop.
    pub loop_frame: i32,
    #[serde(with = "crate::float::array")]
    pub base_trans: [f32; 4],
    #[serde(with = "crate::float::array")]
    pub base_quat: [f32; 4],
    /// `info.attr`.
    pub attr: u16,
    /// `info.seq_num`, 3 bits.
    pub seq_num: u8,
    /// `info.duplicate`, 3 bits: `D_MOTION` (1), `D_SEQUENCE` (2), `D_KEYFRAME` (4).
    pub duplicate: u8,
    /// `info.reserved`, 5 bits.
    pub reserved: u8,
    /// `seq_info`: the [`MotionBlock::Sequences`] block.
    pub seq_info: Option<u32>,
    /// `kf_info`: the [`MotionBlock::Keyframes`] block.
    pub kf_info: Option<u32>,
}

/// `nMotion::MOTION_PARAM`, its offsets as block numbers; `param_size` is the length of the
/// block `keys` names.
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionParam {
    /// `header.type`.
    pub kind: u8,
    /// `header.usage`.
    pub usage: u8,
    pub jnt_type: u8,
    pub jnt_no: u8,
    #[serde(with = "crate::float")]
    pub weight: f32,
    /// `pparam`: the [`MotionBlock::Keys`] block.
    pub keys: Option<u32>,
    #[serde(with = "crate::float::array")]
    pub value: [f32; 4],
    /// `pparamex`: the [`MotionBlock::ParamEx`] block, for a type the load follows it for.
    pub ex: Option<u32>,
}

/// `nMotion::SEQUENCE_INFO`; `seq_num` is the length of the block `seq` names.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SequenceInfo {
    pub work: [u16; 32],
    /// `seq`: the [`MotionBlock::Sequence`] block.
    pub seq: Option<u32>,
}

/// `nMotion::KEYFRAME_INFO`; `key_num` is the length of the block `key` names.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyframeInfo {
    /// `info`: `type:8 work:16 attr:8`.
    pub info: u32,
    /// `key`: the [`MotionBlock::KeyframeKeys`] block.
    pub key: Option<u32>,
}

/// A block's kind, as an offset names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Motion,
    Params,
    ParamEx,
    Keys,
    Sequences,
    Sequence,
    Keyframes,
    KeyframeKeys,
}

impl Kind {
    /// The offset that points to the block, as a refusal names it.
    const fn pointer(self) -> &'static str {
        match self {
            Self::Motion => "pmotion",
            Self::Params => "param",
            Self::ParamEx => "pparamex",
            Self::Keys => "pparam",
            Self::Sequences => "seq_info",
            Self::Sequence => "seq",
            Self::Keyframes => "kf_info",
            Self::KeyframeKeys => "key",
        }
    }

    const fn align(self) -> u64 {
        match self {
            Self::Motion | Self::ParamEx => 16,
            _ => 4,
        }
    }

    fn of(block: &MotionBlock) -> Option<Self> {
        Some(match block {
            MotionBlock::Motion(_) => Self::Motion,
            MotionBlock::Params(_) => Self::Params,
            MotionBlock::ParamEx(_) => Self::ParamEx,
            MotionBlock::Keys(_) => Self::Keys,
            MotionBlock::Sequences(_) => Self::Sequences,
            MotionBlock::Sequence(_) => Self::Sequence,
            MotionBlock::Keyframes(_) => Self::Keyframes,
            MotionBlock::KeyframeKeys(_) => Self::KeyframeKeys,
            MotionBlock::Unreferenced(_) => return None,
        })
    }
}

/// A block an offset points to: where, whether it holds bytes, and its kind, in the order the
/// blocks lie (an empty block before one that starts where it does).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Target {
    start: u64,
    holds: bool,
    kind: Kind,
}

/// The refusal of an offset that points outside the motions.
const fn outside(what: &'static str) -> Error {
    Error::Invalid {
        what,
        why: "it points outside the motions",
    }
}

/// The bytes after the `pmotion` table, the first at the file offset `start`.
struct Image<'a> {
    bytes: &'a [u8],
    start: u64,
}

impl<'a> Image<'a> {
    /// `len` bytes at the file offset `at`; outside the motions refused naming `what`.
    fn get(&self, at: u64, len: u64, what: &'static str) -> Result<&'a [u8], Error> {
        let from = at.checked_sub(self.start).ok_or(outside(what))?;
        let to = from.checked_add(len).ok_or(outside(what))?;
        let from = usize::try_from(from).map_err(|_| outside(what))?;
        let to = usize::try_from(to).map_err(|_| outside(what))?;
        self.bytes.get(from..to).ok_or(outside(what))
    }

    fn end(&self) -> u64 {
        self.start.saturating_add(crate::wide(self.bytes.len()))
    }
}

fn word(record: &[u8], at: usize) -> u32 {
    record
        .get(at..at.saturating_add(4))
        .and_then(|bytes| <[u8; 4]>::try_from(bytes).ok())
        .map_or(0, u32::from_le_bytes)
}

fn float4(record: &[u8], at: usize) -> [f32; 4] {
    [0, 4, 8, 12].map(|step| f32::from_bits(word(record, at + step)))
}

/// The blocks the offsets reach, each with its length.
struct Targets {
    image_end: u64,
    found: BTreeMap<Target, u64>,
}

impl Targets {
    /// The block `len` bytes long of `kind` at `at`, which must lie in the motions; a second
    /// offset to it must give it the same length. Returns its bytes.
    fn add<'a>(
        &mut self,
        image: &Image<'a>,
        at: u32,
        kind: Kind,
        len: u64,
    ) -> Result<&'a [u8], Error> {
        let bytes = image.get(at.into(), len, kind.pointer())?;
        let target = Target {
            start: at.into(),
            holds: len != 0,
            kind,
        };
        match self.found.insert(target, len) {
            Some(before) if before != len => Err(Error::Invalid {
                what: kind.pointer(),
                why: "two records give its block two lengths",
            }),
            _ => Ok(bytes),
        }
    }
}

/// An offset of `what` that is 0 while the count beside it is not.
const fn count_without(what: &'static str) -> Error {
    Error::Invalid {
        what,
        why: "it is 0 while its count is not",
    }
}

/// The blocks every non-null `pmotion` entry reaches, followed as `rMotionList::load` does.
fn targets(image: &Image<'_>, pmotion: &[u32]) -> Result<Targets, Error> {
    let mut targets = Targets {
        image_end: image.end(),
        found: BTreeMap::new(),
    };
    for &motion in pmotion.iter().filter(|&&motion| motion != 0) {
        let record = targets.add(image, motion, Kind::Motion, MOTION_INFO_SIZE)?;
        let (param, param_num) = (word(record, 0), word(record, 4));
        let info = word(record, 0x30);
        let (seq_info, kf_info) = (word(record, 0x34), word(record, 0x38));
        if param != 0 {
            let len = u64::from(param_num) * MOTION_PARAM_SIZE;
            let params = targets.add(image, param, Kind::Params, len)?;
            for record in params.as_chunks::<0x24>().0 {
                track_targets(&mut targets, image, record)?;
            }
        } else if param_num != 0 {
            return Err(count_without("param"));
        }
        if seq_info != 0 {
            let len = SEQUENCE_INFO_SIZE * crate::wide(SEQUENCES);
            let sequences = targets.add(image, seq_info, Kind::Sequences, len)?;
            for record in sequences.as_chunks::<0x48>().0 {
                let (num, seq) = (word(record, 0x40), word(record, 0x44));
                if seq != 0 {
                    targets.add(image, seq, Kind::Sequence, u64::from(num) * SEQUENCE_ENTRY)?;
                } else if num != 0 {
                    return Err(count_without("seq"));
                }
            }
        }
        let kf_num = bit_field::<u32>(info, 16, 5);
        if kf_info != 0 {
            let len = u64::from(kf_num) * KEYFRAME_INFO_SIZE;
            let keyframes = targets.add(image, kf_info, Kind::Keyframes, len)?;
            for record in keyframes.as_chunks::<12>().0 {
                let (num, key) = (word(record, 4), word(record, 8));
                if key != 0 {
                    targets.add(
                        image,
                        key,
                        Kind::KeyframeKeys,
                        u64::from(num) * KEYINFO_SIZE,
                    )?;
                } else if num != 0 {
                    return Err(count_without("key"));
                }
            }
        } else if kf_num != 0 {
            return Err(count_without("kf_info"));
        }
    }
    Ok(targets)
}

/// The blocks a `MOTION_PARAM` record reaches.
fn track_targets(targets: &mut Targets, image: &Image<'_>, record: &[u8]) -> Result<(), Error> {
    let (size, pparam, pparamex) = (word(record, 8), word(record, 0xc), word(record, 0x20));
    if pparam != 0 {
        targets.add(image, pparam, Kind::Keys, size.into())?;
    } else if size != 0 {
        return Err(count_without("pparam"));
    }
    let kind = TrackType::from_code(record.first().copied().unwrap_or_default());
    if kind.has_ex() {
        if pparamex != 0 {
            targets.add(image, pparamex, Kind::ParamEx, PARAM_EX_SIZE)?;
        }
    } else if pparamex != 0 {
        return Err(Error::Invalid {
            what: "pparamex",
            why: "it is not 0 for a type the load does not follow it for",
        });
    }
    Ok(())
}

/// The block numbers of the blocks the offsets reach, and the blocks with the bytes between
/// them as [`MotionBlock::Unreferenced`] blocks (records still to decode stand as their bytes).
struct Laid<'a> {
    numbers: BTreeMap<Target, u32>,
    /// Each block: its target, or the bytes no offset reaches.
    order: Vec<(Option<Target>, &'a [u8])>,
}

fn number(len: usize) -> Result<u32, Error> {
    u32::try_from(len).map_err(|_| Error::Overflow {
        what: "the motion blocks",
    })
}

/// The blocks in file order, refusing an overlap and a block off its alignment.
fn lay<'a>(image: &Image<'a>, targets: &Targets) -> Result<Laid<'a>, Error> {
    let mut laid = Laid {
        numbers: BTreeMap::new(),
        order: Vec::new(),
    };
    let mut cursor = image.start;
    for (&target, &len) in &targets.found {
        let what = target.kind.pointer();
        if target.start < cursor {
            return Err(Error::Invalid {
                what,
                why: "its block overlaps the block before",
            });
        }
        let gap = image.get(cursor, target.start - cursor, what)?;
        let padded = cursor.next_multiple_of(target.kind.align());
        if target.start != padded || gap.iter().any(|&byte| byte != 0) {
            if target.start % target.kind.align() != 0 {
                return Err(Error::Invalid {
                    what,
                    why: "its block is off its alignment",
                });
            }
            laid.order.push((None, gap));
        }
        laid.numbers.insert(target, number(laid.order.len())?);
        laid.order
            .push((Some(target), image.get(target.start, len, what)?));
        cursor = target.start + len;
    }
    if cursor < targets.image_end {
        let tail = image.get(cursor, targets.image_end - cursor, "the motions")?;
        laid.order.push((None, tail));
    }
    Ok(laid)
}

impl Laid<'_> {
    /// The block number of the offset `at` of `kind`, `len` bytes long; 0 is `None`.
    fn number(&self, at: u32, kind: Kind, len: u64) -> Option<u32> {
        let target = Target {
            start: at.into(),
            holds: len != 0,
            kind,
        };
        self.numbers.get(&target).copied()
    }

    fn decode(&self, kind: Kind, bytes: &[u8]) -> MotionBlock {
        match kind {
            Kind::Motion => MotionBlock::Motion(self.motion(bytes)),
            Kind::Params => MotionBlock::Params(
                bytes
                    .as_chunks::<0x24>()
                    .0
                    .iter()
                    .map(|record| self.param(record))
                    .collect(),
            ),
            Kind::ParamEx => MotionBlock::ParamEx(ParamEx {
                range: float4(bytes, 0),
                bottom: float4(bytes, 0x10),
            }),
            Kind::Keys => MotionBlock::Keys(Payload(bytes.to_vec())),
            Kind::Sequences => MotionBlock::Sequences(
                bytes
                    .as_chunks::<0x48>()
                    .0
                    .iter()
                    .map(|record| {
                        let (num, seq) = (word(record, 0x40), word(record, 0x44));
                        let mut work = [0; 32];
                        for (index, slot) in work.iter_mut().enumerate() {
                            let at = 2 * index;
                            *slot = u16::from_le_bytes([record[at], record[at + 1]]);
                        }
                        SequenceInfo {
                            work,
                            seq: self.number(seq, Kind::Sequence, u64::from(num) * SEQUENCE_ENTRY),
                        }
                    })
                    .collect(),
            ),
            Kind::Sequence => MotionBlock::Sequence(Payload(bytes.to_vec())),
            Kind::Keyframes => MotionBlock::Keyframes(
                bytes
                    .as_chunks::<12>()
                    .0
                    .iter()
                    .map(|record| {
                        let (num, key) = (word(record, 4), word(record, 8));
                        KeyframeInfo {
                            info: word(record, 0),
                            key: self.number(
                                key,
                                Kind::KeyframeKeys,
                                u64::from(num) * KEYINFO_SIZE,
                            ),
                        }
                    })
                    .collect(),
            ),
            Kind::KeyframeKeys => MotionBlock::KeyframeKeys(Payload(bytes.to_vec())),
        }
    }

    fn motion(&self, record: &[u8]) -> MotionInfo {
        let info = word(record, 0x30);
        let param_num = word(record, 4);
        let kf_num = bit_field::<u32>(info, 16, 5);
        MotionInfo {
            param: self.number(
                word(record, 0),
                Kind::Params,
                u64::from(param_num) * MOTION_PARAM_SIZE,
            ),
            frame_num: word(record, 8),
            loop_frame: word(record, 0xc).cast_signed(),
            base_trans: float4(record, 0x10),
            base_quat: float4(record, 0x20),
            attr: bit_field(info, 0, 16),
            seq_num: bit_field(info, 21, 3),
            duplicate: bit_field(info, 24, 3),
            reserved: bit_field(info, 27, 5),
            seq_info: self.number(
                word(record, 0x34),
                Kind::Sequences,
                SEQUENCE_INFO_SIZE * crate::wide(SEQUENCES),
            ),
            kf_info: self.number(
                word(record, 0x38),
                Kind::Keyframes,
                u64::from(kf_num) * KEYFRAME_INFO_SIZE,
            ),
        }
    }

    fn param(&self, record: &[u8]) -> MotionParam {
        let [kind, usage, jnt_type, jnt_no] = word(record, 0).to_le_bytes();
        MotionParam {
            kind,
            usage,
            jnt_type,
            jnt_no,
            weight: f32::from_bits(word(record, 4)),
            keys: self.number(word(record, 0xc), Kind::Keys, word(record, 8).into()),
            value: float4(record, 0x10),
            ex: self.number(word(record, 0x20), Kind::ParamEx, PARAM_EX_SIZE),
        }
    }
}

/// The blocks after a `pmotion` table of `pmotion`, read to the end of the file.
#[binrw::parser(reader)]
pub(crate) fn read_blocks(pmotion: &[u32]) -> BinResult<Vec<MotionBlock>> {
    let start = position(reader)?;
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes).map_err(binrw::Error::Io)?;
    let image = Image {
        bytes: &bytes,
        start,
    };
    let blocks = targets(&image, pmotion)
        .and_then(|targets| lay(&image, &targets))
        .map_err(|error| refused(start, error))?;
    Ok(blocks
        .order
        .iter()
        .map(|&(target, bytes)| match target {
            Some(target) => blocks.decode(target.kind, bytes),
            None => MotionBlock::Unreferenced(Payload(bytes.to_vec())),
        })
        .collect())
}

/// The `pmotion` table's entries as block numbers: each must point to a `MOTION_INFO` block.
pub(crate) fn motion_numbers(
    pmotion: &[u32],
    blocks: &[MotionBlock],
    start: u64,
) -> Result<Vec<Option<u32>>, Error> {
    let places = places(blocks, start);
    pmotion
        .iter()
        .map(|&entry| {
            if entry == 0 {
                return Ok(None);
            }
            let found = places.iter().zip(blocks).position(|(&at, block)| {
                at == u64::from(entry) && matches!(block, MotionBlock::Motion(_))
            });
            found
                .map(number)
                .transpose()?
                .map(Some)
                .ok_or(outside("pmotion"))
        })
        .collect()
}

/// The block's length in bytes.
fn length(block: &MotionBlock) -> u64 {
    let records = |count: usize, size: u64| crate::wide(count).saturating_mul(size);
    match block {
        MotionBlock::Motion(_) => MOTION_INFO_SIZE,
        MotionBlock::Params(params) => records(params.len(), MOTION_PARAM_SIZE),
        MotionBlock::ParamEx(_) => PARAM_EX_SIZE,
        MotionBlock::Sequences(sequences) => records(sequences.len(), SEQUENCE_INFO_SIZE),
        MotionBlock::Keyframes(keyframes) => records(keyframes.len(), KEYFRAME_INFO_SIZE),
        MotionBlock::Keys(bytes)
        | MotionBlock::Sequence(bytes)
        | MotionBlock::KeyframeKeys(bytes)
        | MotionBlock::Unreferenced(bytes) => crate::wide(bytes.0.len()),
    }
}

/// Each block's file offset, the first after the `pmotion` table that ends at `start`: from the
/// next multiple of its alignment after the block before, an unreferenced block straight after.
pub(crate) fn places(blocks: &[MotionBlock], start: u64) -> Vec<u64> {
    let mut cursor = start;
    blocks
        .iter()
        .map(|block| {
            let align = Kind::of(block).map_or(1, Kind::align);
            let at = cursor.next_multiple_of(align);
            cursor = at.saturating_add(length(block));
            at
        })
        .collect()
}

/// Where each block lies, and the blocks, to write the offsets that name them.
struct Placed<'a> {
    blocks: &'a [MotionBlock],
    places: Vec<u64>,
}

impl Placed<'_> {
    /// The file offset of the block `number` of `kind`, 0 for none. A number past the blocks,
    /// or of a block of another kind, is refused naming the offset.
    fn offset(&self, number: Option<u32>, kind: Kind) -> Result<u32, Error> {
        let Some(number) = number else {
            return Ok(0);
        };
        let index = usize::try_from(number).unwrap_or(usize::MAX);
        let block = self
            .blocks
            .get(index)
            .filter(|block| Kind::of(block) == Some(kind));
        let at = block.and(self.places.get(index)).ok_or(Error::Invalid {
            what: kind.pointer(),
            why: "it names no block of its kind",
        })?;
        u32::try_from(*at).map_err(|_| Error::Overflow {
            what: kind.pointer(),
        })
    }

    /// The block `number` of `kind`, and its file offset; 0 and `None` for none.
    fn block(&self, number: Option<u32>, kind: Kind) -> Result<(u32, Option<&MotionBlock>), Error> {
        let at = self.offset(number, kind)?;
        let block = number.and_then(|number| self.blocks.get(usize::try_from(number).ok()?));
        Ok((at, block))
    }
}

/// `len` as a count, refused as an overflow of `what`.
fn count_of(len: usize, what: &'static str) -> Result<u32, Error> {
    u32::try_from(len).map_err(|_| Error::Overflow { what })
}

/// The bytes of a payload block counted in `size`-byte entries, refused naming `what` when
/// they are not whole entries.
fn entries(block: Option<&MotionBlock>, size: u64, what: &'static str) -> Result<u32, Error> {
    let len = block.map_or(0, length);
    if !len.is_multiple_of(size) {
        return Err(Error::Invalid {
            what,
            why: "its block is not a whole number of entries",
        });
    }
    u32::try_from(len / size).map_err(|_| Error::Overflow { what })
}

fn put(out: &mut Vec<u8>, value: u32) {
    out.extend(value.to_le_bytes());
}

fn put_floats(out: &mut Vec<u8>, values: [f32; 4]) {
    for value in values {
        put(out, value.to_bits());
    }
}

impl Placed<'_> {
    fn write_motion(&self, motion: &MotionInfo, out: &mut Vec<u8>) -> Result<(), Error> {
        let (param, params) = self.block(motion.param, Kind::Params)?;
        let param_num = match params {
            Some(MotionBlock::Params(params)) => count_of(params.len(), "param_num")?,
            _ => 0,
        };
        let (kf_info, keyframes) = self.block(motion.kf_info, Kind::Keyframes)?;
        let kf_num = match keyframes {
            Some(MotionBlock::Keyframes(keyframes)) => count_of(keyframes.len(), "kf_num")?,
            _ => 0,
        };
        let info = pack_bits(&[
            Bits {
                name: "attr",
                value: motion.attr.into(),
                width: 16,
            },
            Bits {
                name: "kf_num",
                value: kf_num,
                width: 5,
            },
            Bits {
                name: "seq_num",
                value: motion.seq_num.into(),
                width: 3,
            },
            Bits {
                name: "duplicate",
                value: motion.duplicate.into(),
                width: 3,
            },
            Bits {
                name: "reserved",
                value: motion.reserved.into(),
                width: 5,
            },
        ])?;
        put(out, param);
        put(out, param_num);
        put(out, motion.frame_num);
        put(out, motion.loop_frame.cast_unsigned());
        put_floats(out, motion.base_trans);
        put_floats(out, motion.base_quat);
        put(out, info);
        put(out, self.offset(motion.seq_info, Kind::Sequences)?);
        put(out, kf_info);
        Ok(())
    }

    fn write_param(&self, param: &MotionParam, out: &mut Vec<u8>) -> Result<(), Error> {
        let (pparam, keys) = self.block(param.keys, Kind::Keys)?;
        let param_size = count_of(
            usize::try_from(keys.map_or(0, length)).unwrap_or(usize::MAX),
            "param_size",
        )?;
        out.extend([param.kind, param.usage, param.jnt_type, param.jnt_no]);
        put(out, param.weight.to_bits());
        put(out, param_size);
        put(out, pparam);
        put_floats(out, param.value);
        put(out, self.offset(param.ex, Kind::ParamEx)?);
        Ok(())
    }

    fn write_block(&self, block: &MotionBlock, out: &mut Vec<u8>) -> Result<(), Error> {
        match block {
            MotionBlock::Motion(motion) => self.write_motion(motion, out)?,
            MotionBlock::Params(params) => {
                for param in params {
                    self.write_param(param, out)?;
                }
            }
            MotionBlock::ParamEx(ex) => {
                put_floats(out, ex.range);
                put_floats(out, ex.bottom);
            }
            MotionBlock::Sequences(sequences) => {
                if sequences.len() != SEQUENCES {
                    return Err(Error::Invalid {
                        what: "seq_info",
                        why: "its block does not hold four SEQUENCE_INFOs",
                    });
                }
                for sequence in sequences {
                    for half in sequence.work {
                        out.extend(half.to_le_bytes());
                    }
                    let (seq, entries_block) = self.block(sequence.seq, Kind::Sequence)?;
                    put(out, entries(entries_block, SEQUENCE_ENTRY, "seq_num")?);
                    put(out, seq);
                }
            }
            MotionBlock::Keyframes(keyframes) => {
                for keyframe in keyframes {
                    let (key, keys) = self.block(keyframe.key, Kind::KeyframeKeys)?;
                    put(out, keyframe.info);
                    put(out, entries(keys, KEYINFO_SIZE, "key_num")?);
                    put(out, key);
                }
            }
            MotionBlock::Keys(bytes)
            | MotionBlock::Sequence(bytes)
            | MotionBlock::KeyframeKeys(bytes)
            | MotionBlock::Unreferenced(bytes) => out.extend(&bytes.0),
        }
        Ok(())
    }
}

/// The `pmotion` table's entries: each motion's block's file offset, 0 for none.
pub(crate) fn table(
    motions: &[Option<u32>],
    blocks: &[MotionBlock],
    start: u64,
) -> Result<Vec<u32>, Error> {
    let placed = Placed {
        blocks,
        places: places(blocks, start),
    };
    motions
        .iter()
        .map(|&motion| placed.offset(motion, Kind::Motion))
        .collect()
}

/// The blocks, from the end of the `pmotion` table, each at its place with zeros between.
#[binrw::writer(writer)]
pub(crate) fn write_blocks(blocks: &Vec<MotionBlock>) -> BinResult<()> {
    let start = position(writer)?;
    let placed = Placed {
        blocks,
        places: places(blocks, start),
    };
    let mut out = Vec::new();
    for (block, &at) in blocks.iter().zip(&placed.places) {
        let here = start.saturating_add(crate::wide(out.len()));
        out.resize(
            out.len()
                .saturating_add(usize::try_from(at - here).unwrap_or(0)),
            0,
        );
        placed
            .write_block(block, &mut out)
            .map_err(|error| refused(at, error))?;
    }
    writer.write_all(&out).map_err(binrw::Error::Io)
}
