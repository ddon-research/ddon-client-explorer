//! The records of a screen's flow and variables, as the PC file holds them (`nGUI.h`): each
//! union of an index and a pointer is the index's `u32`. The member offsets are the PS4
//! build's.

use crate::core::model;
use crate::core::{Bits, FieldTable, bit_field, pack_bits};
use binrw::binrw;

/// `nGUI::FLOW`: a node of the flow graph; its last word is the next node, process, input,
/// switch or function by index, as `type` (`nGUI::FLOW_TYPE`) says.
#[derive(FieldTable)]
#[field_table(record = "FLOW", layout = "pc")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flow {
    #[field(member_offset = 0)]
    pub id: u32,
    /// `type`: `nGUI::FLOW_TYPE`.
    #[field(name = "type", member_offset = 4)]
    pub flow_type: u32,
    /// `attr`: `ATTR_SKIPPABLE` 1.
    #[field(member_offset = 8)]
    pub attr: u32,
    /// `nameOffset`: the name's offset in the string pool.
    #[field(name = "nameOffset", member_offset = 0x10)]
    pub name_offset: u32,
    /// `nextIndex`, `processIndex`, `inputIndex`, `switchIndex` or `functionIndex`.
    #[field(name = "nextIndex", member_offset = 0x18)]
    pub next_index: u32,
}

/// `nGUI::FLOW_PROCESS`: a flow node that plays parameters and actions for a time.
#[derive(FieldTable)]
#[field_table(record = "FLOW_PROCESS", layout = "pc")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlowProcess {
    #[field(bits = "isLoop:8, loopStart:24", member_offset = 0)]
    #[br(temp)]
    #[bw(try_calc = pack_bits(&[
        Bits { name: "isLoop", value: (*is_loop).into(), width: 8 },
        Bits { name: "loopStart", value: *loop_start, width: 24 },
    ]))]
    word: u32,
    /// `isLoop`, 8 bits.
    #[field(skip)]
    #[br(calc = bit_field(word, 0, 8))]
    #[bw(ignore)]
    pub is_loop: u8,
    /// `loopStart`, 24 bits.
    #[field(skip)]
    #[br(calc = bit_field(word, 8, 24))]
    #[bw(ignore)]
    pub loop_start: u32,
    #[field(name = "totalFrame", member_offset = 4)]
    pub total_frame: u32,
    #[field(name = "paramNum", member_offset = 8)]
    pub param_num: u32,
    #[field(name = "paramIndex", member_offset = 0xc)]
    pub param_index: u32,
    #[field(name = "actionNum", member_offset = 0x10)]
    pub action_num: u32,
    #[field(name = "endConditionType", member_offset = 0x14)]
    pub end_condition_type: u32,
    #[field(name = "endConditionParam", member_offset = 0x18)]
    pub end_condition_param: u32,
    #[field(name = "nextIndex", member_offset = 0x20)]
    pub next_index: u32,
    #[field(name = "actionIndex", member_offset = 0x28)]
    pub action_index: u32,
}

/// `nGUI::FLOW_INPUT` and `nGUI::FLOW_SWITCH`: a flow node's conditions, a range of the input
/// or switch conditions.
#[derive(FieldTable)]
#[field_table(record = "FLOW_INPUT", layout = "pc")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlowConditions {
    #[field(name = "conditionNum", member_offset = 0)]
    pub condition_num: u32,
    #[field(name = "conditionIndex", member_offset = 8)]
    pub condition_index: u32,
}

/// `nGUI::FLOW_FUNCTION`: a called sub-flow, its start and the node after it by index.
#[derive(FieldTable)]
#[field_table(record = "FLOW_FUNCTION", layout = "pc")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlowFunction {
    #[field(name = "startIndex", member_offset = 0)]
    pub start_index: u32,
    #[field(name = "nextIndex", member_offset = 8)]
    pub next_index: u32,
}

/// `nGUI::ACTION`: a property set on an object while a process runs.
#[derive(FieldTable)]
#[field_table(record = "ACTION", layout = "pc")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    /// `type`.
    #[field(name = "type", member_offset = 0)]
    pub action_type: u32,
    #[field(name = "objectIndex", member_offset = 4)]
    pub object_index: u32,
    /// `substitutionIndex`, or `value` as a signed word.
    #[field(name = "substitutionIndex", member_offset = 8)]
    pub substitution_index: u32,
    /// `propNameOffset`: the property's name's offset in the string pool.
    #[field(name = "propNameOffset", member_offset = 0x10)]
    pub prop_name_offset: u32,
}

/// `nGUI::INPUT_CONDITION`: the flow node an input leads to, by index.
#[derive(FieldTable)]
#[field_table(record = "INPUT_CONDITION", layout = "pc")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputCondition {
    #[field(name = "nextIndex", member_offset = 0)]
    pub next_index: u32,
}

/// `nGUI::SWITCH_OPERATOR`: one comparison of a switch condition.
#[derive(FieldTable)]
#[field_table(record = "SWITCH_OPERATOR", layout = "pc")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwitchOperator {
    #[field(member_offset = 0)]
    pub value: i32,
    #[field(name = "operatorType", member_offset = 4)]
    pub operator_type: u32,
    #[field(name = "objectIndex", member_offset = 8)]
    pub object_index: u32,
}

/// `nGUI::SWITCH_CONDITION`: a branch of a switch, its comparisons a range of the operators.
#[derive(FieldTable)]
#[field_table(record = "SWITCH_CONDITION", layout = "pc")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwitchCondition {
    /// `type`.
    #[field(name = "type", member_offset = 0)]
    pub condition_type: u32,
    #[field(name = "operatorNum", member_offset = 4)]
    pub operator_num: u32,
    #[field(name = "nextIndex", member_offset = 8)]
    pub next_index: u32,
    #[field(name = "operatorIndex", member_offset = 0x10)]
    pub operator_index: u32,
}

/// `nGUI::VARIABLE`: a screen variable, its class (`cGUIVarInt` or `cGUIVarFloat`) by DTI
/// id and its initial value and range as that class reads them.
#[derive(FieldTable)]
#[field_table(record = "VARIABLE", layout = "pc")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variable {
    #[field(member_offset = 0)]
    pub id: u32,
    #[field(bits = "isLoopValue:1, padding:31", member_offset = 4)]
    #[br(temp, assert(word >> 1 == 0, crate::Error::Invalid {
        what: "VARIABLE's bits after isLoopValue", why: "they are not zero"
    }))]
    #[bw(calc = u32::from(*is_loop_value))]
    word: u32,
    /// `isLoopValue`, 1 bit.
    #[field(skip)]
    #[br(calc = word != 0)]
    #[bw(ignore)]
    pub is_loop_value: bool,
    /// `nameOffset`: the name's offset in the string pool.
    #[field(name = "nameOffset", member_offset = 8)]
    pub name_offset: u32,
    /// `dtiId`: the variable's class.
    #[field(name = "dtiId", member_offset = 0x10)]
    pub dti_id: u32,
    /// `iInit` or `fInit`, as its bits.
    #[field(name = "iInit", member_offset = 0x18)]
    pub init: u32,
    /// `iMin` or `fMin`, as its bits.
    #[field(name = "iMin", member_offset = 0x1c)]
    pub min: u32,
    /// `iMax` or `fMax`, as its bits.
    #[field(name = "iMax", member_offset = 0x20)]
    pub max: u32,
}
