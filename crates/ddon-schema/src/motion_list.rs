//! rMotionList (`.lmt`): a unit's motions, 1,818 loose files on the PC client.
//!
//! `rMotionList::load` (`recompilation/src/XFramework/rMotionList.cpp:35`, its types in
//! `rMotionList.h` and `nMotion.h` from DWARF) reads the whole file as one block, `mpHdr`,
//! checks `magic` (`LMT\0`) and `version` (`DATA_VERSION`, 67), and turns each `pmotion`
//! entry that is not 0 into a pointer, then the offsets inside each `nMotion::MOTION_INFO`
//! (its parameters, sequences and key frames). `MOTION_LIST_HDR` is `magic`, `version`,
//! `motion_num` and `motion_num` pointers, 4 bytes each on the PC.
//!
//! The motions after the table are kept as bytes, each table entry's offset into them relative
//! to their start. The `MOTION_INFO`s and their parameters hold pointers this reader does not
//! decode, so this class reads and writes the PC layout only and refuses the PS4 one.

use crate::image::{absolute, relative};
use crate::stream::{Reader, Writer};
use crate::{Error, FieldRow, Layout, expect};
use serde::{Deserialize, Serialize};

/// `magic`, `LMT\0`.
pub const MAGIC: u32 = 0x0054_4d4c;
/// `rMotionList::DATA_VERSION`.
pub const VERSION: u16 = 67;

/// The PS4 layout's refusal.
pub const PS4_REFUSED: Error = Error::Invalid {
    what: "rMotionList's PS4 layout",
    why: "its motions hold pointers kept as bytes",
};

/// A motion list file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MotionList {
    /// `pmotion`: each motion's offset in [`MotionList::data`], `None` for a null pointer.
    pub motions: Vec<Option<u32>>,
    /// The motions, from the end of the table to the end of the file.
    #[serde(with = "crate::bytes")]
    pub data: Vec<u8>,
}

impl MotionList {
    /// Reads an `.lmt` file in the PC layout; the PS4 one is refused ([`PS4_REFUSED`]).
    pub fn read(bytes: &[u8], layout: Layout) -> Result<Self, Error> {
        if layout == Layout::Ps4 {
            return Err(PS4_REFUSED);
        }
        let mut reader = Reader::new(bytes);
        let magic = reader.u32("magic")?;
        expect("magic", 0, magic.into(), MAGIC.into())?;
        let version = reader.u16("version")?;
        expect("version", 4, version.into(), VERSION.into())?;
        let count = reader.u16("motion_num")?;
        let start = 8 + 4 * usize::from(count);
        let motions = (0..count)
            .map(|_| relative(reader.u32("pmotion")?, start, bytes.len(), "pmotion"))
            .collect::<Result<_, _>>()?;
        let data = reader.take(reader.remaining(), "the motions")?.to_vec();
        Ok(Self { motions, data })
    }

    /// Writes the file in the PC layout; the PS4 one is refused ([`PS4_REFUSED`]).
    pub fn write(&self, layout: Layout) -> Result<Vec<u8>, Error> {
        if layout == Layout::Ps4 {
            return Err(PS4_REFUSED);
        }
        let count = u16::try_from(self.motions.len())
            .map_err(|_| Error::Overflow { what: "motion_num" })?;
        let start = 8 + 4 * self.motions.len();
        let end = start + self.data.len();
        let mut writer = Writer::default();
        writer.u32(MAGIC);
        writer.u16(VERSION);
        writer.u16(count);
        for motion in &self.motions {
            writer.u32(absolute(*motion, start, end, "pmotion")?);
        }
        writer.bytes.extend_from_slice(&self.data);
        Ok(writer.bytes)
    }

    /// The field table of the PC layout's `MOTION_LIST_HDR`, each field's PS4 offset from
    /// DWARF beside it.
    pub fn field_table(_layout: Layout) -> Vec<FieldRow> {
        let row = |name, kind, offset, width| FieldRow {
            record: "MOTION_LIST_HDR",
            name,
            kind,
            offset: Some(offset),
            width: Some(width),
            member_offset: Some(offset),
        };
        vec![
            row("magic", "u32", 0, 4),
            row("version", "u16", 4, 2),
            row("motion_num", "u16", 6, 2),
            row("pmotion", "u32[motion_num]", 8, 4),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::{MotionList, PS4_REFUSED};
    use crate::{Error, Layout};
    use rstest::rstest;

    fn list(motions: Vec<Option<u32>>, data: usize) -> MotionList {
        MotionList {
            motions,
            data: vec![0x11; data],
        }
    }

    #[rstest]
    #[case::empty(list(vec![], 0))]
    #[case::one(list(vec![Some(0)], 8))]
    #[case::many_with_gaps(list(vec![None, Some(8), None, Some(16)], 16))]
    fn a_list_round_trips_in_the_pc_layout(#[case] model: MotionList) {
        let bytes = model.write(Layout::Pc).expect("writes");
        assert_eq!(MotionList::read(&bytes, Layout::Pc).as_ref(), Ok(&model));
        let json = serde_json::to_string(&model).expect("serializes");
        assert_eq!(
            serde_json::from_str::<MotionList>(&json).expect("and back"),
            model
        );
        assert_eq!(model.write(Layout::Ps4), Err(PS4_REFUSED));
        assert_eq!(MotionList::read(&bytes, Layout::Ps4), Err(PS4_REFUSED));
        assert_eq!(MotionList::field_table(Layout::Pc).len(), 4);
    }

    #[rstest]
    #[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "magic", at: 0 })]
    #[case::another_version(
        |mut b: Vec<u8>| { b[4] = 66; b },
        Error::Unexpected { what: "version", at: 4, found: 66, expected: 67 }
    )]
    #[case::an_entry_into_the_table(
        |mut b: Vec<u8>| { b[8] = 4; b },
        Error::Invalid { what: "pmotion", why: "it does not point into the data after the tables" }
    )]
    #[case::a_table_past_the_file(
        |mut b: Vec<u8>| { b[6] = 9; b },
        Error::Invalid { what: "pmotion", why: "it does not point into the data after the tables" }
    )]
    fn a_malformed_list_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
        let bytes = list(vec![Some(0)], 8).write(Layout::Pc).expect("writes");
        assert_eq!(MotionList::read(&spoil(bytes), Layout::Pc), Err(expected));
    }

    #[test]
    fn an_entry_past_the_data_is_refused() {
        assert_eq!(
            list(vec![Some(9)], 8).write(Layout::Pc),
            Err(Error::Invalid {
                what: "pmotion",
                why: "it points past the data"
            })
        );
    }
}
