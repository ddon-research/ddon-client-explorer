//! rScheduler's typed tracks: every bool track's values read one byte each, every `.sdl` comes
//! back byte for byte from its typed document (with no data kept as bytes) and crosses to the
//! PS4 and back, the units' class ids are counted with the names the DTI table gives, and an
//! event's timeline edited in one key changes that key's bytes alone.

use crate::support::dti_id;
use crate::support::{cross, format_of, rom, shown, walked};
use ddon_export::document::{self, TextForm};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::dti::name_of;
use ddon_client::scheduler::{Schedule, Scheduler, Track, TrackType, Unit, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn schedule(bytes: &[u8]) -> Schedule {
    match Scheduler::read(bytes, Layout::Pc).expect("reads") {
        Scheduler::V22(schedule) => Some(schedule),
        Scheduler::Unknown { .. } => None,
    }
    .expect("a scheduler of version 22")
}

fn word(bytes: &[u8], at: usize) -> usize {
    let word = u32::from_le_bytes(bytes[at..at + 4].try_into().expect("4 bytes"));
    usize::try_from(word).expect("fits")
}

/// The `.sdl` files, and whether each is an event's timeline.
fn timelines(rom: &Path, paths: &[PathBuf]) -> Vec<(PathBuf, bool)> {
    paths
        .iter()
        .filter(|path| path.extension().is_some_and(|extension| extension == "sdl"))
        .map(|path| {
            let event = shown(path, rom).replace('\\', "/").starts_with("event/");
            (path.clone(), event)
        })
        .collect()
}

/// The bool tracks of 2 or more keys in a PC file, and how many of them the model reads
/// otherwise than the file's bytes at `key_value`, one per key.
fn bools(bytes: &[u8], model: &Schedule) -> (usize, usize) {
    let (mut tracks, mut misread) = (0, 0);
    for (index, track) in model.tracks.iter().enumerate() {
        let keys = word(bytes, 0x18 + 0x20 * index) >> 16;
        if track.kind() != TrackType::Bool || keys < 2 {
            continue;
        }
        tracks += 1;
        let at = word(bytes, 0x18 + 0x20 * index + 0x1c);
        let file: Vec<bool> = (0..keys).map(|key| bytes[at + key] != 0).collect();
        let read: Vec<bool> = track
            .keys
            .iter()
            .map(|key| matches!(key.value, Value::Bool(true)))
            .collect();
        misread += usize::from(file != read);
    }
    (tracks, misread)
}

#[test]
#[ignore = "milestone: every timeline"]
fn every_timeline_comes_back_from_its_typed_document() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let format = format_of(Path::new("x.sdl")).expect("the class");
    let files = timelines(&rom, paths);
    let (mut bool_tracks, mut misread, mut back, mut events_back, mut crossed) = (0, 0, 0, 0, 0);
    let mut units = BTreeSet::new();
    for (path, event) in &files {
        let bytes = crate::support::read(path).expect("the file reads");
        let model = schedule(&bytes);
        let (tracks, wrong) = bools(&bytes, &model);
        bool_tracks += tracks;
        misread += wrong;
        units.extend(model.units().iter().map(|unit| unit.dti_id));
        let exported = document::export(format, &bytes, Layout::Pc, TextForm::Json, "t.pixels")
            .expect("exports");
        let text = String::from_utf8(exported.document.clone()).expect("UTF-8");
        assert!(!text.contains("\"data\": \""), "{}", shown(path, &rom));
        let imported =
            document::import(&exported.document, TextForm::Json, None, |_| Ok(Vec::new()))
                .expect("imports");
        if imported.bytes == bytes {
            back += 1;
            events_back += usize::from(*event);
        }
        crossed += usize::from(cross(format, &bytes).as_ref() == Ok(&bytes));
    }
    let events = files.iter().filter(|(_, event)| *event).count();
    let named = units.iter().filter(|&&id| name_of(id).is_some()).count();
    eprintln!(
        "conformance: rScheduler: bool tracks with 2 or more keys {bool_tracks}, misread \
         {misread}; from the typed JSON document {back} of {} files ({events_back} of {events} \
         event timelines); crossed PC to PS4 to PC {crossed}; unit class ids {}, named {named}",
        files.len(),
        units.len()
    );
    assert_eq!((named, units.len()), (63, 64));
    assert_eq!((bool_tracks, misread), (2299, 0));
    assert_eq!((back, events_back, crossed), (files.len(), events, files.len()));
    assert_eq!((files.len(), events), (2476, 538));
}

