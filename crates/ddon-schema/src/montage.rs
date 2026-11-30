//! rDDOModelMontage (`.dmt`): a model's montages, the parts, colours and settings each one
//! applies, 2,038 loose files on the PC client.
//!
//! `rDDOModelMontage::load` (`recompilation/src/DD_ONLINE/prog/rDDOModelMontage.cpp:40`, its
//! types in `rDDOModelMontage.h` from DWARF) reads the whole file as one block, `mpHeader`,
//! checks `magic` (`DMT\0`) and `version` (`DATA_VERSION`, 10), and turns the header's eight
//! offsets and each `mindex` entry that is not 0 into pointers. `HEADER` is the counts
//! (`modelType`, `parts_num`, `montage_num`, `montage_max`, `color_num`, `material_num`),
//! `other` (`OTHER_INFO`, a word of bit fields) and the offsets of `parts`, `mindex` (an array
//! of `montage_max` pointers), `montage`, `color`, `hide`, `se`, `body` and `expression`; 0x44
//! bytes on the PC, whose 32-bit build has no padding after `other` (0x68 on the PS4).
//!
//! The data after the header is kept as bytes in the PC layout, each offset into it relative
//! to its start. The PS4 layout is the PC image widened by [`crate::pc32`]'s rDDOModelMontage
//! rules (the header's pointers and `mindex` to 8 bytes, the blocks placed by each side's
//! rule), and a PS4 file is read through the PC image it narrows to; every PC file crosses
//! (2,038 of 2,038).

use crate::core::{Ctx, FieldTable, Parsed, Ps4Route, Resource};
use crate::image::{absolute, relative};
use crate::pc32::montage::CROSSING;
use crate::stream::{Reader, Writer, bits};
use crate::{Error, FieldRow, Layout, expect};
use serde::{Deserialize, Serialize};

/// `magic`, `DMT\0`.
pub const MAGIC: u32 = 0x0054_4d44;
/// `rDDOModelMontage::DATA_VERSION`.
pub const VERSION: u32 = 10;
const HEADER: usize = 0x44;

/// The header's offsets, in its order.
const OFFSETS: [&str; 8] = [
    "parts",
    "mindex",
    "montage",
    "color",
    "hide",
    "se",
    "body",
    "expression",
];

/// A model montage file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelMontage {
    pub model_type: u32,
    pub parts_num: u32,
    pub montage_num: u32,
    pub montage_max: u32,
    pub color_num: u32,
    pub material_num: u32,
    /// `other.swing`.
    pub swing: bool,
    /// `other.dummy`, 31 bits.
    pub dummy: u32,
    /// The eight offsets in [`ModelMontage::data`], in the header's order (`parts`, `mindex`,
    /// `montage`, `color`, `hide`, `se`, `body`, `expression`), `None` for 0.
    pub offsets: [Option<u32>; 8],
    /// The records after the header, to the end of the file.
    #[serde(with = "crate::bytes")]
    pub data: Vec<u8>,
}

impl ModelMontage {
    /// Reads the PC layout.
    fn read_pc(bytes: &[u8]) -> Result<Self, Error> {
        let mut reader = Reader::new(bytes);
        let magic = reader.u32("magic")?;
        expect("magic", 0, magic.into(), MAGIC.into())?;
        let version = reader.u32("version")?;
        expect("version", 4, version.into(), VERSION.into())?;
        let mut counts = [0; 6];
        for count in &mut counts {
            *count = reader.u32("HEADER's counts")?;
        }
        let other = reader.u32("other")?;
        let mut offsets = [None; 8];
        for (slot, what) in offsets.iter_mut().zip(OFFSETS) {
            *slot = relative(reader.u32(what)?, HEADER, bytes.len(), what)?;
        }
        let data = reader.take(reader.remaining(), "the data")?.to_vec();
        let [
            model_type,
            parts_num,
            montage_num,
            montage_max,
            color_num,
            material_num,
        ] = counts;
        Ok(Self {
            model_type,
            parts_num,
            montage_num,
            montage_max,
            color_num,
            material_num,
            swing: bits(other, 0, 1) == 1,
            dummy: bits(other, 1, 31),
            offsets,
            data,
        })
    }

