//! A technique (`nDraw::TECHNIQUE` and `nDraw::PASS`, `nDrawShader.h`), read field by field in
//! the PC and PS4 layouts.
//!
//! After its `nDraw::OBJECT`, a technique holds a word of `pass_num:16`, `segmentation:1` and
//! `reserved2:15`, a word of padding in the PS4 layout, then `pass_num` PASS records (`40` bytes
//! PC, `48` bytes PS4): the stage functions' handles `vs_handle`, `ps_handle`, `gs_handle`,
//! `hs_handle`, `ds_handle` and `cs_handle` (0 for a stage the pass lacks), a word of `blend:10`,
//! `rasterizer:10` and `depthstencil:12`, a word of `technique:16` and `annotation_num:16`, then
//! `name`, a string pool offset, and `annotations`, a file offset (`rShader2::load`). Each pass's
//! annotations follow the passes, in the passes' order, then the object's own.
//!
//! A technique whose bytes do not read this way (including non-zero PS4 padding) is kept as
//! bytes; its passes are read from and written back into those bytes in the PC layout.

use super::flat::Annotations;
use super::pool::Builder;
use super::records::{Out, Place, Variable};
use super::{Kept, Object, ObjectBody, TECHNIQUE, expect_at, position, seek};
use crate::core::{Bits, Ps4Zeros, ReadContext, Word, bit_field, model, pack_bits, refused};
use crate::{Error, Layout, Text, wide};
use binrw::{BinRead, BinResult, BinWrite, binrw};
use std::io::{Cursor, Read, Seek, Write};

/// The refusal of an object that is not a technique read field by field or kept as bytes in
/// the PC layout.
pub const NOT_A_TECHNIQUE: Error = Error::Invalid {
    what: "an object",
    why: "it is not a technique read field by field or kept as bytes in the PC layout",
};

/// The refusal of a technique whose passes run past its object's bytes.
pub const PASSES_PAST_THE_OBJECT: Error = Error::Invalid {
    what: "a technique's passes",
    why: "they run past the bytes its object is kept as",
};

/// The refusal of passes written back at another count.
pub const PASS_COUNT: Error = Error::Invalid {
    what: "a technique's passes",
    why: "they are written back in place, as many as were read",
};

/// A PASS's width in the PC layout.
const PASS_WIDTH: usize = 40;
/// Where the passes start: after the pass count's word.
const PASSES: usize = 4;
/// The bytes of a PASS that [`Pass`] holds: the handles, the states and `technique`.
const PASS_HELD: usize = 30;

/// The stages and states of an `nDraw::PASS`.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pass {
    /// `vs_handle`: the vertex stage's function.
    pub vs_handle: u32,
    /// `ps_handle`: the pixel stage's function.
    pub ps_handle: u32,
    /// `gs_handle`: the geometry stage's function.
    pub gs_handle: u32,
    /// `hs_handle`: the hull stage's function.
    pub hs_handle: u32,
    /// `ds_handle`: the domain stage's function.
    pub ds_handle: u32,
    /// `cs_handle`: the compute stage's function.
    pub cs_handle: u32,
    /// `blend:10`, `rasterizer:10`, `depthstencil:12`.
    pub states: u32,
    /// `technique`, 16 bits.
    pub technique: u16,
}

/// Unpacked object-table indices of an `nDraw::PASS`'s render states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PassStateIndices {
    /// Blend state object index (`blend:10`).
    pub blend: u16,
    /// Rasterizer state object index (`rasterizer:10`).
    pub rasterizer: u16,
    /// Depth-stencil state object index (`depthstencil:12`).
    pub depth_stencil: u16,
}

impl Pass {
    /// The stage functions' handles in the order `sShader2::calcShaderID` takes them: vertex,
    /// hull, domain, geometry, pixel, compute.
    pub const fn stages(&self) -> [u32; 6] {
        [
            self.vs_handle,
            self.hs_handle,
            self.ds_handle,
            self.gs_handle,
            self.ps_handle,
            self.cs_handle,
        ]
    }

