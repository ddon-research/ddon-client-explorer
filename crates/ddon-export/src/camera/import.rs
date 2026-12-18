//! Camera lists built again from a camera export's document and sidecar.
//!
//! Each list starts from the cameras the sidecar holds. A track stays as it is while the
//! document's values at every frame are the ones the export wrote, within the `f32` noise of
//! the document. An edited eye, target or field of view is encoded again in its track's own
//! codec: each key takes the document's value at the frame it starts on, keeps its frame count
//! and its track's range and bottom, and must give that value back within one step. A
//! constant track takes the document's value when it is the same at every frame.
//!
//! The camera node's rotation follows from the eye, the target and the list's up vector; an up
//! vector names no single `mot_quat` rotation, so a rotation that is neither the exported one nor
//! the look-at of the document's eye and target is reported `not-applied`. An edit that a key's range cannot hold, or that a constant track
//! cannot hold, is reported `not-applied` with why, and the track keeps its keys.

use super::sidecar::{CutMap, ListMap, Sidecar};
use super::{CameraError, ImportSource, Imported, Outcome, Part, TrackReport, look_at, views};
use crate::motion::ImportedList;
use crate::motion::gltf_io::{self, Channels, Keys, PathKey};
use ddon_client::camera_list::{Camera, CameraList, View};
use ddon_client::core::Resource;
use ddon_client::motion_list::codec;
use ddon_client::motion_list::curve::{self, Curve};
use ddon_client::motion_list::param::Param;
use std::collections::BTreeMap;

/// The `f32` noise a value carries through the document, relative to its size.
fn float_noise(value: f32) -> f32 {
    1e-5 * value.abs().max(1.0)
}

/// How far a rotation's components may move and still count as the look-at.
const ROTATION_NOISE: f32 = 1e-4;

pub(super) fn import(source: &ImportSource<'_>) -> Result<Imported, CameraError> {
    let sidecar: &Sidecar = source.sidecar;
    if sidecar.format != super::sidecar::FORMAT {
        return Err(CameraError(format!(
            "the sidecar's format is {}, not {}",
            sidecar.format,
            super::sidecar::FORMAT
        )));
    }
    let channels = gltf_io::channels(source.document, source.buffer)
        .map_err(|error| CameraError(error.to_string()))?;
    let fovs = yfovs(source.document)?;
    let mut imported = Imported {
        lists: Vec::new(),
        report: Vec::new(),
    };
    for list in &sidecar.lists {
        let failed = |why: String| CameraError(format!("{}: {why}", list.path));
        let mut cameras = list.cameras.clone();
        if cameras.cameras.len() != list.cuts.len() {
            return Err(failed("the sidecar's cuts are not its cameras".to_owned()));
        }
        for (cut, camera) in list.cuts.iter().zip(&mut cameras.cameras) {
            let views = views(camera).map_err(|error| failed(error.to_string()))?;
            let document = Document::of(&channels, &fovs, cut, views.len());
            for (part, outcome) in outcomes(camera, &views, document.as_ref()) {
                imported.report.push(TrackReport {
                    list: list.name.clone(),
                    slot: cut.slot,
                    part,
                    outcome,
                });
            }
        }
        let bytes = CameraList::V5(cameras)
            .write(sidecar.layout)
            .map_err(|error| failed(error.to_string()))?;
        imported.lists.push(written(list, bytes));
    }
    Ok(imported)
}

fn written(list: &ListMap, bytes: Vec<u8>) -> ImportedList {
    ImportedList {
        path: list.path.clone(),
        name: list.name.clone(),
        identical: crate::motion::sha256(&bytes) == list.sha256,
        bytes,
    }
}

/// Each animation's field of view per frame, in radians, from its `extras`.
fn yfovs(document: &[u8]) -> Result<BTreeMap<String, Vec<f32>>, CameraError> {
    let gltf = gltf::Gltf::from_slice(document)
        .map_err(|error| CameraError(format!("the document: {error}")))?;
    let mut fovs = BTreeMap::new();
    for animation in gltf.animations() {
        let (Some(name), Some(extras)) = (animation.name(), animation.extras()) else {
            continue;
        };
        let value: serde_json::Value = serde_json::from_str(extras.get())
            .map_err(|error| CameraError(format!("animation {name}'s extras: {error}")))?;
        let Some(radians) = value["yfov"]["radians"].as_array() else {
            continue;
        };
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the document holds each value as the f32 the export wrote"
        )]
        let radians = radians
            .iter()
            .map(|value| value.as_f64().map_or(f32::NAN, |value| value as f32))
            .collect();
        fovs.insert(name.to_owned(), radians);
    }
    Ok(fovs)
}

