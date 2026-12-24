//! rGUI (`.gui`): a screen of the interface, its animations (objects, their sequences and
//! keyed parameters), the instances that place them, the flow that switches their states,
//! and the textures, fonts, messages and screens it loads.
//!
//! `rGUI::load` reads the whole file as one block, `mpHeader`, checks `magic` (`GUI\0`) and
//! `version` (`rGUI::VERSION`, 0x21f13), and `rGUI::setData` turns the header's offsets into
//! pointers and each record's offsets into pointers into the lists and pools. `HEADER`
//! (`rGUI.h`) is 0xa0 bytes of fields and counts, then 33 slots of a pointer's width: on the PC
//! 4 bytes, so its sections start at 0x130, the next multiple of 16.
//!
//! The sections follow in a fixed order ([`sections`]): the records of `nGUI.h`, each section
//! followed by zeros to the next multiple of 16, then the font filters, the three value pools
//! (derived from the parameters, [`values`]), the extend data ([`extend`]), the strings and the
//! vertices, the last ending the file, whose length is `HEADER::size`. The writer computes
//! every count, offset and the size from the model; a section away from where the one before
//! it ends, a padding byte that is not zero, and a size that is not the file's length are
//! refused by name.
//!
//! A parameter's value is resolved as `setData` resolves it ([`values::Value`]), and the PS4
//! layout is the PC image with every slot widened to 8 bytes (`crate::pc32`'s rGUI rules).

pub mod extend;
pub mod flow;
pub mod font_filters;
pub mod records;
pub mod resources;
pub mod sections;
mod strings;
mod types;
pub mod values;

pub use types::{KeyMode, ParamType, PoolKind};

use crate::core::model;
use crate::core::{
    Bits, FieldTable, FieldType, Ps4Route, ReadContext, Rest, bit_field, pack_bits, position,
    refused, resource,
};
use crate::pc32::gui::CROSSING;
use binrw::{BinRead, BinResult, BinWrite, Endian, binrw};
use sections::{INST_EXE_PARAM, SectionName as S, Sections};
use std::io::{Read, Seek, SeekFrom, Write};