/// The schedule of a JSON document of an rScheduler file.
fn document_schedule(document: &serde_json::Value) -> Schedule {
    let model = document["data"]["class"]
        .as_object()
        .and_then(|class| class.values().next())
        .expect("the class's value");
    serde_json::from_value(model["V22"].clone()).expect("a schedule")
}

/// The first unit of class `class`.
fn unit<'a>(units: &'a [Unit<'a>], class: &str) -> &'a Unit<'a> {
    units
        .iter()
        .find(|unit| unit.dti_id == dti_id(class))
        .expect("the unit")
}

/// The property's keys' frames, and the first key's value.
fn keyed<'a>(unit: &'a Unit<'a>, name: &str) -> (Vec<Option<u32>>, &'a Value) {
    let track: &Track = unit.property(name).expect("the property");
    let frames = track.keys.iter().map(|key| key.frame).collect();
    (frames, &track.keys[0].value)
}

fn resource_class(value: &Value) -> Option<(&str, String)> {
    match value {
        Value::Resource(Some(resource)) => Some((
            resource.class.as_deref()?,
            String::from_utf8_lossy(resource.path.as_bytes()).into_owned(),
        )),
        _ => None,
    }
}

#[test]
fn an_event_s_document_keys_its_camera_subtitles_and_actors() {
    let Some(rom) = rom() else {
        return;
    };
    let path = rom.join("event/st0120/st0120ev045/event/st0120/ev045/st0120ev045.sdl");
    let bytes = crate::support::read(&path).expect("the file reads");
    let format = format_of(&path).expect("the class");
    let exported = document::export(format, &bytes, Layout::Pc, TextForm::Json, "t.pixels")
        .expect("exports");
    let mut document: serde_json::Value =
        serde_json::from_slice(&exported.document).expect("JSON");
    let schedule = document_schedule(&document);
    let units = schedule.units();
    let camera = unit(&units, "uOfsMotionCamera");
    assert_eq!(camera.class(), Some("uOfsMotionCamera"));
    let (frames, list) = keyed(camera, "mpCameraList");
    assert!(frames.iter().all(Option::is_some));
    assert_eq!(
        resource_class(list),
        Some(("rCameraList", r"event\st0120\ev045\list\camera\camera".to_owned()))
    );
    let (cuts, cut) = keyed(camera, "mCut");
    let (frames, frame) = keyed(camera, "mFrame");
    assert_eq!((cuts.len(), frames.len()), (15, 15));
    assert!(matches!(cut, Value::Int(_)) && matches!(frame, Value::Float(_)));
    let telop = unit(&units, "uGUITelop");
    assert_eq!(telop.class(), Some("uGUITelop"));
    let (_, message) = keyed(telop, "MessageResource");
    assert_eq!(
        resource_class(message).map(|(class, _)| class),
        Some("rGUIMessage")
    );
    let (indices, index) = keyed(telop, "MessageIndex");
    assert_eq!(indices.len(), 18);
    assert!(matches!(index, Value::Int(_)));
    let actor = unit(&units, "uDDOActorModelPl");
    assert_eq!(actor.class(), Some("uDDOActorModelPl"));
    assert_eq!(schedule.warnings(), []);
    let (_, motion) = keyed(actor, "mpMotionList");
    assert_eq!(
        resource_class(motion).map(|(class, _)| class),
        Some("rMotionList")
    );
    let offset = actor.property("mOffsetPos").expect("mOffsetPos");
    let track = schedule
        .tracks
        .iter()
        .position(|track| std::ptr::eq(track, offset))
        .expect("its index");
    let at = 0x18 + 0x20 * schedule.tracks.len()
        + usize::try_from(offset.key_value.0.expect("its values")).expect("fits");
    document["data"]["class"]
        .as_object_mut()
        .and_then(|class| class.values_mut().next())
        .expect("the class's value")["V22"]["tracks"][track]["keys"][0]["value"]["vector"] =
        serde_json::json!([1.5, -2.5, 3.25, 0.125]);
    let edited = serde_json::to_vec(&document).expect("JSON");
    let imported =
        document::import(&edited, TextForm::Json, None, |_| Ok(Vec::new())).expect("imports");
    assert_eq!(imported.bytes.len(), bytes.len());
    let changed: Vec<usize> = (0..bytes.len())
        .filter(|&byte| imported.bytes[byte] != bytes[byte])
        .collect();
    assert!(
        !changed.is_empty() && changed.iter().all(|&byte| (at..at + 16).contains(&byte)),
        "{changed:x?} outside 0x{at:x}..+16"
    );
    eprintln!(
        "conformance: st0120ev045.sdl: its document keys the camera, the subtitles and the \
         actors; one mOffsetPos key edited changes {} bytes, all in its 16",
        changed.len()
    );
}
