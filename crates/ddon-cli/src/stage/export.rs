//! `stage export <number> [--client <dir>] [--strict | --strict-applied] --out <dir>`: a stage as
//! one glTF scene, from the client's archives alone.
//!
//! The scene places the tree `stage deps` resolves. Each distinct model is exported as `model
//! export --client` exports it, into a folder under `--out` named by its path in the archives,
//! with its sidecar, and drawn at each place that names it ([`crate::scene`]'s placed parts):
//! - **scenery:** each scheduler unit's model at the stage's origin, its vertices in the
//!   stage's space;
//! - **objects:** each object record of the stage's layouts, drawn with its unit's object
//!   parameter record's model (`mrModel`) at the record's place: `T(mPosition) · Ry · Rx · Rz ·
//!   S(mScale)`, the angles of `mAngle` in radians, Z applied first
//!   (`cLayoutSetOm::createUnitOm`, `uCoord`'s order `ORDER_ZXY`);
//! - **object collision:** the unit's `mrObjCollision`, its shapes at the record's place;
//! - **scroll collision** and **effect collision:** the stage info's `mprScrSbc` and
//!   `mprEffSbc` meshes, at the origin.
//!
//! Each kind is a layer, rooted under its own `st<NNNN> <layer>` node that scales the stage's
//! centimetres to metres, all combined under the one glTF scene `st<NNNN>`. The scene is
//! `<out>/st<NNNN>.gltf`.
//!
//! What the scene does not place is marked not applied on its node, by cause: a member of the
//! stage info no layer draws, an object resource other than the model and the object
//! collision, a scheduler unit's resource that is not a model, a placement whose model or
//! record is missing, and a file the export refuses. The output is a line per file drawn, the
//! scene's counts, then the tree's missing and not-applied lines and the `completeness` line.

use super::groups;
use super::resolve;
use super::sidecar::{self, ClientEntry, DrawnFile, PlacedLayout, StageSidecar};
use crate::collision::{self as collision_export, ExportSource, Kind};
use crate::modding::sha256;
use crate::model::client::{self, ClientFiles, ClientModel, Found, fetch, read_model};
use crate::model::lookup::{self, StrictArgs};
use crate::model::{Container, write_shared_files};
use crate::scene::{Frame, Instance, Part, Placement};
use crate::{Context, Failure, inputs};
use clap::Args;
use ddon_client::Layout;
use ddon_client::deps::ResourceKey;
use ddon_client::montage::color::ItemColor;
use ddon_client_fs::{Node, Origin, Resolver};
use ddon_export::stage::{self as stage_plan, Drawn, Layer, LayoutRead, mark, stand_for};
use glam::{Mat4, Vec3};
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Upper bound on concurrent model/texture exports so in-flight PNG buffers stay bounded.
const MAX_EXPORT_THREADS: usize = 8;

/// `stage export`'s arguments.
#[derive(Args, Debug)]
pub(crate) struct ExportArgs {
    /// The stage's number in the stage list (`mStageNo`).
    number: u32,
    /// The client folder (its native folder or `rom`); without it, the one `DDON_CLIENT_DIR`
    /// names.
    #[arg(long)]
    client: Option<PathBuf>,
    /// The folder to write the scene and its files in.
    #[arg(short = 'o', long)]
    out: PathBuf,
    #[command(flatten)]
    strict: StrictArgs,
}

/// Each layout whose records the objects layer places, and each of them that is a parts
/// layout, placed at a run-time offset the scene does not apply ([`groups`]).
struct Placed {
    layouts: Vec<PlacedLayout>,
    parts_layouts: Vec<String>,
}

/// A file written for the scene: its name, its folder from the scene, its document, and the
/// layer and places it is drawn at.
struct Written {
    name: String,
    folder: String,
    document: Vec<u8>,
    layer: Layer,
    instances: Vec<Instance>,
    /// The tree the export of a model found, to stand for the model's node.
    tree: Option<Node>,
    /// Its entry, where an archive holds it.
    entry: Option<ClientEntry>,
    /// Each file the export wrote that an edit changes, by name, and its SHA-256.
    hashes: BTreeMap<String, String>,
}

