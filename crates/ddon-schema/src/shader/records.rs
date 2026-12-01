//! The records the effect file reads field by field: an input layout's elements
//! (`nDraw::INPUT_ELEMENT`) and a constant buffer's variables (`nDraw::VARIABLE`) with their
//! annotations and initial values.

use super::pool::{Builder, Pool, PoolIndex};
use crate::stream::{Reader, Writer, bits, narrow, pack};
use crate::{Error, Layout, Text, expect, wide};
use serde::{Deserialize, Serialize};

/// Where a record is read: the layout and the string pool its names are in.
#[derive(Clone, Copy)]
pub(super) struct Place<'p, 'a> {
    pub(super) layout: Layout,
    pub(super) pool: &'p Pool<'a>,
    pub(super) index: &'p PoolIndex<'a>,
    /// The value of the word after an object's `hash` in the PS4 layout.
    pub(super) fill: u32,
}

/// How a record is written.
#[derive(Clone, Copy)]
pub(super) struct Out {
    pub(super) layout: Layout,
    /// The value of the word after an object's `hash` in the PS4 layout.
    pub(super) fill: u32,
}

/// The word after an object's `hash` in the PS4 layout, which must hold the file's `fill`.
pub(super) fn read_padding(
    reader: &mut Reader<'_>,
    fill: u32,
    what: &'static str,
) -> Result<(), Error> {
    let at = reader.at();
    let word = reader.u32(what)?;
    expect(what, at, word.into(), fill.into())
}

/// An input layout: the vertex stride and its elements.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputLayout {
    /// `stride`: a vertex's size in bytes.
    pub stride: u16,
    pub elements: Vec<InputElement>,
}

/// `nDraw::INPUT_ELEMENT`: a vertex attribute's semantic and where and how it is stored.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConstantBuffer {
    /// The word after the size and count, which identifies the buffer.
    pub id: u32,
    pub variables: Vec<Variable>,
    /// The buffer's initial contents, one 32-bit word each: its size is their count.
    pub initial_values: Vec<u32>,
}

/// `nDraw::VARIABLE`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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
        Ok(pack(self.sindex.into(), 0, 6, "sindex")?
            | pack(self.format.into(), 6, 5, "format")?
            | pack(self.count.into(), 11, 7, "count")?
            | pack(self.start.into(), 18, 4, "start")?
            | pack(self.offset.into(), 22, 9, "offset")?
            | pack(self.instance.into(), 31, 1, "instance")?)
    }

    /// The element of `sname` with the fields of `word`.
    pub fn from_bits(sname: Option<Text>, word: u32) -> Self {
        Self {
            sname,
            sindex: narrow(bits(word, 0, 6)),
            format: narrow(bits(word, 6, 5)),
            count: narrow(bits(word, 11, 7)),
            start: narrow(bits(word, 18, 4)),
            offset: narrow(bits(word, 22, 9)),
            instance: bits(word, 31, 1) != 0,
        }
    }
}

impl InputLayout {
    pub(super) fn read(reader: &mut Reader<'_>, place: Place<'_, '_>) -> Result<Self, Error> {
        let count = reader.u16("element_num")?;
        let stride = reader.u16("stride")?;
        if place.layout == Layout::Ps4 {
            reader.zeros(4, "an input layout's padding")?;
        }
        let at = reader.at();
        let pointer = reader.word(place.layout, "an input layout's elements")?;
        expect("an input layout's elements", at, pointer, 0)?;
        let mut elements = Vec::with_capacity(usize::from(count));
        for _ in 0..count {
            let sname = place
                .pool
                .name(reader, place.layout, place.index, "an element's sname")?;
            let word = reader.u32("an element's bit fields")?;
            if place.layout == Layout::Ps4 {
                reader.zeros(4, "an element's padding")?;
            }
            elements.push(InputElement::from_bits(sname, word));
        }
        Ok(Self { stride, elements })
    }

