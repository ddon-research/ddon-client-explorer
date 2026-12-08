//! The records of a screen's animations and instances, as the PC file holds them (`nGUI.h`):
//! each union of an offset and a pointer is the offset's `u32`, and each pointer the load
//! fills in is zero. The member offsets are the PS4 build's.

use super::values::{PoolBytes, Pools, Value};
use crate::Error;
use crate::core::model;
use crate::core::{Bits, FieldTable, Zeros, bit_field, pack_bits};
use crate::tbl2::types::F32;
use binrw::binrw;

/// `nGUI::ANIMATION`: one animation, its objects and sequences as ranges of the object and
/// sequence lists.
#[derive(FieldTable)]
#[field_table(record = "ANIMATION", layout = "pc")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Animation {
    #[field(member_offset = 0)]
    pub id: u32,
    /// `objectNum`, 16 bits.
    #[field(name = "objectNum", member_offset = 4)]
    pub object_num: u16,
    /// `sequenceNum`, 16 bits.
    #[field(name = "sequenceNum", member_offset = 4)]
    pub sequence_num: u16,
    /// `drawableObjectNum`, 16 bits.
    #[field(name = "drawableObjectNum", member_offset = 8)]
    pub drawable_object_num: u16,
    /// `animateParamNum`, 16 bits.
    #[field(name = "animateParamNum", member_offset = 8)]
    pub animate_param_num: u16,
    #[field(name = "objectIndex", member_offset = 0xc)]
    pub object_index: u32,
    /// `nameOffset`: the name's offset in the string pool.
    #[field(name = "nameOffset", member_offset = 0x10)]
    pub name_offset: u32,
    #[field(name = "sequenceIndex", member_offset = 0x18)]
    pub sequence_index: u32,
}

/// `nGUI::SEQUENCE`: a named state of an animation, its length in frames.
#[derive(FieldTable)]
#[field_table(record = "SEQUENCE", layout = "pc")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sequence {
    #[field(member_offset = 0)]
    pub id: u32,
    #[field(name = "frameCount", member_offset = 4)]
    pub frame_count: u32,
    /// `nameOffset`: the name's offset in the string pool.
    #[field(name = "nameOffset", member_offset = 8)]
    pub name_offset: u32,
}

/// `nGUI::OBJECT`: one object of an animation, its siblings and children by index, its class
/// by DTI id, and its parameters and per-sequence settings as ranges.
#[derive(FieldTable)]
#[field_table(record = "OBJECT", layout = "pc")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Object {
    #[field(member_offset = 0)]
    pub id: u32,
    /// `initParamNum`, 8 bits.
    #[field(name = "initParamNum", member_offset = 4)]
    pub init_param_num: u8,
    /// `animateParamNum`, 8 bits.
    #[field(name = "animateParamNum", member_offset = 4)]
    pub animate_param_num: u8,
    #[field(name = "padding", kind = "u16", member_offset = 4)]
    #[br(temp)]
    #[bw(calc = Zeros)]
    padding: Zeros<2>,
    #[field(name = "nextIndex", member_offset = 8)]
    pub next_index: u32,
    #[field(name = "childIndex", member_offset = 0xc)]
    pub child_index: u32,
    /// `nameOffset`: the name's offset in the string pool.
    #[field(name = "nameOffset", member_offset = 0x10)]
    pub name_offset: u32,
    /// `dtiId`: the object's class.
    #[field(name = "dtiId", member_offset = 0x18)]
    pub dti_id: u32,
    #[field(name = "initParamIndex", member_offset = 0x20)]
    pub init_param_index: u32,
    #[field(name = "objSequenceIndex", member_offset = 0x28)]
    pub obj_sequence_index: u32,
    /// `extendDataOffset`: the class's own data in the extend data, 0xffffffff for none.
    #[field(name = "extendDataOffset", member_offset = 0x30)]
    pub extend_data_offset: u32,
}

/// `nGUI::OBJ_SEQUENCE`: an object's settings in one sequence, its parameters as ranges.
#[derive(FieldTable)]
#[field_table(record = "OBJ_SEQUENCE", layout = "pc")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjSequence {
    /// `attr`, 16 bits: `ATTR_LOOP` 1, `ATTR_FIX_FRAME` 2.
    #[field(member_offset = 0)]
    pub attr: u16,
    /// `initParamNum`, 8 bits.
    #[field(name = "initParamNum", member_offset = 0)]
    pub init_param_num: u8,
    /// `paramNum`, 8 bits.
    #[field(name = "paramNum", member_offset = 0)]
    pub param_num: u8,
    /// `loopStart`, 16 bits.
    #[field(name = "loopStart", member_offset = 4)]
    pub loop_start: u16,
    /// `frameCount`, 16 bits.
    #[field(name = "frameCount", member_offset = 4)]
    pub frame_count: u16,
    #[field(name = "initParamIndex", member_offset = 8)]
    pub init_param_index: u32,
    #[field(name = "paramIndex", member_offset = 0x10)]
    pub param_index: u32,
}

