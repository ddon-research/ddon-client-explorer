//! rQuestTextData (`.qtd`): a quest's texts, each a type and a message of its `.gmd`, 1,355
//! loose files on the PC client.
//!
//! `rQuestTextData::load` (`recompilation/src/DD_ONLINE/prog/rQuestTextData.cpp:79`) reads,
//! through an `MtDataReader`, the magic `QTD\0` and the version 2 (`u32` each), then
//! `nDDOIO::readMtArray`: a count (`u32`) and that many `cTextData`, each `mType` and
//! `mMsgGmdIdx` (`u32` each, `cTextData::load`, `rQuestTextData.h:144`, DWARF offsets 0x8 and
//! 0xc); `rQuestTextData::save` (line 59) writes the same. The two layouts are the same bytes.

use crate::core::{Ctx, FieldTable, Parsed, Ps4Route, Resource};
use crate::stream::{Reader, Writer};
use crate::{Error, FieldRow, Layout, expect};
use serde::{Deserialize, Serialize};

/// The magic, `QTD\0`.
pub const MAGIC: u32 = 0x0044_5451;
/// The version the load takes.
pub const VERSION: u32 = 2;

/// A quest's texts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestText {
    pub texts: Vec<TextData>,
}

/// `rQuestTextData::cTextData`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextData {
    pub kind: u32,
    /// `mMsgGmdIdx`: the message's index in the quest's `.gmd`.
    pub msg_gmd_idx: u32,
}

impl QuestText {
    /// Reads a `.qtd` file; both layouts are the same bytes.
    fn read_file(bytes: &[u8], _layout: Layout) -> Result<Self, Error> {
        let mut reader = Reader::new(bytes);
        let magic = reader.u32("the magic")?;
        expect("the magic", 0, magic.into(), MAGIC.into())?;
        let version = reader.u32("the version")?;
        expect("the version", 4, version.into(), VERSION.into())?;
        let count = reader.u32("the count")?;
        let mut texts = Vec::new();
        for _ in 0..count {
            texts.push(TextData {
                kind: reader.u32("mType")?,
                msg_gmd_idx: reader.u32("mMsgGmdIdx")?,
            });
        }
        reader.finish()?;
        Ok(Self { texts })
    }

    /// Writes the file; both layouts are the same bytes.
    fn write_file(&self, _layout: Layout) -> Result<Vec<u8>, Error> {
        let mut writer = Writer::default();
        writer.u32(MAGIC);
        writer.u32(VERSION);
        writer.u32(Writer::len32(self.texts.len(), "the count")?);
        for text in &self.texts {
            writer.u32(text.kind);
            writer.u32(text.msg_gmd_idx);
        }
        Ok(writer.bytes)
    }

    /// The field table: the header and `cTextData`.
    fn fields(_layout: Layout) -> Vec<FieldRow> {
        let row = |record, name, offset, member| FieldRow {
            record,
            name,
            kind: "u32",
            offset: Some(offset),
            width: Some(4),
            member_offset: member,
        };
        vec![
            row("header", "magic", 0, None),
            row("header", "version", 4, None),
            row("header", "count", 8, None),
            row("cTextData", "mType", 0, Some(8)),
            row("cTextData", "mMsgGmdIdx", 4, Some(0xc)),
        ]
    }
}

impl Resource for QuestText {
    const CLASS: &'static str = "rQuestTextData";
    const EXTENSION: &'static str = "qtd";
    const PS4: Ps4Route = Ps4Route::Same;
    const SEASON2_VERSION: Option<u32> = Some(VERSION);

    fn parse(bytes: &[u8], ctx: Ctx) -> Result<Parsed<Self>, Error> {
        Ok(Parsed::whole(Self::read_file(bytes, ctx.layout)?, bytes))
    }

    fn emit(&self, ctx: Ctx) -> Result<Vec<u8>, Error> {
        self.write_file(ctx.layout)
    }
}

impl FieldTable for QuestText {
    fn field_table(layout: Layout) -> Vec<FieldRow> {
        Self::fields(layout)
    }
}

#[cfg(test)]
mod tests {
    use super::{MAGIC, QuestText, TextData};
    use crate::core::{FieldTable, Resource};
    use crate::{Error, Layout};
    use rstest::rstest;

    fn texts(count: u32) -> QuestText {
        QuestText {
            texts: (0..count)
                .map(|at| TextData {
                    kind: at % 3,
                    msg_gmd_idx: at,
                })
                .collect(),
        }
    }

    #[rstest]
    #[case::empty(texts(0))]
    #[case::one(texts(1))]
    #[case::many(texts(9))]
    fn texts_round_trip_in_both_layouts(#[case] texts: QuestText) {
        let pc = texts.write(Layout::Pc).expect("writes");
        assert_eq!(pc.len(), 12 + 8 * texts.texts.len());
        for layout in Layout::ALL {
            let read = QuestText::read(&pc, layout).expect("reads");
            assert_eq!(read, texts, "{layout}");
            assert_eq!(read.write(layout), Ok(pc.clone()), "{layout}");
        }
        let json = serde_json::to_string(&texts).expect("serializes");
        assert_eq!(
            serde_json::from_str::<QuestText>(&json).expect("and back"),
            texts
        );
    }

    #[rstest]
    #[case::empty(|_: Vec<u8>| Vec::new(), Error::Truncated { what: "the magic", at: 0 })]
    #[case::not_qtd(
        |mut bytes: Vec<u8>| { bytes[0] = 0; bytes },
        Error::Unexpected { what: "the magic", at: 0, found: u64::from(MAGIC & !0xff), expected: MAGIC.into() }
    )]
    #[case::another_version(
        |mut bytes: Vec<u8>| { bytes[4] = 1; bytes },
        Error::Unexpected { what: "the version", at: 4, found: 1, expected: 2 }
    )]
    #[case::a_count_past_the_texts(
        |mut bytes: Vec<u8>| { bytes[8] = 3; bytes },
        Error::Truncated { what: "mType", at: 28 }
    )]
    #[case::a_trailing_byte(
        |mut bytes: Vec<u8>| { bytes.push(0); bytes },
        Error::Trailing { at: 28, count: 1 }
    )]
    fn a_malformed_file_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
        let bytes = texts(2).write(Layout::Pc).expect("writes");
        assert_eq!(QuestText::read(&spoil(bytes), Layout::Pc), Err(expected));
        assert_eq!(QuestText::field_table(Layout::Pc).len(), 5);
    }
}
