//! The sections after `rGUI::HEADER`, in the order the file holds them, and the reader and
//! writer that place them: each record section at the end of the one before it, followed by
//! zeros to the next multiple of 16; each byte section up to the next section the file has;
//! the last one ending the file. A section the file does not have has 0 for its offset.

use super::extend::{self, Extend};
use super::flow::{
    Action, Flow, FlowConditions, FlowFunction, FlowProcess, InputCondition, SwitchCondition,
    SwitchOperator, Variable,
};
use super::font_filters::{self, FontFilter};
use super::records::{
    Animation, InitParam, Instance, Key, ObjSequence, Object, Param, RawInitParam, RawParam,
    Sequence, Vertex,
};
use super::resources::{CameraSetting, GeneralResource, Linked, Texture};
use super::strings;
use super::values::{PoolBytes, Pools};
use crate::core::model;
use crate::{Error, Text, wide};
use binrw::{BinRead, BinWrite};
use std::io::Cursor;

/// `HEADER`'s offset slots: `startFlowIndex` at 0xa0, then 32 more `u32`s on the PC.
pub(crate) const SLOTS: usize = 0xa0;
/// The slots: `startFlowIndex`, the 30 sections' offsets, `instExeParamOffset` (a parameter's
/// index) and `vertexOffset`.
pub(crate) const SLOT_COUNT: usize = 33;
/// `HEADER::instExeParamOffset`'s slot.
pub(crate) const INST_EXE_PARAM: usize = 31;
/// `HEADER::size`'s offset.
const SIZE_AT: usize = 8;
/// `HEADER::fontFilterNum`'s offset.
const FONT_FILTER_NUM: usize = 0x78;
/// The sections' alignment.
const ALIGN: usize = 16;

/// A section of the file.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum SectionName {
    Animations,
    Sequences,
    Objects,
    ObjSequences,
    InitParams,
    Params,
    Instances,
    Flows,
    FlowProcesses,
    FlowInputs,
    FlowSwitches,
    FlowFunctions,
    Actions,
    InputConditions,
    SwitchOperators,
    SwitchConditions,
    Variables,
    Textures,
    Fonts,
    FontFilters,
    Messages,
    GuiResources,
    GeneralResources,
    CameraSettings,
    Keys,
    Values8,
    Values32,
    Values128,
    ExtendData,
    Strings,
    Vertices,
}

/// A section: its name, its offset's slot, and for a record section the offset of its count
/// in `HEADER`.
struct Spec {
    name: SectionName,
    slot: usize,
    count_at: Option<usize>,
}

const fn records(name: SectionName, slot: usize, count_at: usize) -> Spec {
    Spec {
        name,
        slot,
        count_at: Some(count_at),
    }
}

const fn bytes(name: SectionName, slot: usize) -> Spec {
    Spec {
        name,
        slot,
        count_at: None,
    }
}

/// The sections in the file's order, each with `HEADER`'s slot of its offset and of its count
/// (`rGUI.h`).
const ORDER: [Spec; 31] = {
    use SectionName as S;
    [
        records(S::Animations, 1, 0x28),
        records(S::Sequences, 2, 0x2c),
        records(S::Objects, 3, 0x30),
        records(S::ObjSequences, 4, 0x34),
        records(S::InitParams, 5, 0x38),
        records(S::Params, 6, 0x3c),
        records(S::Instances, 7, 0x44),
        records(S::Flows, 8, 0x48),
        records(S::FlowProcesses, 9, 0x4c),
        records(S::FlowInputs, 10, 0x50),
        records(S::FlowSwitches, 11, 0x54),
        records(S::FlowFunctions, 12, 0x58),
        records(S::Actions, 13, 0x5c),
        records(S::InputConditions, 14, 0x60),
        records(S::SwitchOperators, 15, 0x68),
        records(S::SwitchConditions, 16, 0x64),
        records(S::Variables, 17, 0x6c),
        records(S::Textures, 18, 0x70),
        records(S::Fonts, 19, 0x74),
        bytes(S::FontFilters, 20),
        records(S::Messages, 21, 0x7c),
        records(S::GuiResources, 22, 0x80),
        records(S::GeneralResources, 23, 0x84),
        records(S::CameraSettings, 24, 0x88),
        records(S::Keys, 26, 0x40),
        bytes(S::Values8, 27),
        bytes(S::Values32, 28),
        bytes(S::Values128, 29),
        bytes(S::ExtendData, 30),
        bytes(S::Strings, 25),
        bytes(S::Vertices, 32),
    ]
};

