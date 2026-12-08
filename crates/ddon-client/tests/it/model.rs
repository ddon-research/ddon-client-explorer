//! rModel reads, writes back in both layouts, crosses between them, computes its counts and
//! section offsets, refuses what its write would not give back, and keeps another version as
//! bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::round_trip as support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus, Word};
use ddon_client::model::{
    self, Boundary, Joint, MaterialName, Model, ModelFile, ModelInfo, Part, Primitive, Rcn,
};
use ddon_client::{Error, Layout, Text};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn primitive(boundaries: usize) -> Primitive {
    Primitive {
        draw_mode: 0x13,
        vertex_num: 300,
        parts_no: 0xabc,
        material_no: 0x123,
        lod: 0xff,
        disp: true,
        shape: false,
        sort: true,
        weight_num: 31,
        alphapri: 7,
        vertex_stride: 28,
        topology: 63,
        binormal_flip: true,
        bridge: true,
        vertex_ofs: 1,
        vertex_base: 2,
        inputlayout: 0x1234_5678,
        index_ofs: 3,
        index_num: 4,
        index_base: 5,
        envelope: 6,
        connect_id: 0xffff,
        min_index: 1,
        max_index: 0xfffe,
        boundary: Word(0),
        boundaries: (0..boundaries)
            .map(|joint| Boundary {
                joint: u32::try_from(joint).expect("few"),
                reserved: [0, 1, 2],
                sphere: [1.0; 4],
                aabb: [-1.0; 8],
                obb: [0.5; 20],
            })
            .collect(),
    }
}

/// A model of `joints` joints, `primitives` primitives of two boundaries each, an index buffer
/// of `indices` indices and recalculated normals or not.
fn body(joints: u8, primitives: usize, indices: usize, rcn: bool) -> Model {
    let parts: Vec<Primitive> = (0..primitives).map(|_| primitive(2)).collect();
    // The header's totals: the primitives' vertices, and their indices three to a polygon.
    let vertex_num = parts.iter().map(|part| u32::from(part.vertex_num)).sum();
    let polygon_num = parts.iter().map(|part| part.index_num).sum::<u32>() / 3;
    Model {
        vertex_num: Some(vertex_num),
        polygon_num: Some(polygon_num),
        texture_num: 0,
        bounding_sphere: [0.0, 1.0, 2.0, 3.0],
        bounding_box: [-1.0, -1.0, -1.0, 0.0, 1.0, 1.0, 1.0, 0.0],
        model_info: ModelInfo {
            middist: -1,
            lowdist: 3000,
            light_group: 1,
            memory: 0,
            reserved: 0,
        },
        joints: (0..joints)
            .map(|no| Joint {
                no,
                parent: 0xff,
                symmetry: no,
                reserved: 0,
                radius: 1.5,
                length: 2.5,
                offset: [0.0, 1.0, -0.0],
                local: [1.0; 16],
                inverse: [-1.0; 16],
            })
            .collect(),
        parts: vec![Part {
            no: 1,
            reserved: [0; 3],
            boundary: [0.0; 4],
        }],
        materials: vec![
            MaterialName(Text::from("mat_00")),
            MaterialName(Text::Bytes(vec![0x94, 0xad])),
        ],
        primitives: parts,
        vertices: vec![0x11; 0x40],
        indices: vec![0x22; 2 * indices],
        rcn: rcn.then(|| Rcn {
            triangle_num: 1,
            width: 2,
            height: 3,
            map_vertex_base: vec![7; primitives],
            triangles: vec![1, 2, 3],
            vertex_to_index: vec![],
        }),
    }
}

fn model(joints: u8, primitives: usize, indices: usize, rcn: bool) -> ModelFile {
    ModelFile::V210(body(joints, primitives, indices, rcn))
}

