//! Validated in-memory mutations for `rMaterial` tables, materials, and state blocks.

use super::state::WORD;
use super::{MaterialInfo, Materials, PATH, StateBlock, StateKind, TextureData};
use crate::Text;
use crate::shader::{Effect, ObjectHandle};
use thiserror::Error;

/// Why mutating a [`Materials`] table, [`MaterialInfo`], or [`StateBlock`] failed validation.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum MaterialEditError {
    /// A blend-factor component was NaN or infinite.
    #[error("blend factor contains non-finite value")]
    NonFiniteBlendFactor,
    /// The material index is outside `Materials::materials`.
    #[error("material index {index} out of range")]
    MaterialOutOfRange { index: usize },
    /// The texture table index is outside `Materials::textures`.
    #[error("texture index #{index} out of range")]
    TextureOutOfRange { index: usize },
    /// A texture slot referenced a 1-based table index past `Materials::textures`.
    #[error("texture table index #{index} out of range")]
    TextureTableOutOfRange { index: usize },
    /// Editing a texture path targeted a LUT entry instead of a path entry.
    #[error("texture #{index} is a LUT, not a path")]
    TextureIsLut { index: usize },
    /// A texture path exceeded the 63-byte limit (64 bytes including its trailing NUL).
    #[error("texture path must be under 64 bytes")]
    TexturePathTooLong,
    /// A constant-buffer member key was not formatted as `"<buffer>.<member>"`.
    #[error("invalid constant member key `{key}`")]
    InvalidConstantKey { key: String },
    /// A constant-buffer state's byte offset was outside the state block or not word-aligned.
    #[error("constant buffer offset outside block")]
    ConstantOffsetOutsideBlock,
    /// The supplied float slice length did not match the shader variable's word count.
    #[error("{key}: expected {expected} floats, got {got}")]
    ConstantLengthMismatch {
        key: String,
        expected: usize,
        got: usize,
    },
    /// The variable's word range extended past `StateBlock::constants`.
    #[error("{key}: member words exceed constant buffer")]
    ConstantWordsOutOfBounds { key: String },
    /// No constant-buffer member matched the requested key.
    #[error("constant `{key}` not found")]
    ConstantNotFound { key: String },
    /// No texture slot matched the requested name.
    #[error("texture slot `{slot}` not found")]
    TextureSlotNotFound { slot: String },
}

impl MaterialInfo {
    /// Replaces `blend_factor` with finite RGBA values.
    pub fn set_blend_factor(&mut self, rgba: [f32; 4]) -> Result<(), MaterialEditError> {
        if !rgba.iter().all(|v| v.is_finite()) {
            return Err(MaterialEditError::NonFiniteBlendFactor);
        }
        self.blend_factor = rgba;
        Ok(())
    }
}

impl StateBlock {
    /// Updates a named constant-buffer member (`"<buffer>.<member>"`) inside this state block.
    pub fn set_constant_member(
        &mut self,
        effect: &Effect,
        member_key: &str,
        values: &[f32],
    ) -> Result<(), MaterialEditError> {
        let (slot_name, member_name) =
            member_key
                .split_once('.')
                .ok_or_else(|| MaterialEditError::InvalidConstantKey {
                    key: member_key.to_owned(),
                })?;
        let constants_at = self.constants_at();
        for state in &self.states {
            if state.kind != StateKind::ConstantBuffer {
                continue;
            }
            let obj_idx = ObjectHandle(state.handle).index_usize();
            let Some(obj) = effect.object(obj_idx) else {
                continue;
            };
            let Some(slot) = obj
                .name
                .as_ref()
                .map(|t| String::from_utf8_lossy(t.as_bytes()))
            else {
                continue;
            };
            if slot != slot_name {
                continue;
            }
            let Some(cb) = obj.constant_buffer() else {
                continue;
            };
            let Some(var) = cb.variables.iter().find(|v| {
                v.name
                    .as_ref()
                    .is_some_and(|n| String::from_utf8_lossy(n.as_bytes()) == member_name)
            }) else {
                continue;
            };
            let start = usize::try_from(state.value)
                .ok()
                .and_then(|s| s.checked_sub(constants_at))
                .filter(|s| s.is_multiple_of(WORD))
                .ok_or(MaterialEditError::ConstantOffsetOutsideBlock)?
                / WORD;
            let first = start.checked_add(usize::from(var.offset)).ok_or_else(|| {
                MaterialEditError::ConstantWordsOutOfBounds {
                    key: member_key.to_owned(),
                }
            })?;
            let size = usize::from(var.size);
            if values.len() != size {
                return Err(MaterialEditError::ConstantLengthMismatch {
                    key: member_key.to_owned(),
                    expected: size,
                    got: values.len(),
                });
            }
            let end = first.checked_add(size).ok_or_else(|| {
                MaterialEditError::ConstantWordsOutOfBounds {
                    key: member_key.to_owned(),
                }
            })?;
            let slice = self.constants.get_mut(first..end).ok_or_else(|| {
                MaterialEditError::ConstantWordsOutOfBounds {
                    key: member_key.to_owned(),
                }
            })?;
            for (dst, &val) in slice.iter_mut().zip(values) {
                *dst = val.to_bits();
            }
            return Ok(());
        }
        Err(MaterialEditError::ConstantNotFound {
            key: member_key.to_owned(),
        })
    }

