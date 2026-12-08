//! The records the effect file reads field by field: an input layout's elements
//! (`nDraw::INPUT_ELEMENT`) and a constant buffer's variables (`nDraw::VARIABLE`) with their
//! annotations and initial values.

use super::pool::{Builder, Pool, PoolIndex};
use super::{count_at, expect_at, seek};
use crate::core::model;
use crate::core::{
    Align, Bits, Ps4Zeros, ReadContext, Word, at, bit_field, pack_bits, position, refused,
};
use crate::{Error, Text, wide};
use binrw::{BinRead, BinResult, BinWrite, binrw};
use std::io::{Read, Seek, Write};

/// Where a record is read: the layout and the string pool its names are in.
#[derive(Clone, Copy)]
pub(super) struct Place<'p, 'a> {
    pub(super) ctx: ReadContext,
    pub(super) pool: &'p Pool<'a>,
    pub(super) index: &'p PoolIndex<'a>,
    /// The value of the word after an object's `hash` in the PS4 layout.
    pub(super) fill: u32,
}

impl Place<'_, '_> {
    /// The text of the name at pool offset `offset`, which the file holds at `at_field`.
    pub(super) fn name(
        &self,
        offset: u64,
        at_field: u64,
        what: &'static str,
    ) -> BinResult<Option<Text>> {
        self.pool
            .name(self.index, offset, at(at_field), what)
            .map_err(|error| refused(at_field, error))
    }
}

/// How a record is written.
#[derive(Clone, Copy)]
pub(super) struct Out {
    pub(super) ctx: ReadContext,
    /// The value of the word after an object's `hash` in the PS4 layout.
    pub(super) fill: u32,
}

/// The offset `name` is written as, refused at the stream's position.
fn name_offset<W: Seek>(
    writer: &mut W,
    pool: &mut Builder,
    name: Option<&Text>,
    what: &'static str,
) -> BinResult<Word> {
    let here = position(writer)?;
    pool.offset(name, what)
        .map(Word)
        .map_err(|error| refused(here, error))
}

/// An input layout: the vertex stride and its elements.
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputLayout {
    /// `stride`: a vertex's size in bytes.
    pub stride: u16,
    pub elements: Vec<InputElement>,
}

/// `nDraw::INPUT_ELEMENT`: a vertex attribute's semantic and where and how it is stored.
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputElement {
    /// `sname`: the semantic (`Position`, `Normal`, `TexCoord`…).
    pub sname: Option<Text>,
    /// `sindex`, 6 bits: the semantic's index.
    pub sindex: u8,
    /// `format`, 5 bits: an `nDraw::INPUT_ELEMENT_FORMAT` (`IEF_F32` 1 … `IEF_COLOR4N` 14).
    pub format: u8,
    /// `count`, 7 bits: the number of components.
    pub count: u8,
    /// `start`, 4 bits: the first component.
    pub start: u8,
    /// `offset`, 9 bits: the byte offset in the vertex.
    pub offset: u16,
    /// `instance`, 1 bit: whether the element is per instance.
    pub instance: bool,
}

/// A constant buffer: its variables and the initial values of its words.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ConstantBuffer {
    /// The word after the size and count, which identifies the buffer.
    pub id: u32,
    pub variables: Vec<Variable>,
    /// The buffer's initial contents, one 32-bit word each: its size is their count.
    pub initial_values: Vec<u32>,
}

/// `nDraw::VARIABLE`.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Variable {
    pub name: Option<Text>,
    /// `attr`, 19 bits.
    pub attr: u32,
    /// `ctype`, 3 bits: an `nDraw::CLASS_TYPE` (scalar 2, vector 3, matrix 4, struct 5…).
    pub ctype: u8,
    /// `size`, 10 bits: the variable's size in 32-bit words.
    pub size: u16,
    /// The union after the first word: `dtype:4`, `col_num:4`, `row_num:4`, `reserved:8`,
    /// `element_num:12` for a value; `hstruct:12` for a structure; `otype:4` and `ttype:4`
    /// from bit 12 for an object.
    pub type_info: u32,
    pub sname: Option<Text>,
    /// `sindex`, 8 bits.
    pub sindex: u8,
    /// `offset`, 10 bits: the variable's offset in its buffer, in 32-bit words.
    pub offset: u16,
    /// `svalue`, 6 bits.
    pub svalue: u8,
    pub annotations: Vec<Variable>,
    /// `pinitvalues`: `size` words, `None` where the pointer is 0. A string's word is a string
    /// pool offset, a pointer wide.
    pub initial_values: Option<Vec<u32>>,
}

