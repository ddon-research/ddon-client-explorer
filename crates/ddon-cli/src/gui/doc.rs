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
use ddon_export::gui::{GuiDocument, ImportKind, export_bundle, import_document, resolved_paths};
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

    let form = if args.yaml {
        TextForm::Yaml
    } else {
        TextForm::Json
    };
    let bundle = export_bundle(
        &bytes,
        Layout::Pc,
        form,
        resolved.as_ref(),
        args.sprites.then_some(&images),
    )
    .map_err(|error| Failure::Refused(error.to_string()))?;
    let doc = &bundle.document;
    let doc_path = args.out.join(format!("{stem}.gui.{}", form.extension()));
    inputs::write(&doc_path, &bundle.document_bytes).map_err(Failure::Output)?;
    writeln!(out, "wrote\t{}", doc_path.display())?;

    if let Some((report, sidecar)) = &bundle.sprites {
        let sprites_dir = args.out.join("sprites");
        for sprite in &report.sprites {
            let path = sprites_dir.join(&sprite.file);
            inputs::write(&path, &sprite.png).map_err(Failure::Output)?;
        }
        let sidecar_path = sprites_dir.join("sprites.json");
        inputs::write(&sidecar_path, sidecar).map_err(Failure::Output)?;
        writeln!(
            out,
            "sprites\t{}\t{}",
            report.sprites.len(),
            sprites_dir.display()
        )?;
        writeln!(out, "wrote\t{}", sidecar_path.display())?;
    }

    let object_count = doc.object_count();
    let instance_count = doc.instance_count();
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

pub(crate) fn deserialize_doc(
    bytes: &[u8],
    form: TextForm,
    path: &Path,
) -> Result<GuiDocument, Failure> {
    GuiDocument::from_bytes(bytes, form)
        .map_err(|error| Failure::Refused(format!("{}: {error}", path.display())))
}