#[rstest]
#[case::no_joint(model(0, 1, 3, false))]
#[case::one_joint(model(1, 1, 4, true))]
#[case::many_joints_and_primitives(model(3, 4, 5, true))]
#[case::no_primitive(model(2, 0, 0, false))]
#[case::no_part_and_no_vertex(ModelFile::V210(Model { parts: vec![], vertices: vec![], ..body(0, 1, 1, false) }))]
fn a_model_round_trips_and_crosses_the_layouts(#[case] model: ModelFile) {
    let pc = round_trip(&model);
    let ps4 = model.write(Layout::Ps4).expect("writes the PS4 layout");
    let primitives = match &model {
        ModelFile::V210(body) => body.primitives.len(),
        ModelFile::Unknown { .. } => 0,
    };
    assert_eq!(
        ps4.len() - pc.len() - 8 * primitives,
        0x20,
        "header and pointers"
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

/// `model(1, 1, 3, false)` at the PC width: the header to 0x80, the boundary count, the joint
/// at 0x84 (0x98 and the table), the part at 0x21c, the materials at 0x23c, the primitive at
/// 0x33c and its two boundaries, the vertices at 0x48c, the indices at 0x4cc, the normals'
/// count at 0x4d4.
#[test]
fn the_writer_computes_the_counts_and_the_section_offsets() {
    let bytes = model(1, 1, 3, false).write(Layout::Pc).expect("writes");
    assert_eq!(&bytes[..6], b"MOD\0\xd2\0");
    let counts = [
        (6, 0x0001_0001),
        (8, 0x0002_0001),
        (0x10, 3),
        (0x18, 0x40),
        (0x20, 1),
        (0x80, 2),
    ];
    for (at, value) in counts {
        assert_eq!(word(&bytes, at), value, "at {at:#x}");
    }
    let sections = [0x84, 0x21c, 0x23c, 0x33c, 0x48c, 0x4cc, 0x4d4];
    for (index, offset) in sections.into_iter().enumerate() {
        assert_eq!(word(&bytes, 0x24 + 4 * index), offset, "section {index}");
    }
    assert_eq!(bytes.len(), 0x4d8);
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rModel", at: 0 })]
#[case::a_moved_section(
    |b: Vec<u8>| { let at = word(&b, 0x28); set_word(b, 0x28, at + 4) },
    Error::Unexpected { what: "parts_info", at: 0x28, found: 0x88, expected: 0x84 }
)]
#[case::an_offset_for_a_missing_section(
    |b: Vec<u8>| set_word(b, 0x24, 0x84),
    Error::Unexpected { what: "joint_info", at: 0x24, found: 0x84, expected: 0 }
)]
#[case::a_boundary_count_off_by_one(
    |b: Vec<u8>| set_word(b, 0x80, 3),
    Error::Invalid { what: "the boundaries' count", why: "it is not the sum of the primitives' boundary_num" }
)]
#[case::a_material_name_after_its_nul(
    |mut b: Vec<u8>| { b[0x84 + 0x20 + 0x7f] = 1; b },
    Error::NonZero { what: "MATERIAL_NAME after its NUL", at: 0x84 + 0x20 + 0x7f }
)]
#[case::a_material_name_without_nul(
    |mut b: Vec<u8>| { b[0x84 + 0x20..0x84 + 0xa0].fill(b'a'); b },
    Error::Invalid { what: "MATERIAL_NAME", why: "it has no NUL in its 128 bytes" }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 0x340, count: 1 }
)]
fn a_malformed_model_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = model(0, 1, 3, false).write(Layout::Pc).expect("writes");
    assert_eq!(ModelFile::read(&spoil(bytes), Layout::Pc), Err(expected));
}

/// The joint table of `model`'s file: after its joints and their matrices, 256 bytes.
fn joint_table(model: &Model) -> Vec<u8> {
    let joints = model.joints.len();
    let bytes = ModelFile::V210(model.clone())
        .write(Layout::Pc)
        .expect("writes");
    let at = usize::try_from(word(&bytes, 0x24)).expect("fits") + joints * 0x98;
    bytes[at..at + 256].to_vec()
}

/// Each joint's index at its number, 0xff elsewhere.
fn table_of(numbers: &[(u8, u8)]) -> Vec<u8> {
    let mut table = vec![0xff; 256];
    for &(number, index) in numbers {
        table[usize::from(number)] = index;
    }
    table
}

