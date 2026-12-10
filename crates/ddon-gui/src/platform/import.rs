use ddon_gui::edit::EditKey;
use ddon_gui::export_io::{self, ImportRequest};
use ddon_gui::state::Opener;
use ddon_gui::ux::{CancelToken, JobQueue};
use std::path::Path;

pub(super) fn import_media_dialog(request: ImportRequest, opener: Opener, picker: &JobQueue) {
    picker.submit(
        CancelToken::new(),
        Box::new(move || dispatch_import(request, &opener)),
    );
}

fn dispatch_import(request: ImportRequest, opener: &Opener) {
    match request {
        ImportRequest::Texture {
            key,
            layout,
            original,
            coverage,
        } => import_texture(key, layout, &original, coverage, opener),
        ImportRequest::Font(ctx) => {
            let Some(path) = pick(
                "Import BMFont Descriptor",
                "BMFont Descriptor",
                &["fnt", "xml"],
            ) else {
                return;
            };
            deliver_staged(read_and_import_font(&ctx, &path), opener);
        }
        ImportRequest::Model {
            key,
            layout,
            effect,
        } => {
            let Some(path) = pick("Import glTF / GLB Model", "glTF Model", &["gltf", "glb"]) else {
                return;
            };
            deliver_staged(
                read_and_import_model(key, layout, &effect, &path).map(|s| vec![s]),
                opener,
            );
        }
        ImportRequest::Collision {
            key,
            class,
            layout,
            original,
        } => {
            let Some(path) = pick(
                "Import Collision glTF / GLB",
                "glTF Collision",
                &["gltf", "glb"],
            ) else {
                return;
            };
            deliver_staged(
                read_and_import_collision(key, class, layout, &original, &path).map(|s| vec![s]),
                opener,
            );
        }
        ImportRequest::Sound {
            key,
            class,
            layout,
            original,
        } => import_sound(key, class, layout, &original, opener),
        other => super::import_extra::dispatch_extra(other, opener),
    }
}

pub(super) fn pick(title: &str, filter: &str, exts: &[&str]) -> Option<std::path::PathBuf> {
    rfd::FileDialog::new()
        .set_title(title)
        .add_filter(filter, exts)
        .pick_file()
}

fn import_texture(
    key: EditKey,
    layout: ddon_client::Layout,
    original: &[u8],
    coverage: export_io::Coverage,
    opener: &Opener,
) {
    let Some(mut paths) = rfd::FileDialog::new()
        .set_title("Import PNG or DDS Texture")
        .add_filter("Texture Images", &["png", "dds"])
        .pick_files()
    else {
        return;
    };
    if paths.is_empty() {
        return;
    }
    if paths.len() == 1 {
        let first = &paths[0];
        let first_name = super::file_name_of(first);
        if let Ok(like) =
            <ddon_client::texture::Texture as ddon_client::core::Resource>::read(original, layout)
            && let Some(image) = like.image()
            && let Some(names) =
                export_io::texture_layer_names(&first_name, usize::from(image.header.array_count))
            && let Some(dir) = first.parent()
        {
            let siblings: Vec<std::path::PathBuf> = names.iter().map(|n| dir.join(n)).collect();
            if siblings.iter().all(|p| p.is_file()) {
                paths = siblings;
            }
        }
    } else if paths
        .iter()
        .all(|p| export_io::texture_layer_index(&super::file_name_of(p)).is_some())
    {
        paths.sort_by_key(|p| export_io::texture_layer_index(&super::file_name_of(p)));
    }
    let name = super::file_name_of(&paths[0]);
    let result = read_texture_inputs(&paths).and_then(|inputs| {
        let layers: Vec<export_io::TextureLayer<'_>> = inputs
            .iter()
            .map(|(bytes, sidecar)| export_io::TextureLayer {
                bytes,
                sidecar: sidecar.as_deref(),
            })
            .collect();
        export_io::import_texture_layers(key, layout, original, &name, &layers, coverage)
    });
    deliver_staged(result.map(|s| vec![s]), opener);
}

type TextureInput = (Vec<u8>, Option<Vec<u8>>);