/// The sections after the header: the records of each list, and the pools and blocks the
/// records point into, kept as bytes.
#[model]
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Sections {
    pub animations: Vec<Animation>,
    pub sequences: Vec<Sequence>,
    pub objects: Vec<Object>,
    pub obj_sequences: Vec<ObjSequence>,
    pub init_params: Vec<InitParam>,
    pub params: Vec<Param>,
    pub instances: Vec<Instance>,
    pub flows: Vec<Flow>,
    pub flow_processes: Vec<FlowProcess>,
    pub flow_inputs: Vec<FlowConditions>,
    pub flow_switches: Vec<FlowConditions>,
    pub flow_functions: Vec<FlowFunction>,
    pub actions: Vec<Action>,
    pub input_conditions: Vec<InputCondition>,
    pub switch_operators: Vec<SwitchOperator>,
    pub switch_conditions: Vec<SwitchCondition>,
    pub variables: Vec<Variable>,
    pub textures: Vec<Texture>,
    pub fonts: Vec<Linked>,
    /// The font filters `rGUI::createFontFilter` builds, `fontFilterNum` of them.
    pub font_filters: Vec<FontFilter>,
    pub messages: Vec<Linked>,
    pub gui_resources: Vec<Linked>,
    pub general_resources: Vec<GeneralResource>,
    pub camera_settings: Vec<CameraSetting>,
    pub keys: Vec<Key>,
    /// The classes' own data (`pExtendData`): the blocks the objects and keys name, in the
    /// order of their offsets.
    pub extend_data: Vec<Extend>,
    /// The names and paths (`pString`), in the pool's order; a record names one by the offset
    /// it starts at.
    pub strings: Vec<Text>,
    /// The `nGUI::VERTEX`es (`pVertex`).
    pub vertices: Vec<Vertex>,
    /// The sections the file does not have, their offset 0; each is empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub absent: Vec<SectionName>,
}

impl Sections {
    /// The NUL-terminated string at `offset` in the string pool, without its NUL.
    pub fn string(&self, offset: u32) -> Option<&[u8]> {
        strings::at(&self.strings, offset)
    }

    /// The extend data's block that starts at `offset`.
    pub fn extend(&self, offset: u32) -> Option<&Extend> {
        extend::at(&self.extend_data, offset)
    }

    /// Each `INIT_INT` `ControlPoint` and `Layout` value typed by its name.
    fn type_named_values(&mut self) {
        let mut params = std::mem::take(&mut self.init_params);
        for param in &mut params {
            if let Some(name) = self.string(param.prop_name_offset) {
                param.value = param.value.clone().named(param.param_type, name);
            }
        }
        self.init_params = params;
    }

    /// Each record's name offset, with the record's name.
    fn name_offsets(&self) -> Vec<(&'static str, u32)> {
        let mut named = Vec::new();
        named.extend(self.animations.iter().map(|a| ("ANIMATION", a.name_offset)));
        named.extend(self.sequences.iter().map(|s| ("SEQUENCE", s.name_offset)));
        named.extend(self.objects.iter().map(|o| ("OBJECT", o.name_offset)));
        named.extend(
            self.init_params
                .iter()
                .map(|p| ("INIT_PARAM", p.prop_name_offset)),
        );
        named.extend(self.params.iter().map(|p| ("PARAM", p.prop_name_offset)));
        named.extend(self.instances.iter().map(|i| ("INSTANCE", i.name_offset)));
        named.extend(self.flows.iter().map(|f| ("FLOW", f.name_offset)));
        named.extend(self.actions.iter().map(|a| ("ACTION", a.prop_name_offset)));
        named.extend(self.variables.iter().map(|v| ("VARIABLE", v.name_offset)));
        named.extend(
            self.textures
                .iter()
                .flat_map(|t| [("TEXTURE", t.path_offset), ("TEXTURE", t.name_offset)]),
        );
        for list in [&self.fonts, &self.messages, &self.gui_resources] {
            named.extend(list.iter().map(|l| ("a linked resource", l.path_offset)));
        }
        named.extend(
            self.general_resources
                .iter()
                .map(|g| ("GENERAL_RESOURCE", g.path_offset)),
        );
        named.extend(font_filters::texture_path_offsets(&self.font_filters));
        named.extend(
            self.camera_settings
                .iter()
                .map(|c| ("CAMERA_SETTING", c.name_offset)),
        );
        named
    }
}

