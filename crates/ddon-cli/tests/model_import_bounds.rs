//! `model import` of an edited model through its public API: the bounds it computes again where
//! an edit moves the positions past them, and those it keeps.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::fixture::model as model_fixture;
use ddon_client_test::fixture::model_import as model_import_fixture;

use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::model::{Boundary, Model, ModelFile, Part};
use model_fixture::{Extra, effect, extra, model};
use model_import_fixture::{edited, exported, imported, read_back, skinned, written};
use rstest::rstest;

#[test]
fn a_moved_vertex_and_an_added_triangle_import_through_the_readers_invariants() {
    let extra = skinned();
    let original = model(&extra, 2);
    let effect = effect(&extra);
    let (document, sidecar) = exported(&original, &effect);
    let document = edited(&document, [-3.0, 4.0, 0.5], 1, [2.5, 2.0, -0.5]);
    let imported = imported(&document, &sidecar, &effect).expect("the edited model imports");
    assert_eq!(
        imported.notes,
        [
            "the bounding box is computed again from the positions",
            "the bounding sphere's radius is computed again from the positions",
            "joint radii grow to cover the moved positions: joint 0 from 1 to 2.795085, \
             joint 1 from 1 to 2.795085",
            "the buffers are laid out again",
        ]
    );
    let bytes = written(imported.model);
    let read = match ModelFile::read(&bytes, Layout::Pc) {
        Ok(ModelFile::V210(model)) => Some(model),
        _ => None,
    }
    .expect("the imported model reads back");
    assert_eq!((read.vertex_num, read.polygon_num), (Some(4), Some(2)));
    let primitive = &read.primitives[0];
    assert_eq!((primitive.vertex_num, primitive.index_num), (4, 6));
    let vertices = read
        .vertices(0, &effect, Layout::Pc)
        .expect("the vertices decode");
    let [min_x, min_y, min_z, _, max_x, max_y, max_z, _] = read.bounding_box;
    let [x, y, z, radius] = read.bounding_sphere;
    for vertex in 0..vertices.count {
        let position = vertices
            .semantic("Position", 0, vertex)
            .expect("a position");
        assert!(
            (min_x..=max_x).contains(&position[0]),
            "{position:?} in the box"
        );
        assert!(
            (min_y..=max_y).contains(&position[1]),
            "{position:?} in the box"
        );
        assert!(
            (min_z..=max_z).contains(&position[2]),
            "{position:?} in the box"
        );
        let distance =
            ((position[0] - x).powi(2) + (position[1] - y).powi(2) + (position[2] - z).powi(2))
                .sqrt();
        assert!(distance <= radius, "{position:?} in the sphere");
    }
    assert_eq!(
        vertices.semantic("Position", 0, 0),
        Some(vec![-3.0, 4.0, 0.5])
    );
    let indices: Vec<u16> = read
        .indices
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    assert!(
        indices.iter().all(|index| *index < primitive.vertex_num),
        "{indices:?}"
    );
    assert_eq!((primitive.min_index, primitive.max_index), (0, 3));
}

/// The fixture's positions' box, `[min, max]`: (0, 1, 0.5), (1, 0, 0.5) and (2, -1, 0.5).
const FIXTURE_BOX: [f32; 8] = [0.0, -1.0, 0.5, 0.0, 2.0, 1.0, 0.5, 0.0];

/// An oriented box no rule computes, so that a kept one shows.
const ROTATED: [f32; 20] = [
    0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.5, 1.0, 1.0, 1.0, 0.0,
    0.0,
];

/// The fixture with a boundary of `joint` and a part, both holding its positions.
fn bounded(extra: &Extra, joints: u8, joint: u32) -> Model {
    let mut model = model(extra, joints);
    let sphere = [1.0, 0.0, 0.5, 2.0_f32.sqrt()];
    model.primitives[0].boundaries = vec![Boundary {
        joint,
        reserved: [0; 3],
        sphere,
        aabb: FIXTURE_BOX,
        obb: ROTATED,
    }];
    model.parts = vec![Part {
        no: 0,
        reserved: [0; 3],
        boundary: [1.0, 0.0, 0.5, 1.5],
    }];
    model.bounding_box = [-1.0, -2.0, 0.0, 0.0, 3.0, 2.0, 1.0, 0.0];
    model.bounding_sphere = [1.0, 0.0, 0.5, 3.0];
    model
}

/// Whether `position` lies in the box `[min, max]`.
fn inside(bounds: &[f32; 8], position: &[f32]) -> bool {
    (0..3).all(|axis| (bounds[axis]..=bounds[axis + 4]).contains(&position[axis]))
}

/// Whether `position` lies in the sphere `[centre, radius]`.
fn within(sphere: &[f32; 4], position: &[f32]) -> bool {
    let distance = (0..3)
        .map(|axis| (position[axis] - sphere[axis]).powi(2))
        .sum::<f32>()
        .sqrt();
    distance <= sphere[3]
}

