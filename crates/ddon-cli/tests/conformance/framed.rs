//! The framed classes (a magic, a version, then the class's members): their files are counted
//! by version status and cross to the PS4 and back, and one file of four classes exports to
//! JSON with the records its arrays hold.

use crate::support::{FamilyInfo, shown, walked};
use ddon_cli::document::{self, TextForm};
use ddon_client::Layout;
use ddon_client::catalog;
use serde_json::Value;

/// The framed classes the generator reads, by name.
const CLASSES: &[&str] = &[
    "rAIPawnAutoMotionTbl",
    "rAISensor",
    "rAreaInfo",
    "rAreaInfoJointArea",
    "rAreaInfoStage",
    "rCycleQuestInfo",
    "rDungeonMarker",
    "rFieldAreaMarkerInfo",
    "rJobTutorialQuestList",
    "rLandInfo",
    "rPawnQuestTalk",
    "rQuestMarkerInfo",
    "rSituationMsgCtrl",
    "rSoundAreaInfo",
    "rTutorialDialogMessage",
    "rTutorialList",
    "rTutorialQuestGroup",
    "rWaypoint",
    "rWaypoint2",
    "rWeatherEffectParam",
    "rWeatherStageInfo",
];

pub(crate) const FAMILY: FamilyInfo = FamilyInfo {
    versioned: CLASSES,
    same_crossed: CLASSES,
    ..FamilyInfo::NONE
};

/// One file of each of four classes, under `rom`, and the arrays its records fill.
const CANARIES: [(&str, &[(&str, usize)]); 4] = [
    (
        "marker/st0960_marker/scr/st0960/etc/st0960_marker_ect.qmi",
        &[("info_list", 1)],
    ),
    ("stage/st0960/st0960/sound/etc/st0960/st0960.sar", &[]),
    ("EM/EM100105/obj/em/em022000/params/em022000.sn2", &[("nodes", 1)]),
    ("title/scr/sky/w_st_def.wsi", &[]),
];

/// The arrays of records in a document's values: each key whose value is an array of objects,
/// with its length.
fn arrays(value: &Value, out: &mut Vec<(String, usize)>) {
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                if let Value::Array(items) = value
                    && items.first().is_some_and(Value::is_object)
                {
                    out.push((key.clone(), items.len()));
                }
                arrays(value, out);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| arrays(item, out)),
        _ => {}
    }
}

#[test]
fn a_framed_file_of_each_canary_class_exports_its_records() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    for (relative, expected) in CANARIES {
        let path = paths
            .iter()
            .find(|path| shown(path, &rom).replace('\\', "/") == relative)
            .expect("the file is in the folder");
        let bytes = std::fs::read(path).expect("the file reads");
        let extension = relative.rsplit('.').next().expect("an extension");
        let format = catalog::by_extension(extension).expect("a framed class");
        let exported = document::export(format, &bytes, Layout::Pc, TextForm::Json, "t.pixels")
            .expect("exports");
        let value: Value = serde_json::from_slice(&exported.document).expect("JSON");
        let mut found = Vec::new();
        arrays(&value, &mut found);
        let counts: Vec<String> = found
            .iter()
            .map(|(key, len)| format!("{key} {len}"))
            .collect();
        eprintln!(
            "conformance: framed canary {relative}: {}: {}",
            format.class,
            if counts.is_empty() {
                "no record array".to_owned()
            } else {
                counts.join(", ")
            }
        );
        for (key, least) in expected {
            let len = found
                .iter()
                .find(|(name, _)| name == key)
                .map_or(0, |(_, len)| *len);
            assert!(len >= *least, "{relative}: {key} holds {len}");
        }
    }
}
