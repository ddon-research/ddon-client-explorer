//! The rTbl2 classes: each value's read and its refusals, a table's head, lists, arrays, an
//! embedded table, the version as data, and the field table, through generated classes.

use binrw::{BinReaderExt, BinWriterExt};
use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::tbl2::types::{Array, Bool, Bool32, F32, Interleaved, List, ResPtr, Words};
use ddon_client::tbl2::{
    AIPawnActNoSwitch, AIPawnActNoSwitchHead, AreaMasterSpotDetailData, CAIPawnActNoSwitch,
    CAreaMasterSpotDetailData, CChildRegionStatusParamList, CSpotItemData, ChildRegionStatusParam,
    ChildRegionStatusParamList, ResourceRef, Tbl2Body, UNREAD,
};
use ddon_client::{Error, FieldRow, Layout, Text};
use rstest::rstest;
use std::io::Cursor;

/// `bytes` read as a `T` and written back: the value when the bytes come back, or the refusal.
fn round_trip<T>(bytes: &[u8]) -> Result<T, Error>
where
    T: for<'a> binrw::BinRead<Args<'a> = ()> + for<'a> binrw::BinWrite<Args<'a> = ()>,
{
    let value: T = Cursor::new(bytes).read_le().map_err(Error::from)?;
    let mut out = Cursor::new(Vec::new());
    out.write_le(&value).map_err(Error::from)?;
    let differs = Error::Invalid {
        what: "the round trip",
        why: "the written bytes differ from the read",
    };
    (out.into_inner() == bytes).then_some(value).ok_or(differs)
}

#[rstest]
#[case::false_(&[0], Ok(Bool(false)))]
#[case::true_(&[1], Ok(Bool(true)))]
#[case::another_byte(&[2], Err(Error::Unexpected { what: "a bool", at: 0, found: 2, expected: 1 }))]
fn a_bool_is_one_byte_of_0_or_1(#[case] bytes: &[u8], #[case] expected: Result<Bool, Error>) {
    assert_eq!(round_trip::<Bool>(bytes), expected);
}

#[rstest]
#[case::true_(&[1, 0, 0, 0], Ok(Bool32(true)))]
#[case::another_word(&[0, 1, 0, 0], Err(Error::Unexpected { what: "a bool", at: 0, found: 0x100, expected: 1 }))]
fn a_bool32_is_a_word_of_0_or_1(#[case] bytes: &[u8], #[case] expected: Result<Bool32, Error>) {
    assert_eq!(round_trip::<Bool32>(bytes), expected);
}

#[rstest]
#[case::empty(&[0], Text::from(""))]
#[case::utf8(b"ab\0", Text::from("ab"))]
#[case::code_page_932(&[0x94, 0xad, 0], Text::from(&[0x94, 0xad][..]))]
fn a_string_reads_to_its_nul(#[case] bytes: &[u8], #[case] expected: Text) {
    assert_eq!(round_trip::<Text>(bytes), Ok(expected));
}

#[test]
fn a_string_holding_a_nul_is_not_written() {
    let mut out = Cursor::new(Vec::new());
    let refused = out.write_le(&Text::from("a\0b")).map_err(Error::from);
    assert_eq!(
        refused,
        Err(Error::Invalid {
            what: "a string",
            why: "a string holds a NUL"
        })
    );
}

#[rstest]
#[case::none(&[0], ResPtr(None))]
#[case::a_resource(b"rTex\0a\\b\0", ResPtr(Some(ResourceRef { class: Text::from("rTex"), path: Text::from("a\\b") })))]
fn a_resource_names_its_class_and_path(#[case] bytes: &[u8], #[case] expected: ResPtr) {
    assert_eq!(round_trip::<ResPtr>(bytes), Ok(expected));
}

#[test]
fn a_resource_of_an_empty_class_is_not_written() {
    let resource = ResPtr(Some(ResourceRef {
        class: Text::from(""),
        path: Text::from("p"),
    }));
    let mut out = Cursor::new(Vec::new());
    assert_eq!(
        out.write_le(&resource).map_err(Error::from),
        Err(Error::Invalid {
            what: "a resource's class",
            why: "an empty class name reads back as no resource",
        })
    );
}