impl InputElement {
    /// The element's word of bit fields, refused where a value does not fit its width.
    pub fn bits(&self) -> Result<u32, Error> {
        pack_bits(&[
            Bits {
                name: "sindex",
                value: self.sindex.into(),
                width: 6,
            },
            Bits {
                name: "format",
                value: self.format.into(),
                width: 5,
            },
            Bits {
                name: "count",
                value: self.count.into(),
                width: 7,
            },
            Bits {
                name: "start",
                value: self.start.into(),
                width: 4,
            },
            Bits {
                name: "offset",
                value: self.offset.into(),
                width: 9,
            },
            Bits {
                name: "instance",
                value: self.instance.into(),
                width: 1,
            },
        ])
    }

    /// The element of `sname` with the fields of `word`.
    pub fn from_bits(sname: Option<Text>, word: u32) -> Self {
        Self {
            sname,
            sindex: bit_field(word, 0, 6),
            format: bit_field(word, 6, 5),
            count: bit_field(word, 11, 7),
            start: bit_field(word, 18, 4),
            offset: bit_field(word, 22, 9),
            instance: bit_field::<u8>(word, 31, 1) != 0,
        }
    }
}

/// An input layout's head: `element_num`, `stride`, and the pointer the load fills.
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
struct LayoutHead {
    element_num: u16,
    stride: u16,
    #[brw(args_raw = ctx)]
    padding: Ps4Zeros<4>,
    #[brw(args_raw = ctx)]
    elements: Word,
}

/// `nDraw::INPUT_ELEMENT` as the file holds it.
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
struct ElementRecord {
    #[brw(args_raw = ctx)]
    sname: Word,
    /// `sindex:6`, `format:5`, `count:7`, `start:4`, `offset:9`, `instance:1`.
    bits: u32,
    #[brw(args_raw = ctx)]
    padding: Ps4Zeros<4>,
}

impl InputLayout {
    pub(super) fn read<R: Read + Seek>(reader: &mut R, place: Place<'_, '_>) -> BinResult<Self> {
        let ctx = place.ctx;
        let head = LayoutHead::read_le_args(reader, ctx)?;
        let pointer_at = position(reader)? - wide(ctx.pointer_width());
        expect_at("an input layout's elements", pointer_at, head.elements.0, 0)?;
        let mut elements = Vec::new();
        for _ in 0..head.element_num {
            let element_at = position(reader)?;
            let record = ElementRecord::read_le_args(reader, ctx)?;
            let sname = place.name(record.sname.0, element_at, "an element's sname")?;
            elements.push(InputElement::from_bits(sname, record.bits));
        }
        Ok(Self {
            stride: head.stride,
            elements,
        })
    }

    pub(super) fn write<W: Write + Seek>(
        &self,
        writer: &mut W,
        out: Out,
        pool: &mut Builder,
    ) -> BinResult<()> {
        LayoutHead {
            element_num: count_at(writer, self.elements.len(), "element_num")?,
            stride: self.stride,
            padding: Ps4Zeros,
            elements: Word(0),
        }
        .write_le_args(writer, out.ctx)?;
        for element in &self.elements {
            let here = position(writer)?;
            ElementRecord {
                sname: name_offset(writer, pool, element.sname.as_ref(), "an element's sname")?,
                bits: element.bits().map_err(|error| refused(here, error))?,
                padding: Ps4Zeros,
            }
            .write_le_args(writer, out.ctx)?;
        }
        Ok(())
    }
}

/// A constant buffer's head: its size in words, its variable count, its id, and the pointers
/// to its variables and its initial values.
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
struct BufferHead {
    size: u16,
    variable_num: u16,
    id: u32,
    #[brw(args_raw = ctx)]
    variables: Word,
    #[brw(args_raw = ctx)]
    initial_values: Word,
}

