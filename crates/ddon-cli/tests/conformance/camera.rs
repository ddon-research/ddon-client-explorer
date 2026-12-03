//! rCameraList: every `.lcm` comes back byte for byte from `camera export` and `camera import`,
//! each camera's tracks sample at every frame, and the event canary's list is the one its
//! timeline names, its 15 cuts switching where the timeline's `mCut` keys do.

use crate::stage::dti_id;
use crate::support::{FamilyInfo, shown, walked};
use ddon_cli::camera::{self, Container, ExportOptions, ImportSource, ListSource, Outcome};
use ddon_client::Layout;
use ddon_client::camera_list::{CameraList, Cameras};
use ddon_client::core::Resource;
use ddon_client::scheduler::{Scheduler, Value};
use std::path::{Path, PathBuf};

pub(crate) const FAMILY: FamilyInfo = FamilyInfo::NONE;

fn cameras(bytes: &[u8]) -> Cameras {
    match CameraList::read(bytes, Layout::Pc).expect("reads") {
        CameraList::V5(cameras) => Some(cameras),
        CameraList::Unknown { .. } => None,
    }
    .expect("a camera list of version 5")
}

fn lists(paths: &[PathBuf]) -> Vec<&PathBuf> {
    paths
        .iter()
        .filter(|path| path.extension().is_some_and(|extension| extension == "lcm"))
        .collect()
}

#[test]
#[ignore = "milestone: every camera list"]
fn every_camera_list_comes_back_through_gltf() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let files = lists(paths);
    let (mut cuts, mut frames, mut keys) = (0, 0u64, 0);
    for path in &files {
        let bytes = std::fs::read(path).expect("the file reads");
        let model = cameras(&bytes);
        for camera in &model.cameras {
            for frame in 0..camera.frame_num {
                camera
                    .view(f32::from(u16::try_from(frame).expect("a short cut")))
                    .expect("samples");
            }
            keys += camera.pos.keys.len() + camera.target.keys.len() + camera.quat.keys.len();
            keys += camera.fov.keys.len();
        }
        let list = ListSource {
            path: shown(path, &rom),
            name: "camera".to_owned(),
            bytes: &bytes,
        };
        let options = ExportOptions {
            layout: Layout::Pc,
            container: Container::Glb,
            name: "camera".to_owned(),
        };
        let exported = camera::export(&[list], &options).expect("exports");
        let buffer = |uri: &str| Err(format!("no buffer {uri}"));
        let imported = camera::import(&ImportSource {
            document: &exported.document,
            buffer: &buffer,
            sidecar: &exported.sidecar,
        })
        .expect("imports");
        assert!(imported.lists[0].identical, "{}", shown(path, &rom));
        assert_eq!(imported.lists[0].bytes, bytes);
        assert!(
            imported
                .report
                .iter()
                .all(|report| report.outcome == Outcome::Kept)
        );
        cuts += exported.lists[0].cuts;
        frames += exported.lists[0].frames;
    }
    eprintln!(
        "conformance: camera: {} .lcm files, {cuts} cuts, {frames} frames, {keys} keys: every \
         one through glTF and back byte for byte",
        files.len()
    );
    assert_eq!((files.len(), cuts, keys), (37, 773, 59_967));
}

#[test]
fn the_event_canary_s_cuts_switch_where_its_timeline_keys_them() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let file = |name: &str| {
        paths
            .iter()
            .find(|path| shown(path, &rom).replace('\\', "/").ends_with(name))
            .expect("the canary")
    };
    let sdl = std::fs::read(file("st0120ev045/event/st0120/ev045/st0120ev045.sdl"))
        .expect("the timeline reads");
    let schedule = match Scheduler::read(&sdl, Layout::Pc).expect("reads") {
        Scheduler::V22(schedule) => Some(schedule),
        Scheduler::Unknown { .. } => None,
    }
    .expect("a timeline of version 22");
    let units = schedule.units();
    let camera = units
        .iter()
        .find(|unit| unit.dti_id == dti_id("uOfsMotionCamera"))
        .expect("the camera unit");
    let list = camera.property("mpCameraList").expect("mpCameraList");
    let Value::Resource(Some(resource)) = &list.keys[0].value else {
        unreachable_value("mpCameraList's first key is no resource");
        return;
    };
    let named = String::from_utf8_lossy(resource.path.as_bytes()).replace('\\', "/");
    let lcm = std::fs::read(file(&format!("{named}.lcm"))).expect("the camera list reads");
    let model = cameras(&lcm);
    let cut = camera.property("mCut").expect("mCut");
    let switches: Vec<(u32, u16)> = cut
        .keys
        .iter()
        .map(|key| match key.value {
            Value::Int(cut) => (
                key.frame.expect("a keyed frame"),
                u16::try_from(cut).expect("a slot"),
            ),
            _ => (u32::MAX, u16::MAX),
        })
        .collect();
    let lengths: Vec<u32> = switches
        .windows(2)
        .map(|pair| {
            let slot = pair[0].1;
            let camera = model
                .cameras
                .iter()
                .find(|camera| camera.slot == slot)
                .expect("the cut's camera");
            assert_eq!(pair[1].0 - pair[0].0, camera.frame_num, "cut {slot}");
            camera.frame_num
        })
        .collect();
    let frames: Vec<u32> = model.cameras.iter().map(|camera| camera.frame_num).collect();
    eprintln!(
        "conformance: camera: st0120ev045.sdl names {named}.lcm: {} cuts, frame_num {} to {}; \
         {} of {} cut switches land on the cut's frame_num",
        model.cameras.len(),
        frames.iter().min().expect("a cut"),
        frames.iter().max().expect("a cut"),
        lengths.len(),
        switches.len() - 1
    );
    assert_eq!(model.cameras.len(), 15);
    assert_eq!(
        (frames.iter().min(), frames.iter().max()),
        (Some(&75), Some(&2060))
    );
    assert_eq!(Path::new(&named).file_name(), Some("camera".as_ref()));
}

/// A canary value of an unexpected kind fails the test.
fn unreachable_value(why: &str) {
    assert!(why.is_empty(), "{why}");
}
