//! rMsgSet (`.mss`): an NPC's talk, its groups of messages, 4,655 loose files on the PC client.
//!
//! `rMsgSet::load` (its types in `rMsgSet.h`) reads, through an `MtDataReader`: the magic
//! `MAGIC` (`u32`), the version (`u16`, `DATA_VERSION`, 3), the group count and the message
//! count (`u32` each), then one slot per group: an enable byte and, when it is not zero, the
//! group (`cMsgGroup::load`): `mGroupSerial`, `mNpcId`, `mGroupNameSerial`, `mGroupType`
//! (`u32` each, in that order), `mNameDispOff` (`bool`, one byte), the message count and one
//! slot per message: an enable byte and, when it is not zero, the message (`cMsgData::load`):
//! seven `u32`, `mVoiceReqNo` (`s32`) and `mTalkFaceType` (`u8`).
//!
//! Every value is fixed-width, so the two layouts are the same bytes. The group count is the
//! slots the load reads, and the message count the messages of the enabled groups, which
//! `rMsgSet::save` computes the same way; the writer computes both.

use crate::Error;
use crate::core::{FieldTable, Ps4Route, Rest, count, resource};
use crate::tbl2::types::Bool;
use binrw::{BinRead, BinResult, BinWrite, Endian, binrw};
use serde::{Deserialize, Serialize};
use std::io::{Read, Seek, Write};

/// A talk file: `MAGIC`, then the version that selects its layout.
#[resource(
    class = "rMsgSet",
    ext = "mss",
    magic = 1_953_720_173_u32,
    ps4 = Ps4Route::Same,
    season2 = V3
)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, FieldTable)]
#[field_table(record = "rMsgSet", magic = "MAGIC", version = "DATA_VERSION")]
pub enum MsgSet {
    /// `rMsgSet::DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 3u16)]
    V3(Groups),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u16, bytes: Rest },
}

/// Version 3's groups' slots, `None` where a slot is disabled.
#[derive(FieldTable)]
#[field_table(record = "rMsgSet")]
#[binrw]
#[brw(little)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Groups {
    #[field(name = "group count")]
    #[br(temp)]
    #[bw(try_calc = count(groups.len(), "the group count"))]
    group_count: u32,
    #[field(name = "message count")]
    #[br(temp)]
    #[bw(try_calc = count(enabled_messages(groups), "the message count"))]
    message_count: u32,
    /// `mMsgGroup`'s slots.
    #[field(
        name = "mMsgGroup",
        kind = "slot[group count]",
        elements = "MsgGroup, MsgData"
    )]
    #[br(count = group_count)]
    #[br(assert(
        enabled_messages(&groups) == usize::try_from(message_count).unwrap_or(usize::MAX),
        Error::Unexpected {
            what: "the message count",
            at: 10,
            found: message_count.into(),
            expected: u64::try_from(enabled_messages(&groups)).unwrap_or(u64::MAX),
        }
    ))]
    pub groups: Vec<Slot<MsgGroup>>,
}

/// `rMsgSet::cMsgGroup`.
#[derive(FieldTable)]
#[field_table(record = "cMsgGroup")]
#[binrw]
#[brw(little)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MsgGroup {
    #[field(name = "mGroupSerial", member_offset = 0x8)]
    pub group_serial: u32,
    #[field(name = "mNpcId", member_offset = 0x10)]
    pub npc_id: u32,
    #[field(name = "mGroupNameSerial", member_offset = 0x14)]
    pub group_name_serial: u32,
    #[field(name = "mGroupType", member_offset = 0xc)]
    pub group_type: u32,
    #[field(name = "mNameDispOff", member_offset = 0x18)]
    pub name_disp_off: Bool,
    #[field(name = "message count")]
    #[br(temp)]
    #[bw(try_calc = count(messages.len(), "a group's message count"))]
    message_count: u32,
    /// `mMsgData`'s slots, `None` where a slot is disabled.
    #[field(name = "mMsgData", kind = "slot[message count]")]
    #[br(count = message_count)]
    pub messages: Vec<Slot<MsgData>>,
}

/// `rMsgSet::cMsgData`.
#[derive(FieldTable)]
#[field_table(record = "cMsgData")]
#[binrw]
#[brw(little)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MsgData {
    #[field(name = "mMsgSerial", member_offset = 0x8)]
    pub msg_serial: u32,
    #[field(name = "mGmdIndex", member_offset = 0xc)]
    pub gmd_index: u32,
    #[field(name = "mMsgType", member_offset = 0x10)]
    pub msg_type: u32,
    #[field(name = "mJumpGroupSerial", member_offset = 0x14)]
    pub jump_group_serial: u32,
    #[field(name = "mDispType", member_offset = 0x18)]
    pub disp_type: u32,
    #[field(name = "mDispTime", member_offset = 0x1c)]
    pub disp_time: u32,
    #[field(name = "mSetMotion", member_offset = 0x20)]
    pub set_motion: u32,
    #[field(name = "mVoiceReqNo", member_offset = 0x24)]
    pub voice_req_no: i32,
    #[field(name = "mTalkFaceType", member_offset = 0x28)]
    pub talk_face_type: u8,
}

/// The messages of the enabled groups: the header's message count.
pub fn enabled_messages(groups: &[Slot<MsgGroup>]) -> usize {
    let groups = groups.iter().filter_map(|slot| slot.0.as_ref());
    groups
        .map(|group| {
            group
                .messages
                .iter()
                .filter(|slot| slot.0.is_some())
                .count()
        })
        .sum()
}

/// A slot: an enable byte, 0 or 1, and when it is 1 the value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Slot<T>(pub Option<T>);

impl<T: for<'a> BinRead<Args<'a> = ()>> BinRead for Slot<T> {
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(reader: &mut R, endian: Endian, (): ()) -> BinResult<Self> {
        if Bool::read_options(reader, endian, ())?.0 {
            T::read_options(reader, endian, ()).map(|value| Self(Some(value)))
        } else {
            Ok(Self(None))
        }
    }
}

impl<T: for<'a> BinWrite<Args<'a> = ()>> BinWrite for Slot<T> {
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        (): (),
    ) -> BinResult<()> {
        Bool(self.0.is_some()).write_options(writer, endian, ())?;
        match &self.0 {
            Some(value) => value.write_options(writer, endian, ()),
            None => Ok(()),
        }
    }
}