impl ConstantBuffer {
    pub(super) fn read<R: Read + Seek>(reader: &mut R, place: Place<'_, '_>) -> BinResult<Self> {
        let ctx = place.ctx;
        let head_at = position(reader)?;
        let head = BufferHead::read_le_args(reader, ctx)?;
        let start = position(reader)?;
        let variables_at = head_at + 8;
        let values_at = variables_at + wide(ctx.pointer_width());
        let expected = if head.variable_num == 0 { 0 } else { start };
        expect_at(
            "a constant buffer's variables",
            variables_at,
            head.variables.0,
            expected,
        )?;
        let variables = Variable::read_list(reader, place, head.variable_num.into())?;
        let aligned = position(reader)?.next_multiple_of(16);
        expect_at(
            "a constant buffer's initial values",
            values_at,
            head.initial_values.0,
            aligned,
        )?;
        Align::<16>::read_le(reader)?;
        let initial_values = words(reader, head.size.into())?;
        Ok(Self {
            id: head.id,
            variables,
            initial_values,
        })
    }

    pub(super) fn write<W: Write + Seek>(
        &self,
        writer: &mut W,
        out: Out,
        pool: &mut Builder,
    ) -> BinResult<()> {
        let ctx = out.ctx;
        let width = wide(ctx.pointer_width());
        let head_at = position(writer)?;
        let variable_num: u16 = count_at(
            writer,
            self.variables.len(),
            "a constant buffer's variable count",
        )?;
        let start = head_at + 8 + 2 * width;
        BufferHead {
            size: count_at(
                writer,
                self.initial_values.len(),
                "a constant buffer's size",
            )?,
            variable_num,
            id: self.id,
            variables: Word(if variable_num == 0 { 0 } else { start }),
            initial_values: Word(0),
        }
        .write_le_args(writer, ctx)?;
        Variable::write_list(&self.variables, writer, out, pool)?;
        Align::<16>.write_le(writer)?;
        let aligned = position(writer)?;
        seek(writer, head_at + 8 + width)?;
        Word(aligned).write_le_args(writer, ctx)?;
        seek(writer, aligned)?;
        for value in &self.initial_values {
            value.write_le(writer)?;
        }
        Ok(())
    }
}

/// `count` 32-bit words.
fn words<R: Read + Seek>(reader: &mut R, count: usize) -> BinResult<Vec<u32>> {
    let mut words = Vec::new();
    for _ in 0..count {
        words.push(u32::read_le(reader)?);
    }
    Ok(words)
}

/// `nDraw::VARIABLE` as the file holds it.
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
struct VariableRecord {
    #[brw(args_raw = ctx)]
    name: Word,
    /// `attr:19`, `ctype:3`, `size:10`.
    first: u32,
    type_info: u32,
    #[brw(args_raw = ctx)]
    sname: Word,
    /// `sindex:8`, `offset:10`, `svalue:6`, `annotation_num:8`.
    second: u32,
    #[brw(args_raw = ctx)]
    padding: Ps4Zeros<4>,
    #[brw(args_raw = ctx)]
    annotations: Word,
    #[brw(args_raw = ctx)]
    initial_values: Word,
}

/// A variable's record, with its pointers and where the file holds them.
struct Record {
    variable: Variable,
    annotation_num: u8,
    annotations_at: u64,
    annotations: u64,
    values_at: u64,
    values: u64,
}

impl Variable {
    /// `count` records, then each one's annotations and initial values in turn.
    pub(super) fn read_list<R: Read + Seek>(
        reader: &mut R,
        place: Place<'_, '_>,
        count: usize,
    ) -> BinResult<Vec<Self>> {
        let mut records = Vec::new();
        for _ in 0..count {
            records.push(Self::read_record(reader, place)?);
        }
        let mut variables = Vec::with_capacity(records.len());
        for mut record in records {
            let start = position(reader)?;
            let annotation_num = usize::from(record.annotation_num);
            let expected = if annotation_num == 0 { 0 } else { start };
            expect_at(
                "a variable's annotations",
                record.annotations_at,
                record.annotations,
                expected,
            )?;
            record.variable.annotations = Self::read_list(reader, place, annotation_num)?;
            if record.values != 0 {
                expect_at(
                    "a variable's initial values",
                    record.values_at,
                    record.values,
                    position(reader)?,
                )?;
                let size = usize::from(record.variable.size);
                record.variable.initial_values = Some(words(reader, size)?);
            }
            variables.push(record.variable);
        }
        Ok(variables)
    }

