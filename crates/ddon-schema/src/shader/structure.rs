//! A structure (`nDraw::STRUCT`, `nDrawShader.h`), read field by field in the PC layout.
//!
//! In the PC layout a structure holds, after its `nDraw::OBJECT`, a word of `size:10`,
//! `member_num:12` and `rcount:10`, then `members`, the file offset of its `member_num`
//! `nDraw::VARIABLE`s (`rShader2::load`), which follow, each followed in turn by its own
//! annotations and initial values (`rShader2::mapVariables`); then the object's annotations.
//!
//! A structure in the PS4 layout, or one whose bytes do not read this way, is kept as bytes.

use super::flat::Annotations;
use super::pool::Builder;
use super::records::{Out, Place, Variable};
use super::{count_at, expect_at, position};
use crate::Error;
use crate::core::{Bits, bit_field, model, pack_bits, refused};
use binrw::{BinRead, BinResult, BinWrite};
use std::io::{Read, Seek, Write};

/// A structure read field by field.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Structure {
    /// `size`, 10 bits: the structure's size in 32-bit words.
    pub size: u16,
    /// `rcount`, 10 bits.
    pub rcount: u16,
    pub members: Vec<Variable>,
    /// The object's annotations.
    pub annotations: Vec<Variable>,
}

impl Structure {
    /// The structure from the reader's position, in the PC layout.
    pub(super) fn read<R: Read + Seek>(
        reader: &mut R,
        annotations: Annotations,
        place: Place<'_, '_>,
    ) -> BinResult<Self> {
        let word = u32::read_le(reader)?;
        let pointer_at = position(reader)?;
        let members = u32::read_le(reader)?;
        let count: usize = bit_field(word, 10, 12);
        let here = position(reader)?;
        let expected = if count == 0 { 0 } else { here };
        expect_at(
            "a structure's members",
            pointer_at,
            members.into(),
            expected,
        )?;
        let members = Variable::read_list(reader, place, count)?;
        Ok(Self {
            size: bit_field(word, 0, 10),
            rcount: bit_field(word, 22, 10),
            members,
            annotations: annotations.read(reader, place)?,
        })
    }

    /// Writes the structure; the offset its object's annotations are written at, 0 for none.
    pub(super) fn write<W: Write + Seek>(
        &self,
        writer: &mut W,
        out: Out,
        pool: &mut Builder,
    ) -> BinResult<u64> {
        let here = position(writer)?;
        let count: u16 = count_at(writer, self.members.len(), "a structure's member_num")?;
        let word = pack_bits(&[
            Bits {
                name: "a structure's size",
                value: self.size.into(),
                width: 10,
            },
            Bits {
                name: "a structure's member_num",
                value: count.into(),
                width: 12,
            },
            Bits {
                name: "a structure's rcount",
                value: self.rcount.into(),
                width: 10,
            },
        ])
        .map_err(|error| refused(here, error))?;
        word.write_le(writer)?;
        let members = if self.members.is_empty() {
            0
        } else {
            u32::try_from(here + 8).map_err(|_| refused(here, FAR))?
        };
        members.write_le(writer)?;
        Variable::write_list(&self.members, writer, out, pool)?;
        let at = if self.annotations.is_empty() {
            0
        } else {
            position(writer)?
        };
        Variable::write_list(&self.annotations, writer, out, pool)?;
        Ok(at)
    }
}

/// The refusal of a file offset past 32 bits in the PC layout.
const FAR: Error = Error::Invalid {
    what: "a file offset",
    why: "it does not fit the PC layout's 32 bits",
};
