//! A material's animation list (`nDraw::Animation`, `nDrawMaterial.h`) in the PC layout, every
//! offset in it from the list's start:
//!
//! 1. `ANIMATION_LIST`: `animation_num` and the offsets of its `ANIMATION`s;
//! 2. for each `ANIMATION` in the list's order: the record (`length`, a word of bit fields
//!    `repeat:1, run:1, param_num:16, cbuffer_num:14`, the offset of its `cbuffers`, `crc`, and
//!    the offsets of its `param_num` PARAMs), its `cbuffer_num` constant-buffer handles (the
//!    offset 0 when there are none), then its PARAMs, each straight after the object before it;
//! 3. a PARAM is its `handle`, a word of bit fields (`type:4, interpolate:4, key_num:24`) and
//!    its keys, which run to the next object or the list's end.
//!
//! `rMaterial::loadEnd` copies the list whole (`animation_bufsize`) and adds its address to every
//! offset in it. A PARAM's keys are kept as the file holds them.

use crate::Error;
use crate::core::{Bits, bit_field, model, pack_bits};

/// `ANIMATION`'s size before its PARAM offsets: `length`, the bits, `cbuffers` and `crc`.
const ANIMATION_HEAD: usize = 16;
/// A PARAM's size before its keys: `handle` and the bits.
const PARAM_HEAD: usize = 8;
const WORD: usize = 4;

/// The refusal of an animation list whose objects do not fill its `animation_bufsize`.
pub const ANIMATION_BUFSIZE: Error = Error::Invalid {
    what: "MATERIAL_INFO::animation_bufsize",
    why: "the animation list's objects do not end where it ends",
};

/// The refusal of an offset in an animation list that is not where the object before it ends.
pub const ANIMATION_OFFSET: Error = Error::Invalid {
    what: "an animation list's offset",
    why: "it is not where the object before it ends",
};

/// A material's animation list.
#[model]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AnimationList {
    /// The `ANIMATION`s, `animation_num` of them.
    pub animations: Vec<Animation>,
    /// The bytes after the list, to its last `0xcd`, which its last PARAM's keys run into past
    /// `animation_bufsize`; none for most lists.
    #[serde(with = "crate::bytes")]
    pub fill: Vec<u8>,
}

/// `nDraw::Animation::ANIMATION`.
#[model]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Animation {
    pub length: u32,
    /// `repeat`, 1 bit.
    pub repeat: bool,
    /// `run`, 1 bit.
    pub run: bool,
    /// `crc`.
    pub crc: u32,
    /// `cbuffers`: the constant buffers' handles, `cbuffer_num` of them.
    pub cbuffers: Vec<u32>,
    /// `params`: `param_num` of them.
    pub params: Vec<Param>,
}

/// `nDraw::Animation::PARAM` and its keys.
#[model]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Param {
    pub handle: u32,
    /// `type`, 4 bits.
    pub kind: u8,
    /// `interpolate`, 4 bits.
    pub interpolate: u8,
    /// `key_num`, 24 bits.
    pub key_num: u32,
    /// The keys, to the next object or the list's end.
    #[serde(with = "crate::bytes")]
    pub keys: Vec<u8>,
}

/// The `u32` at `at` of `block`, refused as truncated past its end.
fn word(block: &[u8], at: usize) -> Result<u32, (usize, Error)> {
    let bytes = block.get(at..at.saturating_add(WORD)).ok_or((
        at,
        Error::Truncated {
            what: "an animation list",
            at,
        },
    ))?;
    let mut word = [0; WORD];
    word.copy_from_slice(bytes);
    Ok(u32::from_le_bytes(word))
}