    /// Unpacks `self.states` into the object-table indices for blend, rasterizer, and
    /// depth-stencil states.
    pub const fn state_indices(&self) -> PassStateIndices {
        PassStateIndices {
            blend: (self.states & 0x3ff) as u16,
            rasterizer: ((self.states >> 10) & 0x3ff) as u16,
            depth_stencil: ((self.states >> 20) & 0xfff) as u16,
        }
    }
}

/// A technique read field by field.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Technique {
    /// `segmentation`, 1 bit.
    pub segmentation: bool,
    /// `reserved2`, 15 bits.
    pub reserved: u16,
    pub passes: Vec<TechniquePass>,
    /// The object's annotations.
    pub annotations: Vec<Variable>,
}

/// An `nDraw::PASS`: its stages and states, its name and its annotations.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct TechniquePass {
    pub pass: Pass,
    pub name: Option<Text>,
    pub annotations: Vec<Variable>,
}

/// `nDraw::PASS` as the file holds it (`0x28` bytes PC, `0x30` bytes PS4).
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
struct PassRecord {
    pass: Pass,
    annotation_num: u16,
    #[brw(args_raw = ctx)]
    name: Word,
    #[brw(args_raw = ctx)]
    annotations: Word,
}

impl Technique {
    /// The technique from the reader's position, in the PC or PS4 layout; `annotations` is the
    /// object's `annotation_num` and its offset.
    pub(super) fn read<R: Read + Seek>(
        reader: &mut R,
        annotations: Annotations,
        place: Place<'_, '_>,
    ) -> BinResult<Self> {
        let word = u32::read_le(reader)?;
        Ps4Zeros::<4>::read_le_args(reader, place.ctx)?;
        let width = wide(place.ctx.pointer_width());
        let mut records = Vec::new();
        for _ in 0..bit_field::<u16>(word, 0, 16) {
            let at = position(reader)?;
            records.push((at, PassRecord::read_le_args(reader, place.ctx)?));
        }
        let mut passes = Vec::with_capacity(records.len());
        for (at, record) in records {
            let count = usize::from(record.annotation_num);
            let here = position(reader)?;
            let expected = if count == 0 { 0 } else { here };
            expect_at(
                "a pass's annotations",
                at + 32 + width,
                record.annotations.0,
                expected,
            )?;
            let name = place.name(record.name.0, at + 32, "a pass's name")?;
            passes.push(TechniquePass {
                pass: record.pass,
                name,
                annotations: Variable::read_list(reader, place, count)?,
            });
        }
        Ok(Self {
            segmentation: bit_field::<u8>(word, 16, 1) != 0,
            reserved: bit_field(word, 17, 15),
            passes,
            annotations: annotations.read(reader, place)?,
        })
    }

