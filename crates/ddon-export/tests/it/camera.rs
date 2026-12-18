//! A camera list's export and import: a two-cut list through glTF and back byte for byte, an
//! eye key moved in the document encoded again at the moved value, and a turned camera, whose
//! rotation no `mot_quat` follows from, kept as it was.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::fixture::camera_lists;
use ddon_client_test::fixture::motion_gltf;

use camera_lists::{EX, cut, exported, two_cuts};
use ddon_client::Layout;
use ddon_client::camera_list::CameraList;
use ddon_client::core::Resource;
use ddon_export::camera::{self, Exported, ImportSource, Imported, Outcome, Part};
use gltf::json::animation::Property;
use motion_gltf::edit_channel;
use rstest::rstest;

fn imported(document: &[u8], exported: &Exported) -> Imported {
    let buffer = |uri: &str| {
        Err(ddon_export::gltf_builder::BufferError::Missing(format!(
            "no buffer {uri}"
        )))
    };
    camera::import(&ImportSource {
        document,
        buffer: &buffer,
        sidecar: &exported.sidecar,
    })
    .expect("imports")
}

/// The document with no edit.
fn unedited(document: &[u8], _: usize) -> Vec<u8> {
    document.to_vec()
}

/// The first cut's eye moved 10 along x at frame 2, where its second key starts.
fn eye_moved(document: &[u8], node: usize) -> Vec<u8> {
    edit_channel(
        document,
        "camera_000",
        node,
        Property::Translation,
        |key, values| {
            if key == 2 {
                values[0] += 10.0;
            }
        },
    )
}

/// The first cut's camera turned a quarter about its view direction at every frame.
fn turned(document: &[u8], node: usize) -> Vec<u8> {
    edit_channel(
        document,
        "camera_000",
        node,
        Property::Rotation,
        |_, values| {
            let half = std::f32::consts::FRAC_PI_4;
            let q = glam::Quat::from_array([values[0], values[1], values[2], values[3]])
                * glam::Quat::from_rotation_z(2.0 * half);
            values.copy_from_slice(&q.to_array());
        },
    )
}

#[rstest]
#[case::unchanged(unedited, true, &[])]
#[case::an_eye_key_moved(eye_moved, false, &[(Part::Pos, "re-encoded")])]
#[case::the_camera_turned(turned, true, &[(Part::Quat, "not-applied")])]
fn an_export_imports_back(
    #[case] edit: fn(&[u8], usize) -> Vec<u8>,
    #[case] identical: bool,
    #[case] changed: &[(Part, &str)],
) {
    let bytes = two_cuts();
    let exported = exported(&bytes);
    let node = exported.sidecar.lists[0].cuts[0].camera_node;
    let imported = imported(&edit(&exported.document, node), &exported);
    assert_eq!(imported.lists[0].identical, identical);
    assert_eq!(imported.lists[0].bytes == bytes, identical);
    let outcomes: Vec<(Part, &str)> = imported
        .report
        .iter()
        .filter(|report| report.outcome != Outcome::Kept)
        .map(|report| {
            let word = match report.outcome {
                Outcome::ReEncoded => "re-encoded",
                _ => "not-applied",
            };
            assert_eq!(report.slot, 0);
            (report.part, word)
        })
        .collect();
    assert_eq!(outcomes, changed);
    assert_eq!(imported.report.len(), 8);
}

#[test]
fn a_moved_key_reads_back_at_its_moved_value_within_one_step() {
    let bytes = two_cuts();
    let exported = exported(&bytes);
    let node = exported.sidecar.lists[0].cuts[0].camera_node;
    let imported = imported(&eye_moved(&exported.document, node), &exported);
    let cameras = match CameraList::read(&imported.lists[0].bytes, Layout::Pc).expect("reads") {
        CameraList::V5(cameras) => Some(cameras),
        CameraList::Unknown { .. } => None,
    }
    .expect("version 5");
    let before = cut(0, 0.0).view(2.0).expect("samples").eye[0];
    let after = cameras.cameras[0].view(2.0).expect("samples").eye[0];
    let step = EX.range[0] / 65520.0;
    assert!(
        (after - (before + 10.0)).abs() <= step,
        "{after} against {before} + 10"
    );
    assert_eq!(cameras.cameras[1], cut(2, 20.0));
}