/// `value` as a `usize` offset.
fn offset(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

/// An offset at `at` that is not `expected`.
fn misplaced(at: usize) -> (usize, Error) {
    (at, ANIMATION_OFFSET)
}

impl AnimationList {
    /// The list in `block`, `animation_bufsize` long; a refusal with its position in the block.
    pub(super) fn read(block: &[u8]) -> Result<Self, (usize, Error)> {
        let count = offset(word(block, 0)?);
        let starts = (0..count)
            .map(|index| word(block, WORD.saturating_mul(index + 1)).map(offset))
            .collect::<Result<Vec<_>, _>>()?;
        let mut cursor = WORD.saturating_mul(count.saturating_add(1));
        let mut animations = Vec::with_capacity(count);
        for (index, start) in starts.iter().enumerate() {
            if *start != cursor {
                return Err(misplaced(WORD * (index + 1)));
            }
            let bits = word(block, start + WORD)?;
            let param_num = offset(bit_field(bits, 2, 16));
            let cbuffer_num = offset(bit_field(bits, 18, 14));
            cursor = start + ANIMATION_HEAD + WORD.saturating_mul(param_num);
            let cbuffers_at = offset(word(block, start + 8)?);
            let cbuffers = if cbuffer_num == 0 {
                if cbuffers_at != 0 {
                    return Err(misplaced(start + 8));
                }
                Vec::new()
            } else {
                if cbuffers_at != cursor {
                    return Err(misplaced(start + 8));
                }
                let handles = (0..cbuffer_num)
                    .map(|handle| word(block, cursor + WORD * handle))
                    .collect::<Result<Vec<_>, _>>()?;
                cursor += WORD * cbuffer_num;
                handles
            };
            let next = starts.get(index + 1).copied().unwrap_or(block.len());
            let param_at = |param: usize| -> Result<usize, (usize, Error)> {
                word(block, start + ANIMATION_HEAD + WORD * param).map(offset)
            };
            let mut params = Vec::with_capacity(param_num);
            for param in 0..param_num {
                let at = param_at(param)?;
                if at != cursor {
                    return Err(misplaced(start + ANIMATION_HEAD + WORD * param));
                }
                let end = if param + 1 < param_num {
                    param_at(param + 1)?
                } else {
                    next
                };
                let keys = block
                    .get(at.saturating_add(PARAM_HEAD)..end)
                    .ok_or((at, ANIMATION_BUFSIZE))?;
                let bits = word(block, at + WORD)?;
                params.push(Param {
                    handle: word(block, at)?,
                    kind: bit_field(bits, 0, 4),
                    interpolate: bit_field(bits, 4, 4),
                    key_num: bit_field(bits, 8, 24),
                    keys: keys.to_vec(),
                });
                cursor = end;
            }
            animations.push(Animation {
                length: word(block, *start)?,
                repeat: bit_field::<u8>(bits, 0, 1) != 0,
                run: bit_field::<u8>(bits, 1, 1) != 0,
                crc: word(block, start + 12)?,
                cbuffers,
                params,
            });
        }
        if cursor != block.len() {
            return Err((cursor, ANIMATION_BUFSIZE));
        }
        Ok(Self {
            animations,
            fill: Vec::new(),
        })
    }

    /// The list's bytes without its fill, appended to `out`: every offset computed from the
    /// objects before it.
    pub(super) fn write(&self, out: &mut Vec<u8>) -> Result<(), Error> {
        let count = |len: usize, what| u32::try_from(len).map_err(|_| Error::Overflow { what });
        let mut block = Vec::new();
        push(&mut block, count(self.animations.len(), "animation_num")?);
        let list_end = WORD * (self.animations.len() + 1);
        block.resize(list_end, 0);
        for (index, animation) in self.animations.iter().enumerate() {
            let start = block.len();
            put(
                &mut block,
                WORD * (index + 1),
                start,
                "ANIMATION_LIST::animations",
            )?;
            let bits = pack_bits(&[
                Bits {
                    name: "ANIMATION::repeat",
                    value: animation.repeat.into(),
                    width: 1,
                },
                Bits {
                    name: "ANIMATION::run",
                    value: animation.run.into(),
                    width: 1,
                },
                Bits {
                    name: "ANIMATION::param_num",
                    value: count(animation.params.len(), "ANIMATION::param_num")?,
                    width: 16,
                },
                Bits {
                    name: "ANIMATION::cbuffer_num",
                    value: count(animation.cbuffers.len(), "ANIMATION::cbuffer_num")?,
                    width: 14,
                },
            ])?;
            push(&mut block, animation.length);
            push(&mut block, bits);
            push(&mut block, 0);
            push(&mut block, animation.crc);
            block.resize(block.len() + WORD * animation.params.len(), 0);
            if !animation.cbuffers.is_empty() {
                let at = block.len();
                put(&mut block, start + 8, at, "ANIMATION::cbuffers")?;
                for handle in &animation.cbuffers {
                    push(&mut block, *handle);
                }
            }
            for (index, param) in animation.params.iter().enumerate() {
                let at = block.len();
                put(
                    &mut block,
                    start + ANIMATION_HEAD + WORD * index,
                    at,
                    "ANIMATION::params",
                )?;
                let bits = pack_bits(&[
                    Bits {
                        name: "PARAM::type",
                        value: param.kind.into(),
                        width: 4,
                    },
                    Bits {
                        name: "PARAM::interpolate",
                        value: param.interpolate.into(),
                        width: 4,
                    },
                    Bits {
                        name: "PARAM::key_num",
                        value: param.key_num,
                        width: 24,
                    },
                ])?;
                push(&mut block, param.handle);
                push(&mut block, bits);
                block.extend_from_slice(&param.keys);
            }
        }
        out.extend_from_slice(&block);
        Ok(())
    }
}

fn push(block: &mut Vec<u8>, value: u32) {
    block.extend_from_slice(&value.to_le_bytes());
}

/// The offset `value` written at `at` of `block`.
fn put(block: &mut [u8], at: usize, value: usize, what: &'static str) -> Result<(), Error> {
    let value = u32::try_from(value).map_err(|_| Error::Overflow { what })?;
    if let Some(slot) = block.get_mut(at..at + WORD) {
        slot.copy_from_slice(&value.to_le_bytes());
    }
    Ok(())
}
