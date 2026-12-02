//! A material's shader states (`nDraw::Material::STATE`, `nDrawMaterial.h`) as values, read from
//! its state block, and the material a model's name finds.
//!
//! A state block starts with `state_num` STATEs of 12 bytes in the PC layout: a word of bit
//! fields (`type`, 4 bits; `group`, 16 bits; `index`, 12 bits), the value (`ivalue`) and the
//! handle of the effect-file object the state sets (`crc`). `rMaterial::loadEnd` maps the
//! handle through `sShader2::remapObjectHandle`, whose low 12 bits are the object's index in the
//! effect file's table, and reads the value by the state's type: a texture state's value is
//! the texture's place in the texture table counting from 1, 0 for the shader's default.
//!
//! `rMaterial::getMaterial` finds a model's material name by its hash,
//! `MtCRC::getCRC(name, 0xffffffff)` ([`name_hash`]), among the materials' `name`s.

use super::{Materials, TextureData};
use crate::Error;
use crate::core::{JAMCRC, model};

/// A STATE's size in the PC layout, the layout [`Materials::data`] is kept in.
const STATE: usize = 12;
/// The bits of a handle that index the effect file's objects.
const HANDLE_INDEX: u32 = 0xfff;

/// The refusal of a state block that does not hold its material's states.
pub const STATES_PAST_THE_DATA: Error = Error::Invalid {
    what: "a material's states",
    why: "its state_num STATEs lie past the material data",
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

impl StateKind {
    fn of(kind: u8) -> Self {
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

    /// Material `material`'s states, read from its state block; none for a material without
    /// one.
    pub fn states(&self, material: usize) -> Result<Vec<State>, Error> {
        let info = self.materials.get(material).ok_or(Error::Invalid {
            what: "a material's index",
            why: "the file has no material at it",
        })?;
        let Some(start) = info.states.0 else {
            return Ok(Vec::new());
        };
        let start = usize::try_from(start).map_err(|_| STATES_PAST_THE_DATA)?;
        let size = usize::from(info.state_num) * STATE;
        let end = start.checked_add(size).ok_or(STATES_PAST_THE_DATA)?;
        let block = self.data.0.get(start..end).ok_or(STATES_PAST_THE_DATA)?;
        Ok(block.as_chunks::<STATE>().0.iter().map(state).collect())
    }

    /// Texture `texture`'s path, `None` for a lookup table or an index past the table.
    pub fn texture_path(&self, texture: usize) -> Option<&crate::Text> {
        match &self.textures.get(texture)?.data {
            TextureData::Path { path, .. } => Some(path),
            TextureData::Lut(_) => None,
        }
    }
}

/// The STATE in `bytes`.
fn state(bytes: &[u8; STATE]) -> State {
    let [b0, b1, b2, b3, v0, v1, v2, v3, h0, h1, h2, h3] = *bytes;
    let bits = u32::from_le_bytes([b0, b1, b2, b3]);
    State {
        kind: StateKind::of(u8::try_from(bits & 0xf).unwrap_or(u8::MAX)),
        group: u16::try_from((bits >> 4) & 0xffff).unwrap_or(u16::MAX),
        index: u16::try_from(bits >> 20).unwrap_or(u16::MAX),
        value: u32::from_le_bytes([v0, v1, v2, v3]),
        handle: u32::from_le_bytes([h0, h1, h2, h3]),
    }
}
