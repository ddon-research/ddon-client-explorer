//! rRigidBody: its rigid bodies, geometries and each geometry's parameters round-trip in both
//! layouts, the header packs its counts, parameters other than the geometries take are refused,
//! and a malformed file is refused in each layout.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus, Word};
use ddon_client::rigid_body::{
    Geometry, GeometryParameters, NUM_PARAMETER, PARAMETER_SHAPE, RigidBodies, RigidBody,
    RigidBodyRecord,
};
use ddon_client::tbl2::types::F32;
use ddon_client::{Error, Layout, Text};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn body(geometries: u32) -> RigidBodyRecord {
    RigidBodyRecord {
        joint_no: -1,
        state_bit: 1,
        collision_id: 2,
        collision_bit: 3,
        part_bit: [4, 5, 6, 7],
        center_offset: [0.5, -1.0, 2.0],
        restitution: 0.25,
        static_friction: 0.5,
        kinetic_friction: 0.75,
        linear_damping: 0.1,
        angular_damping: 0.2,
        inertia_tensor: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        geometry: Word(0),
        num_geometry: geometries,
        mass: 10.0,
        linear_velocity: [0.0; 3],
        max_linear_velocity: 100.0,
        angular_velocity: [0.0; 3],
        max_angular_velocity: 50.0,
        reserve: 0,
        level_bit: 1,
        primary_filter: 0xffff,
        primary_attribute: 1,
        secondary_filter: 2,
        secondary_attribute: 3,
        scroll_type: 0,
        scroll_filter: 0,
    }
}

fn geometry(kind: i16) -> Geometry {
    Geometry {
        kind,
        material_no: -2,
        parameter: Word(0),
        use_bit: 1,
        density: 1.5,
    }
}

/// The parameters a geometry of `Type` `kind` takes, a type 10's path `path`.
fn parameters(kind: i16, path: &str) -> GeometryParameters {
    let values: u16 = match kind {
        5 => 4,
        6 | 9 => 7,
        8 => 15,
        10 => 3,
        _ => 0,
    };
    GeometryParameters {
        values: (0..values).map(|at| F32(0.5 * f32::from(at))).collect(),
        path: (kind == 10).then(|| Text::from(path)),
    }
}

/// The file of `bodies` and `geometries`, each geometry with the parameters its type takes.
fn bodies(bodies: Vec<RigidBodyRecord>, geometries: Vec<Geometry>) -> RigidBody {
    with_path(bodies, geometries, "hull/a.chl")
}

/// [`bodies`], a type 10's path `path`.
fn with_path(bodies: Vec<RigidBodyRecord>, geometries: Vec<Geometry>, path: &str) -> RigidBody {
    RigidBody::V77de39d8(RigidBodies {
        num_level: 3,
        model_scale: [1.0, 1.0, 1.0],
        start_show_bit: [0xffff_ffff, 0, 0, 1],
        rigid_bodies: bodies,
        parameters: geometries
            .iter()
            .map(|geometry| parameters(geometry.kind, path))
            .collect(),
        geometries,
    })
}

#[rstest]
#[case::no_record(bodies(vec![], vec![]), 0)]
#[case::one_of_each(bodies(vec![body(1)], vec![geometry(5)]), 4)]
#[case::a_type_without_parameters(bodies(vec![body(1)], vec![geometry(-3)]), 0)]
#[case::every_type(
    bodies(
        vec![body(3), body(3)],
        vec![geometry(5), geometry(6), geometry(8), geometry(9), geometry(10), geometry(0)],
    ),
    4 + 7 + 15 + 7 + 3 + 3
)]
#[case::an_empty_path(with_path(vec![body(1)], vec![geometry(10)], ""), 3 + 1)]
#[case::a_path_of_three(with_path(vec![body(1)], vec![geometry(10)], "abc"), 3 + 1)]
#[case::a_path_of_four(with_path(vec![body(1)], vec![geometry(10)], "abcd"), 3 + 2)]
fn a_file_round_trips_in_both_layouts(#[case] model: RigidBody, #[case] num_parameter: u32) {
    let pc = round_trip(&model);
    assert_eq!(word(&pc, 0x1c), num_parameter);
    let fields = model.bodies().expect("the season 2 version");
    let (records, geometries) = (fields.rigid_bodies.len(), fields.geometries.len());
    let rest = 4 * usize::try_from(num_parameter).expect("small");
    assert_eq!(pc.len(), 0x30 + 0xb0 * records + 0x10 * geometries + rest);
    let ps4 = model.write(Layout::Ps4).expect("widens");
    assert_eq!(ps4.len(), 0x30 + 0xb8 * records + 0x18 * geometries + rest);
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn the_header_packs_the_counts_and_the_records_their_fields() {
    let mut first = body(1);
    first.geometry = Word(0x30);
    let model = bodies(vec![first, body(0)], vec![geometry(-3)]);
    let pc = model.write(Layout::Pc).expect("writes");
    assert_eq!(
        [0, 4, 8, 0xc, 0x1c].map(|at| word(&pc, at)),
        [0x0044_4252, 0x77de_39d8, 0x203, 1, 0]
    );
    assert_eq!([0x94, 0x98].map(|at| word(&pc, at)), [0x30, 1]);
    assert_eq!(word(&pc, 0x190), 0xfffe_fffd);
    let ps4 = model.write(Layout::Ps4).expect("widens");
    assert_eq!(
        [0x94, 0x98, 0x9c, 0xa0].map(|at| word(&ps4, at)),
        [0, 0x30, 0, 1]
    );
}

#[rstest]
#[case::an_earlier_version(0x77de_39d7)]
#[case::zero(0)]
fn another_version_reads_and_writes_back_as_bytes(#[case] version: u32) {
    let (read, bytes) = with_version(&bodies(vec![body(0)], vec![]), version);
    let read = read.expect("reads");
    assert_eq!(
        read,
        RigidBody::Unknown {
            version,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
}

#[test]
fn a_pointer_the_pc_layout_cannot_hold_is_refused() {
    let mut fields = bodies(vec![body(1)], vec![geometry(5)])
        .bodies()
        .expect("the season 2 version")
        .clone();
    fields.geometries[0].parameter = Word(1 << 32);
    assert_eq!(
        RigidBody::V77de39d8(fields).write(Layout::Pc),
        Err(Error::Overflow {
            what: "a pointer-width word"
        })
    );
}

#[rstest]
#[case::more_bodies_than_the_file_holds(
    |b: Vec<u8>| set_word(b, 8, 0x203),
    Error::Invalid { what: "the records", why: "it runs past the image's end" }
)]
#[case::a_pointer_s_high_half(
    |b: Vec<u8>| set_word(b, 0x30 + 0x6c, 1),
    Error::Overflow { what: "a value" }
)]
#[case::the_padding(
    |b: Vec<u8>| set_word(b, 0x30 + 0x64, 1),
    Error::NonZero { what: "a byte the PS4 translation drops", at: 0x94 }
)]
#[case::another_magic(
    |b: Vec<u8>| set_word(b, 0, 0),
    Error::Invalid { what: "the PS4 translation", why: "no RBD magic of version 0x77de39d8" }
)]
fn a_malformed_ps4_file_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = bodies(vec![body(1)], vec![geometry(5)])
        .write(Layout::Ps4)
        .expect("widens");
    assert_eq!(RigidBody::read(&spoil(bytes), Layout::Ps4), Err(expected));
}

