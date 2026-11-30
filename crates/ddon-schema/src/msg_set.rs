//! rMsgSet (`.mss`): an NPC's talk, its groups of messages, 4,655 loose files on the PC client.
//!
//! `rMsgSet::load` (`recompilation/src/DD_ONLINE/prog/rMsgSet.cpp:36`, its types in
//! `rMsgSet.h` from DWARF) reads, through an `MtDataReader`: the magic `MAGIC` (`u32`), the
//! version (`u16`, `DATA_VERSION`, 3), the group count and the message count (`u32` each), then
//! one slot per group: an enable byte and, when it is not zero, the group
//! (`cMsgGroup::load`, line 245): `mGroupSerial`, `mNpcId`, `mGroupNameSerial`, `mGroupType`
//! (`u32` each, in that order), `mNameDispOff` (`bool`, one byte), the message count and one
//! slot per message: an enable byte and, when it is not zero, the message (`cMsgData::load`,
//! line 332): seven `u32`, `mVoiceReqNo` (`s32`) and `mTalkFaceType` (`u8`).
//!
//! Every value is fixed-width, so the two layouts are the same bytes. The group count is the
//! slots the load reads, and the message count the messages of the enabled groups, which
//! `rMsgSet::save` computes the same way; the writer computes both.

use crate::core::{Ctx, FieldTable, Parsed, Ps4Route, Resource, version16};
use crate::stream::{Reader, Writer};
use crate::{Error, FieldRow, Layout, expect, wide};
use serde::{Deserialize, Serialize};

/// `rMsgSet::MAGIC`.
pub const MAGIC: u32 = 1_953_720_173;
/// `rMsgSet::DATA_VERSION`.
pub const VERSION: u16 = 3;

/// A talk file: its groups' slots, `None` where a slot is disabled.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MsgSet {
    pub groups: Vec<Option<MsgGroup>>,
}

/// `rMsgSet::cMsgGroup`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MsgGroup {
    pub group_serial: u32,
    pub npc_id: u32,
    pub group_name_serial: u32,
    pub group_type: u32,
    pub name_disp_off: bool,
    /// `mMsgData`'s slots, `None` where a slot is disabled.
    pub messages: Vec<Option<MsgData>>,
}

/// `rMsgSet::cMsgData`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MsgData {
    pub msg_serial: u32,
    pub gmd_index: u32,
    pub msg_type: u32,
    pub jump_group_serial: u32,
    pub disp_type: u32,
    pub disp_time: u32,
    pub set_motion: u32,
    pub voice_req_no: i32,
    pub talk_face_type: u8,
}

/// The field table: each field's offset in its record as the file holds it, and DWARF's.
const FIELDS: [FieldRow; 19] = [
    field("header", "MAGIC", "u32", 0, 4, None),
    field("header", "DATA_VERSION", "u16", 4, 2, None),
    field("header", "group count", "u32", 6, 4, None),
    field("header", "message count", "u32", 10, 4, None),
    field("cMsgGroup", "mGroupSerial", "u32", 0, 4, Some(0x8)),
    field("cMsgGroup", "mNpcId", "u32", 4, 4, Some(0x10)),
    field("cMsgGroup", "mGroupNameSerial", "u32", 8, 4, Some(0x14)),
    field("cMsgGroup", "mGroupType", "u32", 12, 4, Some(0xc)),
    field("cMsgGroup", "mNameDispOff", "bool", 16, 1, Some(0x18)),
    // `mMsgData`: its count, then its `cMsgData` records.
    field("cMsgGroup", "mMsgData", "list", 17, 4, None),
    field("cMsgData", "mMsgSerial", "u32", 0, 4, Some(0x8)),
    field("cMsgData", "mGmdIndex", "u32", 4, 4, Some(0xc)),
    field("cMsgData", "mMsgType", "u32", 8, 4, Some(0x10)),
    field("cMsgData", "mJumpGroupSerial", "u32", 12, 4, Some(0x14)),
    field("cMsgData", "mDispType", "u32", 16, 4, Some(0x18)),
    field("cMsgData", "mDispTime", "u32", 20, 4, Some(0x1c)),
    field("cMsgData", "mSetMotion", "u32", 24, 4, Some(0x20)),
    field("cMsgData", "mVoiceReqNo", "s32", 28, 4, Some(0x24)),
    field("cMsgData", "mTalkFaceType", "u8", 32, 1, Some(0x28)),
];

impl MsgSet {
    /// Reads a `.mss` file; both layouts are the same bytes.
    fn read_file(bytes: &[u8], _layout: Layout) -> Result<Self, Error> {
        let mut reader = Reader::new(bytes);
        let magic = reader.u32("the magic")?;
        expect("the magic", 0, magic.into(), MAGIC.into())?;
        let version = reader.u16("the version")?;
        expect("the version", 4, version.into(), VERSION.into())?;
        let group_count = reader.u32("the group count")?;
        let message_count_at = reader.at();
        let message_count = reader.u32("the message count")?;
        let mut groups = Vec::new();
        for _ in 0..group_count {
            groups.push(slot(&mut reader, read_group)?);
        }
        reader.finish()?;
        let set = Self { groups };
        expect(
            "the message count",
            message_count_at,
            message_count.into(),
            wide(set.message_count()),
        )?;
        Ok(set)
    }