    pub(super) fn write(
        &self,
        writer: &mut Writer,
        out: Out,
        pool: &mut Builder,
    ) -> Result<(), Error> {
        let count: u16 = crate::core::count(self.elements.len(), "element_num")?;
        writer.u16(count);
        writer.u16(self.stride);
        if out.layout == Layout::Ps4 {
            writer.zeros(4);
        }
        writer.word(0, out.layout, "an input layout's elements")?;
        for element in &self.elements {
            pool.write_name(
                writer,
                element.sname.as_ref(),
                out.layout,
                "an element's sname",
            )?;
            writer.u32(element.bits()?);
            if out.layout == Layout::Ps4 {
                writer.zeros(4);
            }
        }
        Ok(())
    }
}

/// The alignment of a constant buffer's initial values from the file's start.
const INITIAL_VALUES_ALIGN: usize = 16;

impl ConstantBuffer {
    pub(super) fn read(reader: &mut Reader<'_>, place: Place<'_, '_>) -> Result<Self, Error> {
        let size = reader.u16("a constant buffer's size")?;
        let count = reader.u16("a constant buffer's variable count")?;
        let id = reader.u32("a constant buffer's id")?;
        let variables_at = reader.at();
        let variables = reader.word(place.layout, "a constant buffer's variables")?;
        let values_at = reader.at();
        let values = reader.word(place.layout, "a constant buffer's initial values")?;
        let start = wide(reader.at());
        expect(
            "a constant buffer's variables",
            variables_at,
            variables,
            if count == 0 { 0 } else { start },
        )?;
        let variables = Variable::read_list(reader, place, count.into())?;
        let aligned = reader.at().next_multiple_of(INITIAL_VALUES_ALIGN);
        expect(
            "a constant buffer's initial values",
            values_at,
            values,
            wide(aligned),
        )?;
        reader.zeros(
            aligned - reader.at(),
            "the padding before a constant buffer's initial values",
        )?;
        let initial_values = words(reader, size.into(), "a constant buffer's initial values")?;
        Ok(Self {
            id,
            variables,
            initial_values,
        })
    }

    pub(super) fn write(
        &self,
        writer: &mut Writer,
        out: Out,
        pool: &mut Builder,
    ) -> Result<(), Error> {
        let size: u16 = crate::core::count(self.initial_values.len(), "a constant buffer's size")?;
        let count: u16 =
            crate::core::count(self.variables.len(), "a constant buffer's variable count")?;
        writer.u16(size);
        writer.u16(count);
        writer.u32(self.id);
        let width = out.layout.pointer_width();
        let start = writer.bytes.len() + 2 * width;
        let variables = if count == 0 { 0 } else { wide(start) };
        writer.word(variables, out.layout, "a constant buffer's variables")?;
        let values_slot = writer.bytes.len();
        writer.zeros(width);
        Variable::write_list(&self.variables, writer, out, pool)?;
        let aligned = writer.bytes.len().next_multiple_of(INITIAL_VALUES_ALIGN);
        writer.zeros(aligned - writer.bytes.len());
        let mut slot = Writer::default();
        slot.word(
            wide(aligned),
            out.layout,
            "a constant buffer's initial values",
        )?;
        writer.bytes[values_slot..values_slot + width].copy_from_slice(&slot.bytes);
        for value in &self.initial_values {
            writer.u32(*value);
        }
        Ok(())
    }
}

/// `count` 32-bit words.
fn words(reader: &mut Reader<'_>, count: usize, what: &'static str) -> Result<Vec<u32>, Error> {
    let mut words = Vec::with_capacity(count.min(reader.remaining() / 4));
    for _ in 0..count {
        words.push(reader.u32(what)?);
    }
    Ok(words)
}

/// A variable's record, with its pointers as the file holds them.
struct Record {
    variable: Variable,
    annotation_num: u8,
    annotations_at: usize,
    annotations: u64,
    values_at: usize,
    values: u64,
}

impl Variable {
    /// `count` records, then each one's annotations and initial values in turn.
    fn read_list(
        reader: &mut Reader<'_>,
        place: Place<'_, '_>,
        count: usize,
    ) -> Result<Vec<Self>, Error> {
        let mut records = Vec::with_capacity(count.min(reader.remaining()));
        for _ in 0..count {
            records.push(Self::read_record(reader, place)?);
        }
        let mut variables = Vec::with_capacity(records.len());
        for mut record in records {
            let start = wide(reader.at());
            let annotation_num = usize::from(record.annotation_num);
            let expected = if annotation_num == 0 { 0 } else { start };
            expect(
                "a variable's annotations",
                record.annotations_at,
                record.annotations,
                expected,
            )?;
            record.variable.annotations = Self::read_list(reader, place, annotation_num)?;
            if record.values != 0 {
                expect(
                    "a variable's initial values",
                    record.values_at,
                    record.values,
                    wide(reader.at()),
                )?;
                let size = usize::from(record.variable.size);
                record.variable.initial_values =
                    Some(words(reader, size, "a variable's initial values")?);
            }
            variables.push(record.variable);
        }
        Ok(variables)
    }

