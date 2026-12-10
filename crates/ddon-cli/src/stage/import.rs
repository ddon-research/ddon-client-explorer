//! `stage import <scene.gltf> --client <rom> --client-build <build> --out <mod>`: an edited
//! stage scene back to a mod, for `mod build` to write into the client's archives.
//!
//! The scene is one `stage export` wrote, with its stage sidecar beside it ([`super::sidecar`]).
//! - **A moved object:** each instance node of the objects layer names its record by
//!   `extras.file` and `extras.id`. Its matrix is set beside the record's place
//!   ([`super::place`]); the position, angle or scale it changes is written to the record, and
//!   each layout with a changed record goes into the mod as a document. A layout no node
//!   changes is written in memory and must give its entry's bytes back.
//! - **An edited model or collision:** a scenery, object, or collision file whose glTF
//!   document or buffer is not the one the export wrote goes into the mod (with its sidecar for a
//!   model), for `mod build` to import as `model import` or `collision import` does.
//!
//! Refused by name, with nothing written: an instance node of no record the export placed (a
//! new object), a record the export placed with no node (a deleted one), a record placed by
//! two nodes, a record moved in a parts layout, whose group's offset the export does not
//! apply ([`super::groups`]), and a client whose entry is not the one the scene was exported from.

use super::scene_meshes;
use super::sidecar::{ClientEntry, DrawnFile, PlacedLayout, StageSidecar};
use crate::Failure;
use crate::document::{self, TextForm};
use crate::inputs::{self, with_suffix};
use crate::modding::{ModFile, ModManifest, manifest_text, print_findings, read_resources, sha256};
use crate::pack::entry_named;
use clap::Args;
use ddon_client::Layout;
use ddon_client::catalog;
use ddon_client::core::Resource;
use ddon_client::stage_layout::StageLayout;
use ddon_client_fs::{Finding, relative_path};
use ddon_export::stage::place::{Changed, place_at, placement};
use glam::{Mat4, Quat, Vec3};
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

/// `stage import`'s arguments.
#[derive(Args, Debug)]
pub(crate) struct ImportArgs {
    /// The scene `stage export` wrote (`st<NNNN>.gltf`), as edited; its stage sidecar
    /// (`st<NNNN>.ddon-stage.json`) and its files beside it.
    scene: PathBuf,
    /// The client's `rom` folder the stage was exported from, which is read and never written
    /// to.
    #[arg(long)]
    client: PathBuf,
    /// The mod's folder: its manifest and each edited file.
    #[arg(short = 'o', long)]
    out: PathBuf,
}

/// A record's place in the scene: its layout's path and its `mID`.
type RecordKey = (String, i32);

/// The objects layer's instance nodes: each record's matrix, and what is refused.
#[derive(Default)]
struct Placed {
    matrices: BTreeMap<RecordKey, Mat4>,
    refused: Vec<String>,
}

impl Placed {
    /// Each record the export placed that no node places (a deleted object), and each node's
    /// record the export did not place (a new one), refused.
    fn refuse_unplaced(&mut self, sidecar: &StageSidecar) {
        for layout in &sidecar.layouts {
            for id in &layout.placed {
                if !self.matrices.contains_key(&(layout.file.clone(), *id)) {
                    self.refused.push(format!(
                        "record {id} of {}: a deleted object: no node of the objects layer \
                         places it; a mod moves the records the export placed and deletes none",
                        layout.file
                    ));
                }
            }
        }
        for (file, id) in self.matrices.keys() {
            let known = sidecar
                .layouts
                .iter()
                .any(|layout| &layout.file == file && layout.placed.contains(id));
            if !known {
                self.refused.push(format!(
                    "record {id} of {file}: a new object: the export placed no such record; a \
                     mod moves the records the export placed and adds none"
                ));
            }
        }
    }
}

/// A file the mod writes: where, and its bytes.
type Written = (PathBuf, Vec<u8>);