#[rstest]
#[case::no_word(&[0, 0, 0, 0], Ok(Words(vec![])))]
#[case::two_words(&[2, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0], Ok(Words(vec![1, 2])))]
#[case::more_words_than_the_file_holds(
    &[3, 0, 0, 0, 1, 0, 0, 0],
    Err(Error::Truncated { what: "a bit set's word count", at: 0 })
)]
fn a_bit_set_is_counted_words(#[case] bytes: &[u8], #[case] expected: Result<Words, Error>) {
    assert_eq!(round_trip::<Words>(bytes), expected);
}

#[rstest]
#[case::empty(&[0, 0, 0, 0], Ok(List(vec![])))]
#[case::two(&[2, 0, 0, 0, 7, 9], Ok(List(vec![7, 9])))]
#[case::more_than_the_file_holds(&[3, 0, 0, 0, 7], Err(Error::Truncated { what: "a list's count", at: 0 }))]
fn a_list_is_counted_records(#[case] bytes: &[u8], #[case] expected: Result<List<u8>, Error>) {
    assert_eq!(round_trip::<List<u8>>(bytes), expected);
}

#[test]
fn interleaved_arrays_read_in_turn_and_give_each_array() {
    let bytes = [1, 10, 2, 20, 3, 30];
    let read = round_trip::<Interleaved<u8, 2, 3>>(&bytes).expect("reads");
    assert_eq!(read.column(0), Some([1, 2, 3]));
    assert_eq!(read.column(1), Some([10, 20, 30]));
    assert_eq!(read.column(2), None);
    let json = serde_json::to_string(&read).expect("serializes");
    assert_eq!(json, "[[1,10],[2,20],[3,30]]");
    assert_eq!(
        serde_json::from_str::<Interleaved<u8, 2, 3>>(&json).expect("and back"),
        read
    );
    assert!(serde_json::from_str::<Array<u8, 3>>("[1,2]").is_err());
}

#[test]
fn a_float_keeps_its_bits_in_a_document() {
    let nan = F32(f32::from_bits(0xffc0_1234));
    let json = serde_json::to_string(&nan).expect("serializes");
    assert_eq!(json, "\"nan:0xffc01234\"");
    let back: F32 = serde_json::from_str(&json).expect("and back");
    assert_eq!(back.0.to_bits(), nan.0.to_bits());
}

fn switch(records: u32) -> AIPawnActNoSwitch {
    AIPawnActNoSwitch::V5(Tbl2Body {
        head: AIPawnActNoSwitchHead { magic: 0x1234 },
        records: (0..records)
            .map(|index| CAIPawnActNoSwitch {
                em_act_no: index,
                pw_act_no: 9,
                type_flag: Words((0..index).collect()),
            })
            .collect(),
    })
}

#[rstest]
#[case::no_record(switch(0), 12)]
#[case::one(switch(1), 12 + 12)]
#[case::many(switch(3), 12 + 12 * 3 + 4 * 3)]
fn a_table_with_a_head_round_trips_in_both_layouts(
    #[case] model: AIPawnActNoSwitch,
    #[case] size: usize,
) {
    for layout in Layout::ALL {
        let bytes = model.write(layout).expect("writes");
        assert_eq!(bytes.len(), size);
        assert_eq!(bytes[..4], 5u32.to_le_bytes());
        assert_eq!(AIPawnActNoSwitch::read(&bytes, layout).as_ref(), Ok(&model));
    }
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
    let json = serde_json::to_string(&model).expect("serializes");
    assert_eq!(
        serde_json::from_str::<AIPawnActNoSwitch>(&json).expect("back"),
        model
    );
}

