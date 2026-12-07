//! A PARAM's keys (`nDraw::Animation`'s `PARAM_*` and `KEY_*`, `nDrawMaterial.h`), laid out by
//! the PARAM's type as the material's animation update in the PC client (`0x1316890`) reads
//! them. A PARAM's `handle` and bits come first; then, for every type but `TYPE_TEX` (3) and
//! `PARAM_SAMPLER` (5), `svhandle`, the word the update passes to the setter with the handle;
//! then `key_num` keys:
//!
//! | type | keys |
//! |---|---|
//! | 0 `PARAM_FLOAT` | `KEY_FLOAT`: `frame`, an `f32` |
//! | 1 `PARAM_VECTOR` | `KEY_VECTOR`: `frame`, four `f32`s |
//! | 2 `PARAM_INT` | `KEY_INT`: `frame`, an `s32` |
//! | 3 `TYPE_TEX` | `KEY_TEX`: `frame`, the texture's place in the texture table from 1 |
//! | 4 `PARAM_LEGACY` | `LEGACY_ANIMATION` (16 bytes) and an `MtHermiteCurve` (64 bytes) |
//! | 5 `PARAM_SAMPLER` | `KEY_SAMPLER`: `frame`, a sampler state's handle |
//! | 6 `PARAM_TEXCOORD`, 7 `TYPE_TEXCOORD2` | `KEY_TEXCOORD`: `frame`, four `f32`s, `rad` |
//!
//! The update finds the key whose `frame` is the last not past the current frame, every type
//! but 4. A type past 7, which the update does not read, and keys of another length than
//! `key_num` keys of their type, are kept as their words.

use crate::Error;
use crate::core::model;

const WORD: usize = 4;
/// `svhandle`'s size.
const SVHANDLE: usize = WORD;
/// A `PARAM_LEGACY` key's size: `LEGACY_ANIMATION` and `MtHermiteCurve`.
pub(super) const LEGACY_KEY: usize = 0x50;

/// The refusal of keys whose type is not the PARAM's.
pub const PARAM_KEYS: Error = Error::Invalid {
    what: "PARAM::keys",
    why: "their layout is not the one the PARAM's type reads",
};

/// A key with an `f32` (`KEY_FLOAT`).
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyFloat {
    pub frame: u32,
    #[serde(with = "crate::float")]
    pub value: f32,
}

/// A key with four `f32`s (`KEY_VECTOR`).
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyVector {
    pub frame: u32,
    #[serde(with = "crate::float::array")]
    pub value: [f32; 4],
}

/// A key with an `s32` (`KEY_INT`).
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyInt {
    pub frame: u32,
    pub value: i32,
}

/// A key with a word the load maps (`KEY_TEX`, `KEY_SAMPLER`): a texture's place in the
/// texture table counting from 1, or a sampler state's handle.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyWord {
    pub frame: u32,
    pub value: u32,
}

/// A key with four `f32`s and an angle (`KEY_TEXCOORD`).
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyTexCoord {
    pub frame: u32,
    #[serde(with = "crate::float::array")]
    pub value: [f32; 4],
    /// `rad`.
    #[serde(with = "crate::float")]
    pub rad: f32,
}

/// A `PARAM_LEGACY` key: `LEGACY_ANIMATION`, then the `MtHermiteCurve` curve 4 evaluates.
///
/// The update takes the frame modulo `period` as a phase `t` from 0 to 1 by `mode` (0 rising, 2
/// falling, any other up then down over the period), maps it by `curve` (1 `t`, 2
/// `t` to the power `factor`, 3 the sine of `t` times `factor`, scaled to 0 to 1, 4 the
/// Hermite curve at `t`; any other value holds at `from`) and sets `from` plus the mapped phase
/// times `to - from`.
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyLegacy {
    /// The bits' low 4: the curve the phase is mapped by.
    pub curve: u8,
    /// The 4 bits after `curve`: how the phase runs over the period.
    pub mode: u8,
    /// The 24 bits after `mode`: the period in frames.
    pub period: u32,
    #[serde(with = "crate::float")]
    pub from: f32,
    #[serde(with = "crate::float")]
    pub to: f32,
    /// The exponent of curve 2 and the frequency of curve 3.
    #[serde(with = "crate::float")]
    pub factor: f32,
    /// `MtHermiteCurve::x`.
    #[serde(with = "crate::float::array")]
    pub x: [f32; 8],
    /// `MtHermiteCurve::y`.
    #[serde(with = "crate::float::array")]
    pub y: [f32; 8],
}

/// A PARAM's keys, by the layout its type reads.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub enum Keys {
    /// Type 0.
    Float { svhandle: u32, keys: Vec<KeyFloat> },
    /// Type 1.
    Vector { svhandle: u32, keys: Vec<KeyVector> },
    /// Type 2.
    Int { svhandle: u32, keys: Vec<KeyInt> },
    /// Type 3.
    Texture(Vec<KeyWord>),
    /// Type 4.
    Legacy { svhandle: u32, keys: Vec<KeyLegacy> },
    /// Type 5.
    Sampler(Vec<KeyWord>),
    /// Types 6 and 7.
    TexCoord {
        svhandle: u32,
        keys: Vec<KeyTexCoord>,
    },
    /// A type past 7, or keys of another length than `key_num` keys of their type: `key_num`
    /// and the keys' words as the file holds them.
    Words { key_num: u32, words: Vec<u32> },
}