/// `stage import`.
pub(super) fn import(
    args: &ImportArgs,
    given: Option<ddon_client::BuildNumber>,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let client = crate::required_build(given, "stage import")?;
    let sidecar = StageSidecar::read(&args.scene)?;
    let refused = |what: String| Failure::Refused(format!("{}: {what}", args.scene.display()));
    let bytes = std::fs::read(&args.scene).map_err(|error| refused(error.to_string()))?;
    let scene: Value =
        serde_json::from_slice(&bytes).map_err(|error| refused(error.to_string()))?;
    let name = args
        .scene
        .file_stem()
        .map_or_default(|stem| stem.to_string_lossy().into_owned());
    let mut placed = placed_nodes(&scene, &format!("{name} objects"));
    placed.refuse_unplaced(&sidecar);
    let mut findings: Vec<Finding> = Vec::new();
    let mut finding = |what: String| {
        findings.push(Finding {
            archive: args.scene.clone(),
            what,
        });
    };
    for what in placed.refused.drain(..) {
        finding(what);
    }
    let mut manifest = ModManifest {
        client,
        files: Vec::new(),
    };
    let mut written: Vec<Written> = Vec::new();
    let mut lines = Vec::new();
    for layout in &sidecar.layouts {
        match import_layout(args, layout, &placed.matrices, &sidecar.parts_layouts) {
            Ok(Imported { line, file }) => {
                lines.push(line);
                if let Some((file, document)) = file {
                    written.push((args.out.join(&file.document), document));
                    manifest.files.push(file);
                }
            }
            Err(what) => finding(format!("{}: {what}", layout.file)),
        }
    }
    let folder = args.scene.parent().unwrap_or_else(|| Path::new(""));
    for drawn in &sidecar.drawn {
        match edited_file(args, folder, drawn) {
            Ok(None) => {}
            Ok(Some((file, copies))) => {
                let kind = if is_model_layer(&drawn.layer) {
                    "model"
                } else {
                    "collision"
                };
                lines.push(format!("{kind}\t{}\t{}\tedited", file.archive, file.entry));
                manifest.files.push(file);
                written.extend(copies);
            }
            Err(what) => finding(format!("{}/{}: {what}", drawn.folder, drawn.name)),
        }
    }
    for what in scene_meshes::edited_in_scene(&bytes, folder, &sidecar.drawn) {
        finding(what);
    }
    if !findings.is_empty() {
        return print_findings(&findings, out);
    }
    let text = manifest_text(&manifest, TextForm::Json).map_err(Failure::Refused)?;
    written.push((args.out.join("mod.json"), text.into_bytes()));
    for (path, bytes) in &written {
        inputs::write(path, bytes).map_err(Failure::Output)?;
    }
    for line in &lines {
        writeln!(out, "{line}")?;
    }
    writeln!(
        out,
        "mod\t{}\t{} files",
        args.out.display(),
        manifest.files.len()
    )?;
    Ok(())
}

/// The objects layer's instance nodes under the layer's root node `root`: each one's record
/// and matrix; a node of no record, or a record of two nodes, refused by name.
fn placed_nodes(scene: &Value, root: &str) -> Placed {
    let mut placed = Placed::default();
    let nodes = scene["nodes"].as_array().map_or_default(Vec::as_slice);
    let Some(layer) = nodes.iter().find(|node| node["name"] == root) else {
        return placed;
    };
    let children = layer["children"].as_array().map_or_default(Vec::as_slice);
    for child in children {
        let Some(node) = child
            .as_u64()
            .and_then(|at| usize::try_from(at).ok())
            .and_then(|at| nodes.get(at))
        else {
            continue;
        };
        let shown = node["name"].as_str().unwrap_or_default();
        let file = node.pointer("/extras/file").and_then(Value::as_str);
        let id = node
            .pointer("/extras/id")
            .and_then(Value::as_i64)
            .and_then(|id| i32::try_from(id).ok());
        let (Some(file), Some(id)) = (file, id) else {
            placed.refused.push(format!(
                "node {shown}: a new object: it names no record (extras.file and extras.id, \
                 which Blender writes with Custom Properties on); a mod moves the records the \
                 export placed and adds none"
            ));
            continue;
        };
        match node_matrix(node) {
            Ok(matrix) => {
                if placed
                    .matrices
                    .insert((file.to_owned(), id), matrix)
                    .is_some()
                {
                    placed.refused.push(format!(
                        "record {id} of {file}: placed by two nodes; a mod moves each record the \
                         export placed to one place"
                    ));
                }
            }
            Err(what) => placed.refused.push(format!("node {shown}: {what}")),
        }
    }
    placed
}

