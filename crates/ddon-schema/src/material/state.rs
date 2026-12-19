//! A material's state block (`nDraw::Material::STATE`, `nDrawMaterial.h`), and the material a
//! model's name finds.
//!
//! A state block starts with `state_num` STATEs of 12 bytes in the PC layout: a word of bit
//! fields (`type`, 4 bits; `group`, 16 bits; `index`, 12 bits), the value (`ivalue`) and the
//! handle of the effect-file object the state sets (`crc`). The constant buffers follow from the
//! next 16-byte boundary of the block, zeros between, to the block's end (`state_bufsize`):
//! `rMaterial::loadEnd` copies them with the block, and a `STATE_CBUFFER`'s value is the offset of
//! its buffer's words from the block's start. A block without constant buffers ends at its
//! STATEs.
//!
//! `rMaterial::loadEnd` maps a handle through `sShader2::remapObjectHandle`, whose low 12 bits
//! are the object's index in the effect file's table, and reads the value by the state's type:
//! a texture state's value is the texture's place in the texture table counting from 1, 0 for
//! the shader's default.
//!
//! `rMaterial::getMaterial` finds a model's material name by its hash,
//! `MtCRC::getCRC(name, 0xffffffff)` ([`name_hash`]), among the materials' `name`s.

use super::{Materials, TextureData};
use crate::Error;
use crate::core::{Bits, JAMCRC, model, pack_bits};

/// A STATE's size in the PC layout.
const STATE: usize = 12;
/// The boundary of the block the constant buffers start at.
const CONSTANTS_ALIGN: usize = 16;
/// The bits of a handle that index the effect file's objects.
const HANDLE_INDEX: u32 = 0xfff;
/// A constant's size.
pub(super) const WORD: usize = 4;

/// The refusal of constant buffers that are not whole 32-bit words: every PC file's 100,540
/// blocks with constants hold whole words.
pub const CONSTANTS: Error = Error::Invalid {
    what: "a state block's constant buffers",
    why: "they are not whole 32-bit words",
};

/// The refusal of a `state_bufsize` that is neither the STATEs' size nor reaches past the
/// 16-byte boundary after them, where the constant buffers start.
pub const STATE_BUFSIZE: Error = Error::Invalid {
    what: "MATERIAL_INFO::state_bufsize",
    why: "it is neither the size of state_num STATEs nor reaches their constant buffers",
};

/// The refusal of a STATE whose type the file would read back as another.
pub const STATE_TYPE: Error = Error::Invalid {
    what: "STATE::type",
    why: "an Other type below 5 reads back as its named type, and one past 15 does not fit",
};

/// `nDraw::Material::STATE_TYPE`.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StateKind {
    /// `STATE_FUNCTION`, 0: a function's choice.
    Function,
    /// `STATE_CBUFFER`, 1: a constant buffer, its value an offset into the state block.
    ConstantBuffer,
    /// `STATE_SAMPLER`, 2: a sampler, its value a sampler state's handle.
    Sampler,
    /// `STATE_TEXTURE`, 3: a texture, its value the texture's place counting from 1.
    Texture,
    /// `STATE_PROCEDURAL`, 4.
    Procedural,
    /// A type past `STATE_PROCEDURAL`, which the load leaves as it is.
    Other(u8),
}

impl From<u8> for StateKind {
    /// The type of the value `type` holds.
    fn from(kind: u8) -> Self {
        match kind {
            0 => Self::Function,
            1 => Self::ConstantBuffer,
            2 => Self::Sampler,
            3 => Self::Texture,
            4 => Self::Procedural,
            other => Self::Other(other),
        }
    }
}

impl StateKind {
    /// The type's value in `type`; refused for an `Other` that reads back as another type.
    const fn code(self) -> Result<u8, Error> {
        match self {
            Self::Function => Ok(0),
            Self::ConstantBuffer => Ok(1),
            Self::Sampler => Ok(2),
            Self::Texture => Ok(3),
            Self::Procedural => Ok(4),
            Self::Other(code @ 5..=15) => Ok(code),
            Self::Other(_) => Err(STATE_TYPE),
        }
    }
}

/// One `nDraw::Material::STATE` of a state block.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    /// `type`, 4 bits.
    pub kind: StateKind,
    /// `group`, 16 bits.
    pub group: u16,
    /// `index`, 12 bits.
    pub index: u16,
    /// `state.ivalue`.
    pub value: u32,
    /// `state.crc`: the handle of the effect-file object the state sets.
    pub handle: u32,
}

impl State {
    /// The index of the object the state sets in the effect file's table.
    pub fn object(&self) -> usize {
        usize::try_from(self.handle & HANDLE_INDEX).unwrap_or(usize::MAX)
    }

    /// A texture state's texture, its index in the texture table; `None` for another type or
    /// the shader's default (a value of 0).
    pub fn texture(&self) -> Option<usize> {
        if self.kind != StateKind::Texture || self.value == 0 {
            return None;
        }
        usize::try_from(self.value - 1).ok()
    }