/// A screen file: `magic`, then the version that selects its layout.
#[resource(
    class = "rGUI",
    ext = "gui",
    magic = 0x0049_5547_u32,
    ps4 = Ps4Route::ViaPc(&CROSSING),
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "HEADER", layout = "pc")]
pub enum Gui {
    /// `rGUI::VERSION`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 0x0002_1f13_u32)]
    V21f13(Box<Screen>),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 0x21f13's `HEADER` after `version`, and its sections.
#[derive(FieldTable)]
#[field_table(record = "HEADER", layout = "pc")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    #[field(member_offset = 8)]
    #[br(temp)]
    #[bw(try_calc = sections.lay_out().and_then(|laid| laid.size()))]
    size: u32,
    #[field(member_offset = 0xc)]
    pub attr: u32,
    #[field(name = "updateTime", member_offset = 0x10)]
    pub update_time: u64,
    #[field(name = "instanceId", member_offset = 0x18)]
    pub instance_id: u32,
    #[field(name = "flowId", member_offset = 0x1c)]
    pub flow_id: u32,
    #[field(name = "variableId", member_offset = 0x20)]
    pub variable_id: u32,
    #[field(name = "startInstanceIndex", member_offset = 0x24)]
    pub start_instance_index: u32,
    #[field(name = "animationNum", member_offset = 0x28)]
    #[br(temp)]
    #[bw(try_calc = sections.count(S::Animations))]
    animation_num: u32,
    #[field(name = "sequenceNum", member_offset = 0x2c)]
    #[br(temp)]
    #[bw(try_calc = sections.count(S::Sequences))]
    sequence_num: u32,
    #[field(name = "objectNum", member_offset = 0x30)]
    #[br(temp)]
    #[bw(try_calc = sections.count(S::Objects))]
    object_num: u32,
    #[field(name = "objSequenceNum", member_offset = 0x34)]
    #[br(temp)]
    #[bw(try_calc = sections.count(S::ObjSequences))]
    obj_sequence_num: u32,
    #[field(name = "initParamNum", member_offset = 0x38)]
    #[br(temp)]
    #[bw(try_calc = sections.count(S::InitParams))]
    init_param_num: u32,
    #[field(name = "paramNum", member_offset = 0x3c)]
    #[br(temp)]
    #[bw(try_calc = sections.count(S::Params))]
    param_num: u32,
    #[field(name = "keyNum", member_offset = 0x40)]
    #[br(temp)]
    #[bw(try_calc = sections.count(S::Keys))]
    key_num: u32,
    #[field(name = "instanceNum", member_offset = 0x44)]
    #[br(temp)]
    #[bw(try_calc = sections.count(S::Instances))]
    instance_num: u32,
    #[field(name = "flowNum", member_offset = 0x48)]
    #[br(temp)]
    #[bw(try_calc = sections.count(S::Flows))]
    flow_num: u32,
    #[field(name = "flowProcessNum", member_offset = 0x4c)]
    #[br(temp)]
    #[bw(try_calc = sections.count(S::FlowProcesses))]
    flow_process_num: u32,
    #[field(name = "flowInputNum", member_offset = 0x50)]
    #[br(temp)]
    #[bw(try_calc = sections.count(S::FlowInputs))]
    flow_input_num: u32,
    #[field(name = "flowSwitchNum", member_offset = 0x54)]
    #[br(temp)]
    #[bw(try_calc = sections.count(S::FlowSwitches))]
    flow_switch_num: u32,
    #[field(name = "flowFunctionNum", member_offset = 0x58)]
    #[br(temp)]
    #[bw(try_calc = sections.count(S::FlowFunctions))]
    flow_function_num: u32,
    #[field(name = "actionNum", member_offset = 0x5c)]
    #[br(temp)]
    #[bw(try_calc = sections.count(S::Actions))]
    action_num: u32,
    #[field(name = "inputConditionNum", member_offset = 0x60)]
    #[br(temp)]
    #[bw(try_calc = sections.count(S::InputConditions))]
    input_condition_num: u32,
    #[field(name = "switchConditionNum", member_offset = 0x64)]
    #[br(temp)]
    #[bw(try_calc = sections.count(S::SwitchConditions))]
    switch_condition_num: u32,
    #[field(name = "switchOperatorNum", member_offset = 0x68)]
    #[br(temp)]
    #[bw(try_calc = sections.count(S::SwitchOperators))]
    switch_operator_num: u32,
    #[field(name = "variableNum", member_offset = 0x6c)]
    #[br(temp)]
    #[bw(try_calc = sections.count(S::Variables))]
    variable_num: u32,
    #[field(name = "textureNum", member_offset = 0x70)]
    #[br(temp)]
    #[bw(try_calc = sections.count(S::Textures))]
    texture_num: u32,
    #[field(name = "fontNum", member_offset = 0x74)]
    #[br(temp)]
    #[bw(try_calc = sections.count(S::Fonts))]
    font_num: u32,
    #[field(name = "fontFilterNum", member_offset = 0x78)]
    #[br(temp)]
    #[bw(try_calc = sections.count(S::FontFilters))]
    font_filter_num: u32,
    #[field(name = "messageNum", member_offset = 0x7c)]
    #[br(temp)]
    #[bw(try_calc = sections.count(S::Messages))]
    message_num: u32,
    #[field(name = "guiResourceNum", member_offset = 0x80)]
    #[br(temp)]
    #[bw(try_calc = sections.count(S::GuiResources))]
    gui_resource_num: u32,
    #[field(name = "generalResourceNum", member_offset = 0x84)]
    #[br(temp)]
    #[bw(try_calc = sections.count(S::GeneralResources))]
    general_resource_num: u32,
    #[field(name = "cameraSettingNum", member_offset = 0x88)]
    #[br(temp)]
    #[bw(try_calc = sections.count(S::CameraSettings))]
    camera_setting_num: u32,
    /// `instExeParamNum`: the parameters from `instExeParamOffset` on that instances run.
    #[field(name = "instExeParamNum", member_offset = 0x8c)]
    pub inst_exe_param_num: u32,
    /// `vertexBufferSize`.
    #[field(name = "vertexBufferSize", member_offset = 0x90)]
    pub vertex_buffer_size: u32,
    #[field(
        bits = "baseZ:2, framerateMode:1, languageSettingNo:2, padding:27",
        member_offset = 0x94
    )]
    #[br(temp, assert(word >> 5 == 0, crate::Error::Invalid {
        what: "HEADER's bits after languageSettingNo", why: "they are not zero"
    }))]
    #[bw(try_calc = pack_bits(&[
        Bits { name: "baseZ", value: (*base_z).into(), width: 2 },
        Bits { name: "framerateMode", value: (*framerate_mode).into(), width: 1 },
        Bits { name: "languageSettingNo", value: (*language_setting_no).into(), width: 2 },
    ]))]
    word: u32,
    /// `baseZ`, 2 bits: `nGUI::BASE_Z`.
    #[field(skip)]
    #[br(calc = bit_field(word, 0, 2))]
    #[bw(ignore)]
    pub base_z: u8,
    /// `framerateMode`, 1 bit: `nGUI::FRAMERATE_MODE`.
    #[field(skip)]
    #[br(calc = bit_field(word, 2, 1))]
    #[bw(ignore)]
    pub framerate_mode: u8,
    /// `languageSettingNo`, 2 bits: `nGUI::LANGUAGE_SETTING`.
    #[field(skip)]
    #[br(calc = bit_field(word, 3, 2))]
    #[bw(ignore)]
    pub language_setting_no: u8,
    /// `viewSize`: the screen's width and height.
    #[field(name = "viewSize", kind = "MtSize", member_offset = 0x98)]
    pub view_size: [i32; 2],
    #[field(name = "the offsets", kind = "u32[33]", member_offset = 0xa0)]
    #[br(temp)]
    #[bw(try_calc = slots(sections, *start_flow_index, *inst_exe_param_offset))]
    slots: [u32; sections::SLOT_COUNT],
    /// `startFlowIndex`: the flow that starts the screen, by index.
    #[field(skip)]
    #[br(calc = slots[0])]
    #[bw(ignore)]
    pub start_flow_index: u32,
    /// `instExeParamOffset`: the first parameter instances run, by index.
    #[field(skip)]
    #[br(calc = slots[INST_EXE_PARAM])]
    #[bw(ignore)]
    pub inst_exe_param_offset: u32,
    /// The sections after the header.
    #[field(elements = "records::Animation, records::Sequence, records::Object, \
                    records::ObjSequence, records::RawInitParam, records::RawParam, \
                    records::Instance, flow::Flow, flow::FlowProcess, flow::FlowConditions, \
                    flow::FlowFunction, flow::Action, flow::InputCondition, \
                    flow::SwitchOperator, flow::SwitchCondition, flow::Variable, \
                    resources::Texture, resources::Linked, resources::GeneralResource, \
                    resources::CameraSetting, records::Key")]
    pub sections: Sections,
}