/// A node's local matrix: its `matrix`, or its `translation`, `rotation` and `scale`.
fn node_matrix(node: &Value) -> Result<Mat4, String> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a node's matrix element is an f32 written as a JSON number"
    )]
    let floats = |key: &str| -> Option<Vec<f32>> {
        node.get(key)?
            .as_array()?
            .iter()
            .map(|value| value.as_f64().map(|value| value as f32))
            .collect()
    };
    if node.get("matrix").is_some() {
        let values = floats("matrix").ok_or("its matrix is not 16 numbers")?;
        let array: [f32; 16] = values
            .try_into()
            .map_err(|_| "its matrix is not 16 numbers")?;
        return Ok(Mat4::from_cols_array(&array));
    }
    let vector = |key: &str, default: Vec3| -> Result<Vec3, String> {
        match floats(key) {
            None if node.get(key).is_none() => Ok(default),
            Some(values) => <[f32; 3]>::try_from(values)
                .map(Vec3::from_array)
                .map_err(|_| format!("its {key} is not 3 numbers")),
            None => Err(format!("its {key} is not 3 numbers")),
        }
    };
    let rotation = match floats("rotation") {
        None if node.get("rotation").is_none() => Quat::IDENTITY,
        Some(values) => <[f32; 4]>::try_from(values)
            .map(Quat::from_array)
            .map_err(|_| "its rotation is not 4 numbers")?,
        None => return Err("its rotation is not 4 numbers".to_owned()),
    };
    Ok(Mat4::from_scale_rotation_translation(
        vector("scale", Vec3::ONE)?,
        rotation,
        vector("translation", Vec3::ZERO)?,
    ))
}

/// A layout imported: its line, and its manifest file and document where a record moved.
struct Imported {
    line: String,
    file: Option<(ModFile, Vec<u8>)>,
}

/// The layout `layout` of the client with each record the scene moves at its node's place.
fn import_layout(
    args: &ImportArgs,
    layout: &PlacedLayout,
    matrices: &BTreeMap<RecordKey, Mat4>,
    parts_layouts: &[String],
) -> Result<Imported, String> {
    let entry = &layout.entry;
    let base = client_entry(&args.client, entry)?;
    let StageLayout::V117(mut set_infos) =
        StageLayout::read(&base, Layout::Pc).map_err(|error| error.to_string())?
    else {
        return Err("a layout version with no layout here".to_owned());
    };
    let mut moved = Vec::new();
    for record in &mut set_infos.records {
        let Some(matrix) = matrices.get(&(layout.file.clone(), record.id)) else {
            continue;
        };
        let Some(om) = record.info.om_mut() else {
            continue;
        };
        if *matrix == placement(&om.coord) {
            continue;
        }
        let changed = place_at(&mut om.coord, matrix);
        if changed.any() {
            moved.push(format!("{} ({})", record.id, changed_words(changed)));
        }
    }
    let bytes = StageLayout::V117(set_infos)
        .write(Layout::Pc)
        .map_err(|error| error.to_string())?;
    let shown = format!("{}\t{}", entry.archive, entry.entry);
    if !moved.is_empty() && parts_layouts.contains(&layout.file) {
        return Err(format!(
            "records {} moved under a group offset the export did not apply: a parts layout, \
             whose objects the game places at their parts group's offset, set when the stage \
             is built",
            moved.join(", ")
        ));
    }
    if moved.is_empty() {
        return if bytes == base {
            Ok(Imported {
                line: format!("layout\t{shown}\tunchanged byte for byte"),
                file: None,
            })
        } else {
            Err("the layout does not write back to its own bytes".to_owned())
        };
    }
    let class = catalog::by_class(StageLayout::CLASS).ok_or("no document form reads a layout")?;
    let archive = relative_path(&entry.archive).map_err(|error| error.to_string())?;
    let path = with_suffix(&archive.with_extension("").join(&entry.entry), "json");
    let pixels = with_suffix(&path, "pixels");
    let pixels_name = pixels
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("the entry's name is not UTF-8")?;
    let exported = document::export(class, &bytes, Layout::Pc, TextForm::Json, pixels_name)
        .map_err(|error| error.to_string())?;
    let file = ModFile {
        document: path.to_string_lossy().replace('\\', "/"),
        sidecar: None,
        archive: entry.archive.clone(),
        entry: entry.entry.clone(),
        base_sha256: entry.base_sha256.clone(),
    };
    Ok(Imported {
        line: format!("layout\t{shown}\tmoved records {}", moved.join(", ")),
        file: Some((file, exported.document)),
    })
}