    /// The STATE in `bytes`.
    fn read(bytes: &[u8; STATE]) -> Self {
        let [b0, b1, b2, b3, v0, v1, v2, v3, h0, h1, h2, h3] = *bytes;
        let bits = u32::from_le_bytes([b0, b1, b2, b3]);
        Self {
            kind: StateKind::from(u8::try_from(bits & 0xf).unwrap_or(u8::MAX)),
            group: u16::try_from((bits >> 4) & 0xffff).unwrap_or(u16::MAX),
            index: u16::try_from(bits >> 20).unwrap_or(u16::MAX),
            value: u32::from_le_bytes([v0, v1, v2, v3]),
            handle: u32::from_le_bytes([h0, h1, h2, h3]),
        }
    }

    /// The STATE's bytes, appended to `out`.
    fn write(&self, out: &mut Vec<u8>) -> Result<(), Error> {
        let bits = pack_bits(&[
            Bits {
                name: "STATE::type",
                value: self.kind.code()?.into(),
                width: 4,
            },
            Bits {
                name: "STATE::group",
                value: self.group.into(),
                width: 16,
            },
            Bits {
                name: "STATE::index",
                value: self.index.into(),
                width: 12,
            },
        ])?;
        out.extend_from_slice(&bits.to_le_bytes());
        out.extend_from_slice(&self.value.to_le_bytes());
        out.extend_from_slice(&self.handle.to_le_bytes());
        Ok(())
    }
}

/// A material's state block: its STATEs and the constant buffers their values point into.
#[model]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StateBlock {
    /// The STATEs, `state_num` of them.
    pub states: Vec<State>,
    /// The constant buffers' 32-bit words, from the 16-byte boundary after the STATEs to the
    /// block's end; none for a block that ends at its STATEs. `rMaterial::loadEnd` copies them
    /// with the block, whole, and moves only the `STATE_CBUFFER`s' values to them; each
    /// buffer's members are the effect file's ([`NamedMaterial`](super::NamedMaterial)).
    pub constants: Vec<u32>,
}

impl StateBlock {
    /// Where the constant buffers start, from the block's start.
    pub fn constants_at(&self) -> usize {
        let states = self.states.len().saturating_mul(STATE);
        if self.constants.is_empty() {
            states
        } else {
            states.next_multiple_of(CONSTANTS_ALIGN)
        }
    }

    /// The block's size, its `state_bufsize`.
    pub fn size(&self) -> usize {
        self.constants_at()
            .saturating_add(self.constants.len().saturating_mul(WORD))
    }

    /// The block in `block`, `count` STATEs; a refusal with its position in the block.
    pub(super) fn read(block: &[u8], count: usize) -> Result<Self, (usize, Error)> {
        let array = count.saturating_mul(STATE);
        let states = block.get(..array).ok_or((0, STATE_BUFSIZE))?;
        let states = states
            .as_chunks::<STATE>()
            .0
            .iter()
            .map(State::read)
            .collect();
        if block.len() == array {
            return Ok(Self {
                states,
                constants: Vec::new(),
            });
        }
        let at = array.next_multiple_of(CONSTANTS_ALIGN);
        let padding = block.get(array..at).ok_or((0, STATE_BUFSIZE))?;
        if let Some(index) = padding.iter().position(|byte| *byte != 0) {
            let at = array.saturating_add(index);
            return Err((
                at,
                Error::NonZero {
                    what: "the padding before a state block's constant buffers",
                    at,
                },
            ));
        }
        let constants = block.get(at..).unwrap_or_default();
        if !constants.len().is_multiple_of(WORD) {
            return Err((block.len(), CONSTANTS));
        }
        Ok(Self {
            states,
            constants: constants
                .as_chunks::<WORD>()
                .0
                .iter()
                .map(|word| u32::from_le_bytes(*word))
                .collect(),
        })
    }

    /// The block's bytes, appended to `out`.
    pub(super) fn write(&self, out: &mut Vec<u8>) -> Result<(), Error> {
        let start = out.len();
        for state in &self.states {
            state.write(out)?;
        }
        out.resize(start.saturating_add(self.constants_at()), 0);
        for word in &self.constants {
            out.extend_from_slice(&word.to_le_bytes());
        }
        Ok(())
    }
}

/// The hash `rMaterial::getMaterial` finds a material's name by: `MtCRC::getCRC(name,
/// 0xffffffff)`, CRC-32 without its final inversion.
pub fn name_hash(name: &[u8]) -> u32 {
    JAMCRC.checksum(name)
}

impl Materials {
    /// The index of the material a model's material `name` finds, as `rMaterial::getMaterial`
    /// finds it: the first whose `name` is its hash.
    pub fn find(&self, name: &[u8]) -> Option<usize> {
        let hash = name_hash(name);
        self.materials
            .iter()
            .position(|material| material.name == hash)
    }

    /// Material `material`'s states; none for a material whose state block holds none.
    pub fn states(&self, material: usize) -> Result<Vec<State>, Error> {
        let info = self.materials.get(material).ok_or(Error::Invalid {
            what: "a material's index",
            why: "the file has no material at it",
        })?;
        Ok(info.states.states.clone())
    }

    /// Texture `texture`'s path, `None` for a lookup table or an index past the table.
    pub fn texture_path(&self, texture: usize) -> Option<&crate::Text> {
        match &self.textures.get(texture)?.data {
            TextureData::Path { path, .. } => Some(path),
            TextureData::Lut(_) => None,
        }
    }
}
