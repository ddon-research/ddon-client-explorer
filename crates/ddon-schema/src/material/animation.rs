//! A material's animation list (`nDraw::Animation`, `nDrawMaterial.h`) in the PC layout, every
//! offset in it from the list's start:
//!
//! 1. `ANIMATION_LIST`: `animation_num` and the offsets of its `ANIMATION`s;
//! 2. for each `ANIMATION` in the list's order: the record (`length`, a word of bit fields
//!    `repeat:1, run:1, param_num:16, cbuffer_num:14`, the offset of its `cbuffers`, `crc`, and
//!    the offsets of its `param_num` PARAMs), its `cbuffer_num` constant-buffer handles (the
//!    offset 0 when there are none), then its PARAMs, each straight after the object before it;
//! 3. a PARAM is its `handle`, a word of bit fields (`type:4, interpolate:4, key_num:24`) and
//!    its keys ([`Keys`]), which run to the next object or the list's end.
//!
//! `rMaterial::loadEnd` copies the list whole (`animation_bufsize`) and adds its address to every
//! offset in it.
//!
//! A `PARAM_LEGACY` (type 4) runs 16 bytes past its keys: in every list that holds one, a copy
//! of the 16 bytes after them, the next object's first 16 (0xcd past the list's end). The
//! list's last `PARAM_LEGACY` ends 32 bytes past `animation_bufsize`: its last key's last 16
//! bytes, then 16 bytes of 0xcd, the copy of bytes past the list. The PC client's 13 lists with
//! a `PARAM_LEGACY`, each in a loose file and an archive entry, hold two, the first followed by
//! the copy and the second ending past the list, and no other list has bytes past its end; the
//! writer lays both out so. A `PARAM_LEGACY` laid out otherwise is kept as its words.

use super::keys::{Keys, LEGACY_KEY};
use crate::Error;
use crate::core::{Bits, bit_field, model, pack_bits};

/// `ANIMATION`'s size before its PARAM offsets: `length`, the bits, `cbuffers` and `crc`.
const ANIMATION_HEAD: usize = 16;
/// A PARAM's size before its keys: `handle` and the bits.
const PARAM_HEAD: usize = 8;
const WORD: usize = 4;
/// The bytes a `PARAM_LEGACY` runs past its keys, and past the list's end its last key's.
const LEGACY_COPY: usize = 16;
/// The byte past the list's bytes that a `PARAM_LEGACY`'s copy holds.
const PAST: u8 = 0xcd;
/// `PARAM_LEGACY`'s type.
const LEGACY: u8 = 4;

/// The refusal of an animation list whose objects do not fill its `animation_bufsize`.
pub const ANIMATION_BUFSIZE: Error = Error::Invalid {
    what: "MATERIAL_INFO::animation_bufsize",
    why: "the animation list's objects do not end where it ends",
};

/// The refusal of a list whose last PARAM is a `PARAM_LEGACY` without keys: its keys are what
/// runs past the list's end.
pub const LAST_LEGACY: Error = Error::Invalid {
    what: "an animation list's last PARAM",
    why: "a PARAM_LEGACY that ends the list has no keys to run past it",
};

/// The refusal of an offset in an animation list that is not where the object before it ends.
pub const ANIMATION_OFFSET: Error = Error::Invalid {
    what: "an animation list's offset",
    why: "it is not where the object before it ends",
};

/// A material's animation list.
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AnimationList {
    /// The `ANIMATION`s, `animation_num` of them.
    pub animations: Vec<Animation>,
}

/// `nDraw::Animation::ANIMATION`.
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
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
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Param {
    pub handle: u32,
    /// `type`, 4 bits.
    pub kind: u8,
    /// `interpolate`, 4 bits: how the update blends a key into the next (0 holds, 2 and 4
    /// Hermite, any other linear; 3 and 4 wrap the last key round to the first).
    pub interpolate: u8,
    /// The keys, `key_num` (24 bits) of them.
    pub keys: Keys,
}

/// The 16 bytes of `bytes` from `at`, 0xcd past its end.
fn copy(bytes: &[u8], at: usize) -> [u8; LEGACY_COPY] {
    let mut out = [PAST; LEGACY_COPY];
    for (index, slot) in out.iter_mut().enumerate() {
        if let Some(byte) = bytes.get(at.saturating_add(index)) {
            *slot = *byte;
        }
    }
    out
}

