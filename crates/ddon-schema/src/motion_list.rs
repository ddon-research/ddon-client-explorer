//! rMotionList (`.lmt`): a unit's motions, 1,818 loose files on the PC client.
//!
//! `rMotionList::load` (`recompilation/src/XFramework/rMotionList.cpp:35`, its types in
//! `rMotionList.h` and `nMotion.h` from DWARF) reads the whole file as one block, `mpHdr`,
//! checks `magic` (`LMT\0`) and `version` (`DATA_VERSION`, 67), and turns each `pmotion`
//! entry that is not 0 into a pointer, then the offsets inside each `nMotion::MOTION_INFO`
//! (its parameters, sequences and key frames). `MOTION_LIST_HDR` is `magic`, `version`,
//! `motion_num` and `motion_num` pointers, 4 bytes each on the PC.
//!
//! The motions after the table are kept as bytes in the PC layout, each table entry's offset
//! into them relative to their start. The PS4 layout is the PC image widened by
//! [`crate::pc32`]'s rMotionList rules (the offsets in every `MOTION_INFO`, `MOTION_PARAM`,
//! `SEQUENCE_INFO` and `KEYFRAME_INFO` to 8 bytes, the records moved by their growth), and a
//! PS4 file is read through the PC image it narrows to. 1,273 of the 1,818 PC files cross; the
//! other 545 hold four zeros the PS4 layout cannot tell from its padding, and their PS4 write
//! is refused ([`PS4_AMBIGUOUS`]).

use crate::core::{Ctx, FieldTable, Parsed, Ps4Route, Resource, version16};
use crate::image::{absolute, relative};
use crate::pc32::motion::CROSSING;
use crate::stream::{Reader, Writer};
use crate::{Error, FieldRow, Layout, expect};
use serde::{Deserialize, Serialize};

/// `magic`, `LMT\0`.
pub const MAGIC: u32 = 0x0054_4d4c;
/// `rMotionList::DATA_VERSION`.
pub const VERSION: u16 = 67;

/// The refusal of a PS4 write that no PS4 reader could give back (see the module's text).
pub const PS4_AMBIGUOUS: Error = Error::Invalid {
    what: "the PS4 translation",
    why: crate::pc32::motion::AMBIGUOUS_WHY,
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
    /// Reads the PC layout.
    fn read_pc(bytes: &[u8]) -> Result<Self, Error> {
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

    /// Writes the PC layout.
    fn write_pc(&self) -> Result<Vec<u8>, Error> {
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
    fn fields(_layout: Layout) -> Vec<FieldRow> {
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

impl Resource for MotionList {
    const CLASS: &'static str = "rMotionList";
    const EXTENSION: &'static str = "lmt";
    const PS4: Ps4Route = Ps4Route::ViaPc(&CROSSING);
    const SEASON2_VERSION: Option<u32> = Some(version16(VERSION));

    fn parse(bytes: &[u8], _ctx: Ctx) -> Result<Parsed<Self>, Error> {
        Ok(Parsed::whole(Self::read_pc(bytes)?, bytes))
    }

    fn emit(&self, _ctx: Ctx) -> Result<Vec<u8>, Error> {
        self.write_pc()
    }
}

impl FieldTable for MotionList {
    fn field_table(layout: Layout) -> Vec<FieldRow> {
        Self::fields(layout)
    }
}

#[cfg(test)]
mod tests {
    use super::{MotionList, PS4_AMBIGUOUS};
    use crate::core::{FieldTable, Resource};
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

    /// A PC file of one `MOTION_INFO` (at 0x10) with one `KEYFRAME_INFO` and 12 bytes of key
    /// data: the keyframe straight after the motion (`kf_info` 0x4c) and the data after it, or
    /// the data first (`kf_info` 0x58). The keyframe's `key` points at the data.
    fn lmt(kf_info: u32, data: [u8; 12]) -> Vec<u8> {
        let key: u32 = if kf_info == 0x4c { 0x58 } else { 0x4c };
        let mut words = vec![0x0054_4d4c, 0x43 | 1 << 16, 0x10, 0];
        // param, param_num, two words, base_trans and base_quat, info (kf_num 1), seq_info,
        // kf_info.
        words.extend([0, 0, 7, 9]);
        words.extend([0x3333_3333; 8]);
        words.extend([1 << 16, 0, kf_info]);
        let mut bytes: Vec<u8> = words.into_iter().flat_map(u32::to_le_bytes).collect();
        let keyframe: Vec<u8> = [5, 1, key].into_iter().flat_map(u32::to_le_bytes).collect();
        if kf_info == 0x4c {
            bytes.extend(keyframe);
            bytes.extend(data);
        } else {
            bytes.extend(data);
            bytes.extend(keyframe);
        }
        bytes
    }

    #[rstest]
    #[case::no_motion(list(vec![], 0).write(Layout::Pc).expect("writes"))]
    #[case::keyframes_after_the_motion(lmt(0x4c, [0x22; 12]))]
    #[case::keyframes_after_their_data(lmt(0x58, [0x22; 12]))]
    fn a_list_crosses_to_the_ps4_layout_and_back(#[case] pc: Vec<u8>) {
        let model = MotionList::read(&pc, Layout::Pc).expect("reads");
        let ps4 = model.write(Layout::Ps4).expect("widens");
        assert!(ps4.len() >= pc.len());
        assert_eq!(MotionList::read(&ps4, Layout::Ps4).as_ref(), Ok(&model));
    }

    #[test]
    fn carried_zeros_the_ps4_layout_cannot_tell_from_its_padding_are_refused() {
        let mut data = [0x22; 12];
        data[8..].fill(0);
        let model = MotionList::read(&lmt(0x58, data), Layout::Pc).expect("reads");
        assert_eq!(model.write(Layout::Ps4), Err(PS4_AMBIGUOUS));
    }

    #[rstest]
    #[case::the_motion_padding(
        |mut b: Vec<u8>| { b[0x24] = 1; b },
        Error::NonZero { what: "a byte the PS4 translation drops", at: 0x24 }
    )]
    #[case::a_pointer_high_half(
        |mut b: Vec<u8>| { b[0xc] = 1; b },
        Error::Invalid { what: "a motion's param", why: "it runs past the image's end" }
    )]
    fn a_malformed_ps4_list_is_refused(
        #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
        #[case] expected: Error,
    ) {
        let model = MotionList::read(&lmt(0x4c, [0x22; 12]), Layout::Pc).expect("reads");
        let bytes = model.write(Layout::Ps4).expect("widens");
        assert_eq!(MotionList::read(&spoil(bytes), Layout::Ps4), Err(expected));
    }
}
