//! rZone (`.zon`): a stage's zones, their shapes, groups and contents, 3,141 loose files on the
//! PC client.
//!
//! `rZone::load` (`recompilation/src/XFramework/rZone.cpp:38`) reads, through an
//! `MtDataReader`: `DATA_MAGIC` (`zon\0`) and `DATA_VERSION` (2016020100), `mBroadPhaseMode`,
//! the category's name (a `u32` length and that many bytes, into a 512-byte buffer it ends
//! with a NUL), `mCategoryDtiID` and `mCategoryAttribute`; then `cMemoryHeader::load` (line
//! 461: the layout and group infos and the counts that size the rest), the contents pool (an
//! `MtSerializer` binary object graph, `nZone::cContentsPool::load`, `nZone.cpp:3058`), each
//! layout element's `loadBinary`, each group manager's, the grid with broad-phase mode 2, and
//! the global layout index and unique id arrays. `rZone::save` writes the same.
//!
//! The header is typed and the body after it kept as bytes: its sizes come from the memory
//! header, and its contents pool is XFS, whose PS4 layout differs (pointer-sized words) and
//! which this reader does not decode inside the body yet. So this class reads and writes the
//! PC layout only and refuses the PS4 one.

use crate::stream::{Reader, Writer};
use crate::{Error, FieldRow, Layout, Text, expect};
use serde::{Deserialize, Serialize};

/// `DATA_MAGIC`, `zon\0`.
pub const MAGIC: u32 = 7_237_498;
/// `DATA_VERSION`.
pub const VERSION: u32 = 2_016_020_100;
/// The load's buffer for the category's name, its NUL included.
const NAME_BUFFER: usize = 512;

/// The PS4 layout's refusal.
pub const PS4_REFUSED: Error = Error::Invalid {
    what: "rZone's PS4 layout",
    why: "its body holds an XFS contents pool kept as bytes",
};

/// A zone file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Zone {
    /// `mBroadPhaseMode`.
    pub broad_phase_mode: u32,
    /// `mCategoryName`.
    pub category_name: Text,
    /// `mCategoryDtiID`.
    pub category_dti_id: u32,
    /// `mCategoryAttribute`.
    pub category_attribute: u32,
    /// The memory header and everything after it.
    #[serde(with = "crate::bytes")]
    pub body: Vec<u8>,
}

impl Zone {
    /// Reads a `.zon` file in the PC layout; the PS4 one is refused ([`PS4_REFUSED`]).
    pub fn read(bytes: &[u8], layout: Layout) -> Result<Self, Error> {
        if layout == Layout::Ps4 {
            return Err(PS4_REFUSED);
        }
        let mut reader = Reader::new(bytes);
        let magic = reader.u32("DATA_MAGIC")?;
        expect("DATA_MAGIC", 0, magic.into(), MAGIC.into())?;
        let version = reader.u32("DATA_VERSION")?;
        expect("DATA_VERSION", 4, version.into(), VERSION.into())?;
        let broad_phase_mode = reader.u32("mBroadPhaseMode")?;
        let length =
            usize::try_from(reader.u32("the category name's length")?).unwrap_or(usize::MAX);
        if length >= NAME_BUFFER {
            return Err(Error::Invalid {
                what: "the category name",
                why: "it does not fit the load's 512-byte buffer with its NUL",
            });
        }
        let category_name = Text::from(reader.take(length, "the category name")?);
        let category_dti_id = reader.u32("mCategoryDtiID")?;
        let category_attribute = reader.u32("mCategoryAttribute")?;
        let body = reader.take(reader.remaining(), "the body")?.to_vec();
        Ok(Self {
            broad_phase_mode,
            category_name,
            category_dti_id,
            category_attribute,
            body,
        })
    }