/// `nGUI::INIT_PARAM` as the file holds it: a property's value when its object, sequence or
/// instance starts, its word resolved by the sections' reader.
#[derive(FieldTable)]
#[field_table(record = "INIT_PARAM", layout = "pc")]
#[binrw]
#[brw(little)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RawInitParam {
    /// `paramType`, 8 bits: `nGUI::PARAM_TYPE`.
    #[field(name = "paramType", member_offset = 0)]
    pub(crate) param_type: u8,
    #[field(name = "paramType's other bits", kind = "u24", member_offset = 0)]
    #[br(temp)]
    #[bw(calc = Zeros)]
    rest: Zeros<3>,
    #[field(name = "pFunc", kind = "u32", member_offset = 8)]
    #[br(temp)]
    #[bw(calc = Zeros)]
    func: Zeros<4>,
    #[field(name = "propNameOffset", member_offset = 0x10)]
    pub(crate) prop_name_offset: u32,
    /// `valueOffset`: a run's place in its pool, or the value itself.
    #[field(name = "valueOffset", member_offset = 0x18)]
    pub(crate) value_offset: u32,
}

/// `nGUI::INIT_PARAM`: a property's value when its object, sequence or instance starts.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct InitParam {
    /// `paramType`, 8 bits: `nGUI::PARAM_TYPE`.
    pub param_type: u8,
    /// `propNameOffset`: the property's name's offset in the string pool.
    pub prop_name_offset: u32,
    /// `valueOffset`'s value, by `paramType`: one value.
    pub value: Value,
}

/// `nGUI::PARAM` as the file holds it: a property animated through a sequence, its keys a
/// range of the key list and its values a run in a value pool.
#[derive(FieldTable)]
#[field_table(record = "PARAM", layout = "pc")]
#[binrw]
#[brw(little)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RawParam {
    #[field(bits = "paramType:8, keyNum:9, padding:15", member_offset = 0)]
    #[br(temp, assert(bit_field::<u32>(word, 17, 15) == 0, crate::Error::Invalid {
        what: "PARAM's bits after keyNum", why: "they are not zero"
    }))]
    #[bw(try_calc = pack_bits(&[
        Bits { name: "paramType", value: (*param_type).into(), width: 8 },
        Bits { name: "keyNum", value: (*key_num).into(), width: 9 },
    ]))]
    word: u32,
    #[field(skip)]
    #[br(calc = bit_field(word, 0, 8))]
    #[bw(ignore)]
    pub(crate) param_type: u8,
    #[field(skip)]
    #[br(calc = bit_field(word, 8, 9))]
    #[bw(ignore)]
    pub(crate) key_num: u16,
    #[field(name = "pFunc", kind = "u32", member_offset = 8)]
    #[br(temp)]
    #[bw(calc = Zeros)]
    func: Zeros<4>,
    #[field(name = "parentId", member_offset = 0x10)]
    pub(crate) parent_id: u32,
    #[field(name = "propNameOffset", member_offset = 0x18)]
    pub(crate) prop_name_offset: u32,
    #[field(name = "frameOffset", member_offset = 0x20)]
    pub(crate) frame_offset: u32,
    /// `valueOffset`: the first key's value's place in its pool, or the value itself.
    #[field(name = "valueOffset", member_offset = 0x28)]
    pub(crate) value_offset: u32,
}

/// `nGUI::PARAM`: a property animated through a sequence, its keys a range of the key list and
/// a value a key.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    /// `paramType`, 8 bits: `nGUI::PARAM_TYPE`.
    pub param_type: u8,
    /// `keyNum`, 9 bits.
    pub key_num: u16,
    /// `parentId`.
    pub parent_id: u32,
    /// `propNameOffset`: the property's name's offset in the string pool.
    pub prop_name_offset: u32,
    /// `frameOffset`: the first key's index in the key list.
    pub frame_offset: u32,
    /// `valueOffset`'s values, by `paramType`: one a key, `keyNum` of them for a type whose
    /// values are in a pool.
    pub value: Value,
}

