//! rGUIIconInfo: icons read and write back with the count and the name buffer's size the
//! writer computes, a file of no icon ends at its count, a count or a size past the end, a
//! name buffer that is not one name for each icon and a trailing byte are refused, and
//! another version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::gui_icon_info::{GuiIconInfo, IconInfo, IconInfos, NAME_BUFFER};
use ddon_client::{Error, Layout, Text};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn icons(names: &[&str]) -> GuiIconInfo {
    GuiIconInfo::V10000(IconInfos {
        icons: names
            .iter()
            .zip(0x31_u32..)
            .map(|(name, code)| IconInfo {
                icon_name: Text::from(*name),
                code,
            })
            .collect(),
    })
}

/// The offset of the icon count, after the magic and the version.
const COUNT: usize = 8;
/// The offset of the name buffer's size in a file of two icons.
const SIZE_OF_TWO: usize = 12 + 2 * 4;

#[rstest]
#[case::no_icon(&[], 12)]
#[case::one_icon(&["PAD_A"], 12 + 4 + 4 + 6)]
#[case::many_icons(&["PAD_A", "KB_Num0", "X"], 12 + 3 * 4 + 4 + 6 + 8 + 2)]
#[case::an_empty_name(&["", "KB"], 12 + 2 * 4 + 4 + 1 + 3)]
fn icons_round_trip(#[case] names: &[&str], #[case] length: usize) {
    let model = icons(names);
    let bytes = round_trip(&model);
    let count = u32::try_from(names.len()).expect("a count");
    assert_eq!(word(&bytes, COUNT), count, "the icon count");
    assert_eq!(bytes.len(), length);
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn the_writer_sizes_the_name_buffer() {
    let bytes = round_trip(&icons(&["PAD_A", "KB"]));
    assert_eq!(word(&bytes, SIZE_OF_TWO), 6 + 3);
    assert_eq!(&bytes[SIZE_OF_TWO + 4..], b"PAD_A\0KB\0");
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rGUIIconInfo", at: 0 })]
#[case::a_count_past_the_end(
    |b: Vec<u8>| set_word(b, COUNT, 1000),
    Error::Truncated { what: "infoNum", at: COUNT }
)]
#[case::a_size_past_the_end(
    |b: Vec<u8>| set_word(b, SIZE_OF_TWO, 10),
    Error::Truncated { what: "nameBufSize", at: SIZE_OF_TWO }
)]
#[case::a_name_buffer_of_one_name_too_few(
    |mut b: Vec<u8>| { b[SIZE_OF_TWO + 4 + 5] = b'_'; b },
    NAME_BUFFER
)]
#[case::a_name_buffer_of_one_name_too_many(
    |mut b: Vec<u8>| { b[SIZE_OF_TWO + 4 + 1] = 0; b },
    NAME_BUFFER
)]
#[case::a_name_buffer_that_no_nul_ends(
    |mut b: Vec<u8>| { b[SIZE_OF_TWO + 4 + 8] = b'_'; b },
    NAME_BUFFER
)]
#[case::a_name_buffer_of_no_byte(
    |mut b: Vec<u8>| { b.truncate(SIZE_OF_TWO); b.extend([0; 4]); b },
    Error::Truncated { what: "infoNum", at: COUNT }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: SIZE_OF_TWO + 4 + 9, count: 1 }
)]
fn malformed_icons_are_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = icons(&["PAD_A", "KB"]).write(Layout::Pc).expect("writes");
    assert_eq!(GuiIconInfo::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn a_name_that_holds_a_nul_is_not_written() {
    let model = icons(&["PAD\0A"]);
    assert!(model.write(Layout::Pc).is_err());
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&icons(&["PAD_A"]), 0x2_0000);
    let model = read.expect("reads");
    assert_eq!(
        model,
        GuiIconInfo::Unknown {
            version: 0x2_0000,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(0x2_0000)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_count("infoNum", None, Some(8))]
#[case::the_icons("mpIconInfo", Some(0x78), Some(12))]
fn the_field_table_names_each_member(
    #[case] name: &str,
    #[case] member_offset: Option<usize>,
    #[case] offset: Option<usize>,
) {
    let rows = GuiIconInfo::field_table(Layout::Pc);
    let found = row(&rows, "rGUIIconInfo", name);
    assert_eq!((found.member_offset, found.offset), (member_offset, offset));
}
