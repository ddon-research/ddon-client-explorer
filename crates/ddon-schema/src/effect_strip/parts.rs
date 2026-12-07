//! rEffectStrip's parameter buffer: a `PARTS_PARAM` per part, after a table of their offsets.
//!
//! The strip's readers in the PC client (`0x15BDC10`, `0x15BDB90`, `0x15BD260` and the
//! joint-blended `0x15BAF80`, `0x15BBC90`) find part `n` at the buffer's word `n`, an offset
//! from the buffer's start. A part holds its vertex count, a word no reader reads, its
//! `VERTEX_PARAM`s (32 bytes each) and then its `INDEX_PARAM`s (8 bytes each), which follow the
//! vertices directly (`0x15BD260` reads entry `i` at `8 + 32 * count + 8 * i`). The
//! vertex count is the only count a part holds, so a part's index entries are the bytes from
//! its vertices' end to the next part's offset, or to the buffer's end for the last part.
//!
//! The writer lays the parts out in order after the table and computes the offsets and the
//! vertex counts. A table whose first offset is not the table's end, an offset before the one
//! before it or past the buffer, a part too short for its vertices and index bytes that are
//! not whole entries are refused on read.

use crate::Error;
use crate::core::model;
use crate::core::{FieldTable, FieldType, ReadContext, at, count, position, refused};
use crate::tbl2::types::{Array, F32};
use binrw::{BinRead, BinResult, BinWrite, Endian, VecArgs, binrw};
use std::io::{Read, Seek, Write};

/// A `VERTEX_PARAM`'s width.
const VERTEX_WIDTH: usize = 32;
/// An `INDEX_PARAM`'s width.
const INDEX_WIDTH: usize = 8;
/// The words a part holds before its vertices.
const PART_HEAD: usize = 8;

/// `rEffectStrip::VERTEX_PARAM`: a vertex of a part, 32 bytes.
#[derive(FieldTable)]
#[field_table(record = "rEffectStrip::VERTEX_PARAM")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VertexParam {
    /// The position, which the readers scale by the strip's scale.
    #[field(name = "position", kind = "f32[3]", member_offset = 0)]
    pub position: Array<F32, 3>,
    /// The joints the vertex blends over, each an index into the model's joint map
    /// (`0x15B9330`).
    #[field(name = "joints", kind = "u8[4]", member_offset = 12)]
    #[serde(with = "crate::small_ints::four")]
    pub joints: [u8; 4],
    /// The normal.
    #[field(name = "normal", kind = "f32[3]", member_offset = 16)]
    pub normal: Array<F32, 3>,
    /// Each joint's weight, `n / 255`; the blend (`0x15B9330`) reads the second, third and
    /// fourth and not the first.
    #[field(name = "weights", kind = "u8[4]", member_offset = 28)]
    #[serde(with = "crate::small_ints::four")]
    pub weights: [u8; 4],
}

/// `rEffectStrip::INDEX_PARAM`: a triangle of a part's vertices, 8 bytes.
#[derive(FieldTable)]
#[field_table(record = "rEffectStrip::INDEX_PARAM")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndexParam {
    /// The three vertices' indices in the part (`0x15BD260`, `0x15BAF80`).
    #[field(name = "vertices", kind = "u16[3]", member_offset = 0)]
    pub vertices: [u16; 3],
    /// The half-word no reader reads, kept as the file holds it.
    #[field(name = "word_6", member_offset = 6)]
    pub word_6: u16,
}

/// `rEffectStrip::PARTS_PARAM`: a part's vertices and triangles.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct PartParam {
    /// The word after the vertex count, which no reader reads, kept as the file holds it: 0 in
    /// all 144 efs files of the client (72 loose, 72 archive entries), each of one part.
    pub word_4: u32,
    /// The part's vertices; the writer computes their count.
    pub vertices: Vec<VertexParam>,
    /// The part's triangles, after its vertices.
    pub indices: Vec<IndexParam>,
}

impl PartParam {
    /// The part's width in the buffer.
    fn width(&self) -> usize {
        PART_HEAD + VERTEX_WIDTH * self.vertices.len() + INDEX_WIDTH * self.indices.len()
    }
}

/// `mpParamBuff`: the parts, in the order of their offsets.
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
#[serde(transparent)]
pub struct Parts(pub Vec<PartParam>);

impl Parts {
    /// The buffer's width: the offset table and every part, `ParamBuffSize`.
    pub fn size(&self) -> Result<u32, Error> {
        let width = self
            .0
            .iter()
            .try_fold(4 * self.0.len(), |sum, part| sum.checked_add(part.width()));
        count(width.unwrap_or(usize::MAX), "ParamBuffSize")
    }
}

