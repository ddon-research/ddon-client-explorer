//! rLayoutGroupParamList: a file of no group, one and many reads and writes back with the group
//! count and totals the writer computes, each zone shape an area hit shape allocates comes
//! back with its total, another version is kept as bytes, and a foreign or truncated file, a
//! count or total the groups do not give, and groups or zones the words or shape types do not
//! name are refused by name.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::round_trip as support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::layout_group::{
    AreaHitShape, GROUP_NUM, GROUPS, GroupList, GroupParam, Id, LayoutGroupParamList, LifeArea,
    NeedAllocCountInfo, TOTALS, ZONE,
};
use ddon_client::tbl2::types::{Bool, Bool32, List};
use ddon_client::zone::{Aabb, Area, Capsule, Cone, Cylinder, Obb, Shape, ShapeKind, Sphere};
use ddon_client::{Error, Layout, Text};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

/// A group word: negative for a slot whose group the file holds.
const HELD: u32 = 0x8000_0000;

fn area() -> ShapeKind {
    ShapeKind::Area(Area {
        height: 500.0,
        bottom: -0.0,
        vertex: [1.0; 16],
        concave_cross_pos: [0.0; 4],
        flg_convex: 1,
        concave_status: 0,
    })
}

fn zone(kind: ShapeKind) -> Shape {
    Shape {
        decay: 0.0,
        is_native_data: 0,
        kind,
    }
}

/// An area hit shape of `shape_type` holding `kind`'s zone.
fn hit(shape_type: i32, kind: Option<ShapeKind>) -> AreaHitShape {
    AreaHitShape {
        name: Text::from("EmArea"),
        check_angle: 45.0,
        check_range: 1.5,
        check_toward: -0.0,
        angle_flag: Bool(true),
        toward_flag: Bool(false),
        shape_type,
        zone: kind.map(zone),
    }
}

fn group(ids: usize, shapes: Vec<AreaHitShape>, life: Vec<LifeArea>) -> GroupParam {
    GroupParam {
        data_common: 0x0040_0203,
        ids: List(
            (0..ids)
                .map(|n| Id {
                    area: 3,
                    group: u32::try_from(n).expect("few"),
                    split_x: 7,
                    split_z: 8,
                })
                .collect(),
        ),
        load_lot_flag: Bool32(false),
        data_lot_flag: 0,
        load_layout_flag: Bool32(true),
        quest_no: 20_005_010,
        layout_flag_no: 512,
        random_only: Bool32(false),
        stage: Bool32(true),
        load_stage_no: 200,
        area_hit: Bool32(!shapes.is_empty()),
        area_hit_shapes: List(shapes),
        simple_ev: Bool32(false),
        set_max: 3,
        delete_lot_flag: Bool32(false),
        delete_layout_flag: Bool32(true),
        life_areas: List(life),
        kill_area_type: 1,
        kill_areas: List(vec![hit(3, Some(cylinder()))]),
    }
}

fn cylinder() -> ShapeKind {
    ShapeKind::Cylinder(Cylinder {
        cylinder: [2.0; 12],
    })
}

/// `GROUP_NUM` words, the first `held` of them negative, the rest group indices.
fn words(held: usize) -> List<u32> {
    List(
        (0..GROUP_NUM)
            .map(|n| {
                let n = u32::try_from(n).expect("few");
                if usize::try_from(n).expect("fits") < held {
                    HELD | n
                } else {
                    n % 7
                }
            })
            .collect(),
    )
}

fn list(group_list: List<u32>, groups: Vec<GroupParam>) -> LayoutGroupParamList {
    LayoutGroupParamList::V64(GroupList { group_list, groups })
}

fn one() -> LayoutGroupParamList {
    list(words(1), vec![group(1, vec![hit(1, Some(area()))], vec![])])
}

fn many() -> LayoutGroupParamList {
    let life = |shapes| LifeArea {
        shapes: List(shapes),
    };
    list(
        words(3),
        vec![
            group(0, vec![], vec![]),
            group(
                2,
                vec![hit(1, Some(area())), hit(0, None)],
                vec![life(vec![]), life(vec![hit(1, Some(area()))])],
            ),
            group(1, vec![hit(4, None)], vec![]),
        ],
    )
}

