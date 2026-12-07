//! The writer of the blocks: each offset a block number names becomes the block's file offset,
//! and each count the length of the block beside it.

use super::{
    KEYINFO_FILL, KEYINFO_HEAD_BITS, KEYINFO_SIZE, Kind, MotionBlock, MotionInfo, MotionParam,
    SEQUENCE_ENTRY, SEQUENCES, length, places,
};
use crate::Error;
use crate::core::{Bits, pack_bits, position, refused};
use binrw::BinResult;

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
            MotionBlock::Keys(bytes) | MotionBlock::Unreferenced(bytes) => out.extend(&bytes.0),
            MotionBlock::Sequence(entries) => {
                for &word in entries.iter().flatten() {
                    put(out, word);
                }
            }
            MotionBlock::KeyframeKeys(keys) => {
                for key in keys {
                    if key.head >> KEYINFO_HEAD_BITS != 0 {
                        return Err(Error::Overflow {
                            what: "KEYINFO_U32::head",
                        });
                    }
                    put(out, (KEYINFO_FILL << KEYINFO_HEAD_BITS) | key.head);
                    for word in key.words {
                        put(out, word);
                    }
                }
            }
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
