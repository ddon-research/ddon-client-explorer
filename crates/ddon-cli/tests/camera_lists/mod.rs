//! What the camera tests build their lists and documents from: a synthetic camera list of two
//! cuts and its export.

use ddon_cli::camera::{self, Container, ExportOptions, Exported, ListSource};
use ddon_client::Layout;
use ddon_client::camera_list::{Camera, CameraList, Cameras};
use ddon_client::core::Resource;
use ddon_client::motion_list::codec::{self, ParamEx, TrackType};
use ddon_client::motion_list::curve::{self, Curve, CurveType};
use ddon_client::motion_list::param::{Param, Usage};

/// The range and bottom of a cut's eye track.
pub(crate) const EX: ParamEx = ParamEx {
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
pub(crate) fn cut(slot: u16, x: f32) -> Camera {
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

/// A list of two cuts, at slots 0 and 2, as its file.
pub(crate) fn two_cuts() -> Vec<u8> {
    CameraList::V5(Cameras {
        camera_num: 4,
        cameras: vec![cut(0, 0.0), cut(2, 20.0)],
    })
    .write(Layout::Pc)
    .expect("writes")
}

/// The list `bytes` exported as `camera.lcm`, as a GLB file.
pub(crate) fn exported(bytes: &[u8]) -> Exported {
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