    /// Writes the PC layout.
    fn write_pc(&self) -> Result<Vec<u8>, Error> {
        if self.dummy >> 31 != 0 {
            return Err(Error::Overflow {
                what: "other.dummy",
            });
        }
        let end = HEADER + self.data.len();
        let mut writer = Writer::default();
        writer.u32(MAGIC);
        writer.u32(VERSION);
        for count in [
            self.model_type,
            self.parts_num,
            self.montage_num,
            self.montage_max,
            self.color_num,
            self.material_num,
        ] {
            writer.u32(count);
        }
        writer.u32(u32::from(self.swing) | self.dummy << 1);
        for (offset, what) in self.offsets.iter().zip(OFFSETS) {
            writer.u32(absolute(*offset, HEADER, end, what)?);
        }
        writer.bytes.extend_from_slice(&self.data);
        Ok(writer.bytes)
    }

    /// The field table of the PC layout's `HEADER`, each field's PS4 offset from DWARF beside
    /// it.
    fn fields(_layout: Layout) -> Vec<FieldRow> {
        let counts = [
            "magic",
            "version",
            "modelType",
            "parts_num",
            "montage_num",
            "montage_max",
            "color_num",
            "material_num",
            "other",
        ];
        let rows = counts.into_iter().map(|name| (name, 0));
        let pointers = OFFSETS.into_iter().map(|name| (name, 1));
        rows.chain(pointers)
            .enumerate()
            .map(|(index, (name, pointer))| FieldRow {
                record: "HEADER",
                name,
                kind: "u32",
                offset: Some(4 * index),
                width: Some(4),
                // The PS4's pointers are 8 bytes from 0x28.
                member_offset: Some(if pointer == 0 {
                    4 * index
                } else {
                    0x28 + 8 * (index - counts.len())
                }),
            })
            .collect()
    }
}

impl Resource for ModelMontage {
    const CLASS: &'static str = "rDDOModelMontage";
    const EXTENSION: &'static str = "dmt";
    const PS4: Ps4Route = Ps4Route::ViaPc(&CROSSING);
    const SEASON2_VERSION: Option<u32> = Some(VERSION);

    fn parse(bytes: &[u8], _ctx: Ctx) -> Result<Parsed<Self>, Error> {
        Ok(Parsed::whole(Self::read_pc(bytes)?, bytes))
    }

    fn emit(&self, _ctx: Ctx) -> Result<Vec<u8>, Error> {
        self.write_pc()
    }
}

impl FieldTable for ModelMontage {
    fn field_table(layout: Layout) -> Vec<FieldRow> {
        Self::fields(layout)
    }
}

#[cfg(test)]
mod tests {
    use super::ModelMontage;
    use crate::core::{FieldTable, Resource};
    use crate::{Error, Layout};
    use rstest::rstest;

    fn montage(offsets: [Option<u32>; 8], data: usize) -> ModelMontage {
        ModelMontage {
            model_type: 5,
            parts_num: 3,
            montage_num: 3,
            montage_max: 3,
            color_num: 16,
            material_num: 2,
            swing: true,
            dummy: 0x7fff_ffff,
            offsets,
            data: vec![0x6e; data],
        }
    }

    #[rstest]
    #[case::no_data(montage([None; 8], 0))]
    #[case::one_offset(montage([Some(0), None, None, None, None, None, None, None], 4))]
    #[case::every_offset(montage([Some(12); 8], 12))]
    fn a_montage_round_trips_in_the_pc_layout(#[case] model: ModelMontage) {
        let bytes = model.write(Layout::Pc).expect("writes");
        assert_eq!(bytes.len(), 0x44 + model.data.len());
        assert_eq!(ModelMontage::read(&bytes, Layout::Pc).as_ref(), Ok(&model));
        let json = serde_json::to_string(&model).expect("serializes");
        assert_eq!(
            serde_json::from_str::<ModelMontage>(&json).expect("and back"),
            model
        );
        let table = ModelMontage::field_table(Layout::Pc);
        assert_eq!(table.last().and_then(|row| row.member_offset), Some(0x60));
    }

