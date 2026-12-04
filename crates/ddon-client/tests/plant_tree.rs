//! rPlantTree: a PC file reads and writes back with no, one and many trees, the writer
//! computing the counts and the block's size; a count past the end, another size and a
//! trailing byte are refused, as is the PS4 layout by name; another version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod placed;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::plant_tree::{PS4_REFUSED, PlantTree, Point, Tree, Trees};
use ddon_client::tbl2::types::{Array, F32, List};
use ddon_client::{Error, Layout};
use placed::{pc_round_trip, row, set_word, word};
use rstest::rstest;

fn point(x: f32) -> Point {
    Point {
        position: Array([F32(x), F32(-0.0), F32(1234.5)]),
        angle: Array([F32(0.0), F32(1.5), F32(0.0)]),
        scale: Array([F32(1.0); 3]),
    }
}

fn tree(om_id: u32, points: u8) -> Tree {
    Tree {
        om_id,
        points: List((0..points).map(|at| point(f32::from(at))).collect()),
    }
}

fn file(trees: Vec<Tree>) -> PlantTree {
    PlantTree::V2(Trees { trees })
}

#[rstest]
#[case::no_tree(vec![], 0, 0)]
#[case::a_tree_without_points(vec![tree(7, 0)], 0, 16)]
#[case::one(vec![tree(500_200, 1)], 1, 16 + 64)]
#[case::many(vec![tree(1, 2), tree(2, 0), tree(3, 3)], 5, 48 + 128 + 192)]
fn a_tree_file_round_trips_36_bytes_a_point(
    #[case] trees: Vec<Tree>,
    #[case] points: usize,
    #[case] size: u32,
) {
    let count = trees.len();
    let model = file(trees);
    let bytes = pc_round_trip(&model, &PS4_REFUSED);
    assert_eq!(bytes.len(), 16 + 8 * count + 36 * points);
    assert_eq!(&bytes[..8], b"plt\0\x02\0\0\0", "the magic and the version");
    assert_eq!(
        usize::try_from(word(&bytes, 8)),
        Ok(count),
        "the tree count"
    );
    assert_eq!(word(&bytes, 12), size, "nSizeBinary");
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn a_tree_is_its_object_its_point_count_then_its_points() {
    let bytes = file(vec![tree(500_200, 1)])
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(word(&bytes, 16), 500_200, "mOmId");
    assert_eq!(word(&bytes, 20), 1, "the point count");
    assert_eq!(word(&bytes, 32), 1234.5_f32.to_bits(), "mPosition.z");
    assert_eq!(word(&bytes, 40), 1.5_f32.to_bits(), "mAngle.y");
    assert_eq!(word(&bytes, 56), 1.0_f32.to_bits(), "mScale.z");
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rPlantTree", at: 0 })]
#[case::a_tree_count_past_the_end(
    |b: Vec<u8>| set_word(b, 8, 2),
    Error::Truncated { what: "rPlantTree", at: 0 }
)]
#[case::a_point_count_past_the_end(
    |b: Vec<u8>| set_word(b, 20, 37),
    Error::Truncated { what: "a list's count", at: 20 }
)]
#[case::another_size(
    |b: Vec<u8>| set_word(b, 12, 96),
    Error::Unexpected { what: "nSizeBinary", at: 12, found: 96, expected: 80 }
)]
#[case::a_trailing_byte(|mut b: Vec<u8>| { b.push(0); b }, Error::Trailing { at: 60, count: 1 })]
fn a_malformed_tree_file_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = file(vec![tree(1, 1)]).write(Layout::Pc).expect("writes");
    assert_eq!(PlantTree::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn another_version_is_kept_as_bytes() {
    let bytes = set_word(file(vec![]).write(Layout::Pc).expect("writes"), 4, 3);
    let model = PlantTree::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(
        model,
        PlantTree::Unknown {
            version: 3,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(3)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_count("rPlantTree", "mArrayNum", Some(8), Some(0x78))]
#[case::the_size("rPlantTree", "nSizeBinary", Some(12), None)]
#[case::the_trees("rPlantTree", "mpArray", Some(16), Some(0x70))]
#[case::the_object("rPlantTree::Tree", "mOmId", Some(0), Some(0x8))]
#[case::the_scale("rPlantTree::Tree::Point", "mScale", Some(24), Some(0x30))]
fn the_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] offset: Option<usize>,
    #[case] member_offset: Option<usize>,
) {
    let rows = PlantTree::field_table(Layout::Pc);
    let row = row(&rows, record, name);
    assert_eq!((row.offset, row.member_offset), (offset, member_offset));
}
