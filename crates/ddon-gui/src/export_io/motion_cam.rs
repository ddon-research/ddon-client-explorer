//! Export and import pipelines for `rMotionList` (`.lmt`) and `rCameraList` (`.lcm`)
//! glTF/GLB animations, plus full `Event` bundle export (`--stage`, `--audio`).

use super::import::{ImportRequest, StagedImport};
use super::scene::{ModelContainer, collect_model_files, export_resolved_model};
use super::{ExportPayload, open_records, selected_record, stem_of};
use crate::content::Records;
use crate::edit::{EditKey, key_of_selected};
use crate::model3d;
use crate::state::State;
use ddon_client::Layout;
use ddon_client::event::EventRequest;
use ddon_client::event_list::EventName;
use ddon_export::camera;
use ddon_export::event::{self, AudioMode, StageContext};
use ddon_export::model::Container;
use ddon_export::motion::{self, ListSource, ModelDocument, Outcome, RigSource, RootChoice};
use std::collections::BTreeMap;

/// Exports the selected `rMotionList` (`.lmt`) as glTF or GLB with its `.ddon-motion.json`
/// sidecar, using a standalone joint-number rig.
pub fn export_motion(state: &State, container: ModelContainer) -> Result<ExportPayload, String> {
    export_motion_with_model(state, container, None)
}

/// Exports the selected `rMotionList` (`.lmt`) as glTF or GLB with its `.ddon-motion.json`
/// sidecar, baking onto `bound_model` when provided or onto a standalone joint-number rig.
pub fn export_motion_with_model(
    state: &State,
    container: ModelContainer,
    bound_model: Option<usize>,
) -> Result<ExportPayload, String> {
    let selected = selected_record(state)?;
    if selected.entry.class != "rMotionList" {
        return Err(format!(
            "motion export requires rMotionList, not {}",
            selected.entry.class
        ));
    }
    let bytes = selected.bytes.as_ref().map_err(Clone::clone)?;
    let layout = state.client_build().layout();
    let stem = stem_of(&selected.entry.path);
    let list = ListSource {
        path: selected.entry.slashed(),
        name: stem.clone(),
        bytes,
    };
    let options = motion::ExportOptions {
        motions: None,
        root: RootChoice::Travel,
        layout,
        container: container.into(),
        name: stem.clone(),
        uri_prefix: String::new(),
    };
    let mut files = BTreeMap::new();
    let exported = if let Some(model_idx) = bound_model {
        let records = open_records(state)?;
        let (model_doc, model_bin) =
            export_bound_model(state, records, model_idx, layout, container, &mut files)?;
        let buf_cb = |_uri: &str| {
            model_bin.clone().ok_or_else(|| {
                ddon_export::gltf_builder::BufferError::Missing(
                    "bound model has no external buffer".to_owned(),
                )
            })
        };
        let rig = RigSource::Model(ModelDocument {
            document: &model_doc,
            buffer: &buf_cb,
        });
        motion::export(&[list], &rig, &options).map_err(|error| error.to_string())?
    } else {
        motion::export(&[list], &RigSource::None, &options).map_err(|error| error.to_string())?
    };
    let sidecar = serde_json::to_vec_pretty(&exported.sidecar)
        .map_err(|error| format!("motion sidecar failed to serialize: {error}"))?;
    let ext = match container {
        ModelContainer::Gltf => "gltf",
        ModelContainer::Glb => "glb",
    };
    files.insert(format!("{stem}.{ext}"), exported.document);
    if let Some(buffer) = exported.buffer {
        files.insert(format!("{stem}.bin"), buffer);
    }
    files.insert(format!("{stem}.ddon-motion.json"), sidecar);
    let title = match container {
        ModelContainer::Gltf => "Export Motion glTF + Sidecar",
        ModelContainer::Glb => "Export Motion GLB + Sidecar",
    };
    Ok(ExportPayload::Folder {
        title: title.to_owned(),
        files,
    })
}

fn export_bound_model(
    state: &State,
    records: &Records,
    model_idx: usize,
    layout: Layout,
    container: ModelContainer,
    files: &mut BTreeMap<String, Vec<u8>>,
) -> Result<(Vec<u8>, Option<Vec<u8>>), String> {
    let entry = state
        .tree
        .entries
        .get(model_idx)
        .ok_or_else(|| "bound rModel entry is no longer in the tree".to_owned())?;
    if entry.class != "rModel" {
        return Err(format!(
            "bound skeleton requires rModel, not {}",
            entry.class
        ));
    }
    let model_bytes = records.read_held(&entry.held)?;
    let effect = model3d::effect(records)?;
    let own = entry
        .archive
        .and_then(|idx| state.tree.archives.get(idx))
        .map(String::as_str);
    let model_stem = stem_of(&entry.path);
    let exported = export_resolved_model(
        &model_bytes,
        &entry.path,
        own,
        records,
        &effect,
        layout,
        container,
        &model_stem,
        state.model_status.into(),
    )?;
    if container == ModelContainer::Gltf {
        let mut model_files = BTreeMap::new();
        collect_model_files(
            &exported,
            "",
            &model_stem,
            Container::Gltf,
            &mut model_files,
        )?;
        for (name, data) in model_files {
            let is_model_file = std::path::Path::new(&name).extension().is_some_and(|ext| {
                ext.eq_ignore_ascii_case("gltf") || ext.eq_ignore_ascii_case("bin")
            });
            if !is_model_file && !name.to_ascii_lowercase().ends_with(".ddon.json") {
                files.insert(name, data);
            }
        }
    }
    Ok((exported.document, exported.buffer))
}