#[rstest]
#[case::moved_inside_the_bounds(extra(vec![], &[]), 0, 255, [0.5, 0.5, 0.5], false)]
#[case::moved_past_the_bounds(extra(vec![], &[]), 0, 255, [-3.0, 4.0, 0.5], true)]
#[case::skinned_moved_inside_a_joints_boundary(skinned(), 2, 1, [0.5, 0.5, 0.5], false)]
fn a_moved_vertex_computes_again_the_bounds_it_passes(
    #[case] extra: Extra,
    #[case] joints: u8,
    #[case] joint: u32,
    #[case] moved: [f32; 3],
    #[case] boundary_again: bool,
) {
    let original = bounded(&extra, joints, joint);
    let effect = effect(&extra);
    let (document, sidecar) = exported(&original, &effect);
    let document = edited(&document, moved, 0, [2.0, -1.0, 0.5]);
    let imported = imported(&document, &sidecar, &effect).expect("the edited model imports");
    let read = read_back(&written(imported.model));
    let vertices = read
        .vertices(0, &effect, Layout::Pc)
        .expect("the vertices decode");
    let positions: Vec<Vec<f32>> = (0..vertices.count)
        .map(|vertex| {
            vertices
                .semantic("Position", 0, vertex)
                .expect("a position")
        })
        .collect();
    let boundary = read.primitives[0].boundaries[0];
    let passed = !inside(&FIXTURE_BOX, &moved);
    for position in &positions {
        assert!(
            inside(&read.bounding_box, position),
            "{position:?} in the box"
        );
        assert!(
            within(&read.bounding_sphere, position),
            "{position:?} in the sphere"
        );
        if passed {
            assert!(
                within(&read.parts[0].boundary, position),
                "{position:?} in the part"
            );
        }
        if boundary_again {
            assert!(
                inside(&boundary.aabb, position),
                "{position:?} in the boundary"
            );
            assert!(
                within(&boundary.sphere, position),
                "{position:?} in its sphere"
            );
        }
    }
    if passed {
        assert_ne!(read.bounding_box, original.bounding_box);
    } else {
        assert_eq!(read.bounding_box, original.bounding_box);
        assert_eq!(read.parts, original.parts);
    }
    if boundary_again {
        assert_eq!(boundary.aabb, [-3.0, -1.0, 0.5, 0.0, 2.0, 4.0, 0.5, 0.0]);
        assert_eq!(&boundary.obb[..16], &IDENTITY_AT_MIDDLE);
    } else {
        assert_eq!(boundary, original.primitives[0].boundaries[0]);
    }
}

/// An unrotated box's matrix at (-0.5, 1.5, 0.5).
const IDENTITY_AT_MIDDLE: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -0.5, 1.5, 0.5, 1.0,
];

/// A position of the skinned fixture in its joints' space: the stored identity inverse
/// matrices take positions scaled to the box of [`bounded`], least corner (-1, -2, 0) and
/// largest side 5.
fn in_joint_space(position: [f32; 3]) -> [f32; 3] {
    [-1.0, -2.0, 0.0_f32]
        .iter()
        .zip(position)
        .map(|(least, value)| (value - least) / 5.0)
        .collect::<Vec<f32>>()
        .try_into()
        .expect("three values")
}

fn length(position: [f32; 3]) -> f32 {
    position
        .iter()
        .map(|value| value * value)
        .sum::<f32>()
        .sqrt()
}

/// What an import of the skinned fixture keeps of joint 1's boundary and the joints' radii.
#[derive(Debug)]
enum Skinned {
    /// The whole model as stored.
    Unedited,
    /// The boundary and radii as stored.
    Kept,
    /// The boundary and radii covering the moved vertex in the joints' space.
    Grown,
}

#[rstest]
#[case::unedited(None, Skinned::Unedited)]
#[case::moved_inside_the_stored_extent(Some([0.5, 0.5, 0.5]), Skinned::Kept)]
#[case::moved_past_a_joints_boundary(Some([-3.0, 4.0, 0.5]), Skinned::Grown)]
fn a_moved_skinned_vertex_grows_its_joints_boundaries_and_radii(
    #[case] moved: Option<[f32; 3]>,
    #[case] expected: Skinned,
) {
    let extra = skinned();
    let original = bounded(&extra, 2, 1);
    let effect = effect(&extra);
    let (document, sidecar) = exported(&original, &effect);
    let document = match moved {
        Some(moved) => edited(&document, moved, 0, [2.0, -1.0, 0.5]),
        None => document,
    };
    let imported = imported(&document, &sidecar, &effect).expect("the model imports");
    let bytes = written(imported.model);
    let read = read_back(&bytes);
    let boundary = read.primitives[0].boundaries[0];
    let radii: Vec<f32> = read.joints.iter().map(|joint| joint.radius).collect();
    match expected {
        Skinned::Unedited => assert_eq!(bytes, written(original)),
        Skinned::Kept => {
            assert_eq!(boundary, original.primitives[0].boundaries[0]);
            assert_eq!(radii, [1.0, 1.0]);
        }
        Skinned::Grown => {
            let local = [[-3.0, 4.0, 0.5], [1.0, 0.0, 0.5], [2.0, -1.0, 0.5]].map(in_joint_space);
            let near = |found: &[f32], wanted: &[f32]| {
                found
                    .iter()
                    .zip(wanted)
                    .all(|(found, wanted)| (found - wanted).abs() <= 1e-5)
            };
            let [min_x, min_y, min_z, _, max_x, max_y, max_z, _] = boundary.aabb;
            assert!(
                near(
                    &[min_x, min_y, min_z, max_x, max_y, max_z],
                    &[-0.4, 0.2, 0.1, 0.6, 1.2, 0.1]
                ),
                "{:?}",
                boundary.aabb
            );
            for position in local {
                assert!(
                    within(&boundary.sphere, &position),
                    "{position:?} in its sphere"
                );
            }
            assert!(
                near(&boundary.obb[..16], &IDENTITY_AT_0_1_0_7_0_1),
                "{:?}",
                boundary.obb
            );
            let reach = length(local[0]);
            assert!(near(&radii, &[reach, reach]), "{radii:?} for {reach}");
        }
    }
}

/// An unrotated box's matrix at (0.1, 0.7, 0.1).
const IDENTITY_AT_0_1_0_7_0_1: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.1, 0.7, 0.1, 1.0,
];
