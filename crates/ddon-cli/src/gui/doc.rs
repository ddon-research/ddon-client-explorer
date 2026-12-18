//! `gui export` and `gui import`: editable screen documents (JSON/YAML), view-only sprite
//! atlas cuts, and compilation back to binary `.gui` files.

use super::{ScreenArgs, locate};
use crate::document::TextForm;
use crate::text_form::form_of;
use crate::{Context, Failure, inputs};
use clap::Args;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::gui::Gui;
use ddon_export::gui::{
    self, GuiDocument, ImportKind, cut_sprites, export_document, import_document, resolved_paths,
};
use ddon_export::gui_raster;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

/// `gui export`'s arguments.
#[derive(Args, Debug)]
pub(crate) struct ExportArgs {
    #[command(flatten)]
    screen: ScreenArgs,
    /// Directory where the exported document (and `sprites/` with `--sprites`) is written.
    #[arg(short = 'o', long)]
    out: PathBuf,
    /// Cut referenced texture atlas rectangles into view-only PNGs under `<out>/sprites/`.
    #[arg(long)]
    sprites: bool,
    /// Write YAML (`.gui.yaml`) instead of JSON (`.gui.json`).
    #[arg(long)]
    yaml: bool,
}

/// `gui import`'s arguments.
#[derive(Args, Debug)]
pub(crate) struct ImportArgs {
    /// The original `.gui` template file.
    source: PathBuf,
    /// The edited `.gui.json` or `.gui.yaml` document.
    document: PathBuf,
    /// The `.gui` file to write.
    #[arg(short = 'o', long)]
    out: PathBuf,
}

pub(super) fn run_export(
    args: &ExportArgs,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let source_path = Path::new(&args.screen.path);
    let (bytes, resolved, images, stem) =
        if args.screen.archive.is_none() && args.screen.client.is_none() && source_path.is_file() {
            let bytes = std::fs::read(source_path)
                .map_err(|error| Failure::Refused(format!("{}: {error}", source_path.display())))?;
            let stem = source_path
                .file_stem()
                .map_or_else(|| "screen".to_owned(), |s| s.to_string_lossy().into_owned());
            (bytes, None, BTreeMap::new(), stem)
        } else {
            let located = locate(&args.screen, context)?;
            let resolver = located.resolver(&args.screen);
            let bytes = resolver
                .lookup(&located.key)
                .bytes
                .map_err(|error| Failure::Refused(error.to_string()))?;
            let resolved = Some(resolved_paths(&resolver, &located.key));
            let images = if args.sprites {
                gui_raster::textures(&resolver, &located.key).images
            } else {
                BTreeMap::new()
            };
            let normalized = args.screen.path.replace('\\', "/");
            let name = Path::new(&normalized)
                .file_name()
                .map_or_else(|| "screen".to_owned(), |s| s.to_string_lossy().into_owned());
            let stem = name
                .strip_suffix(&format!(".{}", Gui::EXTENSION))
                .or_else(|| name.strip_suffix(".GUI"))
                .unwrap_or(&name)
                .to_owned();
            (bytes, resolved, images, stem)
        };

    let doc = export_document(&bytes, Layout::Pc, resolved.as_ref())
        .map_err(|error| Failure::Refused(error.to_string()))?;
    let form = if args.yaml {
        TextForm::Yaml
    } else {
        TextForm::Json
    };
    let doc_bytes = serialize_doc(&doc, form)?;
    let doc_path = args.out.join(format!("{stem}.gui.{}", form.extension()));
    inputs::write(&doc_path, &doc_bytes).map_err(Failure::Output)?;
    writeln!(out, "wrote\t{}", doc_path.display())?;

    if args.sprites {
        let report =
            cut_sprites(&doc, &images).map_err(|error| Failure::Refused(error.to_string()))?;
        let sprites_dir = args.out.join("sprites");
        for sprite in &report.sprites {
            let path = sprites_dir.join(&sprite.file);
            inputs::write(&path, &sprite.png).map_err(Failure::Output)?;
        }
        let sidecar_path = sprites_dir.join("sprites.json");
        let sidecar = serde_json::to_vec_pretty(&report)
            .map_err(|error| Failure::Refused(error.to_string()))?;
        inputs::write(&sidecar_path, &sidecar).map_err(Failure::Output)?;
        writeln!(
            out,
            "sprites\t{}\t{}",
            report.sprites.len(),
            sprites_dir.display()
        )?;
        writeln!(out, "wrote\t{}", sidecar_path.display())?;
    }

    let object_count: usize = doc
        .animations
        .iter()
        .map(|a| count_objects(&a.objects) + a.unlinked_objects.len())
        .sum();
    let instance_count = count_instances(&doc.instances) + doc.unlinked_instances.len();
    writeln!(
        out,
        "gui\t{stem}\tanimations {}\tobjects {object_count}\tinstances {instance_count}\ttextures {}\tfonts {}",
        doc.animations.len(),
        doc.resources.textures.len(),
        doc.resources.fonts.len()
    )?;
    Ok(())
}