#[test]
fn the_field_table_is_the_pc_layout_with_each_member_s_offset() {
    let rows = RigidBody::field_table(Layout::Pc);
    let at = |record, name| {
        let row = row(&rows, record, name);
        (row.kind, row.offset, row.width, row.member_offset)
    };
    assert_eq!(
        at("RIGID_BODY", "Geometry"),
        ("u32", Some(0x64), Some(4), Some(0x68))
    );
    assert_eq!(
        at("RIGID_BODY", "ScrollFilter"),
        ("u32", Some(0xac), Some(4), Some(0xb4))
    );
    assert_eq!(
        at("GEOMETRY", "Density"),
        ("f32", Some(0xc), Some(4), Some(0x14))
    );
}

#[rstest]
#[case::a_parameter_short(|b: Vec<u8>| b[..b.len() - 4].to_vec(), Error::Truncated { what: "rRigidBody", at: 0 })]
#[case::a_parameter_over(|b: Vec<u8>| [b, vec![0; 4]].concat(), Error::Trailing { at: 0x100, count: 4 })]
#[case::num_parameter_one_over(|b: Vec<u8>| set_word(b, 0x1c, 5), NUM_PARAMETER)]
#[case::num_parameter_one_short(|b: Vec<u8>| set_word(b, 0x1c, 3), NUM_PARAMETER)]
#[case::a_path_s_padding(
    |b: Vec<u8>| set_word(b, 0xfc, 0x0100_6261),
    Error::Invalid { what: "Parameter", why: "a byte after a path's NUL is not 0" }
)]
#[case::a_path_without_a_nul(|b: Vec<u8>| set_word(b, 0xfc, 0x6464_6464), Error::Truncated { what: "rRigidBody", at: 0 })]
fn a_parameter_block_of_another_length_than_its_counts_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    // A type 10 geometry: three values from 0xf0, then "abc" and its NUL at 0xfc.
    let bytes = with_path(vec![body(1)], vec![geometry(10)], "abc")
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(RigidBody::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::a_value_over(|p: &mut Vec<GeometryParameters>| p[0].values.push(F32(1.0)))]
#[case::a_value_short(|p: &mut Vec<GeometryParameters>| { p[0].values.pop(); })]
#[case::a_path_for_another_type(|p: &mut Vec<GeometryParameters>| p[0].path = Some(Text::from("a")))]
#[case::no_path_for_type_ten(|p: &mut Vec<GeometryParameters>| p[1].path = None)]
#[case::a_nul_in_a_path(|p: &mut Vec<GeometryParameters>| p[1].path = Some(Text::from("a\0b")))]
#[case::a_geometry_without_parameters(|p: &mut Vec<GeometryParameters>| { p.pop(); })]
fn parameters_other_than_the_geometries_take_are_not_written(
    #[case] spoil: fn(&mut Vec<GeometryParameters>),
) {
    let mut fields = bodies(vec![body(2)], vec![geometry(5), geometry(10)])
        .bodies()
        .expect("the season 2 version")
        .clone();
    spoil(&mut fields.parameters);
    assert_eq!(
        RigidBody::V77de39d8(fields).write(Layout::Pc),
        Err(PARAMETER_SHAPE)
    );
}