#[rstest]
#[case::another_version(&[6, 0, 0, 0, 1, 2], Ok(AIPawnActNoSwitch::Unknown { version: 6, bytes: Rest(vec![1, 2]) }))]
#[case::a_version_alone(&[4, 0, 0, 0], Ok(AIPawnActNoSwitch::Unknown { version: 4, bytes: Rest(vec![]) }))]
#[case::cut_in_the_version(&[5, 0], Err(Error::Truncated { what: "rAIPawnActNoSwitch", at: 0 }))]
#[case::cut_in_a_record(
    &[5, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 7],
    Err(Error::Truncated { what: "rAIPawnActNoSwitch", at: 0 })
)]
fn a_table_of_another_version_reads_as_bytes(
    #[case] bytes: &[u8],
    #[case] expected: Result<AIPawnActNoSwitch, Error>,
) {
    let read = AIPawnActNoSwitch::read(bytes, Layout::Pc);
    assert_eq!(read, expected);
    if let Ok(model) = read {
        assert_eq!(model.write(Layout::Pc).as_deref(), Ok(bytes));
        assert!(matches!(
            model.version_status(&ddon_client::Layout::Pc.into()),
            VersionStatus::Uncited(_)
        ));
    }
}

#[test]
fn a_record_embeds_a_whole_table() {
    let model = ChildRegionStatusParamList::V65(Tbl2Body {
        head: (),
        records: vec![CChildRegionStatusParamList {
            mp_child_region: ChildRegionStatusParam::V65(Tbl2Body {
                head: (),
                records: vec![],
            }),
            status_no: 1,
            status_type: 2,
            status_prio: -3,
        }],
    });
    let bytes = model.write(Layout::Pc).expect("writes");
    assert_eq!(bytes[8..16], [65, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(
        ChildRegionStatusParamList::read(&bytes, Layout::Pc),
        Ok(model)
    );
}

#[test]
fn a_record_holds_lists_of_its_elements() {
    let item = CSpotItemData {
        item_id: 3,
        is_feature: Bool(true),
        is_cannot_pawn_take: Bool(false),
    };
    let model = AreaMasterSpotDetailData::V4(Tbl2Body {
        head: (),
        records: vec![CAreaMasterSpotDetailData {
            spot_id: 1,
            item_array: List(vec![item.clone(), item]),
            enemy_array: List(vec![]),
        }],
    });
    let bytes = model.write(Layout::Pc).expect("writes");
    assert_eq!(
        AreaMasterSpotDetailData::read(&bytes, Layout::Pc),
        Ok(model)
    );
}

const fn row(
    record: &'static str,
    name: &'static str,
    kind: &'static str,
    offset: Option<usize>,
    width: Option<usize>,
    member_offset: Option<usize>,
) -> FieldRow {
    FieldRow {
        record,
        name,
        kind,
        offset,
        width,
        member_offset,
    }
}

#[test]
fn the_field_table_lists_the_version_head_count_and_record() {
    assert_eq!(
        AIPawnActNoSwitch::field_table(Layout::Pc),
        vec![
            row("rTbl2", "version", "u32", Some(0), Some(4), None),
            row("rAIPawnActNoSwitch", "magic", "u32", Some(4), Some(4), None),
            row("rTbl2", "count", "u32", Some(8), Some(4), None),
            row(
                "cAIPawnActNoSwitch",
                "mEmActNo",
                "u32",
                Some(0),
                Some(4),
                Some(0x8)
            ),
            row(
                "cAIPawnActNoSwitch",
                "mPwActNo",
                "u32",
                Some(4),
                Some(4),
                Some(0xc)
            ),
            row(
                "cAIPawnActNoSwitch",
                "mTypeFlag",
                "words",
                Some(8),
                None,
                Some(0x10)
            ),
        ]
    );
}

#[test]
fn a_list_s_element_rows_follow_the_record_s() {
    let rows = AreaMasterSpotDetailData::field_table(Layout::Pc);
    let records: Vec<_> = rows.iter().map(|row| (row.record, row.name)).collect();
    assert_eq!(
        records[..6],
        [
            ("rTbl2", "version"),
            ("rTbl2", "count"),
            ("cAreaMasterSpotDetailData", "mSpotId"),
            ("cAreaMasterSpotDetailData", "mItemArray"),
            ("cAreaMasterSpotDetailData", "mEnemyArray"),
            ("cSpotItemData", "mItemId"),
        ]
    );
}

#[test]
fn an_unread_class_says_why() {
    assert!(UNREAD.iter().all(|unread| !unread.reason.is_empty()));
}