    #[rstest]
    #[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "magic", at: 0 })]
    #[case::another_version(
        |mut b: Vec<u8>| { b[4] = 9; b },
        Error::Unexpected { what: "version", at: 4, found: 9, expected: 10 }
    )]
    #[case::an_offset_into_the_header(
        |mut b: Vec<u8>| { b[0x24] = 0x10; b },
        Error::Invalid { what: "parts", why: "it does not point into the data after the tables" }
    )]
    fn a_malformed_montage_is_refused(
        #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
        #[case] expected: Error,
    ) {
        let model = montage([Some(0), None, None, None, None, None, None, None], 4);
        let bytes = model.write(Layout::Pc).expect("writes");
        assert_eq!(ModelMontage::read(&spoil(bytes), Layout::Pc), Err(expected));
    }

    #[rstest]
    #[case::dummy_past_31_bits(ModelMontage { dummy: 1 << 31, ..montage([None; 8], 0) }, Error::Overflow { what: "other.dummy" })]
    #[case::an_offset_past_the_data(
        montage([None, Some(5), None, None, None, None, None, None], 4),
        Error::Invalid { what: "mindex", why: "it points past the data" }
    )]
    fn a_montage_the_format_cannot_hold_is_refused(
        #[case] model: ModelMontage,
        #[case] expected: Error,
    ) {
        assert_eq!(model.write(Layout::Pc), Err(expected));
    }

    /// A montage laid out as every PC file is: `parts` at the 16-byte boundary after the
    /// header, `mindex` and `montage` straight after, the rest from the next 16-byte boundary.
    fn shaped(parts: u32, montages: u32, rest: usize) -> ModelMontage {
        let parts_at = 0x50 - 0x44;
        let mindex_at = parts_at + 12 * parts;
        let montage_at = mindex_at + 4 * montages;
        let rest_at = (0x44 + montage_at + 0x28 * montages).next_multiple_of(16) - 0x44;
        let mut data = vec![0; usize::try_from(rest_at).expect("small")];
        for index in 0..usize::try_from(parts).expect("small") {
            data[usize::try_from(parts_at).expect("small") + 12 * index] = 0x11;
        }
        for index in 0..montages {
            let at = usize::try_from(mindex_at + 4 * index).expect("small");
            let entry = 0x44 + montage_at + 0x28 * index;
            data[at..at + 4].copy_from_slice(&entry.to_le_bytes());
        }
        data.extend(std::iter::repeat_n(0x6e, rest));
        let pointer = |at: u32| Some(at);
        // Every PC file's pointers after `montage` point into the rest, or at its end.
        let rest_pointer = Some(rest_at);
        ModelMontage {
            parts_num: parts,
            montage_num: montages,
            montage_max: montages,
            offsets: [
                pointer(parts_at),
                pointer(mindex_at),
                pointer(montage_at),
                rest_pointer,
                rest_pointer,
                rest_pointer,
                rest_pointer,
                rest_pointer,
            ],
            data,
            ..montage([None; 8], 0)
        }
    }

    #[rstest]
    #[case::no_part(shaped(0, 0, 0))]
    #[case::one_of_each(shaped(1, 1, 4))]
    #[case::many(shaped(3, 2, 40))]
    fn a_montage_crosses_to_the_ps4_layout_and_back(#[case] model: ModelMontage) {
        let ps4 = model.write(Layout::Ps4).expect("widens");
        assert_eq!(ModelMontage::read(&ps4, Layout::Ps4).as_ref(), Ok(&model));
        let pc = model.write(Layout::Pc).expect("writes");
        assert!(ps4.len() > pc.len());
    }

    #[rstest]
    #[case::the_header_padding(
        |mut b: Vec<u8>| { b[0x24] = 1; b },
        Error::NonZero { what: "a byte the PS4 translation drops", at: 0x24 }
    )]
    #[case::parts_moved(
        |mut b: Vec<u8>| { b[0x28] = 0x80; b },
        Error::Invalid { what: "the PS4 translation", why: "a header offset not where its block's rule puts it" }
    )]
    #[case::another_magic(
        |mut b: Vec<u8>| { b[0] = 0; b },
        Error::Invalid { what: "the PS4 translation", why: "no DMT magic of version 10" }
    )]
    fn a_malformed_ps4_montage_is_refused(
        #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
        #[case] expected: Error,
    ) {
        let bytes = shaped(1, 1, 4).write(Layout::Ps4).expect("widens");
        assert_eq!(
            ModelMontage::read(&spoil(bytes), Layout::Ps4),
            Err(expected)
        );
    }
}