impl InitParam {
    /// The parameter `raw` holds, its value read from `pools`.
    pub(crate) fn read(raw: &RawInitParam, pools: PoolBytes<'_>) -> Result<Self, Error> {
        Ok(Self {
            param_type: raw.param_type,
            prop_name_offset: raw.prop_name_offset,
            value: Value::read(raw.param_type, raw.value_offset, 1, pools)?,
        })
    }

    /// The record the file holds, its value placed in `pools`.
    pub(crate) fn raw(&self, pools: &mut Pools) -> Result<RawInitParam, Error> {
        Ok(RawInitParam {
            param_type: self.param_type,
            prop_name_offset: self.prop_name_offset,
            value_offset: pools.place(self.param_type, &self.value, 1)?,
        })
    }
}

impl Param {
    /// The parameter `raw` holds, its values read from `pools`.
    pub(crate) fn read(raw: &RawParam, pools: PoolBytes<'_>) -> Result<Self, Error> {
        let count = usize::from(raw.key_num);
        Ok(Self {
            param_type: raw.param_type,
            key_num: raw.key_num,
            parent_id: raw.parent_id,
            prop_name_offset: raw.prop_name_offset,
            frame_offset: raw.frame_offset,
            value: Value::read(raw.param_type, raw.value_offset, count, pools)?,
        })
    }

    /// The record the file holds, its values placed in `pools`.
    pub(crate) fn raw(&self, pools: &mut Pools) -> Result<RawParam, Error> {
        let count = usize::from(self.key_num);
        Ok(RawParam {
            param_type: self.param_type,
            key_num: self.key_num,
            parent_id: self.parent_id,
            prop_name_offset: self.prop_name_offset,
            frame_offset: self.frame_offset,
            value_offset: pools.place(self.param_type, &self.value, count)?,
        })
    }
}

/// `nGUI::INSTANCE`: a placed animation or group, its siblings and children by index.
#[derive(FieldTable)]
#[field_table(record = "INSTANCE", layout = "pc")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instance {
    #[field(member_offset = 0)]
    pub id: u32,
    /// `attr`: `ATTR_HITTEST` 1.
    #[field(member_offset = 4)]
    pub attr: u32,
    #[field(name = "nextIndex", member_offset = 8)]
    pub next_index: u32,
    #[field(name = "childIndex", member_offset = 0xc)]
    pub child_index: u32,
    #[field(name = "initParamNum", member_offset = 0x10)]
    pub init_param_num: u32,
    /// `nameOffset`: the name's offset in the string pool.
    #[field(name = "nameOffset", member_offset = 0x18)]
    pub name_offset: u32,
    /// `dtiId`: the instance's class.
    #[field(name = "dtiId", member_offset = 0x20)]
    pub dti_id: u32,
    #[field(name = "initParamIndex", member_offset = 0x28)]
    pub init_param_index: u32,
    /// `extendDataOffset`: the class's own data in the extend data, 0xffffffff for none.
    #[field(name = "extendDataOffset", member_offset = 0x30)]
    pub extend_data_offset: u32,
}

/// `nGUI::KEY`: one key of a parameter.
#[derive(FieldTable)]
#[field_table(record = "KEY", layout = "pc")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    #[field(bits = "frame:24, mode:8", member_offset = 0)]
    #[br(temp)]
    #[bw(try_calc = pack_bits(&[
        Bits { name: "frame", value: *frame, width: 24 },
        Bits { name: "mode", value: (*mode).into(), width: 8 },
    ]))]
    word: u32,
    /// `frame`, 24 bits.
    #[field(skip)]
    #[br(calc = bit_field(word, 0, 24))]
    #[bw(ignore)]
    pub frame: u32,
    /// `mode`, 8 bits: `nGUI::KEY::MODE`.
    #[field(skip)]
    #[br(calc = bit_field(word, 24, 8))]
    #[bw(ignore)]
    pub mode: u8,
    /// `curveOffset`: a `MODE_HERMITE2` key's curve in the extend data.
    #[field(name = "curveOffset", member_offset = 8)]
    pub curve_offset: u32,
}

/// `nGUI::VERTEX`: a vertex of a quad, its place, colour and texture coordinates.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub x: F32,
    pub y: F32,
    pub z: F32,
    /// The colour.
    pub color: u32,
    pub u: F32,
    pub v: F32,
}
