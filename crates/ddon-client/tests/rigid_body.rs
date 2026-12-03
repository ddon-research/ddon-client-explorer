//! rRigidBody: its rigid bodies and geometries round-trip in both layouts with the parameters
//! after them, the header packs its counts, and a malformed file is refused in each layout.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus, Word};
use ddon_client::rigid_body::{Geometry, RigidBodies, RigidBody, RigidBodyRecord};
use ddon_client::{Error, Layout};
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

fn bodies(bodies: Vec<RigidBodyRecord>, geometries: Vec<Geometry>, parameters: usize) -> RigidBody {
    RigidBody::V77de39d8(RigidBodies {
        num_level: 3,
        model_scale: [1.0, 1.0, 1.0],
        num_parameter: u32::try_from(parameters / 4).expect("small"),
        start_show_bit: [0xffff_ffff, 0, 0, 1],
        rigid_bodies: bodies,
        geometries,
        parameters: Rest(vec![0x3f; parameters]),
    })
}

#[rstest]
#[case::no_record(bodies(vec![], vec![], 0))]
#[case::one_of_each(bodies(vec![body(1)], vec![geometry(5)], 16))]
#[case::many(bodies(vec![body(2), body(1)], vec![geometry(5), geometry(6), geometry(10)], 40))]
fn a_file_round_trips_in_both_layouts(#[case] model: RigidBody) {
    let pc = round_trip(&model);
    let fields = model.bodies().expect("the season 2 version");
    let (records, geometries) = (fields.rigid_bodies.len(), fields.geometries.len());
    let rest = fields.parameters.0.len();
    assert_eq!(pc.len(), 0x30 + 0xb0 * records + 0x10 * geometries + rest);
    let ps4 = model.write(Layout::Ps4).expect("widens");
    assert_eq!(ps4.len(), 0x30 + 0xb8 * records + 0x18 * geometries + rest);
    assert_eq!(model.version_status(), VersionStatus::Season2);
}

#[test]
fn the_header_packs_the_counts_and_the_records_their_fields() {
    let mut first = body(1);
    first.geometry = Word(0x30);
    let model = bodies(vec![first, body(0)], vec![geometry(-3)], 8);
    let pc = model.write(Layout::Pc).expect("writes");
    assert_eq!(
        [0, 4, 8, 0xc, 0x1c].map(|at| word(&pc, at)),
        [0x0044_4252, 0x77de_39d8, 0x203, 1, 2]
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
    let (read, bytes) = with_version(&bodies(vec![body(0)], vec![], 4), version);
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
    let mut fields = bodies(vec![body(1)], vec![geometry(5)], 0)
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
    Error::Overflow { what: "a record's pointer" }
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
    let bytes = bodies(vec![body(1)], vec![geometry(5)], 4)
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