pub(super) fn run_import(args: &ImportArgs, out: &mut impl Write) -> Result<(), Failure> {
    let form = form_of(&args.document).ok_or_else(|| {
        Failure::Refused(format!(
            "{}: expected a .json, .yaml or .yml document",
            args.document.display()
        ))
    })?;
    let source_bytes = std::fs::read(&args.source)
        .map_err(|error| Failure::Refused(format!("{}: {error}", args.source.display())))?;
    let doc_bytes = std::fs::read(&args.document)
        .map_err(|error| Failure::Refused(format!("{}: {error}", args.document.display())))?;
    let doc = deserialize_doc(&doc_bytes, form, &args.document)?;

    let outcome = import_document(&source_bytes, &doc, doc.layout)
        .map_err(|error| Failure::Refused(format!("{}: {error}", args.document.display())))?;
    inputs::write(&args.out, &outcome.bytes).map_err(Failure::Output)?;

    let state = match outcome.kind {
        ImportKind::Identical => "identical",
        ImportKind::ValuesEdited => "values-edited",
        ImportKind::Rebuilt => "rebuilt",
    };
    writeln!(out, "wrote\t{}\t{state}", args.out.display())?;
    let nc = &outcome.need_counters;
    let total_objects = nc.obj_text
        + nc.obj_message
        + nc.obj_child_animation_root
        + nc.obj_null
        + nc.obj_texture_set
        + nc.obj_texture
        + nc.obj_polygon
        + nc.obj_scissor_mask
        + nc.obj_color_adjust
        + nc.obj_root;
    let total_instances = nc.instance_null
        + nc.instance_scissor_mask
        + nc.instance_animation
        + nc.instance_anim_variable
        + nc.instance_anim_control;
    writeln!(
        out,
        "need\tobjects {total_objects}\tinstances {total_instances}\tanim_buf {}\tset_obj_buf {}",
        nc.create_animation_buffer_size, nc.obj_root_need_set_object_buffer_size
    )?;
    Ok(())
}

fn serialize_doc(doc: &GuiDocument, form: TextForm) -> Result<Vec<u8>, Failure> {
    match form {
        TextForm::Json => {
            let mut bytes = serde_json::to_vec_pretty(doc)
                .map_err(|error| Failure::Refused(error.to_string()))?;
            bytes.push(b'\n');
            Ok(bytes)
        }
        TextForm::Yaml => serde_saphyr::to_string_with_options(
            doc,
            serde_saphyr::ser_options! { prefer_block_scalars: false },
        )
        .map(String::into_bytes)
        .map_err(|error| Failure::Refused(error.to_string())),
    }
}

pub(crate) fn deserialize_doc(
    bytes: &[u8],
    form: TextForm,
    path: &Path,
) -> Result<GuiDocument, Failure> {
    match form {
        TextForm::Json => {
            let mut de = serde_json::Deserializer::from_slice(bytes);
            serde_path_to_error::deserialize(&mut de).map_err(|error| {
                Failure::Refused(format!(
                    "{}: {}: {}",
                    path.display(),
                    error.path(),
                    error.inner()
                ))
            })
        }
        TextForm::Yaml => {
            serde_saphyr::from_slice_with_options(bytes, serde_saphyr::options! { budget: None })
                .map_err(|error| Failure::Refused(format!("{}: {error}", path.display())))
        }
    }
}

fn count_objects(nodes: &[gui::ObjectDoc]) -> usize {
    nodes
        .iter()
        .map(|node| 1 + count_objects(&node.children))
        .sum()
}

fn count_instances(nodes: &[gui::InstanceDoc]) -> usize {
    nodes
        .iter()
        .map(|node| 1 + count_instances(&node.children))
        .sum()
}