    /// Writes the technique; the offset its object's annotations are written at, 0 for none.
    pub(super) fn write<W: Write + Seek>(
        &self,
        writer: &mut W,
        out: Out,
        pool: &mut Builder,
    ) -> BinResult<u64> {
        let here = position(writer)?;
        let count: u16 = super::count_at(writer, self.passes.len(), "a technique's pass_num")?;
        let word = pack_bits(&[
            Bits {
                name: "a technique's pass_num",
                value: count.into(),
                width: 16,
            },
            Bits {
                name: "a technique's segmentation",
                value: self.segmentation.into(),
                width: 1,
            },
            Bits {
                name: "a technique's reserved2",
                value: self.reserved.into(),
                width: 15,
            },
        ])
        .map_err(|error| refused(here, error))?;
        word.write_le(writer)?;
        Ps4Zeros::<4>.write_le_args(writer, out.ctx)?;
        let width = wide(out.ctx.pointer_width());
        let mut slots = Vec::with_capacity(self.passes.len());
        for pass in &self.passes {
            let at = position(writer)?;
            let name = pool
                .offset(pass.name.as_ref(), "a pass's name")
                .map_err(|error| refused(at, error))?;
            PassRecord {
                pass: pass.pass,
                annotation_num: super::count_at(
                    writer,
                    pass.annotations.len(),
                    "a pass's annotation_num",
                )?,
                name: Word(name),
                annotations: Word(0),
            }
            .write_le_args(writer, out.ctx)?;
            slots.push(at + 32 + width);
        }
        for (pass, slot) in self.passes.iter().zip(slots) {
            let annotations = if pass.annotations.is_empty() {
                0
            } else {
                position(writer)?
            };
            Variable::write_list(&pass.annotations, writer, out, pool)?;
            if annotations != 0 {
                let end = position(writer)?;
                seek(writer, slot)?;
                Word(annotations).write_le_args(writer, out.ctx)?;
                seek(writer, end)?;
            }
        }
        let at = if self.annotations.is_empty() {
            0
        } else {
            position(writer)?
        };
        Variable::write_list(&self.annotations, writer, out, pool)?;
        Ok(at)
    }
}

/// The technique kept as `object`'s bytes in the PC layout, with its pass count.
fn kept_technique(object: &Object) -> Result<(&Kept, usize), Error> {
    let kept = match &object.body {
        ObjectBody::Kept(kept) if object.kind == TECHNIQUE && kept.layout == Layout::Pc => kept,
        _ => return Err(NOT_A_TECHNIQUE),
    };
    let word = kept.bytes.get(..PASSES).ok_or(PASSES_PAST_THE_OBJECT)?;
    let count = usize::from(u16::from_le_bytes([word[0], word[1]]));
    if PASSES + count * PASS_WIDTH > kept.bytes.len() {
        return Err(PASSES_PAST_THE_OBJECT);
    }
    Ok((kept, count))
}

impl Object {
    /// The technique's passes, in order. Refused for another kind, a technique kept as bytes
    /// in the PS4 layout, and where the passes run past the object's bytes.
    pub fn passes(&self) -> Result<Vec<Pass>, Error> {
        if let ObjectBody::Technique(technique) = &self.body {
            return Ok(technique.passes.iter().map(|pass| pass.pass).collect());
        }
        let (kept, count) = kept_technique(self)?;
        (0..count)
            .map(|index| {
                let at = PASSES + index * PASS_WIDTH;
                Pass::read(&mut Cursor::new(&kept.bytes[at..at + PASS_HELD]))
                    .map_err(|_| PASSES_PAST_THE_OBJECT)
            })
            .collect()
    }

    /// Writes `passes` back into the technique, each in its place. Refused for another kind or
    /// a technique kept as bytes in the PS4 layout, and for another count than it holds.
    pub fn set_passes(&mut self, passes: &[Pass]) -> Result<(), Error> {
        if let ObjectBody::Technique(technique) = &mut self.body {
            if passes.len() != technique.passes.len() {
                return Err(PASS_COUNT);
            }
            for (held, pass) in technique.passes.iter_mut().zip(passes) {
                held.pass = *pass;
            }
            return Ok(());
        }
        let (_, count) = kept_technique(self)?;
        if passes.len() != count {
            return Err(PASS_COUNT);
        }
        let ObjectBody::Kept(kept) = &mut self.body else {
            return Err(NOT_A_TECHNIQUE);
        };
        for (index, pass) in passes.iter().enumerate() {
            let mut bytes = Cursor::new(Vec::with_capacity(PASS_HELD));
            pass.write(&mut bytes).map_err(|error| Error::Binary {
                at: None,
                why: error.to_string(),
            })?;
            let at = PASSES + index * PASS_WIDTH;
            kept.bytes[at..at + PASS_HELD].copy_from_slice(bytes.get_ref());
        }
        Ok(())
    }
}