/// A cut's values in the document at each frame.
struct Document {
    eye: Vec<[f32; 3]>,
    target: Vec<[f32; 3]>,
    rotation: Vec<[f32; 4]>,
    /// The field of view in degrees.
    fov: Vec<f32>,
}

impl Document {
    /// The cut's values at frames 0 to `frames − 1`; `None` where the document lacks one of its
    /// channels or its field of view.
    fn of(
        channels: &Channels,
        fovs: &BTreeMap<String, Vec<f32>>,
        cut: &CutMap,
        frames: usize,
    ) -> Option<Self> {
        let animation = channels.get(&cut.animation)?;
        let keys = |node: usize, path: PathKey| animation.get(&(node, path));
        let at = |keys: &Keys, frame: usize, rotation: bool| {
            let frame = u32::try_from(frame).unwrap_or(u32::MAX);
            keys.at(gltf_io::seconds(frame), rotation)
        };
        let eye_keys = keys(cut.camera_node, PathKey::Translation)?;
        let target_keys = keys(cut.target_node, PathKey::Translation)?;
        let rotation_keys = keys(cut.camera_node, PathKey::Rotation)?;
        let three = |value: [f32; 4]| [value[0], value[1], value[2]];
        let fov = fovs.get(&cut.animation)?;
        if fov.len() != frames {
            return None;
        }
        Some(Self {
            eye: (0..frames)
                .map(|frame| at(eye_keys, frame, false).map(three))
                .collect::<Option<_>>()?,
            target: (0..frames)
                .map(|frame| at(target_keys, frame, false).map(three))
                .collect::<Option<_>>()?,
            rotation: (0..frames)
                .map(|frame| at(rotation_keys, frame, true))
                .collect::<Option<_>>()?,
            fov: fov.iter().map(|radians| radians.to_degrees()).collect(),
        })
    }
}

/// Each track's outcome, its edit written into `camera`.
fn outcomes(
    camera: &mut Camera,
    views: &[View],
    document: Option<&Document>,
) -> Vec<(Part, Outcome)> {
    let Some(document) = document else {
        let missing = || Outcome::NotApplied("the document lacks the cut's channels".to_owned());
        return [Part::Pos, Part::Target, Part::Quat, Part::Fov]
            .map(|part| (part, missing()))
            .to_vec();
    };
    let eyes: Vec<[f32; 3]> = views.iter().map(|view| view.eye).collect();
    let targets: Vec<[f32; 3]> = views.iter().map(|view| view.target).collect();
    let fovs: Vec<f32> = views.iter().map(|view| view.fov).collect();
    let quat = if views
        .iter()
        .zip(&document.eye)
        .zip(&document.target)
        .zip(&document.rotation)
        .all(|(((view, eye), target), rotation)| {
            same_rotation(look_at(*eye, *target, view.up), *rotation)
                || same_rotation(look_at(view.eye, view.target, view.up), *rotation)
        }) {
        Outcome::Kept
    } else {
        Outcome::NotApplied(
            "the rotation is not the look-at of the eye and target with the list's up vector, \
             and an up vector names no single mot_quat rotation"
                .to_owned(),
        )
    };
    vec![
        (Part::Pos, vector(&mut camera.pos, &eyes, &document.eye)),
        (
            Part::Target,
            vector(&mut camera.target, &targets, &document.target),
        ),
        (Part::Quat, quat),
        (Part::Fov, scalar(&mut camera.fov, &fovs, &document.fov)),
    ]
}

fn same_rotation(a: [f32; 4], b: [f32; 4]) -> bool {
    let dot: f32 = a.iter().zip(b).map(|(a, b)| a * b).sum();
    let toward = if dot < 0.0 { -1.0 } else { 1.0 };
    a.iter()
        .zip(b)
        .all(|(a, b)| (a - toward * b).abs() <= ROTATION_NOISE)
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= float_noise(a)
}