fn read_texture_inputs(paths: &[std::path::PathBuf]) -> Result<Vec<TextureInput>, String> {
    paths
        .iter()
        .map(|path| {
            let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
            let is_png = path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("png"));
            let sidecar = if is_png {
                let mut sidecar_name = path.as_os_str().to_owned();
                sidecar_name.push(".json");
                let sidecar_path = std::path::PathBuf::from(sidecar_name);
                match std::fs::read(&sidecar_path) {
                    Ok(json) => Some(json),
                    Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
                    Err(err) => return Err(format!("{}: {err}", sidecar_path.display())),
                }
            } else {
                None
            };
            Ok((bytes, sidecar))
        })
        .collect()
}

fn import_sound(
    key: EditKey,
    class: &'static str,
    layout: ddon_client::Layout,
    original: &[u8],
    opener: &Opener,
) {
    let exts: &[&str] = if class == "rSoundSourceOggVorbis" {
        &["ogg", "wav", "flac"]
    } else {
        &["wav", "flac"]
    };
    let Some(path) = pick("Import Audio File", "Audio", exts) else {
        return;
    };
    let name = super::file_name_of(&path);
    let result = std::fs::read(&path)
        .map_err(|e| format!("{}: {e}", path.display()))
        .and_then(|bytes| {
            export_io::import_sound_bytes(key, class, layout, original, &name, &bytes)
        });
    deliver_staged(result.map(|s| vec![s]), opener);
}

fn read_and_import_font(
    ctx: &export_io::FontImportContext,
    descriptor_path: &Path,
) -> Result<Vec<export_io::StagedImport>, String> {
    let dir = descriptor_path
        .parent()
        .ok_or_else(|| "descriptor has no parent folder".to_owned())?;
    let stem = descriptor_path
        .file_stem()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let sidecar_path = dir.join(format!("{stem}.ddon.json"));
    let descriptor = std::fs::read(descriptor_path)
        .map_err(|e| format!("{}: {e}", descriptor_path.display()))?;
    let sidecar = std::fs::read(&sidecar_path)
        .map_err(|e| format!("missing sidecar {}: {e}", sidecar_path.display()))?;
    let png_reader = |name: &str| {
        let p = dir.join(name);
        std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))
    };
    export_io::import_font_files(ctx, &descriptor, &sidecar, &png_reader)
}

fn read_and_import_model(
    key: EditKey,
    layout: ddon_client::Layout,
    effect: &ddon_client::shader::Effect,
    model_path: &Path,
) -> Result<export_io::StagedImport, String> {
    let dir = model_path
        .parent()
        .ok_or_else(|| "model has no parent folder".to_owned())?;
    let stem = model_path
        .file_stem()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let sidecar_path = dir.join(format!("{stem}.ddon.json"));
    let document =
        std::fs::read(model_path).map_err(|e| format!("{}: {e}", model_path.display()))?;
    let sidecar = std::fs::read(&sidecar_path)
        .map_err(|e| format!("missing sidecar {}: {e}", sidecar_path.display()))?;
    let name = super::file_name_of(model_path);
    let buffer_reader = |uri: &str| {
        let p = dir.join(uri);
        std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))
    };
    export_io::import_model_files(
        key,
        layout,
        effect,
        &name,
        &document,
        &sidecar,
        &buffer_reader,
    )
}

fn read_and_import_collision(
    key: EditKey,
    class: &'static str,
    layout: ddon_client::Layout,
    original: &[u8],
    collision_path: &Path,
) -> Result<export_io::StagedImport, String> {
    let dir = collision_path
        .parent()
        .ok_or_else(|| "collision document has no parent folder".to_owned())?;
    let document =
        std::fs::read(collision_path).map_err(|e| format!("{}: {e}", collision_path.display()))?;
    let name = super::file_name_of(collision_path);
    let buffer_reader = |uri: &str| {
        let p = dir.join(uri);
        std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))
    };
    export_io::import_collision_files(
        key,
        class,
        layout,
        original,
        &name,
        &document,
        &buffer_reader,
    )
}

pub(super) fn deliver_staged(
    result: Result<Vec<export_io::StagedImport>, String>,
    opener: &Opener,
) {
    match result {
        Ok(items) => {
            for item in items {
                opener.imported_edit(item.key, item.class, item.label, item.bytes);
            }
        }
        Err(why) => opener.edit_io(Err(why)),
    }
}
