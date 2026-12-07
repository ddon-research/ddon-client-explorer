//! rCnsTinyChain: version 22 reads and writes back with the counts the writer computes and the
//! records' fill and reserved bytes written, a fill byte other than 0xCD or a reserved byte
//! other than zero is refused, a cut file, a count past the end and a trailing byte are refused,
//! and another version is kept as bytes.

use ddon_client_test::round_trip as support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::tbl2::types::{Array, F32};
use ddon_client::tiny_chain::{Chain, ChainGroup, ChainNode, TinyChain};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

/// The bytes before the groups: the header, `mID` and `mPri`, and `ChainData`.
const FIXED: usize = 8 + 8 + 0x2c;
/// One group's bytes.
const GROUP: usize = 0x50;
/// One node's bytes.
const NODE: usize = 0x60;
/// The fill the records' padding holds in the client's files.
const FILL: u8 = 0xcd;
/// The offset of `Reserved` in the file.
const RESERVED: usize = 8 + 8 + 0x2a;

fn group(node_num: u32) -> ChainGroup {
    ChainGroup {
        node_num,
        attr: 0x2100,
        col_attribute: u32::MAX,
        col_group: 1,
        col_type: 1,
        gravity: Array([F32(0.0), F32(-100.0), F32(0.0), F32(0.0)]),
        damping: F32(0.005),
        trans_force_coef: F32(1.0),
        spring_coef: F32(1.0),
        wind_coef: F32(1.0),
        limit_force: F32(500.0),
        friction_coef: F32(0.0),
        reflect_coef: F32(1.0),
    }
}

fn node(joint_no: u8) -> ChainNode {
    let row = |x: f32| Array([F32(x), F32(0.0), F32(-x), F32(0.0)]);
    ChainNode {
        joint_no,
        attr: 1,
        attach: 0,
        rot_mode: 1,
        angle_mode: 1,
        ref_jnt_no: u8::MAX,
        shape_object: 0,
        shape_scroll: 0,
        r: F32(5.0),
        angle_axis: Array([row(-0.17), row(1.0), row(0.98), row(-527.0)]),
        angle_limit: F32(1.57),
        mass: F32(1.0),
        elastic_coef: F32(1.0),
    }
}

fn v22(groups: u8, nodes: u8) -> TinyChain {
    TinyChain::V22(Chain {
        id: 0,
        pri: 1000,
        attr: 0,
        step_time: F32(0.016_667),
        gravity_scaling: F32(1.0),
        global_damping: F32(0.0),
        global_trans_force_coef: F32(1.0),
        spring_scaling: F32(1.0),
        wind_scaling: F32(1.0),
        solve_str_num: 1,
        solve_ang_num: 1,
        solve_mdl_col_num: 1,
        solve_sel_col_num: 1,
        solve_scr_col_num: 1,
        solve_chn_col_num: 1,
        groups: (0..groups).map(|n| group(u32::from(n) + 1)).collect(),
        nodes: (0..nodes).map(node).collect(),
    })
}

#[rstest]
#[case::empty(0, 0)]
#[case::one(1, 1)]
#[case::many(3, 6)]
fn a_tiny_chain_round_trips(#[case] groups: u8, #[case] nodes: u8) {
    let model = v22(groups, nodes);
    let bytes = round_trip(&model);
    assert_eq!(&bytes[..4], b"CTC\0");
    assert_eq!(word(&bytes, 4), 22, "the version");
    assert_eq!(word(&bytes, 16), u32::from(groups), "ChainGroupNum");
    assert_eq!(word(&bytes, 20), u32::from(nodes), "ChainNodeAllNum");
    assert_eq!(
        bytes.len(),
        FIXED + GROUP * usize::from(groups) + NODE * usize::from(nodes)
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rCnsTinyChain", at: 0 })]
#[case::a_group_count_past_the_end(
    |b: Vec<u8>| set_word(b, 16, 1000),
    Error::Unexpected { what: "fill", at: FIXED + GROUP + 0x14, found: 0, expected: 0xcd }
)]
#[case::a_node_count_past_the_end(
    |b: Vec<u8>| set_word(b, 20, 3),
    Error::Truncated { what: "rCnsTinyChain", at: 0 }
)]
#[case::a_cut_node(
    |mut b: Vec<u8>| { b.truncate(b.len() - 1); b },
    Error::Truncated { what: "rCnsTinyChain", at: 0 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: FIXED + GROUP + 2 * NODE, count: 1 }
)]
fn a_malformed_tiny_chain_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = v22(1, 2).write(Layout::Pc).expect("writes");
    assert_eq!(TinyChain::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&v22(1, 1), 21);
    let model = read.expect("reads");
    assert_eq!(
        model,
        TinyChain::Unknown {
            version: 21,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(21)
    );
    assert_eq!(model.chain(), None);
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_priority("rCnsTinyChain", "mPri", Some(0x74))]
#[case::the_group_count("rCnsTinyChain", "ChainGroupNum", Some(0x80))]
#[case::a_group_s_gravity("rCnsTinyChain::ChainGroup", "Gravity", Some(0x20))]
#[case::a_node_s_axis("rCnsTinyChain::ChainNode", "AngleAxis", Some(0x10))]
fn the_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] member_offset: Option<usize>,
) {
    let rows = TinyChain::field_table(Layout::Pc);
    assert_eq!(row(&rows, record, name).member_offset, member_offset);
}

#[rstest]
#[case::a_group_s_padding(FIXED + 0x14, 12)]
#[case::a_group_s_tail(FIXED + 0x4c, 4)]
#[case::a_node_s_padding(FIXED + GROUP + 0xc, 4)]
#[case::the_last_node_s_tail(FIXED + GROUP + NODE + 0x5c, 4)]
fn a_record_s_fill_is_written(#[case] at: usize, #[case] width: usize) {
    let bytes = v22(1, 2).write(Layout::Pc).expect("writes");
    assert_eq!(bytes[at..at + width], vec![FILL; width]);
    assert_eq!(bytes[RESERVED..RESERVED + 2], [0, 0]);
}

#[rstest]
#[case::a_group_s_padding(
    FIXED + 0x14,
    0,
    Error::Unexpected { what: "fill", at: FIXED + 0x14, found: 0, expected: 0xcd }
)]
#[case::a_node_s_tail_s_last_byte(
    FIXED + GROUP + 0x5f,
    0xcc,
    Error::Unexpected { what: "fill", at: FIXED + GROUP + 0x5f, found: 0xcc, expected: 0xcd }
)]
#[case::a_reserved_byte(
    RESERVED + 1,
    1,
    Error::NonZero { what: "padding", at: RESERVED + 1 }
)]
fn a_fill_or_reserved_byte_the_writer_would_not_give_back_is_refused(
    #[case] at: usize,
    #[case] byte: u8,
    #[case] expected: Error,
) {
    let mut bytes = v22(1, 1).write(Layout::Pc).expect("writes");
    bytes[at] = byte;
    assert_eq!(TinyChain::read(&bytes, Layout::Pc), Err(expected));
}
