//! A technique's passes (`nDraw::PASS`, `nDrawShader.h`), read from and written back into the
//! bytes its object is kept as.
//!
//! In the PC layout a technique holds, after its `nDraw::OBJECT`, a word whose low 16 bits are
//! its pass count, then that many 40-byte PASS records: the stage functions' handles
//! `vs_handle`, `ps_handle`, `gs_handle`, `hs_handle`, `ds_handle` and `cs_handle` (0 for a
//! stage the pass lacks), a word of `blend:10`, `rasterizer:10` and `depthstencil:12`, and three
//! words kept as they are. The PS4 layout's technique is not read here.

use super::{Kept, Object, ObjectBody, TECHNIQUE};
use crate::{Error, Layout};
use binrw::{BinRead, BinWrite, binrw};
use std::io::Cursor;

/// The refusal of an object that is not a technique kept as bytes in the PC layout.
pub const NOT_A_TECHNIQUE: Error = Error::Invalid {
    what: "an object",
    why: "it is not a technique kept as bytes in the PC layout",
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

/// `nDraw::PASS` in the PC layout.
#[binrw]
#[brw(little)]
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
    /// The record's last three words, kept as they are.
    pub rest: [u32; 3],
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
    /// The technique's passes, in order. Refused for another kind or layout, and where the
    /// passes run past the object's bytes.
    pub fn passes(&self) -> Result<Vec<Pass>, Error> {
        let (kept, count) = kept_technique(self)?;
        let mut reader = Cursor::new(&kept.bytes[PASSES..PASSES + count * PASS_WIDTH]);
        (0..count)
            .map(|_| Pass::read(&mut reader).map_err(|_| PASSES_PAST_THE_OBJECT))
            .collect()
    }

    /// Writes `passes` back into the technique's bytes, each in its place. Refused for another
    /// kind or layout, and for another count than the technique holds.
    pub fn set_passes(&mut self, passes: &[Pass]) -> Result<(), Error> {
        let (_, count) = kept_technique(self)?;
        if passes.len() != count {
            return Err(PASS_COUNT);
        }
        let mut bytes = Cursor::new(Vec::with_capacity(count * PASS_WIDTH));
        for pass in passes {
            pass.write(&mut bytes).map_err(|error| Error::Binary {
                at: None,
                why: error.to_string(),
            })?;
        }
        let ObjectBody::Kept(kept) = &mut self.body else {
            return Err(NOT_A_TECHNIQUE);
        };
        kept.bytes[PASSES..PASSES + count * PASS_WIDTH].copy_from_slice(bytes.get_ref());
        Ok(())
    }
}
