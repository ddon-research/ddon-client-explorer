//! `camera export` and `camera import`: a two-cut list through glTF and back byte for byte, an
//! eye key moved in the document encoded again at the moved value, and a turned camera, whose
//! rotation no `mot_quat` follows from, kept as it was.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

#[expect(
    dead_code,
    reason = "the camera tests edit a channel and walk no skeleton"
)]
#[path = "motion_gltf/mod.rs"]
mod motion_gltf;

use ddon_cli::camera::{
    self, Container, ExportOptions, Exported, ImportSource, Imported, ListSource, Outcome, Part,
};
use ddon_client::Layout;
use ddon_client::camera_list::{Camera, CameraList, Cameras};
use ddon_client::core::Resource;
use ddon_client::motion_list::codec::{self, ParamEx, TrackType};
use ddon_client::motion_list::curve::{self, Curve, CurveType};
use ddon_client::motion_list::param::{Param, Usage};
use gltf::json::animation::Property;
use motion_gltf::edit_channel;
use rstest::rstest;

const EX: ParamEx = ParamEx {
    range: [100.0, 100.0, 100.0, 0.0],
    bottom: [-50.0, -50.0, -50.0, 0.0],
};

fn param(kind: TrackType, value: [f32; 4], keys: &[([f32; 4], u32)], ex: Option<ParamEx>) -> Param {
    Param {
        kind,
        usage: Usage::JointTranslation,
        jnt_type: 0,
        jnt_no: 0,
        weight: 1.0,
        value,
        ex,
        keys: keys
            .iter()
            .map(|(value, frames)| {
                let bytes = codec::encode(kind, *value, *frames, ex.as_ref()).expect("encodes");
                codec::decode(kind, &bytes, ex.as_ref()).expect("decodes")
            })
            .collect(),
    }
}

/// A cut of 5 frames at `slot`: the eye in `T_LINEARKEY_16` keys at frames 0, 2 and 4, the
/// target in `T_LINEARKEY`, a constant up rotation and a `T_FLOATKEY_8` field of view.
fn cut(slot: u16, x: f32) -> Camera {
    let eye = [
        ([x, 0.0, 10.0, 0.0], 2),
        ([x + 5.0, 1.0, 10.0, 0.0], 2),
        ([x + 10.0, 2.0, 10.0, 0.0], 0),
    ];
    let target = [([x, 0.0, -20.0, 0.0], 4), ([x, 5.0, -20.0, 0.0], 0)];
    let fov = [(40.0, 4), (50.0, 0)];
    Camera {
        slot,
        userdata: [0; 8],
        frame_num: 5,
        fovtype: 1,
        aspect: 1.7778,
        pos: param(TrackType::LinearKey16, [0.0; 4], &eye, Some(EX)),
        target: param(TrackType::LinearKey, [0.0; 4], &target, None),
        quat: param(TrackType::Quaternion3Const, [0.0, 0.0, 0.0, 1.0], &[], None),
        fov: Curve {
            kind: CurveType::FloatKey8,
            usage: 0,
            curve_type: 0,
            curve_no: 0,
            bottom: 30.0,
            range: 40.0,
            keys: fov
                .iter()
                .map(|(value, frames)| {
                    let bytes = curve::encode(CurveType::FloatKey8, *value, *frames, 30.0, 40.0)
                        .expect("encodes");
                    curve::decode(CurveType::FloatKey8, &bytes, 30.0, 40.0).expect("decodes")
                })
                .collect(),
        },
    }
}

fn two_cuts() -> Vec<u8> {
    CameraList::V5(Cameras {
        camera_num: 4,
        cameras: vec![cut(0, 0.0), cut(2, 20.0)],
    })
    .write(Layout::Pc)
    .expect("writes")
}

fn exported(bytes: &[u8]) -> Exported {
    let list = ListSource {
        path: "camera.lcm".to_owned(),
        name: "camera".to_owned(),
        bytes,
    };
    let options = ExportOptions {
        layout: Layout::Pc,
        container: Container::Glb,
        name: "camera".to_owned(),
    };
    camera::export(&[list], &options).expect("exports")
}

fn imported(document: &[u8], exported: &Exported) -> Imported {
    let buffer = |uri: &str| Err(format!("no buffer {uri}"));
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