/// `stage export`.
pub(super) fn export(
    args: &ExportArgs,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let opened = client::open(args.client.as_ref(), context)?;
    let files = opened.files()?;
    let mut resolved = resolve(
        &opened.client,
        &opened.cipher,
        Some(files.effect),
        args.number,
    )?;
    super::line(&resolved, out)?;
    let resolver = client::resolver(&files, Some(resolved.own.as_str()));
    let layouts = |key: &ResourceKey| -> LayoutRead<Option<ClientEntry>> {
        let lookup = resolver.lookup(key);
        let bytes = lookup.bytes?;
        let entry = match &lookup.origin {
            Some(Origin::OwnArchive { archive, .. } | Origin::Indexed { archive, .. }) => Some(
                sidecar::entry_of(key, Path::new(archive), &bytes)
                    .map_err(stage_plan::StageError::Skipped)?,
            ),
            _ => None,
        };
        Ok((stage_plan::records(&bytes)?, entry))
    };
    let planned = stage_plan::plan(&mut resolved.tree, &layouts);
    let placed_layouts: Vec<PlacedLayout> = planned
        .layouts
        .into_iter()
        .filter_map(|layout| {
            Some(PlacedLayout {
                file: layout.file,
                entry: layout.held?,
                placed: layout.placed,
            })
        })
        .collect();
    let results = export_drawn(args, &files, &resolver, planned.drawn);
    let mut written = Vec::new();
    for ((layer, key), result) in results {
        match result {
            Ok(file) => {
                writeln!(
                    out,
                    "drawn\t{}\t{}\t{}\tplaces {}",
                    layer.name(),
                    file.folder,
                    key,
                    file.instances.len()
                )?;
                if let Some(tree) = &file.tree {
                    stand_for(&mut resolved.tree, &key, tree);
                }
                written.push(file);
            }
            Err(why) => mark(&mut resolved.tree, &key, &format!("not placed: {why}")),
        }
    }
    let name = resolved_name(args.number);
    write_scene(args, &name, &written, out)?;
    let parts_layouts = groups::parts_layouts(&placed_layouts);
    for layout in &parts_layouts {
        writeln!(
            out,
            "not-applied\tgroup offset\t{layout}\ta parts layout: its objects are drawn \
             without its parts group's offset, which is set when the stage is built"
        )?;
    }
    let placed = Placed {
        layouts: placed_layouts,
        parts_layouts,
    };
    write_sidecar(args, &name, placed, &written)?;
    let findings = lookup::report(&resolved.tree, "stage", args.strict.strictness(), out)?;
    match findings {
        0 => Ok(()),
        count => Err(Failure::Findings(count)),
    }
}

/// Exports every planned file using a bounded worker pool and shared bounded texture cache.
/// Maximum encoded PNG bytes retained by stage export's shared texture cache (64 MiB).
const STAGE_TEXTURE_CACHE_BYTES: usize = 64 * 1024 * 1024;

fn export_drawn(
    args: &ExportArgs,
    files: &ClientFiles<'_>,
    resolver: &Resolver<'_>,
    drawn: stage_plan::Plan,
) -> Vec<((Layer, ResourceKey), Result<Written, String>)> {
    let texture_cache = ddon_export::model::TextureCache::with_max_bytes(STAGE_TEXTURE_CACHE_BYTES);
    let threads = std::thread::available_parallelism()
        .map_or(1, std::num::NonZeroUsize::get)
        .min(MAX_EXPORT_THREADS);
    let run_one = |(layer, key): (Layer, ResourceKey), item: Drawn| {
        let written = write_drawn(args, files, resolver, layer, &key, item, &texture_cache);
        ((layer, key), written)
    };
    match rayon::ThreadPoolBuilder::new().num_threads(threads).build() {
        Ok(pool) => pool.install(|| {
            drawn
                .into_par_iter()
                .map(|(target, item)| run_one(target, item))
                .collect()
        }),
        Err(_) => drawn
            .into_iter()
            .map(|(target, item)| run_one(target, item))
            .collect(),
    }
}

/// The scene's name: `st` and the stage's number in four digits.
fn resolved_name(number: u32) -> String {
    format!("st{number:04}")
}

/// The stage sidecar of the scene `<out>/<name>.gltf` ([`sidecar`]): `layouts`, and each
/// file of `written` an archive holds.
fn write_sidecar(
    args: &ExportArgs,
    name: &str,
    placed: Placed,
    written: &[Written],
) -> Result<(), Failure> {
    let drawn = written
        .iter()
        .filter_map(|file| {
            Some(DrawnFile {
                folder: file.folder.clone(),
                name: file.name.clone(),
                layer: file.layer.name().to_owned(),
                entry: file.entry.clone()?,
                written: file.hashes.clone(),
            })
        })
        .collect();
    let stage = StageSidecar {
        stage: args.number,
        layouts: placed.layouts,
        parts_layouts: placed.parts_layouts,
        drawn,
    };
    let path = sidecar::path_of(&args.out.join(format!("{name}.gltf")));
    let bytes = serde_json::to_vec_pretty(&stage)
        .map_err(|error| Failure::Refused(format!("the stage sidecar: {error}")))?;
    inputs::write(&path, &bytes).map_err(Failure::Output)
}

