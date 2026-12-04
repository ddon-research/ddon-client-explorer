//! rArchiveListArray: its tags round-trip in both layouts with the paths and node arrays they
//! point to, the paths and nodes read through the tags, data the tags' blocks do not cover
//! exactly is refused, and a malformed file is refused in each layout.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::Text;
use ddon_client::archive_list::{
    ArchiveList, ArchiveListArray, ArchiveListNode, ArchiveListTag, BLOCKS, ListBlock, tag_id,
    target_tag_no,
};
use ddon_client::core::{FieldTable, RelOffset, Resource, Rest, VersionStatus};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

/// A tag whose path lies at `path` in the data and whose one node at `nodes`, no node when
/// `nodes` is `None`.
fn tag(tag_id: u32, path: Option<u32>, nodes: Option<u32>) -> ArchiveListTag {
    ArchiveListTag {
        arc_path: RelOffset(path),
        tag_id,
        group: 2,
        kind: 3,
        node_num: u32::from(nodes.is_some()),
        node_array: RelOffset(nodes),
    }
}

fn list(tags: Vec<ArchiveListTag>, data: Vec<ListBlock>) -> ArchiveListArray {
    ArchiveListArray::V11(ArchiveList {
        magic_no: 0,
        conv_hash: 0x1234_5678,
        target_tag_no: 0x7f,
        tags,
        data,
    })
}

/// A path block.
fn path(text: &str) -> ListBlock {
    ListBlock::Path(Text::from(text))
}

/// A block of one node.
fn node() -> ListBlock {
    ListBlock::Nodes(vec![ArchiveListNode {
        search_id: 0x5a5a_5a5a,
        tag_id: 0x4b07_8874,
        res_id: 0x0123_4567_89ab_cdef,
        dbg_res_data: 0,
    }])
}

/// `em\em0101` and its NUL (10 bytes), then one node of 0x18 bytes.
fn data() -> Vec<ListBlock> {
    vec![path("em\\em0101"), node()]
}

#[rstest]
#[case::no_tag_and_no_data(list(vec![], vec![]))]
#[case::one_tag(list(vec![tag(0x4b07_8874, Some(0), Some(10))], data()))]
#[case::many_tags(list(
    vec![tag(1, Some(0), Some(10)), tag(2, Some(0), Some(10)), tag(3, None, None)],
    data(),
))]
#[case::the_nodes_first(list(vec![tag(1, Some(0x18), Some(0))], vec![node(), path("a")]))]
#[case::an_empty_path(list(vec![tag(1, Some(0), None)], vec![path("")]))]
fn a_list_round_trips_in_both_layouts(#[case] model: ArchiveListArray) {
    let pc = round_trip(&model);
    let list = model.list().expect("version 11");
    let tags = list.tags.len();
    let data: usize = list
        .data
        .iter()
        .map(|block| match block {
            ListBlock::Path(path) => path.as_bytes().len() + 1,
            ListBlock::Nodes(nodes) => 0x18 * nodes.len(),
        })
        .sum();
    assert_eq!(pc.len(), 0x10 + 0x18 * tags + data);
    let ps4 = model.write(Layout::Ps4).expect("widens");
    assert_eq!(ps4.len(), 0x10 + 0x20 * tags + data);
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn a_tag_holds_offsets_from_the_file_s_start_in_each_layout() {
    let model = list(vec![tag(7, Some(0), Some(10)), tag(8, None, None)], data());
    let pc = model.write(Layout::Pc).expect("writes");
    let ps4 = model.write(Layout::Ps4).expect("widens");
    assert_eq!(
        [0, 0xc, 0x10, 0x14, 0x24].map(|at| word(&pc, at)),
        [11, 0x007f_0002, 0x40, 7, 0x4a]
    );
    assert_eq!(
        [0x10, 0x14, 0x18, 0x28, 0x2c].map(|at| word(&ps4, at)),
        [0x50, 0, 7, 0x5a, 0]
    );
    assert_eq!(word(&pc, 0x28), 0);
}

#[test]
fn the_paths_and_nodes_read_through_the_tags() {
    let model = list(
        vec![tag(0x4b07_8874, Some(0), Some(10)), tag(5, None, None)],
        data(),
    );
    let list = model.list().expect("version 11");
    let found = list.tag(0x4b07_8874).expect("the tag");
    assert_eq!(
        list.arc_path(found),
        Some(&Text::Utf8("em\\em0101".to_owned()))
    );
    assert_eq!(list.nodes(found).len(), 1);
    assert_eq!(list.arc_path(&list.tags[1]), None);
    assert_eq!(list.nodes(&list.tags[1]), []);
    assert_eq!(list.tag(6), None);
    assert_eq!(target_tag_no(0x4b07_8874), 0x74);
    assert_eq!(list.arc_path(&tag(1, Some(3), None)), None);
    assert_eq!(list.arc_path(&tag(1, Some(10), None)), None);
}

#[rstest]
#[case::an_earlier_version(10)]
#[case::a_later_version(12)]
fn another_version_reads_and_writes_back_as_bytes(#[case] version: u32) {
    let model = list(vec![tag(1, Some(0), None)], vec![path("a")]);
    let bytes = set_word(model.write(Layout::Pc).expect("writes"), 0, version);
    let read = ArchiveListArray::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(
        read,
        ArchiveListArray::Unknown {
            version,
            bytes: Rest(bytes[4..].to_vec())
        }
    );
    assert_eq!(
        read.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(version)
    );
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
}

const OUTSIDE: Error = Error::Invalid {
    what: "mpArcPath",
    why: "it does not point into the data after the tables",
};

#[rstest]
#[case::an_offset_into_the_tags(|b: Vec<u8>| set_word(b, 0x10, 0x14), OUTSIDE)]
#[case::an_offset_past_the_file(|b: Vec<u8>| set_word(b, 0x10, 0x100), OUTSIDE)]
#[case::more_tags_than_the_file_holds(|b: Vec<u8>| set_word(b, 0xc, 0x007f_0009), OUTSIDE)]
#[case::a_byte_no_tag_points_to(|b: Vec<u8>| [b, vec![0]].concat(), BLOCKS)]
#[case::a_path_into_another(|b: Vec<u8>| set_word(b, 0x10, 0x2b), BLOCKS)]
#[case::a_node_more(|b: Vec<u8>| set_word(b, 0x20, 2), BLOCKS)]
#[case::nodes_into_the_path(|b: Vec<u8>| set_word(b, 0x24, 0x29), BLOCKS)]
#[case::a_path_without_a_nul(
    |b: Vec<u8>| [&set_word(set_word(b, 0x20, 0), 0x24, 0)[..0x28], b"em"].concat(),
    Error::Invalid { what: "mpArcPath", why: "no NUL ends its string before the end of the file" }
)]
#[case::nodes_at_a_null_pointer(
    |b: Vec<u8>| set_word(b, 0x24, 0),
    Error::Invalid { what: "mpNodeArray", why: "a null pointer with nodes" }
)]
fn a_malformed_pc_list_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    // One tag at 0x10, the path at 0x28, the node at 0x32.
    let bytes = list(vec![tag(1, Some(0), Some(10))], data())
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(
        ArchiveListArray::read(&spoil(bytes), Layout::Pc),
        Err(expected)
    );
}