#[rstest]
#[case::as_built(|_: &mut Model| {}, table_of(&[(0, 0), (1, 1), (2, 2)]))]
#[case::a_joint_renumbered(|m: &mut Model| m.joints[1].no = 40, table_of(&[(0, 0), (40, 1), (2, 2)]))]
#[case::joints_moved(|m: &mut Model| m.joints.swap(0, 2), table_of(&[(2, 0), (1, 1), (0, 2)]))]
#[case::a_joint_added(
    |m: &mut Model| { let joint = m.joints[0]; m.joints.push(Joint { no: 255, ..joint }); },
    table_of(&[(0, 0), (1, 1), (2, 2), (255, 3)])
)]
fn an_edit_to_the_joints_gives_their_table(#[case] edit: fn(&mut Model), #[case] table: Vec<u8>) {
    let mut edited = body(3, 1, 2, false);
    edit(&mut edited);
    assert_eq!(joint_table(&edited), table);
    round_trip(&ModelFile::V210(edited));
}

#[test]
fn a_joint_table_the_joints_do_not_give_is_refused() {
    let bytes = model(1, 1, 3, false).write(Layout::Pc).expect("writes");
    let mut spoiled = bytes;
    // The table follows the joint at 0x84 and its matrices; number 5 has no joint.
    spoiled[0x84 + 0x98 + 5] = 0;
    assert_eq!(
        ModelFile::read(&spoiled, Layout::Pc),
        Err(model::JOINT_TABLE_NOT_DERIVED)
    );
}

#[rstest]
#[case::parts_no(|m: &mut Model| m.primitives[0].parts_no = 0x1000, Error::Overflow { what: "parts_no" })]
#[case::topology(|m: &mut Model| m.primitives[0].topology = 64, Error::Overflow { what: "topology" })]
#[case::weight_num(|m: &mut Model| m.primitives[0].weight_num = 32, Error::Overflow { what: "weight_num" })]
#[case::boundary_num(
    |m: &mut Model| m.primitives[0].boundaries = vec![m.primitives[0].boundaries[0]; 256],
    Error::Overflow { what: "boundary_num" }
)]
#[case::two_joints_of_one_number(
    |m: &mut Model| { *m = body(2, 1, 2, false); m.joints[1].no = 0; },
    Error::Field { record: "JOINT_INFO 1".to_owned(), field: "no", why: "is 0, the number of an earlier joint".to_owned() }
)]
#[case::a_joint_past_the_indices_a_byte_holds(
    |m: &mut Model| {
        let joint = body(1, 1, 2, false).joints[0];
        m.joints = (0..257u32).map(|at| Joint { no: at.to_le_bytes()[0], ..joint }).collect();
    },
    Error::Overflow { what: "jnt_num" }
)]
#[case::an_odd_index_buffer(|m: &mut Model| m.indices.push(0), model::ODD_INDICES)]
#[case::normals_of_no_triangle(
    |m: &mut Model| m.rcn = Some(Rcn { triangle_num: 0, width: 0, height: 0, map_vertex_base: vec![0], triangles: vec![], vertex_to_index: vec![] }),
    Error::Invalid { what: "RECALCNORMAL_INFO::triangle_num", why: "0 reads back as no data" }
)]
#[case::a_vertex_base_missing(
    |m: &mut Model| m.rcn = Some(Rcn { triangle_num: 1, width: 0, height: 0, map_vertex_base: vec![], triangles: vec![], vertex_to_index: vec![] }),
    model::MAP_VERTEX_BASES
)]
#[case::a_material_name_of_128_bytes(
    |m: &mut Model| m.materials[0] = MaterialName(Text::Bytes(vec![b'a'; 128])),
    Error::Overflow { what: "MATERIAL_NAME" }
)]
fn a_model_the_file_cannot_hold_is_refused(#[case] spoil: fn(&mut Model), #[case] expected: Error) {
    let mut body = body(0, 1, 2, false);
    spoil(&mut body);
    assert_eq!(ModelFile::V210(body).write(Layout::Pc), Err(expected));
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&model(0, 1, 3, false), 211);
    let expected = ModelFile::Unknown {
        version: 211,
        bytes: Rest(bytes[6..].to_vec()),
    };
    assert_eq!(read.as_ref(), Ok(&expected));
    assert_eq!(
        expected.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(211)
    );
    assert_eq!(expected.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::pc(Layout::Pc, 0x24, 0x2c, None)]