impl Default for Keys {
    fn default() -> Self {
        Self::Words {
            key_num: 0,
            words: Vec::new(),
        }
    }
}

/// The `u32`s of `bytes`, which are whole words.
fn words(bytes: &[u8]) -> Vec<u32> {
    bytes
        .as_chunks::<WORD>()
        .0
        .iter()
        .map(|word| u32::from_le_bytes(*word))
        .collect()
}

fn float(word: u32) -> f32 {
    f32::from_bits(word)
}

/// `N` floats from `words`, which hold at least `N`.
fn floats<const N: usize>(words: &[u32]) -> [f32; N] {
    let mut out = [0.0; N];
    for (slot, word) in out.iter_mut().zip(words) {
        *slot = float(*word);
    }
    out
}

/// `words` cut into `count` keys of `width` words each, each read by `key`.
fn keys<T>(words: &[u32], width: usize, key: impl Fn(&[u32]) -> T) -> Vec<T> {
    words.chunks_exact(width).map(key).collect()
}

/// A `KEY_FLOAT`, `KEY_INT`, `KEY_TEX` or `KEY_SAMPLER`'s width in words.
const PAIR: usize = 2;
/// A `KEY_VECTOR`'s width in words.
const VECTOR: usize = 5;
/// A `KEY_TEXCOORD`'s width in words.
const TEXCOORD: usize = 6;
/// A `PARAM_LEGACY` key's width in words.
const LEGACY: usize = LEGACY_KEY / WORD;

impl Keys {
    /// Whether a PARAM of type `kind` has `svhandle` before its keys, and its keys' width in
    /// words; `None` for a type the update does not read.
    pub(super) const fn layout(kind: u8) -> Option<(bool, usize)> {
        match kind {
            0 | 2 => Some((true, PAIR)),
            1 => Some((true, VECTOR)),
            3 | 5 => Some((false, PAIR)),
            4 => Some((true, LEGACY)),
            6 | 7 => Some((true, TEXCOORD)),
            _ => None,
        }
    }

    /// The keys' size in bytes for a PARAM of type `kind` with `key_num` keys; `None` for a type
    /// the update does not read.
    pub(super) fn size(kind: u8, key_num: u32) -> Option<usize> {
        let (svhandle, width) = Self::layout(kind)?;
        let head = if svhandle { SVHANDLE } else { 0 };
        usize::try_from(key_num)
            .ok()?
            .checked_mul(width * WORD)?
            .checked_add(head)
    }

    /// The keys of a PARAM of type `kind` with `key_num` keys in `bytes`; their words as the
    /// file holds them where `bytes` is not their size. Refused for bytes that are not whole
    /// words.
    pub(super) fn read(kind: u8, key_num: u32, bytes: &[u8]) -> Result<Self, Error> {
        let kept = Self::kept(key_num, bytes)?;
        let (Some((has_svhandle, width)), Some(size)) =
            (Self::layout(kind), Self::size(kind, key_num))
        else {
            return Ok(kept);
        };
        let Self::Words { words: all, .. } = &kept else {
            return Ok(kept);
        };
        if size != bytes.len() {
            return Ok(kept);
        }
        let (svhandle, list) = match (has_svhandle, all.split_first()) {
            (true, Some((svhandle, list))) => (*svhandle, list),
            (true, None) => return Ok(kept),
            (false, _) => (0, all.as_slice()),
        };
        Ok(Self::typed(kind, svhandle, list, width))
    }

    /// The keys in `bytes` kept as their words, with `key_num`; refused for bytes that are not
    /// whole words.
    pub(super) fn kept(key_num: u32, bytes: &[u8]) -> Result<Self, Error> {
        if !bytes.len().is_multiple_of(WORD) {
            return Err(Error::Invalid {
                what: "PARAM::keys",
                why: "they are not whole words",
            });
        }
        Ok(Self::Words {
            key_num,
            words: words(bytes),
        })
    }