    fn read_record<R: Read + Seek>(reader: &mut R, place: Place<'_, '_>) -> BinResult<Record> {
        let width = wide(place.ctx.pointer_width());
        let record_at = position(reader)?;
        let record = VariableRecord::read_le_args(reader, place.ctx)?;
        let values_at = position(reader)? - width;
        let name = place.name(record.name.0, record_at, "a variable's name")?;
        let sname = place.name(record.sname.0, record_at + width + 8, "a variable's sname")?;
        Ok(Record {
            variable: Self {
                name,
                attr: bit_field(record.first, 0, 19),
                ctype: bit_field(record.first, 19, 3),
                size: bit_field(record.first, 22, 10),
                type_info: record.type_info,
                sname,
                sindex: bit_field(record.second, 0, 8),
                offset: bit_field(record.second, 8, 10),
                svalue: bit_field(record.second, 18, 6),
                annotations: Vec::new(),
                initial_values: None,
            },
            annotation_num: bit_field(record.second, 24, 8),
            annotations_at: values_at - width,
            annotations: record.annotations.0,
            values_at,
            values: record.initial_values.0,
        })
    }

    fn write_record<W: Write + Seek>(
        &self,
        writer: &mut W,
        out: Out,
        pool: &mut Builder,
    ) -> BinResult<()> {
        let here = position(writer)?;
        let annotation_num: u8 = count_at(
            writer,
            self.annotations.len(),
            "a variable's annotation_num",
        )?;
        let first = pack_bits(&[
            Bits {
                name: "a variable's attr",
                value: self.attr,
                width: 19,
            },
            Bits {
                name: "a variable's ctype",
                value: self.ctype.into(),
                width: 3,
            },
            Bits {
                name: "a variable's size",
                value: self.size.into(),
                width: 10,
            },
        ]);
        let second = pack_bits(&[
            Bits {
                name: "a variable's sindex",
                value: self.sindex.into(),
                width: 8,
            },
            Bits {
                name: "a variable's offset",
                value: self.offset.into(),
                width: 10,
            },
            Bits {
                name: "a variable's svalue",
                value: self.svalue.into(),
                width: 6,
            },
            Bits {
                name: "a variable's annotation_num",
                value: annotation_num.into(),
                width: 8,
            },
        ]);
        VariableRecord {
            name: name_offset(writer, pool, self.name.as_ref(), "a variable's name")?,
            first: first.map_err(|error| refused(here, error))?,
            type_info: self.type_info,
            sname: name_offset(writer, pool, self.sname.as_ref(), "a variable's sname")?,
            second: second.map_err(|error| refused(here, error))?,
            padding: Ps4Zeros,
            annotations: Word(0),
            initial_values: Word(0),
        }
        .write_le_args(writer, out.ctx)
    }

    pub(super) fn write_list<W: Write + Seek>(
        variables: &[Self],
        writer: &mut W,
        out: Out,
        pool: &mut Builder,
    ) -> BinResult<()> {
        let width = wide(out.ctx.pointer_width());
        let mut slots = Vec::with_capacity(variables.len());
        for variable in variables {
            variable.write_record(writer, out, pool)?;
            slots.push(position(writer)? - 2 * width);
        }
        for (variable, slot) in variables.iter().zip(slots) {
            let annotations = if variable.annotations.is_empty() {
                0
            } else {
                position(writer)?
            };
            Self::write_list(&variable.annotations, writer, out, pool)?;
            let values = match &variable.initial_values {
                None => 0,
                Some(values) => {
                    let values_at = position(writer)?;
                    if values.len() != usize::from(variable.size) {
                        return Err(refused(
                            values_at,
                            Error::Invalid {
                                what: "a variable's initial values",
                                why: "their count is not the variable's size",
                            },
                        ));
                    }
                    for value in values {
                        value.write_le(writer)?;
                    }
                    values_at
                }
            };
            let end = position(writer)?;
            seek(writer, slot)?;
            Word(annotations).write_le_args(writer, out.ctx)?;
            Word(values).write_le_args(writer, out.ctx)?;
            seek(writer, end)?;
        }
        Ok(())
    }
}