/// The byte where the group count follows `words` words.
fn group_num_at(words: usize) -> usize {
    12 + 4 * words
}

#[rstest]
#[case::no_group(list(words(0), vec![]), 0, None)]
#[case::no_group_and_no_word(list(List(vec![]), vec![]), 0, None)]
#[case::no_group_with_held_words(list(words(2), vec![]), 0, None)]
#[case::one(one(), 1, Some([1, 0, 2, 1, 0, 1, 0, 0, 0]))]
#[case::many(many(), 3, Some([3, 2, 7, 2, 0, 3, 0, 0, 0]))]
fn a_file_round_trips(
    #[case] model: LayoutGroupParamList,
    #[case] groups: u32,
    #[case] totals: Option<[u32; 9]>,
) {
    let bytes = round_trip(&model);
    let words = model.list().expect("version 64").group_list.0.len();
    let at = group_num_at(words);
    assert_eq!(word(&bytes, 0), 0x006c_7067, "the magic");
    assert_eq!(word(&bytes, 8), u32::try_from(words).expect("few"));
    assert_eq!(word(&bytes, at), groups, "groupNum");
    let read: Option<[u32; 9]> =
        (groups != 0).then(|| std::array::from_fn(|n| word(&bytes, at + 4 + 4 * n)));
    assert_eq!(read, totals, "NeedAllocCountInfo");
    if groups == 0 {
        assert_eq!(
            bytes.len(),
            at + 4,
            "the load ends at a group count of zero"
        );
    }
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

/// The totals' slot each zone shape's kind counts in, past the three part totals.
#[rstest]
#[case::none(0, None, None)]
#[case::a_dummy_type(5, None, None)]
#[case::a_box(1, Some(area()), Some(3))]
#[case::a_sphere(2, Some(ShapeKind::Sphere(Sphere { sphere: [1.0, 2.0, 3.0, 4.0] })), Some(4))]
#[case::a_cylinder(3, Some(cylinder()), Some(5))]
#[case::a_cone(6, Some(ShapeKind::Cone(Cone { height: 2.0, top_radius: 0.5, pos: [0.0; 4], bottom_radius: 1.0 })), Some(6))]
#[case::an_aabb(8, Some(ShapeKind::Aabb(Aabb { aabb: [3.0; 8], decay_y: 0.1, decay_z: 0.2, is_enable_extended_decay: 1 })), Some(7))]
#[case::an_obb(9, Some(ShapeKind::Obb(Obb { obb: [4.0; 20], decay_y: 0.0, decay_z: 0.0, is_enable_extended_decay: 0 })), Some(8))]
fn each_area_hit_shape_round_trips_with_its_total(
    #[case] shape_type: i32,
    #[case] kind: Option<ShapeKind>,
    #[case] slot: Option<usize>,
) {
    let mut param = group(0, vec![hit(shape_type, kind)], vec![]);
    param.kill_areas = List(vec![]);
    let model = list(words(1), vec![param]);
    let bytes = round_trip(&model);
    let totals: [u32; 9] =
        std::array::from_fn(|n| word(&bytes, group_num_at(GROUP_NUM) + 4 + 4 * n));
    let mut expected = [0, 0, 1, 0, 0, 0, 0, 0, 0];
    if let Some(slot) = slot {
        expected[slot] = 1;
    }
    assert_eq!(totals, expected);
    let shape = &model.list().expect("version 64").groups[0]
        .area_hit_shapes
        .0[0];
    assert_eq!(
        shape.zone.as_ref().and_then(AreaHitShape::shape_type_of),
        slot.map(|_| shape_type)
    );
}

#[test]
fn the_totals_count_every_group_s_parts() {
    let model = many();
    let list = model.list().expect("version 64");
    let totals = NeedAllocCountInfo::of(&list.groups).expect("counts");
    assert_eq!(
        (totals.id_total_num, totals.area_hit_shape_total_num),
        (3, 7)
    );
    assert_eq!(list.groups[1].shapes().count(), 4);
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&one(), 63);
    let model = read.expect("reads");
    assert_eq!(
        model,
        LayoutGroupParamList::Unknown {
            version: 63,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(63)
    );
    assert_eq!(model.list(), None);
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

fn refusal(spoil: fn(Vec<u8>) -> Vec<u8>) -> Result<LayoutGroupParamList, Error> {
    let bytes = one().write(Layout::Pc)?;
    LayoutGroupParamList::read(&spoil(bytes), Layout::Pc)
}

/// The byte where the one group of [`one`] starts.
const GROUP: usize = 12 + 4 * GROUP_NUM + 4 + 36;

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rLayoutGroupParamList", at: 0 })]
#[case::another_magic(
    |b: Vec<u8>| set_word(b, 0, 0x006c_7068),
    Error::Binary { at: Some(0), why: "the magic is 7106664".to_owned() }
)]
#[case::cut_in_the_group(
    |mut b: Vec<u8>| { b.truncate(GROUP + 30); b },
    Error::Truncated { what: "rLayoutGroupParamList", at: 0 }
)]
#[case::an_id_count_past_the_end(
    |b: Vec<u8>| set_word(b, GROUP + 4, 1_000_000),
    Error::Truncated { what: "a list's count", at: GROUP + 4 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: GROUP + 293, count: 1 }
)]
#[case::a_group_count_not_the_held_words(
    |b: Vec<u8>| set_word(b, 12 + 4 * GROUP_NUM, 2),
    Error::Field {
        record: "rLayoutGroupParamList".to_owned(),
        field: "groupNum",
        why: "is 2, not the computed 1".to_owned(),
    }
)]
#[case::a_total_the_groups_do_not_give(
    |b: Vec<u8>| set_word(b, 12 + 4 * GROUP_NUM + 4, 9),
    TOTALS
)]
#[case::a_condition_bit_of_two(
    |b: Vec<u8>| set_word(b, GROUP + 24, 2),
    Error::Unexpected { what: "a bool", at: GROUP + 24, found: 2, expected: 1 }
)]
fn a_foreign_or_malformed_file_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    assert_eq!(refusal(spoil), Err(expected));
}