    /// Writes the file in the PC layout; the PS4 one is refused ([`PS4_REFUSED`]).
    pub fn write(&self, layout: Layout) -> Result<Vec<u8>, Error> {
        if layout == Layout::Ps4 {
            return Err(PS4_REFUSED);
        }
        let name = self.category_name.as_bytes();
        if name.len() >= NAME_BUFFER {
            return Err(Error::Overflow {
                what: "the category name",
            });
        }
        let mut writer = Writer::default();
        writer.u32(MAGIC);
        writer.u32(VERSION);
        writer.u32(self.broad_phase_mode);
        writer.u32(Writer::len32(name.len(), "the category name's length")?);
        writer.bytes.extend_from_slice(name);
        writer.u32(self.category_dti_id);
        writer.u32(self.category_attribute);
        writer.bytes.extend_from_slice(&self.body);
        Ok(writer.bytes)
    }

    /// The field table of the header.
    pub fn field_table(_layout: Layout) -> Vec<FieldRow> {
        let row = |name, kind, offset, width, member| FieldRow {
            record: "rZone",
            name,
            kind,
            offset,
            width,
            member_offset: member,
        };
        vec![
            row("DATA_MAGIC", "u32", Some(0), Some(4), None),
            row("DATA_VERSION", "u32", Some(4), Some(4), None),
            row("mBroadPhaseMode", "u32", Some(8), Some(4), Some(0xec)),
            row("CategoryNameLen", "u32", Some(0xc), Some(4), None),
            row(
                "mCategoryName",
                "char[CategoryNameLen]",
                Some(0x10),
                None,
                None,
            ),
            row("mCategoryDtiID", "u32", None, Some(4), Some(0x80)),
            row("mCategoryAttribute", "u32", None, Some(4), Some(0x74)),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::{PS4_REFUSED, VERSION, Zone};
    use crate::{Error, Layout, Text};
    use rstest::rstest;

    fn zone(name: &str, body: usize) -> Zone {
        Zone {
            broad_phase_mode: 2,
            category_name: Text::from(name),
            category_dti_id: 0x0bef_f9c0,
            category_attribute: 0x117ff,
            body: vec![1; body],
        }
    }

    #[rstest]
    #[case::empty(zone("", 0))]
    #[case::a_category(zone("SoundTrigger", 12))]
    #[case::the_longest_name(zone(&"a".repeat(511), 1))]
    fn a_zone_round_trips_in_the_pc_layout(#[case] model: Zone) {
        let bytes = model.write(Layout::Pc).expect("writes");
        assert_eq!(Zone::read(&bytes, Layout::Pc).as_ref(), Ok(&model));
        let json = serde_json::to_string(&model).expect("serializes");
        assert_eq!(
            serde_json::from_str::<Zone>(&json).expect("and back"),
            model
        );
        assert_eq!(model.write(Layout::Ps4), Err(PS4_REFUSED));
        assert_eq!(Zone::read(&bytes, Layout::Ps4), Err(PS4_REFUSED));
        assert_eq!(Zone::field_table(Layout::Pc).len(), 7);
    }

    #[rstest]
    #[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "DATA_MAGIC", at: 0 })]
    #[case::another_version(
        |mut b: Vec<u8>| { b[4] = 0; b },
        Error::Unexpected { what: "DATA_VERSION", at: 4, found: u64::from(VERSION & !0xff), expected: VERSION.into() }
    )]
    #[case::a_name_past_the_buffer(
        |mut b: Vec<u8>| { b[0xc..0x10].copy_from_slice(&512u32.to_le_bytes()); b },
        Error::Invalid { what: "the category name", why: "it does not fit the load's 512-byte buffer with its NUL" }
    )]
    #[case::a_name_past_the_file(
        |mut b: Vec<u8>| { b[0xc] = 200; b },
        Error::Truncated { what: "the category name", at: 0x10 }
    )]
    fn a_malformed_zone_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
        let bytes = zone("Zone", 4).write(Layout::Pc).expect("writes");
        assert_eq!(Zone::read(&spoil(bytes), Layout::Pc), Err(expected));
    }

    #[test]
    fn a_name_the_buffer_cannot_hold_is_refused() {
        assert_eq!(
            zone(&"a".repeat(512), 0).write(Layout::Pc),
            Err(Error::Overflow {
                what: "the category name"
            })
        );
    }
}