#[rstest]
#[case::a_block_no_tag_points_to(list(vec![], vec![path("a")]))]
#[case::a_tag_pointing_to_no_block(list(vec![tag(1, Some(0), Some(10))], vec![path("em\\em0101")]))]
#[case::the_blocks_out_of_their_order(list(vec![tag(1, Some(0), Some(10))], vec![node(), path("em\\em0101")]))]
fn blocks_the_tags_do_not_point_to_are_not_written(#[case] model: ArchiveListArray) {
    assert_eq!(model.write(Layout::Pc), Err(BLOCKS));
}

#[test]
fn a_path_with_a_nul_is_not_written() {
    let model = list(vec![tag(1, Some(0), None)], vec![path("a\0b")]);
    assert_eq!(
        model.write(Layout::Pc),
        Err(Error::Invalid {
            what: "mpArcPath",
            why: "no NUL ends its string before the end of the file"
        })
    );
}

#[rstest]
#[case::a_pointer_s_high_half(
    |b: Vec<u8>| set_word(b, 0x14, 1),
    Error::Invalid { what: "the PS4 translation", why: "an offset to no record and not into the rest" }
)]
#[case::an_offset_inside_a_tag(
    |b: Vec<u8>| set_word(b, 0x10, 0x14),
    Error::Invalid { what: "the PS4 translation", why: "an offset to no record and not into the rest" }
)]
#[case::a_truncated_tag(
    |mut b: Vec<u8>| { b.truncate(0x28); b },
    Error::Invalid { what: "the records", why: "it runs past the image's end" }
)]
#[case::another_version(
    |b: Vec<u8>| set_word(b, 0, 12),
    Error::Invalid { what: "the PS4 translation", why: "no rArchiveListArray version 11" }
)]
fn a_malformed_ps4_list_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = list(vec![tag(1, Some(0), Some(10))], data())
        .write(Layout::Ps4)
        .expect("widens");
    assert_eq!(
        ArchiveListArray::read(&spoil(bytes), Layout::Ps4),
        Err(expected)
    );
}

#[test]
fn magic_no_is_data_the_load_does_not_check() {
    let (read, _) = with_version(&list(vec![], vec![]), 3);
    assert_eq!(
        read.expect("reads").list().map(|list| list.magic_no),
        Some(3)
    );
}

#[test]
fn the_field_table_is_the_pc_layout_with_each_member_s_offset() {
    let rows = ArchiveListArray::field_table(Layout::Pc);
    assert_eq!(rows, ArchiveListArray::field_table(Layout::Ps4));
    let at = |record, name| {
        let row = row(&rows, record, name);
        (row.kind, row.offset, row.width, row.member_offset)
    };
    assert_eq!(at("stHeader", "Version"), ("u32", Some(0), Some(4), None));
    assert_eq!(
        at("stHeader", "TagNum"),
        ("u16", Some(0xc), Some(2), Some(0xc))
    );
    assert_eq!(
        at("cArchiveListTag", "mTagId"),
        ("u32", Some(4), Some(4), Some(8))
    );
    assert_eq!(
        at("cArchiveListTag", "mpNodeArray"),
        ("u32", Some(0x14), Some(4), Some(0x18))
    );
}

#[rstest]
#[case::an_empty_name("", 0)]
#[case::a_name("123456789", 0x340b_c6d9)]
fn a_name_s_tag_is_its_jamcrc(#[case] name: &str, #[case] tag: u32) {
    assert_eq!(tag_id(name), tag);
}