    /// The messages of the enabled groups: the header's message count.
    pub fn message_count(&self) -> usize {
        let groups = self.groups.iter().flatten();
        groups
            .map(|group| group.messages.iter().flatten().count())
            .sum()
    }

    /// Writes the file; both layouts are the same bytes.
    fn write_file(&self, _layout: Layout) -> Result<Vec<u8>, Error> {
        let mut writer = Writer::default();
        writer.u32(MAGIC);
        writer.u16(VERSION);
        writer.u32(Writer::len32(self.groups.len(), "the group count")?);
        writer.u32(Writer::len32(self.message_count(), "the message count")?);
        for group in &self.groups {
            writer.bool(group.is_some());
            let Some(group) = group else { continue };
            writer.u32(group.group_serial);
            writer.u32(group.npc_id);
            writer.u32(group.group_name_serial);
            writer.u32(group.group_type);
            writer.bool(group.name_disp_off);
            writer.u32(Writer::len32(
                group.messages.len(),
                "a group's message count",
            )?);
            for message in &group.messages {
                writer.bool(message.is_some());
                let Some(message) = message else { continue };
                for value in [
                    message.msg_serial,
                    message.gmd_index,
                    message.msg_type,
                    message.jump_group_serial,
                    message.disp_type,
                    message.disp_time,
                    message.set_motion,
                ] {
                    writer.u32(value);
                }
                writer
                    .bytes
                    .extend_from_slice(&message.voice_req_no.to_le_bytes());
                writer.u8(message.talk_face_type);
            }
        }
        Ok(writer.bytes)
    }

    /// The field table: the header, `cMsgGroup` and `cMsgData` as the file holds them.
    fn fields(_layout: Layout) -> Vec<FieldRow> {
        FIELDS.to_vec()
    }
}

const fn field(
    record: &'static str,
    name: &'static str,
    kind: &'static str,
    offset: usize,
    width: usize,
    member_offset: Option<usize>,
) -> FieldRow {
    FieldRow {
        record,
        name,
        kind,
        offset: Some(offset),
        width: Some(width),
        member_offset,
    }
}

/// A slot: its enable byte and, when it is set, the value.
fn slot<T>(
    reader: &mut Reader<'_>,
    read: fn(&mut Reader<'_>) -> Result<T, Error>,
) -> Result<Option<T>, Error> {
    if reader.bool("an enable byte")? {
        read(reader).map(Some)
    } else {
        Ok(None)
    }
}

fn read_group(reader: &mut Reader<'_>) -> Result<MsgGroup, Error> {
    let group_serial = reader.u32("mGroupSerial")?;
    let npc_id = reader.u32("mNpcId")?;
    let group_name_serial = reader.u32("mGroupNameSerial")?;
    let group_type = reader.u32("mGroupType")?;
    let name_disp_off = reader.bool("mNameDispOff")?;
    let count = reader.u32("a group's message count")?;
    let mut messages = Vec::new();
    for _ in 0..count {
        messages.push(slot(reader, read_message)?);
    }
    Ok(MsgGroup {
        group_serial,
        npc_id,
        group_name_serial,
        group_type,
        name_disp_off,
        messages,
    })
}

fn read_message(reader: &mut Reader<'_>) -> Result<MsgData, Error> {
    let mut words = [0; 7];
    for word in &mut words {
        *word = reader.u32("cMsgData")?;
    }
    let [
        msg_serial,
        gmd_index,
        msg_type,
        jump_group_serial,
        disp_type,
        disp_time,
        set_motion,
    ] = words;
    let voice_req_no = i32::from_le_bytes(reader.u32("mVoiceReqNo")?.to_le_bytes());
    let talk_face_type = reader.u8("mTalkFaceType")?;
    Ok(MsgData {
        msg_serial,
        gmd_index,
        msg_type,
        jump_group_serial,
        disp_type,
        disp_time,
        set_motion,
        voice_req_no,
        talk_face_type,
    })
}

#[cfg(test)]
mod tests;

impl Resource for MsgSet {
    const CLASS: &'static str = "rMsgSet";
    const EXTENSION: &'static str = "mss";
    const PS4: Ps4Route = Ps4Route::Same;
    const SEASON2_VERSION: Option<u32> = Some(version16(VERSION));

    fn parse(bytes: &[u8], ctx: Ctx) -> Result<Parsed<Self>, Error> {
        Ok(Parsed::whole(Self::read_file(bytes, ctx.layout)?, bytes))
    }

    fn emit(&self, ctx: Ctx) -> Result<Vec<u8>, Error> {
        self.write_file(ctx.layout)
    }
}

impl FieldTable for MsgSet {
    fn field_table(layout: Layout) -> Vec<FieldRow> {
        Self::fields(layout)
    }
}
