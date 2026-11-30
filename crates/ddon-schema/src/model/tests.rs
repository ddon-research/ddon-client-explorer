use super::{Boundary, Joint, ModelFile, ModelInfo, Part, Primitive, Rcn};
use crate::core::{FieldTable, Resource};
use crate::{Error, Layout, Text};
use rstest::rstest;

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
fn model(joints: u8, primitives: usize, indices: usize, rcn: bool) -> ModelFile {
    ModelFile {
        vertex_num: 3,
        polygon_num: 1,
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
        joint_table: if joints == 0 { vec![] } else { vec![9; 256] },
        parts: vec![Part {
            no: 1,
            reserved: [0; 3],
            boundary: [0.0; 4],
        }],
        materials: vec![Text::from("mat_00"), Text::Bytes(vec![0x94, 0xad])],
        primitives: (0..primitives).map(|_| primitive(2)).collect(),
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

#[rstest]
#[case::no_joint(model(0, 1, 3, false))]
#[case::one_joint(model(1, 1, 4, true))]
#[case::many_joints_and_primitives(model(3, 4, 5, true))]
#[case::no_primitive(model(2, 0, 0, false))]
fn a_model_round_trips_and_crosses_the_layouts(#[case] model: ModelFile) {
    let pc = model.write(Layout::Pc).expect("writes");
    assert_eq!(ModelFile::read(&pc, Layout::Pc).as_ref(), Ok(&model));
    let ps4 = model.write(Layout::Ps4).expect("writes the PS4 layout");
    let primitives = model.primitives.len();
    assert_eq!(
        ps4.len() - pc.len() - 8 * primitives,
        0x20,
        "header and pointers"
    );
    let back = ModelFile::read(&ps4, Layout::Ps4).expect("reads the PS4 layout");
    assert_eq!(back.write(Layout::Pc), Ok(pc));
    let json = serde_json::to_string(&model).expect("serializes");
    assert_eq!(
        serde_json::from_str::<ModelFile>(&json).expect("and back"),
        model
    );
    assert!(ModelFile::field_table(Layout::Ps4).len() > ModelFile::field_table(Layout::Pc).len());
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "magic", at: 0 })]
#[case::another_version(
    |mut b: Vec<u8>| { b[4] = 211; b },
    Error::Unexpected { what: "version", at: 4, found: 211, expected: 210 }
)]
#[case::a_moved_section(
    |mut b: Vec<u8>| { b[0x28] += 4; b },
    Error::Unexpected { what: "parts_info", at: 0x28, found: 0x88 + 0x20 * 0x98 + 0x100 + 4, expected: 0x88 + 0x20 * 0x98 + 0x100 - 0x20 * 0x80 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 0, count: 1 }
)]
fn a_malformed_model_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = model(1, 1, 3, false).write(Layout::Pc).expect("writes");
    let found = ModelFile::read(&spoil(bytes.clone()), Layout::Pc);
    match (found, expected) {
        (Err(Error::Trailing { count, .. }), Error::Trailing { count: want, .. }) => {
            assert_eq!(count, want);
        }
        (Err(Error::Unexpected { what, at, .. }), Error::Unexpected { what: w, at: a, .. }) => {
            assert_eq!((what, at), (w, a));
        }
        (found, expected) => assert_eq!(found, Err(expected)),
    }
}

#[rstest]
#[case::parts_no(|p: &mut Primitive| p.parts_no = 0x1000, "parts_no")]
#[case::topology(|p: &mut Primitive| p.topology = 64, "topology")]
#[case::weight_num(|p: &mut Primitive| p.weight_num = 32, "weight_num")]
#[case::boundary_num(|p: &mut Primitive| p.boundaries = vec![p.boundaries[0]; 256], "boundary_num")]
fn a_bit_field_past_its_width_is_refused(#[case] spoil: fn(&mut Primitive), #[case] what: &str) {
    let mut model = model(0, 1, 2, false);
    spoil(&mut model.primitives[0]);
    assert_eq!(
        model.write(Layout::Pc),
        Err(Error::Overflow { what: leak(what) })
    );
}

fn leak(what: &str) -> &'static str {
    ["parts_no", "topology", "weight_num", "boundary_num"]
        .into_iter()
        .find(|name| *name == what)
        .expect("a known field")
}