    fn read_record(reader: &mut Reader<'_>, place: Place<'_, '_>) -> Result<Record, Error> {
        let name = place
            .pool
            .name(reader, place.layout, place.index, "a variable's name")?;
        let first = reader.u32("a variable's attr, ctype and size")?;
        let type_info = reader.u32("a variable's type")?;
        let sname = place
            .pool
            .name(reader, place.layout, place.index, "a variable's sname")?;
        let second = reader.u32("a variable's sindex, offset, svalue and annotation_num")?;
        if place.layout == Layout::Ps4 {
            reader.zeros(4, "a variable's padding")?;
        }
        let annotations_at = reader.at();
        let annotations = reader.word(place.layout, "a variable's annotations")?;
        let values_at = reader.at();
        let values = reader.word(place.layout, "a variable's initial values")?;
        Ok(Record {
            variable: Self {
                name,
                attr: bits(first, 0, 19),
                ctype: narrow(bits(first, 19, 3)),
                size: narrow(bits(first, 22, 10)),
                type_info,
                sname,
                sindex: narrow(bits(second, 0, 8)),
                offset: narrow(bits(second, 8, 10)),
                svalue: narrow(bits(second, 18, 6)),
                annotations: Vec::new(),
                initial_values: None,
            },
            annotation_num: narrow(bits(second, 24, 8)),
            annotations_at,
            annotations,
            values_at,
            values,
        })
    }

    fn write_list(
        variables: &[Self],
        writer: &mut Writer,
        out: Out,
        pool: &mut Builder,
    ) -> Result<(), Error> {
        let width = out.layout.pointer_width();
        let mut slots = Vec::with_capacity(variables.len());
        for variable in variables {
            pool.write_name(
                writer,
                variable.name.as_ref(),
                out.layout,
                "a variable's name",
            )?;
            writer.u32(
                pack(variable.attr, 0, 19, "a variable's attr")?
                    | pack(variable.ctype.into(), 19, 3, "a variable's ctype")?
                    | pack(variable.size.into(), 22, 10, "a variable's size")?,
            );
            writer.u32(variable.type_info);
            pool.write_name(
                writer,
                variable.sname.as_ref(),
                out.layout,
                "a variable's sname",
            )?;
            let annotation_num: u8 =
                crate::core::count(variable.annotations.len(), "a variable's annotation_num")?;
            writer.u32(
                u32::from(variable.sindex)
                    | pack(variable.offset.into(), 8, 10, "a variable's offset")?
                    | pack(variable.svalue.into(), 18, 6, "a variable's svalue")?
                    | (u32::from(annotation_num) << 24),
            );
            if out.layout == Layout::Ps4 {
                writer.zeros(4);
            }
            slots.push(writer.bytes.len());
            writer.zeros(2 * width);
        }
        for (variable, slot) in variables.iter().zip(slots) {
            let annotations = if variable.annotations.is_empty() {
                0
            } else {
                wide(writer.bytes.len())
            };
            Self::write_list(&variable.annotations, writer, out, pool)?;
            let values = match &variable.initial_values {
                None => 0,
                Some(values) => {
                    if values.len() != usize::from(variable.size) {
                        return Err(Error::Invalid {
                            what: "a variable's initial values",
                            why: "their count is not the variable's size",
                        });
                    }
                    let at = wide(writer.bytes.len());
                    for value in values {
                        writer.u32(*value);
                    }
                    at
                }
            };
            let mut pointers = Writer::default();
            pointers.word(annotations, out.layout, "a variable's annotations")?;
            pointers.word(values, out.layout, "a variable's initial values")?;
            writer.bytes[slot..slot + 2 * width].copy_from_slice(&pointers.bytes);
        }
        Ok(())
    }
}