/// The file of `key` exported into its folder under `--out`, drawn at `drawn`'s places.
fn write_drawn(
    args: &ExportArgs,
    files: &ClientFiles<'_>,
    resolver: &Resolver<'_>,
    layer: Layer,
    key: &ResourceKey,
    drawn: Drawn,
    texture_cache: &ddon_export::model::TextureCache,
) -> Result<Written, String> {
    let found =
        fetch(resolver, files.client, &drawn.edge, key).map_err(|error| error.to_string())?;
    let name = found
        .path
        .rsplit('\\')
        .next()
        .unwrap_or_default()
        .to_owned();
    let folder = found.path.replace('\\', "/");
    let path = args.out.join(&folder).join(format!("{name}.gltf"));
    let entry = found
        .archive
        .as_ref()
        .map(|archive| sidecar::entry_of(&found.key, Path::new(archive), &found.bytes))
        .transpose()?;
    let (exported, tree) = if layer.is_model() {
        export_model(files, found, &name, &path, texture_cache)?
    } else {
        (export_collision(&found, layer, &name, &path)?, None)
    };
    let mut hashes = BTreeMap::from([(format!("{name}.gltf"), sha256(&exported.document))]);
    if let Some(buffer) = &exported.buffer {
        hashes.insert(format!("{name}.bin"), sha256(buffer));
    }
    Ok(Written {
        name,
        folder,
        document: exported.document,
        layer,
        instances: drawn.instances,
        tree,
        entry,
        hashes,
    })
}

/// A file's export: its document and its buffer.
struct Document {
    document: Vec<u8>,
    buffer: Option<Vec<u8>>,
}

/// The model of `found` exported as `model export --client` exports it and written at `path`
/// with its files: its document and buffer, and the tree the export found.
fn export_model(
    files: &ClientFiles<'_>,
    mut found: Found,
    name: &str,
    path: &std::path::Path,
    texture_cache: &ddon_export::model::TextureCache,
) -> Result<(Document, Option<Node>), String> {
    let model = read_model(&found, files.layout).map_err(|error| error.to_string())?;
    found.bytes = Vec::new();
    let archive = found.archive.unwrap_or_default();
    let part = ClientModel {
        model: &model,
        path: &found.path,
        archive: &archive,
        montage: None,
        item: ItemColor {
            model_parts: 0,
            color_no: -1,
        },
        edit: None,
        set: &[],
    };
    let exported = client::export_shared(files, &part, name, texture_cache)
        .map_err(|error| error.to_string())?;
    write_shared_files(path, name, &exported, &mut std::io::sink())
        .map_err(|error| error.to_string())?;
    let (document, buffer, sidecar) = exported.into_parts();
    Ok((Document { document, buffer }, sidecar.dependencies))
}

/// The collision file of `found` exported and written at `path` with its buffer: its
/// document and buffer.
fn export_collision(
    found: &Found,
    layer: Layer,
    name: &str,
    path: &std::path::Path,
) -> Result<Document, String> {
    let kind = if layer == Layer::ObjectCollision {
        Kind::Object
    } else {
        Kind::Mesh
    };
    let exported = collision_export::export(&ExportSource {
        bytes: &found.bytes,
        kind,
        layout: Layout::Pc,
        stem: name,
        container: Container::Gltf,
        name,
    })
    .map_err(|error| error.0)?;
    inputs::write(path, &exported.document).map_err(|error| error.to_string())?;
    if let Some(buffer) = &exported.buffer {
        let bin = path.with_file_name(format!("{name}.bin"));
        inputs::write(&bin, buffer).map_err(|error| error.to_string())?;
    }
    Ok(Document {
        document: exported.document,
        buffer: exported.buffer,
    })
}

/// The scene of `written` at `<out>/<name>.gltf`, then its counts.
fn write_scene(
    args: &ExportArgs,
    name: &str,
    written: &[Written],
    out: &mut impl Write,
) -> Result<(), Failure> {
    let parts: Vec<Part<'_>> = written
        .iter()
        .map(|file| Part {
            name: &file.name,
            folder: &file.folder,
            document: &file.document,
            placement: Placement::Placed {
                layer: file.layer.name(),
                instances: &file.instances,
            },
            drawn: None,
        })
        .collect();
    let frame = Frame {
        name: name.to_owned(),
        matrix: Mat4::from_scale(Vec3::splat(0.01)).to_cols_array(),
    };
    let rest = |joints: &[ddon_client::character_edit::pose::SkeletonJoint]| -> Vec<Mat4> {
        joints.iter().map(|joint| joint.local).collect()
    };
    let document = stage_plan::assemble(&parts, &rest, frame)
        .map_err(|error| Failure::Refused(format!("{name}: {}", error.0)))?;
    let path = args.out.join(format!("{name}.gltf"));
    inputs::write(&path, &document).map_err(Failure::Output)?;
    writeln!(out, "wrote\t{}", path.display())?;
    let mut layers: BTreeMap<Layer, (usize, usize)> = BTreeMap::new();
    for file in written {
        let entry = layers.entry(file.layer).or_default();
        entry.0 += 1;
        entry.1 += file.instances.len();
    }
    for (layer, (files, places)) in layers {
        writeln!(
            out,
            "layer\t{}\tfiles {files}\tplaces {places}",
            layer.name()
        )?;
    }
    Ok(())
}