/// Exports the selected `rCameraList` (`.lcm`) as glTF or GLB with its `.ddon-camera.json`
/// sidecar.
pub fn export_camera(state: &State, container: ModelContainer) -> Result<ExportPayload, String> {
    let selected = selected_record(state)?;
    if selected.entry.class != "rCameraList" {
        return Err(format!(
            "camera export requires rCameraList, not {}",
            selected.entry.class
        ));
    }
    let bytes = selected.bytes.as_ref().map_err(Clone::clone)?;
    let layout = state.client_build().layout();
    let stem = stem_of(&selected.entry.path);
    let list = ListSource {
        path: selected.entry.slashed(),
        name: stem.clone(),
        bytes,
    };
    let options = camera::ExportOptions {
        layout,
        container: container.into(),
        name: stem.clone(),
    };
    let exported = camera::export(&[list], &options).map_err(|error| error.0)?;
    let sidecar = serde_json::to_vec_pretty(&exported.sidecar)
        .map_err(|error| format!("camera sidecar failed to serialize: {error}"))?;
    let ext = match container {
        ModelContainer::Gltf => "gltf",
        ModelContainer::Glb => "glb",
    };
    let mut files = BTreeMap::new();
    files.insert(format!("{stem}.{ext}"), exported.document);
    if let Some(buffer) = exported.buffer {
        files.insert(format!("{stem}.bin"), buffer);
    }
    files.insert(format!("{stem}.ddon-camera.json"), sidecar);
    let title = match container {
        ModelContainer::Gltf => "Export Camera glTF + Sidecar",
        ModelContainer::Glb => "Export Camera GLB + Sidecar",
    };
    Ok(ExportPayload::Folder {
        title: title.to_owned(),
        files,
    })
}

/// Builds an [`ImportRequest::Motion`] for the currently selected `rMotionList`.
pub fn prepare_motion_import(state: &State) -> Result<ImportRequest, String> {
    let selected = selected_record(state)?;
    if selected.entry.class != "rMotionList" {
        return Err(format!(
            "motion import requires rMotionList, not {}",
            selected.entry.class
        ));
    }
    Ok(ImportRequest::Motion {
        key: key_of_selected(selected),
        layout: state.client_build().layout(),
    })
}