impl FieldType for Sections {
    fn kind(_: ReadContext) -> &'static str {
        "sections"
    }

    fn width(_: ReadContext) -> Option<usize> {
        None
    }
}

/// `HEADER`'s slots: the sections' offsets as laid out, and the two indices the model holds.
fn slots(
    sections: &Sections,
    start_flow_index: u32,
    inst_exe_param_offset: u32,
) -> Result<[u32; sections::SLOT_COUNT], crate::Error> {
    let mut slots = sections.lay_out()?.slots;
    slots[0] = start_flow_index;
    slots[INST_EXE_PARAM] = inst_exe_param_offset;
    Ok(slots)
}

/// The sections of the whole file the reader holds, which they end; written laid out, from the
/// end of `HEADER`'s slots.
impl BinRead for Sections {
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(reader: &mut R, _: Endian, (): ()) -> BinResult<Self> {
        let pos = position(reader)?;
        reader.seek(SeekFrom::Start(0)).map_err(binrw::Error::Io)?;
        let mut image = Vec::new();
        reader.read_to_end(&mut image).map_err(binrw::Error::Io)?;
        sections::read(&image).map_err(|error| refused(pos, error))
    }
}

impl BinWrite for Sections {
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(&self, writer: &mut W, _: Endian, (): ()) -> BinResult<()> {
        let pos = position(writer)?;
        let laid = self.lay_out().map_err(|error| refused(pos, error))?;
        writer.write_all(&laid.body).map_err(binrw::Error::Io)
    }
}