/// What a move changed, in words.
fn changed_words(changed: Changed) -> String {
    let words: Vec<&str> = [
        (changed.position, "mPosition"),
        (changed.angle, "mAngle"),
        (changed.scale, "mScale"),
    ]
    .into_iter()
    .filter_map(|(changed, word)| changed.then_some(word))
    .collect();
    words.join(" ")
}

/// The content of `entry` in the client's `rom` folder `client`, refused where it is not the
/// one the scene was exported from.
fn client_entry(client: &Path, entry: &ClientEntry) -> Result<Vec<u8>, String> {
    let archive = relative_path(&entry.archive).map_err(|error| error.to_string())?;
    let mut resources = read_resources(&client.join(archive))?;
    let found = entry_named(&mut resources, &entry.entry)?;
    let bytes = found.inflate().map_err(|error| error.to_string())?.data;
    let sha = sha256(&bytes);
    if sha.eq_ignore_ascii_case(&entry.base_sha256) {
        Ok(bytes)
    } else {
        Err(format!(
            "{} in {}: the client's entry is not the one the scene was exported from: its \
             SHA-256 is {sha}, the stage sidecar's {}",
            entry.entry, entry.archive, entry.base_sha256
        ))
    }
}

fn is_model_layer(layer: &str) -> bool {
    matches!(layer, "scenery" | "objects" | "shadow proxy")
}

/// `drawn`'s manifest file and the files the mod copies, where a file its export wrote in
/// `folder` changed.
fn edited_file(
    args: &ImportArgs,
    folder: &Path,
    drawn: &DrawnFile,
) -> Result<Option<(ModFile, Vec<Written>)>, String> {
    let at = folder.join(&drawn.folder);
    let mut edited = false;
    for (file, hash) in &drawn.written {
        let bytes = std::fs::read(at.join(file)).map_err(|error| format!("{file}: {error}"))?;
        edited |= !sha256(&bytes).eq_ignore_ascii_case(hash);
    }
    if !edited {
        return Ok(None);
    }
    if !is_model_layer(&drawn.layer)
        && !matches!(
            drawn.layer.as_str(),
            "scroll collision" | "effect collision" | "object collision"
        )
    {
        return Err(format!("an edited {} file is not supported", drawn.layer));
    }
    let sidecar = format!("{}.ddon.json", drawn.name);
    let mut copies = Vec::new();
    let extra = is_model_layer(&drawn.layer).then_some(&sidecar);
    for file in drawn.written.keys().chain(extra) {
        let bytes = std::fs::read(at.join(file)).map_err(|error| format!("{file}: {error}"))?;
        copies.push((args.out.join(&drawn.folder).join(file), bytes));
    }
    let file = ModFile {
        document: format!("{}/{}.gltf", drawn.folder, drawn.name),
        sidecar: None,
        archive: drawn.entry.archive.clone(),
        entry: drawn.entry.entry.clone(),
        base_sha256: drawn.entry.base_sha256.clone(),
    };
    Ok(Some((file, copies)))
}