/// The little-endian `u32` at `at`.
fn word(image: &[u8], at: usize, what: &'static str) -> Result<u32, Error> {
    image
        .get(at..at + 4)
        .and_then(|bytes| bytes.first_chunk::<4>())
        .map(|bytes| u32::from_le_bytes(*bytes))
        .ok_or(Error::Truncated { what, at })
}

/// Refuses a non-zero byte in `image[from..to]`.
fn zeros(image: &[u8], from: usize, to: usize, what: &'static str) -> Result<(), Error> {
    let bytes = image
        .get(from..to)
        .ok_or(Error::Truncated { what, at: from })?;
    match bytes.iter().position(|byte| *byte != 0) {
        Some(at) => Err(Error::NonZero {
            what,
            at: from + at,
        }),
        None => Ok(()),
    }
}

/// The end of `HEADER` and its zeros: the first section's place.
pub(crate) const fn header_end(pointer_width: usize) -> usize {
    (SLOTS + SLOT_COUNT * pointer_width).next_multiple_of(ALIGN)
}

/// The sections of a whole PC file, `image`.
pub(crate) fn read(image: &[u8]) -> Result<Sections, Error> {
    let size = word(image, SIZE_AT, "HEADER::size")?;
    if u64::from(size) != wide(image.len()) {
        return Err(Error::Unexpected {
            what: "HEADER::size",
            at: SIZE_AT,
            found: size.into(),
            expected: wide(image.len()),
        });
    }
    let mut slots = [0usize; SLOT_COUNT];
    for (index, slot) in slots.iter_mut().enumerate() {
        let value = word(image, SLOTS + 4 * index, "HEADER's offsets")?;
        *slot = usize::try_from(value).map_err(|_| Error::Overflow {
            what: "a section's offset",
        })?;
    }
    let start = header_end(4);
    zeros(image, SLOTS + SLOT_COUNT * 4, start, "HEADER's padding")?;
    let mut reader = Reader {
        image,
        slots,
        pos: start,
        at: 0,
        absent: Vec::new(),
    };
    let animations = reader.records()?;
    let sequences = reader.records()?;
    let objects = reader.records()?;
    let obj_sequences = reader.records()?;
    let raw_init_params: Vec<RawInitParam> = reader.records()?;
    let raw_params: Vec<RawParam> = reader.records()?;
    let mut sections = Sections {
        animations,
        sequences,
        objects,
        obj_sequences,
        init_params: Vec::new(),
        params: Vec::new(),
        instances: reader.records()?,
        flows: reader.records()?,
        flow_processes: reader.records()?,
        flow_inputs: reader.records()?,
        flow_switches: reader.records()?,
        flow_functions: reader.records()?,
        actions: reader.records()?,
        input_conditions: reader.records()?,
        switch_operators: reader.records()?,
        switch_conditions: reader.records()?,
        variables: reader.records()?,
        textures: reader.records()?,
        fonts: reader.records()?,
        font_filters: reader.font_filters()?,
        messages: reader.records()?,
        gui_resources: reader.records()?,
        general_resources: reader.records()?,
        camera_settings: reader.records()?,
        keys: reader.records()?,
        extend_data: Vec::new(),
        strings: Vec::new(),
        vertices: Vec::new(),
        absent: Vec::new(),
    };
    sections.values(&mut reader, &raw_init_params, &raw_params)?;
    sections.extend_data = extend::read(
        &reader.bytes()?,
        &sections.objects,
        &sections.instances,
        &sections.keys,
    )?;
    sections.strings = strings::read(&reader.bytes()?)?;
    sections.vertices = vertices(&reader.bytes()?)?;
    if reader.pos != image.len() {
        return Err(Error::Trailing {
            at: reader.pos,
            count: image.len() - reader.pos,
        });
    }
    sections.absent = reader.absent;
    sections.type_named_values();
    Ok(sections)
}