/// The frame each key starts on, clamped to the last of `frames`.
fn starts(counts: impl Iterator<Item = u32>, frames: usize) -> Vec<usize> {
    let last = frames.saturating_sub(1);
    let mut next = 0usize;
    counts
        .map(|count| {
            let start = next.min(last);
            next = next.saturating_add(usize::try_from(count).unwrap_or(usize::MAX));
            start
        })
        .collect()
}

/// A vector track's outcome against the document's `edited` values, its edit written into
/// `param`.
fn vector(param: &mut Param, original: &[[f32; 3]], edited: &[[f32; 3]]) -> Outcome {
    let unchanged = original
        .iter()
        .zip(edited)
        .all(|(a, b)| a.iter().zip(b).all(|(a, b)| near(*a, *b)));
    if unchanged {
        return Outcome::Kept;
    }
    let Some(first) = edited.first() else {
        return Outcome::Kept;
    };
    if param.keys.is_empty() {
        if !edited
            .iter()
            .all(|value| value.iter().zip(first).all(|(a, b)| near(*a, *b)))
        {
            return Outcome::NotApplied(
                "a constant track holds one value for every frame".to_owned(),
            );
        }
        param.value[..3].copy_from_slice(first);
        return Outcome::ReEncoded;
    }
    let starts = starts(param.keys.iter().map(|key| key.frames), edited.len());
    let mut keys = Vec::with_capacity(param.keys.len());
    for (key, start) in param.keys.iter().zip(starts) {
        let [x, y, z] = edited[start];
        let value = [x, y, z, key.value[3]];
        let encoded = codec::encode(param.kind, value, key.frames, param.ex.as_ref())
            .and_then(|bytes| codec::decode(param.kind, &bytes, param.ex.as_ref()));
        let steps = codec::steps(param.kind, param.ex.as_ref());
        let (new, steps) = match (encoded, steps) {
            (Ok(new), Ok(steps)) => (new, steps),
            (Err(error), _) | (_, Err(error)) => return Outcome::NotApplied(error.to_string()),
        };
        let within = (0..3).all(|at| {
            let step = steps[at].unwrap_or(0.0);
            (new.value[at] - value[at]).abs() <= step + float_noise(value[at])
        });
        if !within {
            return Outcome::NotApplied(
                "an edited key lies beyond one step of its track's codec".to_owned(),
            );
        }
        keys.push(new);
    }
    param.keys = keys;
    Outcome::ReEncoded
}

/// A curve's outcome against the document's `edited` values, its edit written into `curve`.
fn scalar(curve: &mut Curve, original: &[f32], edited: &[f32]) -> Outcome {
    if original.iter().zip(edited).all(|(a, b)| near(*a, *b)) {
        return Outcome::Kept;
    }
    let Some(&first) = edited.first() else {
        return Outcome::Kept;
    };
    if curve.keys.is_empty() {
        if !edited.iter().all(|value| near(*value, first)) {
            return Outcome::NotApplied(
                "a constant curve holds one value for every frame".to_owned(),
            );
        }
        curve.bottom = first;
        return Outcome::ReEncoded;
    }
    let starts = starts(curve.keys.iter().map(|key| key.frames), edited.len());
    let step = match curve.kind {
        curve::CurveType::FloatKey16 => curve.range.abs() / 65520.0,
        curve::CurveType::FloatKey8 => curve.range.abs() / 240.0,
        _ => 0.0,
    };
    let mut keys = Vec::with_capacity(curve.keys.len());
    for (key, start) in curve.keys.iter().zip(starts) {
        let value = edited[start];
        let new = match curve::encode(curve.kind, value, key.frames, curve.bottom, curve.range)
            .and_then(|bytes| curve::decode(curve.kind, &bytes, curve.bottom, curve.range))
        {
            Ok(new) => new,
            Err(error) => return Outcome::NotApplied(error.to_string()),
        };
        if (new.value - value).abs() > step + float_noise(value) {
            return Outcome::NotApplied(
                "an edited key lies beyond one step of its curve's codec".to_owned(),
            );
        }
        keys.push(new);
    }
    curve.keys = keys;
    Outcome::ReEncoded
}