    /// The keys of type `kind` in `list`, keys of `width` words, after `svhandle`.
    fn typed(kind: u8, svhandle: u32, list: &[u32], width: usize) -> Self {
        let at = |key: &[u32], index: usize| key.get(index).copied().unwrap_or_default();
        match kind {
            0 => Self::Float {
                svhandle,
                keys: keys(list, width, |key| KeyFloat {
                    frame: at(key, 0),
                    value: float(at(key, 1)),
                }),
            },
            1 => Self::Vector {
                svhandle,
                keys: keys(list, width, |key| KeyVector {
                    frame: at(key, 0),
                    value: floats(key.get(1..).unwrap_or_default()),
                }),
            },
            2 => Self::Int {
                svhandle,
                keys: keys(list, width, |key| KeyInt {
                    frame: at(key, 0),
                    value: i32::from_le_bytes(at(key, 1).to_le_bytes()),
                }),
            },
            3 | 5 => {
                let pairs = keys(list, width, |key| KeyWord {
                    frame: at(key, 0),
                    value: at(key, 1),
                });
                if kind == 3 {
                    Self::Texture(pairs)
                } else {
                    Self::Sampler(pairs)
                }
            }
            4 => Self::Legacy {
                svhandle,
                keys: keys(list, width, |key| {
                    let bits = at(key, 0);
                    KeyLegacy {
                        curve: u8::try_from(bits & 0xf).unwrap_or_default(),
                        mode: u8::try_from((bits >> 4) & 0xf).unwrap_or_default(),
                        period: bits >> 8,
                        from: float(at(key, 1)),
                        to: float(at(key, 2)),
                        factor: float(at(key, 3)),
                        x: floats(key.get(4..).unwrap_or_default()),
                        y: floats(key.get(12..).unwrap_or_default()),
                    }
                }),
            },
            _ => Self::TexCoord {
                svhandle,
                keys: keys(list, width, |key| KeyTexCoord {
                    frame: at(key, 0),
                    value: floats(key.get(1..).unwrap_or_default()),
                    rad: float(at(key, 5)),
                }),
            },
        }
    }

    /// The PARAM's `key_num`.
    pub fn key_num(&self) -> usize {
        match self {
            Self::Float { keys, .. } => keys.len(),
            Self::Vector { keys, .. } => keys.len(),
            Self::Int { keys, .. } => keys.len(),
            Self::Texture(keys) | Self::Sampler(keys) => keys.len(),
            Self::Legacy { keys, .. } => keys.len(),
            Self::TexCoord { keys, .. } => keys.len(),
            Self::Words { key_num, .. } => usize::try_from(*key_num).unwrap_or(usize::MAX),
        }
    }

    /// Whether a PARAM of type `kind` holds these keys.
    const fn fits(&self, kind: u8) -> bool {
        matches!(
            (self, kind),
            (Self::Float { .. }, 0)
                | (Self::Vector { .. }, 1)
                | (Self::Int { .. }, 2)
                | (Self::Texture(_), 3)
                | (Self::Legacy { .. }, 4)
                | (Self::Sampler(_), 5)
                | (Self::TexCoord { .. }, 6 | 7)
                | (Self::Words { .. }, _)
        )
    }

    /// The keys' bytes for a PARAM of type `kind`, appended to `out`; refused for keys of
    /// another type's layout.
    pub(super) fn write(&self, kind: u8, out: &mut Vec<u8>) -> Result<(), Error> {
        if !self.fits(kind) {
            return Err(PARAM_KEYS);
        }
        let mut push = |word: u32| out.extend_from_slice(&word.to_le_bytes());
        match self {
            Self::Float { svhandle, keys } => {
                push(*svhandle);
                for key in keys {
                    push(key.frame);
                    push(key.value.to_bits());
                }
            }
            Self::Vector { svhandle, keys } => {
                push(*svhandle);
                for key in keys {
                    push(key.frame);
                    key.value.iter().for_each(|value| push(value.to_bits()));
                }
            }
            Self::Int { svhandle, keys } => {
                push(*svhandle);
                for key in keys {
                    push(key.frame);
                    push(u32::from_le_bytes(key.value.to_le_bytes()));
                }
            }
            Self::Texture(keys) | Self::Sampler(keys) => {
                for key in keys {
                    push(key.frame);
                    push(key.value);
                }
            }
            Self::Legacy { svhandle, keys } => {
                push(*svhandle);
                for key in keys {
                    push(legacy_bits(key)?);
                    push(key.from.to_bits());
                    push(key.to.to_bits());
                    push(key.factor.to_bits());
                    key.x.iter().for_each(|value| push(value.to_bits()));
                    key.y.iter().for_each(|value| push(value.to_bits()));
                }
            }
            Self::TexCoord { svhandle, keys } => {
                push(*svhandle);
                for key in keys {
                    push(key.frame);
                    key.value.iter().for_each(|value| push(value.to_bits()));
                    push(key.rad.to_bits());
                }
            }
            Self::Words { words, .. } => words.iter().for_each(|word| push(*word)),
        }
        Ok(())
    }
}

/// `LEGACY_ANIMATION`'s bits word; refused for a field past its width.
fn legacy_bits(key: &KeyLegacy) -> Result<u32, Error> {
    crate::core::pack_bits(&[
        crate::core::Bits {
            name: "LEGACY_ANIMATION::curve",
            value: key.curve.into(),
            width: 4,
        },
        crate::core::Bits {
            name: "LEGACY_ANIMATION::mode",
            value: key.mode.into(),
            width: 4,
        },
        crate::core::Bits {
            name: "LEGACY_ANIMATION::period",
            value: key.period,
            width: 24,
        },
    ])
}