impl Sections {
    /// The parameters `init_params` and `params` hold, their values read from the three pools,
    /// the reader's next sections.
    fn values(
        &mut self,
        reader: &mut Reader<'_>,
        init_params: &[RawInitParam],
        params: &[RawParam],
    ) -> Result<(), Error> {
        let values8 = reader.bytes()?;
        let values32 = reader.bytes()?;
        let values128 = reader.bytes()?;
        let pools = PoolBytes {
            values8: &values8,
            values32: &values32,
            values128: &values128,
        };
        self.init_params = init_params
            .iter()
            .map(|raw| InitParam::read(raw, pools))
            .collect::<Result<_, _>>()?;
        self.params = params
            .iter()
            .map(|raw| Param::read(raw, pools))
            .collect::<Result<_, _>>()?;
        Ok(())
    }
}

/// The vertices of `bytes`, whole `nGUI::VERTEX`es.
fn vertices(bytes: &[u8]) -> Result<Vec<Vertex>, Error> {
    let mut cursor = Cursor::new(bytes);
    let mut list = Vec::new();
    while usize::try_from(cursor.position()).unwrap_or(usize::MAX) < bytes.len() {
        list.push(Vertex::read_le(&mut cursor).map_err(|_| Error::Truncated {
            what: "nGUI::VERTEX",
            at: usize::try_from(cursor.position()).unwrap_or(usize::MAX),
        })?);
    }
    Ok(list)
}

/// The reader's place: the next section in [`ORDER`] and its expected offset.
struct Reader<'a> {
    image: &'a [u8],
    slots: [usize; SLOT_COUNT],
    pos: usize,
    at: usize,
    absent: Vec<SectionName>,
}

impl Reader<'_> {
    /// The next section's spec and whether the file has it, its offset checked to be where the
    /// section before it ends.
    fn next(&mut self) -> Result<(&'static Spec, bool), Error> {
        let spec = ORDER.get(self.at).ok_or(Error::Invalid {
            what: "rGUI's sections",
            why: "a section past the last",
        })?;
        self.at += 1;
        let offset = self.slots[spec.slot];
        if offset == 0 {
            self.absent.push(spec.name);
            return Ok((spec, false));
        }
        if offset != self.pos {
            return Err(Error::Field {
                record: "HEADER".to_owned(),
                field: "a section's offset",
                why: format!(
                    "{:?} is at 0x{offset:x}, not 0x{:x} where the section before it ends",
                    spec.name, self.pos
                ),
            });
        }
        Ok((spec, true))
    }

    /// The next section's records, then the zeros to the next multiple of 16.
    fn records<T>(&mut self) -> Result<Vec<T>, Error>
    where
        T: for<'a> BinRead<Args<'a> = ()>,
    {
        let (spec, present) = self.next()?;
        let count_at = spec.count_at.unwrap_or_default();
        let count = word(self.image, count_at, "a section's count")?;
        if !present {
            return if count == 0 {
                Ok(Vec::new())
            } else {
                Err(Error::Field {
                    record: "HEADER".to_owned(),
                    field: "a section's offset",
                    why: format!("{:?} has {count} records and no offset", spec.name),
                })
            };
        }
        let mut cursor = Cursor::new(self.image);
        cursor.set_position(wide(self.pos));
        let mut list = Vec::new();
        for _ in 0..count {
            list.push(T::read_le(&mut cursor).map_err(|error| match error {
                binrw::Error::Io(_) => Error::Truncated {
                    what: "a record section",
                    at: self.pos,
                },
                other => Error::from(other),
            })?);
        }
        let end = usize::try_from(cursor.position()).unwrap_or(usize::MAX);
        let aligned = end.next_multiple_of(ALIGN);
        zeros(self.image, end, aligned, "a section's padding")?;
        self.pos = aligned;
        Ok(list)
    }

    /// The font filters' section: `HEADER::fontFilterNum` filters in the section's bytes.
    fn font_filters(&mut self) -> Result<Vec<FontFilter>, Error> {
        let count = word(self.image, FONT_FILTER_NUM, "HEADER::fontFilterNum")?;
        let (spec, present) = self.next()?;
        if !present {
            return if count == 0 {
                Ok(Vec::new())
            } else {
                Err(Error::Field {
                    record: "HEADER".to_owned(),
                    field: "a section's offset",
                    why: format!("{:?} has {count} records and no offset", spec.name),
                })
            };
        }
        let bytes = self.raw_bytes(spec)?;
        font_filters::read(&bytes, count)
    }

    /// The next section's bytes, up to the next section the file has or the file's end.
    fn bytes(&mut self) -> Result<Vec<u8>, Error> {
        let (spec, present) = self.next()?;
        if !present {
            return Ok(Vec::new());
        }
        self.raw_bytes(spec)
    }

    /// The current present section's bytes, up to the next section the file has or the file's end.
    fn raw_bytes(&mut self, spec: &Spec) -> Result<Vec<u8>, Error> {
        let end = ORDER[self.at..]
            .iter()
            .map(|next| self.slots[next.slot])
            .find(|offset| *offset != 0)
            .unwrap_or(self.image.len());
        let block = self
            .image
            .get(self.pos..end)
            .ok_or_else(|| Error::Field {
                record: "HEADER".to_owned(),
                field: "a section's offset",
                why: format!("{:?} ends before it starts or past the file", spec.name),
            })?
            .to_vec();
        self.pos = end;
        Ok(block)
    }
}