#[case::ps4(Layout::Ps4, 0x28, 0x30, Some(0x24))]
fn the_field_table_takes_the_layout_width(
    #[case] layout: Layout,
    #[case] joint_info: usize,
    #[case] boundary: usize,
    #[case] padding1: Option<usize>,
) {
    let rows = ModelFile::field_table(layout);
    let offset = row(&rows, "MODEL_HDR", "joint_info").offset;
    assert_eq!(offset, Some(joint_info));
    assert_eq!(
        row(&rows, "PRIMITIVE_INFO", "boundary").offset,
        Some(boundary)
    );
    let padding = rows
        .iter()
        .find(|row| (row.record, row.name) == ("MODEL_HDR", "padding1"));
    assert_eq!(padding.and_then(|row| row.offset), padding1);
    let connect = row(&rows, "PRIMITIVE_INFO", "connect_id");
    assert_eq!((connect.offset, connect.kind), (Some(0x24), "u32 : 16"));
    assert_eq!(row(&rows, "JOINT_INFO", "parent").kind, "u32 : 8");
}

#[rstest]
#[case::add_a_primitive(|model: &mut Model| {
    model.vertex_num = None;
    model.polygon_num = None;
    model.primitives.push(primitive(0));
}, None)]
#[case::remove_a_primitive(|model: &mut Model| {
    model.vertex_num = None;
    model.polygon_num = None;
    model.primitives.pop();
}, None)]
#[case::a_vertex_total_that_disagrees(
    |model: &mut Model| model.vertex_num = Some(1),
    Some(Error::Field {
        record: "MODEL_HDR".to_owned(),
        field: "vertex_num",
        why: "is 1, not the computed 600".to_owned(),
    })
)]
#[case::a_polygon_total_that_disagrees(
    |model: &mut Model| model.polygon_num = Some(0),
    Some(Error::Field {
        record: "MODEL_HDR".to_owned(),
        field: "polygon_num",
        why: "is 0, not the computed 2".to_owned(),
    })
)]
fn an_edited_model_writes_totals_of_its_primitives(
    #[case] edit: fn(&mut Model),
    #[case] refused: Option<Error>,
) {
    let mut model = body(1, 2, 3, false);
    edit(&mut model);
    let written = ModelFile::V210(model).write(Layout::Pc);
    match refused {
        Some(refused) => assert_eq!(written, Err(refused)),
        None => match ModelFile::read(&written.expect("writes"), Layout::Pc) {
            Ok(ModelFile::V210(read)) => {
                let vertices: u32 = read
                    .primitives
                    .iter()
                    .map(|p| u32::from(p.vertex_num))
                    .sum();
                let indices: u32 = read.primitives.iter().map(|p| p.index_num).sum();
                assert_eq!(
                    (read.vertex_num, read.polygon_num),
                    (Some(vertices), Some(indices / 3))
                );
            }
            other => assert!(other.is_err(), "reads back as version 210"),
        },
    }
}

#[test]
fn a_model_without_its_totals_writes_the_same_bytes() {
    let bytes = model(1, 2, 3, false).write(Layout::Pc).expect("writes");
    let mut read = match ModelFile::read(&bytes, Layout::Pc) {
        Ok(ModelFile::V210(read)) => Some(read),
        _ => None,
    }
    .expect("the model reads back");
    read.vertex_num = None;
    read.polygon_num = None;
    assert_eq!(ModelFile::V210(read).write(Layout::Pc), Ok(bytes));
}