/// Compiles an edited `.gltf`/`.glb` and its `.ddon-motion.json` sidecar back into an
/// `rMotionList` staged import.
pub fn import_motion_files(
    key: EditKey,
    _layout: Layout,
    file_name: &str,
    document: &[u8],
    sidecar_bytes: &[u8],
    buffer_reader: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<StagedImport, String> {
    let sidecar: motion::Sidecar = serde_json::from_slice(sidecar_bytes)
        .map_err(|error| format!("invalid motion sidecar: {error}"))?;
    let buf_cb =
        |uri: &str| buffer_reader(uri).map_err(ddon_export::gltf_builder::BufferError::Missing);
    let imported = motion::import(&motion::ImportSource {
        document,
        buffer: &buf_cb,
        sidecar: &sidecar,
    })
    .map_err(|error| error.to_string())?;
    let not_applied: Vec<String> = imported
        .report
        .iter()
        .filter_map(|row| match &row.outcome {
            Outcome::NotApplied(why) => Some(format!(
                "{}_{:03} track {}: {why}",
                row.list, row.motion, row.track
            )),
            _ => None,
        })
        .collect();
    if !not_applied.is_empty() {
        return Err(format!(
            "motion import refused ({} track(s) not applied): {}",
            not_applied.len(),
            not_applied.join("; ")
        ));
    }
    let target_stem = stem_of(&key.entry);
    let chosen = imported
        .lists
        .iter()
        .find(|list| list.name.eq_ignore_ascii_case(&target_stem))
        .or_else(|| imported.lists.first())
        .ok_or_else(|| "motion import produced no motion lists".to_owned())?;
    let state_word = if chosen.identical {
        "identical"
    } else {
        "edited"
    };
    Ok(StagedImport {
        key,
        class: "rMotionList",
        label: format!("{file_name} -> .lmt ({state_word})"),
        bytes: chosen.bytes.clone(),
    })
}

/// Builds an [`ImportRequest::Camera`] for the currently selected `rCameraList`.
pub fn prepare_camera_import(state: &State) -> Result<ImportRequest, String> {
    let selected = selected_record(state)?;
    if selected.entry.class != "rCameraList" {
        return Err(format!(
            "camera import requires rCameraList, not {}",
            selected.entry.class
        ));
    }
    Ok(ImportRequest::Camera {
        key: key_of_selected(selected),
        layout: state.client_build().layout(),
    })
}

/// Compiles an edited `.gltf`/`.glb` and its `.ddon-camera.json` sidecar back into an
/// `rCameraList` staged import.
pub fn import_camera_files(
    key: EditKey,
    _layout: Layout,
    file_name: &str,
    document: &[u8],
    sidecar_bytes: &[u8],
    buffer_reader: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<StagedImport, String> {
    let sidecar: camera::Sidecar = serde_json::from_slice(sidecar_bytes)
        .map_err(|error| format!("invalid camera sidecar: {error}"))?;
    let buf_cb =
        |uri: &str| buffer_reader(uri).map_err(ddon_export::gltf_builder::BufferError::Missing);
    let imported = camera::import(&camera::ImportSource {
        document,
        buffer: &buf_cb,
        sidecar: &sidecar,
    })
    .map_err(|error| error.0)?;
    let not_applied: Vec<String> = imported
        .report
        .iter()
        .filter_map(|row| match &row.outcome {
            Outcome::NotApplied(why) => Some(format!(
                "{}_{:03} {}: {why}",
                row.list,
                row.slot,
                row.part.name()
            )),
            _ => None,
        })
        .collect();
    if !not_applied.is_empty() {
        return Err(format!(
            "camera import refused ({} track(s) not applied): {}",
            not_applied.len(),
            not_applied.join("; ")
        ));
    }
    let target_stem = stem_of(&key.entry);
    let chosen = imported
        .lists
        .iter()
        .find(|list| list.name.eq_ignore_ascii_case(&target_stem))
        .or_else(|| imported.lists.first())
        .ok_or_else(|| "camera import produced no camera lists".to_owned())?;
    let state_word = if chosen.identical {
        "identical"
    } else {
        "edited"
    };
    Ok(StagedImport {
        key,
        class: "rCameraList",
        label: format!("{file_name} -> .lcm ({state_word})"),
        bytes: chosen.bytes.clone(),
    })
}

/// Exports the event `event_id` (`stNNNNevMMM`) as a folder bundle containing its timeline
/// JSON, glTF cutscene (optionally including stage geometry), WebVTT subtitles, and audio
/// cue manifest (optionally decoded to WAV files).
pub fn export_event(
    state: &State,
    event_id: &str,
    include_stage: bool,
    decode_audio: bool,
) -> Result<ExportPayload, String> {
    let parsed = EventName::parse(event_id)
        .or_else(|| EventName::of_archive(&event_id.replace('\\', "/")))
        .ok_or_else(|| format!("{event_id}: expected event identifier stNNNNevMMM"))?;
    let records = open_records(state)?;
    let effect = model3d::effect(records).ok();
    let request = EventRequest {
        event: Some(parsed),
        archive: None,
        timelines: Vec::new(),
        loaded: Vec::new(),
    };
    let options = event::ExportOptions {
        container: Container::Gltf,
        stage: if include_stage {
            StageContext::Include
        } else {
            StageContext::Skip
        },
        audio: if decode_audio {
            AudioMode::DecodeWav
        } else {
            AudioMode::CueListOnly
        },
        name: None,
    };
    let src = event::Source {
        index: &records.index,
        source: records.source.as_ref(),
        cipher: &records.cipher,
        effect: effect.as_ref(),
        layout: state.client_build().layout(),
    };
    let exported = event::export(&src, &request, &options).map_err(|err| err.to_string())?;
    let mut files = BTreeMap::new();
    let stem = &exported.name;
    if let Some(scene) = &exported.scene {
        files.insert(format!("{stem}.gltf"), scene.document.clone());
        if let Some(buffer) = &scene.buffer {
            files.insert(format!("{stem}.bin"), buffer.clone());
        }
        for (rel, bytes) in &scene.images {
            files.insert(rel.clone(), bytes.clone());
        }
    }
    let timeline_bytes = serde_json::to_vec_pretty(&exported.timeline)
        .map_err(|err| format!("timeline JSON: {err}"))?;
    files.insert(format!("{stem}.timeline.json"), timeline_bytes);
    if let Some(subtitles) = &exported.subtitles {
        files.insert(format!("{stem}.vtt"), subtitles.vtt.as_bytes().to_vec());
    }
    let audio_bytes = serde_json::to_vec_pretty(&exported.audio.manifest)
        .map_err(|err| format!("audio JSON: {err}"))?;
    files.insert(format!("{stem}.audio.json"), audio_bytes);
    for wav in &exported.audio.decoded {
        files.insert(wav.name.clone(), wav.bytes.clone());
    }
    Ok(ExportPayload::Folder {
        title: format!("Export Event {stem}"),
        files,
    })
}