/// A screen's sections laid out: the bytes from the end of `HEADER`'s slots on, and each
/// section's offset in its slot.
pub(crate) struct Laid {
    pub(crate) slots: [u32; SLOT_COUNT],
    pub(crate) body: Vec<u8>,
}

impl Laid {
    /// The whole file's size.
    pub(crate) fn size(&self) -> Result<u32, Error> {
        u32::try_from(SLOTS + SLOT_COUNT * 4 + self.body.len()).map_err(|_| Error::Overflow {
            what: "HEADER::size",
        })
    }
}

impl Sections {
    /// The sections laid out in [`ORDER`], each where the one before it ends.
    pub(crate) fn lay_out(&self) -> Result<Laid, Error> {
        let mut writer = Writer {
            sections: self,
            image: vec![0; header_end(4)],
            slots: [0; SLOT_COUNT],
            at: 0,
        };
        writer.records(&self.animations)?;
        writer.records(&self.sequences)?;
        writer.records(&self.objects)?;
        writer.records(&self.obj_sequences)?;
        let mut pools = Pools::default();
        let init_params = self
            .init_params
            .iter()
            .map(|param| param.raw(&mut pools))
            .collect::<Result<Vec<_>, _>>()?;
        let params = self
            .params
            .iter()
            .map(|param| param.raw(&mut pools))
            .collect::<Result<Vec<_>, _>>()?;
        let [values8, values32, values128] = pools.finish();
        let (extend_data, extend_starts) = extend::lay_out(&self.extend_data)?;
        extend::check(
            &self.extend_data,
            &extend_starts,
            &self.objects,
            &self.instances,
            &self.keys,
        )?;
        strings::check(&self.strings, self.name_offsets())?;
        let mut vertices = Cursor::new(Vec::new());
        for vertex in &self.vertices {
            vertex.write_le(&mut vertices)?;
        }
        writer.records(&init_params)?;
        writer.records(&params)?;
        writer.records(&self.instances)?;
        writer.records(&self.flows)?;
        writer.records(&self.flow_processes)?;
        writer.records(&self.flow_inputs)?;
        writer.records(&self.flow_switches)?;
        writer.records(&self.flow_functions)?;
        writer.records(&self.actions)?;
        writer.records(&self.input_conditions)?;
        writer.records(&self.switch_operators)?;
        writer.records(&self.switch_conditions)?;
        writer.records(&self.variables)?;
        writer.records(&self.textures)?;
        writer.records(&self.fonts)?;
        writer.bytes(&font_filters::lay_out(&self.font_filters))?;
        writer.records(&self.messages)?;
        writer.records(&self.gui_resources)?;
        writer.records(&self.general_resources)?;
        writer.records(&self.camera_settings)?;
        writer.records(&self.keys)?;
        writer.bytes(&values8)?;
        writer.bytes(&values32)?;
        writer.bytes(&values128)?;
        writer.bytes(&extend_data)?;
        writer.bytes(&strings::lay_out(&self.strings))?;
        writer.bytes(vertices.get_ref())?;
        let body = writer.image.split_off(SLOTS + SLOT_COUNT * 4);
        Ok(Laid {
            slots: writer.slots,
            body,
        })
    }