/// What the parts' read takes from the header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartsArgs {
    /// `PartsNum`.
    pub parts_num: u32,
    /// `ParamBuffSize`.
    pub buff_size: u32,
}

/// A width the buffer's offsets compare with, as a `u64`.
fn wide(width: usize) -> u64 {
    u64::try_from(width).unwrap_or(u64::MAX)
}

impl BinRead for Parts {
    type Args<'a> = PartsArgs;

    fn read_options<R: Read + Seek>(
        reader: &mut R,
        endian: Endian,
        PartsArgs {
            parts_num,
            buff_size,
        }: PartsArgs,
    ) -> BinResult<Self> {
        let start = position(reader)?;
        let size = u64::from(buff_size);
        let table = 4 * u64::from(parts_num);
        if table > size {
            return Err(refused(
                start,
                Error::Truncated {
                    what: "the parts' offsets",
                    at: at(start),
                },
            ));
        }
        let parts = usize::try_from(parts_num)
            .map_err(|_| refused(start, Error::Overflow { what: "PartsNum" }))?;
        let offsets: Vec<u32> = Vec::read_options(
            reader,
            endian,
            VecArgs {
                count: parts,
                inner: (),
            },
        )?;
        let mut read = Vec::with_capacity(parts);
        let mut expected = table;
        for (n, offset) in offsets.iter().enumerate() {
            let offset = u64::from(*offset);
            let entry = start + 4 * wide(n);
            if n == 0 && offset != table {
                return Err(refused(
                    entry,
                    Error::Unexpected {
                        what: "the first part's offset",
                        at: at(entry),
                        found: offset,
                        expected: table,
                    },
                ));
            }
            let end = offsets.get(n + 1).map_or(size, |next| u64::from(*next));
            if offset != expected || end < offset || end > size {
                return Err(refused(
                    entry,
                    Error::Invalid {
                        what: "a part's offset",
                        why: "it is not the end of the part before it, or the next offset lies \
                              before it or past the buffer",
                    },
                ));
            }
            read.push(read_part(reader, endian, start + offset, end - offset)?);
            expected = end;
        }
        Ok(Self(read))
    }
}

/// The part at `pos`, `width` bytes up to the next part or the buffer's end.
fn read_part<R: Read + Seek>(
    reader: &mut R,
    endian: Endian,
    pos: u64,
    width: u64,
) -> BinResult<PartParam> {
    let vertex_count = u32::read_options(reader, endian, ())?;
    let word_4 = u32::read_options(reader, endian, ())?;
    let vertices_end = wide(PART_HEAD) + wide(VERTEX_WIDTH) * u64::from(vertex_count);
    if width < vertices_end {
        return Err(refused(
            pos,
            Error::Truncated {
                what: "a part's vertices",
                at: at(pos + wide(PART_HEAD)),
            },
        ));
    }
    let rest = width - vertices_end;
    if !rest.is_multiple_of(wide(INDEX_WIDTH)) {
        return Err(refused(
            pos,
            Error::Invalid {
                what: "a part's triangles",
                why: "the bytes after its vertices are not whole 8-byte entries",
            },
        ));
    }
    let length =
        |n: u64| usize::try_from(n).map_err(|_| refused(pos, Error::Overflow { what: "a part" }));
    let vertices = Vec::read_options(
        reader,
        endian,
        VecArgs {
            count: length(vertex_count.into())?,
            inner: (),
        },
    )?;
    let indices = Vec::read_options(
        reader,
        endian,
        VecArgs {
            count: length(rest / wide(INDEX_WIDTH))?,
            inner: (),
        },
    )?;
    Ok(PartParam {
        word_4,
        vertices,
        indices,
    })
}

impl BinWrite for Parts {
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        (): (),
    ) -> BinResult<()> {
        let pos = position(writer)?;
        let fail = |error: Error| refused(pos, error);
        let mut offset = 4 * self.0.len();
        for part in &self.0 {
            count::<u32>(offset, "a part's offset")
                .map_err(fail)?
                .write_options(writer, endian, ())?;
            offset = offset.checked_add(part.width()).ok_or_else(|| {
                fail(Error::Overflow {
                    what: "a part's offset",
                })
            })?;
        }
        for part in &self.0 {
            count::<u32>(part.vertices.len(), "a part's vertex count")
                .map_err(fail)?
                .write_options(writer, endian, ())?;
            part.word_4.write_options(writer, endian, ())?;
            part.vertices.write_options(writer, endian, ())?;
            part.indices.write_options(writer, endian, ())?;
        }
        Ok(())
    }
}

impl FieldType for Parts {
    fn kind(_: ReadContext) -> &'static str {
        "u32[PartsNum], PARTS_PARAM[PartsNum]"
    }

    fn width(_: ReadContext) -> Option<usize> {
        None
    }
}
