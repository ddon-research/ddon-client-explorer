//! `collision export <.sbc|.col> [--layout pc|ps4] --out <.gltf|.glb>`: a collision file as a
//! glTF 2.0 document, in the frame `model export` writes (the file's units, centimetres, y up,
//! the positions as stored).
//!
//! An rCollision mesh (`.sbc`) is one glTF mesh per part, one primitive per collision material
//! the part's triangles name, each with a flat-coloured material of its own. A triangle's
//! corners are its own vertices (none shared), so each corner carries its triangle's
//! `material_index` as `_MATERIAL` (a float) and its `attribute[1]` word as `_ATTRIBUTE` (two
//! floats: the low half, then the high half; a float holds every `u16` exactly). A primitive's
//! `extras` list its triangles' places in the part and their `adjustParam` codes; a material's
//! `extras` hold its `MaterialInfo`.
//!
//! A stage registers its `_h` meshes as the scroll collision (movement and camera) and its `_e`
//! meshes as the effect collision (projectiles, aiming, effects, surface material); a mesh whose
//! file stem ends in `_h` or `_e` and digits is named so in the document's `extras`.
//!
//! An rObjCollision file (`.col`) is one node with no mesh per geometry record of each node,
//! its shape's kind, radius, offsets, extent and joints in the node's `extras`.

pub(crate) use ddon_export::collision::*;

use crate::{Failure, inputs};
use clap::{Args, Subcommand};
use ddon_client::Layout;
use std::io::Write;
use std::path::{Path, PathBuf};

/// `collision`'s subcommands.
#[derive(Subcommand, Debug)]
pub(crate) enum CollisionCommand {
    /// Write a collision mesh (`.sbc`) or an object collision (`.col`) as a glTF document
    /// (`.gltf` with a `.bin` buffer, or one `.glb`); then print its parts, triangles and
    /// vertices, or its shapes.
    Export(ExportArgs),
}

/// The arguments of `collision export`.
#[derive(Args, Debug)]
pub(crate) struct ExportArgs {
    /// The `.sbc` or `.col` file.
    file: PathBuf,
    /// The layout the file is in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
    /// The file to write: `.gltf` or `.glb`.
    #[arg(long)]
    out: PathBuf,
}

pub(crate) fn run(command: &CollisionCommand, out: &mut impl Write) -> Result<(), Failure> {
    match command {
        CollisionCommand::Export(args) => run_export(args, out),
    }
}

fn run_export(args: &ExportArgs, out: &mut impl Write) -> Result<(), Failure> {
    let extension = args.file.extension().unwrap_or_default().to_string_lossy();
    let kind = Kind::of_extension(&extension).ok_or_else(|| {
        Failure::Refused(format!(
            "{}: not an .sbc or a .col file",
            args.file.display()
        ))
    })?;
    let bytes = crate::motion::read(&args.file)?;
    let container = if inputs::has_extension(&args.out, "glb") {
        Container::Glb
    } else {
        Container::Gltf
    };
    let stem = crate::motion::stem(&args.file);
    let name = crate::motion::stem(&args.out);
    let exported = export(&ExportSource {
        bytes: &bytes,
        kind,
        layout: args.layout,
        stem: &stem,
        container,
        name: &name,
    })
    .map_err(|error| Failure::Refused(format!("{}: {}", args.file.display(), error.0)))?;
    let folder = args.out.parent().unwrap_or_else(|| Path::new(""));
    let mut written = vec![(args.out.clone(), exported.document.as_slice())];
    if let Some(buffer) = &exported.buffer {
        written.push((folder.join(format!("{name}.bin")), buffer.as_slice()));
    }
    for (path, bytes) in written {
        inputs::write(&path, bytes).map_err(Failure::Output)?;
        writeln!(out, "wrote\t{}", path.display())?;
    }
    let summary = &exported.summary;
    match kind {
        Kind::Mesh => writeln!(
            out,
            "collision\t{stem}\tparts {}\ttriangles {}\tvertices {}\tmaterials {}{}",
            summary.parts,
            summary.triangles,
            summary.vertices,
            summary.materials,
            match summary.layer {
                Some(Layer::Scroll) => "\tscroll collision",
                Some(Layer::Effect) => "\teffect collision",
                None => "",
            }
        )?,
        Kind::Object => writeln!(out, "collision\t{stem}\tshapes {}", summary.shapes)?,
    }
    Ok(())
}