    /// The number of records in the section `name` (0 for a byte section).
    pub(crate) fn count(&self, name: SectionName) -> Result<u32, Error> {
        use SectionName as S;
        let len = match name {
            S::Animations => self.animations.len(),
            S::Sequences => self.sequences.len(),
            S::Objects => self.objects.len(),
            S::ObjSequences => self.obj_sequences.len(),
            S::InitParams => self.init_params.len(),
            S::Params => self.params.len(),
            S::Instances => self.instances.len(),
            S::Flows => self.flows.len(),
            S::FlowProcesses => self.flow_processes.len(),
            S::FlowInputs => self.flow_inputs.len(),
            S::FlowSwitches => self.flow_switches.len(),
            S::FlowFunctions => self.flow_functions.len(),
            S::Actions => self.actions.len(),
            S::InputConditions => self.input_conditions.len(),
            S::SwitchOperators => self.switch_operators.len(),
            S::SwitchConditions => self.switch_conditions.len(),
            S::Variables => self.variables.len(),
            S::Textures => self.textures.len(),
            S::Fonts => self.fonts.len(),
            S::FontFilters => self.font_filters.len(),
            S::Messages => self.messages.len(),
            S::GuiResources => self.gui_resources.len(),
            S::GeneralResources => self.general_resources.len(),
            S::CameraSettings => self.camera_settings.len(),
            S::Keys => self.keys.len(),
            S::Values8 | S::Values32 | S::Values128 | S::ExtendData | S::Strings | S::Vertices => 0,
        };
        u32::try_from(len).map_err(|_| Error::Overflow {
            what: "a section's count",
        })
    }
}

/// The writer's place: the image so far and the next section in [`ORDER`].
struct Writer<'a> {
    sections: &'a Sections,
    image: Vec<u8>,
    slots: [u32; SLOT_COUNT],
    at: usize,
}

impl Writer<'_> {
    /// The next section's spec and whether the model has it, its offset set where the image
    /// ends; an absent section must be empty.
    fn next(&mut self, empty: bool) -> Result<bool, Error> {
        let spec = ORDER.get(self.at).ok_or(Error::Invalid {
            what: "rGUI's sections",
            why: "a section past the last",
        })?;
        self.at += 1;
        if self.sections.absent.contains(&spec.name) {
            return if empty {
                Ok(false)
            } else {
                Err(Error::Field {
                    record: "rGUI".to_owned(),
                    field: "absent",
                    why: format!("lists {:?}, which is not empty", spec.name),
                })
            };
        }
        self.slots[spec.slot] = u32::try_from(self.image.len()).map_err(|_| Error::Overflow {
            what: "a section's offset",
        })?;
        Ok(true)
    }

    fn records<T>(&mut self, list: &[T]) -> Result<(), Error>
    where
        T: for<'a> BinWrite<Args<'a> = ()>,
    {
        if !self.next(list.is_empty())? {
            return Ok(());
        }
        let mut cursor = Cursor::new(std::mem::take(&mut self.image));
        cursor.set_position(wide(cursor.get_ref().len()));
        for record in list {
            record.write_le(&mut cursor)?;
        }
        self.image = cursor.into_inner();
        self.image
            .resize(self.image.len().next_multiple_of(ALIGN), 0);
        Ok(())
    }

    fn bytes(&mut self, block: &[u8]) -> Result<(), Error> {
        if self.next(block.is_empty())? {
            self.image.extend_from_slice(block);
        }
        Ok(())
    }
}