    /// Binds texture slot `slot_name` to 1-based texture table value `table_value`
    /// (`0` = shader default), resolving slot names through `effect` when present.
    pub fn set_texture_slot(
        &mut self,
        slot_name: &str,
        effect: Option<&Effect>,
        table_value: u32,
    ) -> Result<(), MaterialEditError> {
        for state in &mut self.states {
            if state.kind != StateKind::Texture {
                continue;
            }
            let resolved = effect
                .and_then(|e| e.object(ObjectHandle(state.handle).index_usize()))
                .and_then(|obj| obj.name.as_ref())
                .map_or_else(
                    || format!("slot 0x{:08x}", state.handle),
                    |t| String::from_utf8_lossy(t.as_bytes()).into_owned(),
                );
            if resolved == slot_name {
                state.value = table_value;
                return Ok(());
            }
        }
        Err(MaterialEditError::TextureSlotNotFound {
            slot: slot_name.to_owned(),
        })
    }
}

impl Materials {
    /// Replaces `blend_factor` on material `mat_idx` with finite RGBA values.
    pub fn set_blend_factor(
        &mut self,
        mat_idx: usize,
        rgba: [f32; 4],
    ) -> Result<(), MaterialEditError> {
        if !rgba.iter().all(|v| v.is_finite()) {
            return Err(MaterialEditError::NonFiniteBlendFactor);
        }
        let info = self
            .materials
            .get_mut(mat_idx)
            .ok_or(MaterialEditError::MaterialOutOfRange { index: mat_idx })?;
        info.set_blend_factor(rgba)
    }

    /// Updates a named constant-buffer member (`"<buffer>.<member>"`) inside material `mat_idx`.
    pub fn set_constant_member(
        &mut self,
        mat_idx: usize,
        effect: &Effect,
        member_key: &str,
        values: &[f32],
    ) -> Result<(), MaterialEditError> {
        if !member_key.contains('.') {
            return Err(MaterialEditError::InvalidConstantKey {
                key: member_key.to_owned(),
            });
        }
        let info = self
            .materials
            .get_mut(mat_idx)
            .ok_or(MaterialEditError::MaterialOutOfRange { index: mat_idx })?;
        info.states.set_constant_member(effect, member_key, values)
    }

    /// Updates texture table entry `tex_idx`'s path string (must fit in 63 bytes + NUL).
    pub fn set_texture_path(
        &mut self,
        tex_idx: usize,
        path: &str,
    ) -> Result<(), MaterialEditError> {
        let trimmed = path.trim();
        if trimmed.len() >= PATH {
            return Err(MaterialEditError::TexturePathTooLong);
        }
        let tex = self
            .textures
            .get_mut(tex_idx)
            .ok_or(MaterialEditError::TextureOutOfRange { index: tex_idx })?;
        match &mut tex.data {
            TextureData::Path { path: slot } => {
                *slot = Text::from(trimmed.as_bytes());
                Ok(())
            }
            TextureData::Lut(_) => Err(MaterialEditError::TextureIsLut { index: tex_idx }),
        }
    }

    /// Binds texture slot `slot_name` on material `mat_idx` to 1-based texture table value
    /// `table_value` (`0` = shader default).
    pub fn set_texture_slot(
        &mut self,
        mat_idx: usize,
        slot_name: &str,
        effect: Option<&Effect>,
        table_value: u32,
    ) -> Result<(), MaterialEditError> {
        if table_value > 0 {
            let idx = usize::try_from(table_value - 1).unwrap_or(usize::MAX);
            if idx >= self.textures.len() {
                return Err(MaterialEditError::TextureTableOutOfRange { index: idx });
            }
        }
        let info = self
            .materials
            .get_mut(mat_idx)
            .ok_or(MaterialEditError::MaterialOutOfRange { index: mat_idx })?;
        info.states.set_texture_slot(slot_name, effect, table_value)
    }
}