/// A PARAM's keys in `region`, the bytes from after its bits to the next object, with `tail`
/// the bytes after the list when it is the list's last: the keys, and how many bytes of `tail`
/// they take.
fn param_keys(
    kind: u8,
    key_num: u32,
    region: &[u8],
    following: &[u8],
    tail: Option<&[u8]>,
) -> Result<(Keys, usize), Error> {
    if kind != LEGACY {
        return Ok((Keys::read(kind, key_num, region)?, 0));
    }
    let size = Keys::size(kind, key_num).unwrap_or(usize::MAX);
    match tail {
        None if region.len() == size.saturating_add(LEGACY_COPY) => {
            let (keys, after) = region.split_at(size);
            if after == copy(following, 0) {
                return Ok((Keys::read(kind, key_num, keys)?, 0));
            }
        }
        Some(tail) if size >= LEGACY_KEY && region.len().saturating_add(LEGACY_COPY) == size => {
            let past = LEGACY_COPY * 2;
            if let Some(beyond) = tail.get(..past)
                && beyond[LEGACY_COPY..].iter().all(|byte| *byte == PAST)
            {
                let mut keys = region.to_vec();
                keys.extend_from_slice(&beyond[..LEGACY_COPY]);
                return Ok((Keys::read(kind, key_num, &keys)?, past));
            }
        }
        _ => {}
    }
    Ok((Keys::kept(key_num, region)?, 0))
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
    /// The list in `block`, `animation_bufsize` long, with `tail` the bytes after it: the list,
    /// and how many bytes of `tail` its last `PARAM_LEGACY` takes; a refusal with its position in
    /// the block.
    pub(super) fn read(block: &[u8], tail: &[u8]) -> Result<(Self, usize), (usize, Error)> {
        let count = offset(word(block, 0)?);
        let mut past = 0;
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
                let region = block
                    .get(at.saturating_add(PARAM_HEAD)..end)
                    .ok_or((at, ANIMATION_BUFSIZE))?;
                let bits = word(block, at + WORD)?;
                let kind = bit_field(bits, 0, 4);
                let last = index + 1 == count && param + 1 == param_num;
                let (keys, taken) = param_keys(
                    kind,
                    bit_field(bits, 8, 24),
                    region,
                    block.get(end..).unwrap_or_default(),
                    last.then_some(tail),
                )
                .map_err(|refusal| (at, refusal))?;
                past = taken;
                params.push(Param {
                    handle: word(block, at)?,
                    kind,
                    interpolate: bit_field(bits, 4, 4),
                    keys,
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
        Ok((Self { animations }, past))
    }

    /// The list's bytes, appended to `out`, every offset computed from the objects before it:
    /// how many of them lie past `animation_bufsize`.
    pub(super) fn write(&self, out: &mut Vec<u8>) -> Result<usize, Error> {
        let mut copies = Vec::new();
        let mut past = 0;
        let count = |len: usize, what| u32::try_from(len).map_err(|_| Error::Overflow { what });
        let mut block = Vec::new();
        push(&mut block, count(self.animations.len(), "animation_num")?);
        let list_end = WORD * (self.animations.len() + 1);
        block.resize(list_end, 0);
        for (index, animation) in self.animations.iter().enumerate() {
            let start = block.len();
            let final_animation = index + 1 == self.animations.len();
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
                push(&mut block, param.handle);
                push(&mut block, param_bits(param)?);
                param.keys.write(param.kind, &mut block)?;
                if let Keys::Legacy { keys, .. } = &param.keys {
                    if final_animation && index + 1 == animation.params.len() {
                        if keys.is_empty() {
                            return Err(LAST_LEGACY);
                        }
                        past = LEGACY_COPY * 2;
                    } else {
                        copies.push(block.len());
                    }
                    block.extend_from_slice(&[PAST; LEGACY_COPY]);
                }
            }
        }
        let list = block.len() - past;
        for at in copies.iter().rev() {
            let bytes = copy(block.get(..list).unwrap_or_default(), at + LEGACY_COPY);
            if let Some(slot) = block.get_mut(*at..at + LEGACY_COPY) {
                slot.copy_from_slice(&bytes);
            }
        }
        out.extend_from_slice(&block);
        Ok(past)
    }
}

/// A PARAM's word of bit fields; refused for a field past its width.
fn param_bits(param: &Param) -> Result<u32, Error> {
    pack_bits(&[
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
            value: u32::try_from(param.keys.key_num()).map_err(|_| Error::Overflow {
                what: "PARAM::key_num",
            })?,
            width: 24,
        },
    ])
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