#[rstest]
#[case::more_groups_than_held_words(list(words(1), vec![group(0, vec![], vec![]); 2]), GROUPS)]
#[case::fewer_groups_than_held_words(list(words(3), vec![group(0, vec![], vec![])]), GROUPS)]
#[case::a_box_type_holding_a_cylinder(list(words(1), vec![group(0, vec![hit(1, Some(cylinder()))], vec![])]), ZONE)]
#[case::a_box_type_holding_none(list(words(1), vec![group(0, vec![hit(1, None)], vec![])]), ZONE)]
#[case::a_dummy_type_holding_a_zone(list(words(1), vec![group(0, vec![hit(4, Some(area()))], vec![])]), ZONE)]
#[case::a_zone_no_type_allocates(
    list(words(1), vec![group(0, vec![hit(1, Some(ShapeKind::Capsule(Capsule { capsule: [0.0; 12] })))], vec![])]),
    ZONE
)]
fn a_model_the_load_could_not_give_is_refused(
    #[case] model: LayoutGroupParamList,
    #[case] expected: Error,
) {
    assert_eq!(model.write(Layout::Pc), Err(expected));
}

#[rstest]
#[case::the_group_words("rLayoutGroupParamList", "mGroupList", Some(0x70))]
#[case::a_total(
    "nLayoutGroupParam::NeedAllocCountInfo",
    "AreaHitShapeTotalNum",
    Some(0x8)
)]
#[case::a_bit_field("cGroupParam", "mPriority", Some(0x2c))]
#[case::a_condition("cGroupParam", "mSetCondition.mSetMax", Some(0x48))]
#[case::an_id("cGroupParam::cID", "mSplitID.mSplitZ", Some(0xc))]
#[case::a_life_area("cGroupParam::cLifeArea", "mShapeList", Some(0x8))]
#[case::an_area_hit_shape("AreaHitShape", "mTowardFlag", Some(0x1d))]
#[case::a_zone_shape("ShapeInfoBase", "mDecay", Some(0x8))]
fn the_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] member_offset: Option<usize>,
) {
    let rows = LayoutGroupParamList::field_table(Layout::Pc);
    assert_eq!(row(&rows, record, name).member_offset, member_offset);
}
