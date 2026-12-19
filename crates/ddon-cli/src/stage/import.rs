//! `stage import <scene.gltf> --client <rom> --client-build <build> --out <mod>`: an edited
//! stage scene back to a mod, for `mod build` to write into the client's archives.

use super::sidecar::{self, ClientEntry, DrawnFile, PlacedLayout};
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
use ddon_export::gltf_builder::BufferError;
use ddon_export::stage::import::{
    RecordKey, apply_layout_moves, is_collision_layer, is_model_layer, placed_nodes,
};
use ddon_export::stage::scene_meshes;
use glam::Mat4;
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

/// A file the mod writes: where, and its bytes.
type Written = (PathBuf, Vec<u8>);

/// `stage import`.
pub(super) fn import(
    args: &ImportArgs,
    given: Option<ddon_client::BuildNumber>,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let client = crate::required_build(given, "stage import")?;
    let sidecar = sidecar::read(&args.scene)?;
    let refused = |what: String| Failure::Refused(format!("{}: {what}", args.scene.display()));
    let bytes = std::fs::read(&args.scene).map_err(|error| refused(error.to_string()))?;
    let scene: Value =
        serde_json::from_slice(&bytes).map_err(|error| refused(error.to_string()))?;
    let name = args
        .scene
        .file_stem()
        .map_or_default(|stem| stem.to_string_lossy().into_owned());
    let root = format!("{name} objects");
    let mut placed = placed_nodes(&scene, &[&root]);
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
    let read_file = |uri: &str| {
        std::fs::read(folder.join(uri))
            .map_err(|error| BufferError::Missing(format!("{uri}: {error}")))
    };
    for what in scene_meshes::edited_in_scene(&bytes, &sidecar.drawn, &read_file) {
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
    let outcome = apply_layout_moves(&base, Layout::Pc, &layout.file, matrices, parts_layouts)
        .map_err(|error| error.to_string())?;
    let shown = format!("{}\t{}", entry.archive, entry.entry);
    if outcome.moved.is_empty() {
        return Ok(Imported {
            line: format!("layout\t{shown}\tunchanged byte for byte"),
            file: None,
        });
    }
    let class = catalog::by_class(StageLayout::CLASS).ok_or("no document form reads a layout")?;
    let archive = relative_path(&entry.archive).map_err(|error| error.to_string())?;
    let path = with_suffix(&archive.with_extension("").join(&entry.entry), "json");
    let pixels = with_suffix(&path, "pixels");
    let pixels_name = pixels
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("the entry's name is not UTF-8")?;
    let exported = document::export(
        class,
        &outcome.bytes,
        Layout::Pc,
        TextForm::Json,
        pixels_name,
    )
    .map_err(|error| error.to_string())?;
    let file = ModFile {
        document: path.to_string_lossy().replace('\\', "/"),
        sidecar: None,
        archive: entry.archive.clone(),
        entry: entry.entry.clone(),
        base_sha256: entry.base_sha256.clone(),
    };
    Ok(Imported {
        line: format!(
            "layout\t{shown}\tmoved records {}",
            outcome.moved.join(", ")
        ),
        file: Some((file, exported.document)),
    })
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
    if !is_model_layer(&drawn.layer) && !is_collision_layer(&drawn.layer) {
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
