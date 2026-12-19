use ddon_gui::edit::EditKey;
use ddon_gui::export_io::{self, ImportRequest};
use ddon_gui::state::Opener;
use ddon_gui::ux::{CancelToken, JobQueue};
use std::path::{Component, Path, PathBuf};

pub(super) enum SidecarSpec {
    None,
    Required(&'static str),
    Optional(&'static str),
}

pub(super) struct BundleSpec<'a> {
    pub(super) title: &'a str,
    pub(super) filter: &'a str,
    pub(super) exts: &'a [&'a str],
    pub(super) kind: &'a str,
    pub(super) sidecar: SidecarSpec,
}

pub(super) struct BundleInput<'a> {
    pub(super) name: &'a str,
    pub(super) document: &'a [u8],
    pub(super) sidecar: Option<&'a [u8]>,
    pub(super) read: &'a dyn Fn(&str) -> Result<Vec<u8>, String>,
}

pub(super) fn import_media_dialog(request: ImportRequest, opener: Opener, picker: &JobQueue) {
    picker.submit(
        CancelToken::new(),
        Box::new(move || dispatch_import(request, &opener)),
    );
}

const FONT_BUNDLE: BundleSpec<'_> = BundleSpec {
    title: "Import BMFont Descriptor",
    filter: "BMFont Descriptor",
    exts: &["fnt", "xml"],
    kind: "descriptor",
    sidecar: SidecarSpec::Required("ddon.json"),
};

const MODEL_BUNDLE: BundleSpec<'_> = BundleSpec {
    title: "Import glTF / GLB Model",
    filter: "glTF Model",
    exts: &["gltf", "glb"],
    kind: "model",
    sidecar: SidecarSpec::Required("ddon.json"),
};

const COLLISION_BUNDLE: BundleSpec<'_> = BundleSpec {
    title: "Import Collision glTF / GLB",
    filter: "glTF Collision",
    exts: &["gltf", "glb"],
    kind: "collision document",
    sidecar: SidecarSpec::None,
};

fn dispatch_import(request: ImportRequest, opener: &Opener) {
    match request {
        ImportRequest::Texture {
            key,
            layout,
            original,
            coverage,
        } => import_texture(key, layout, &original, coverage, opener),
        ImportRequest::Font(ctx) => {
            pick_and_import_bundle(&FONT_BUNDLE, opener, deliver_ok, |input| {
                let sidecar = input.sidecar.unwrap_or_default();
                export_io::import_font_files(&ctx, input.document, sidecar, input.read)
            });
        }
        ImportRequest::Model {
            key,
            layout,
            effect,
        } => pick_and_import_bundle(&MODEL_BUNDLE, opener, deliver_ok, |input| {
            let sidecar = input.sidecar.unwrap_or_default();
            export_io::import_model_files(
                key,
                layout,
                &effect,
                input.name,
                input.document,
                sidecar,
                input.read,
            )
            .map(|s| vec![s])
        }),
        ImportRequest::Collision {
            key,
            class,
            layout,
            original,
        } => pick_and_import_bundle(&COLLISION_BUNDLE, opener, deliver_ok, |input| {
            export_io::import_collision_files(
                key,
                class,
                layout,
                &original,
                input.name,
                input.document,
                input.read,
            )
            .map(|s| vec![s])
        }),
        ImportRequest::Sound {
            key,
            class,
            layout,
            original,
        } => import_sound(key, class, layout, &original, opener),
        other => super::import_extra::dispatch_extra(other, opener),
    }
}

pub(super) fn pick(title: &str, filter: &str, exts: &[&str]) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title(title)
        .add_filter(filter, exts)
        .pick_file()
}

pub(super) fn pick_and_import_bundle<T>(
    spec: &BundleSpec<'_>,
    opener: &Opener,
    on_ok: impl FnOnce(T, &Opener),
    compile: impl FnOnce(BundleInput<'_>) -> Result<T, String>,
) {
    let Some(path) = pick(spec.title, spec.filter, spec.exts) else {
        return;
    };
    let result = read_bundle(spec, &path, compile);
    match result {
        Ok(value) => on_ok(value, opener),
        Err(why) => opener.edit_io(Err(why)),
    }
}

fn read_bundle<T>(
    spec: &BundleSpec<'_>,
    path: &Path,
    compile: impl FnOnce(BundleInput<'_>) -> Result<T, String>,
) -> Result<T, String> {
    let dir = path
        .parent()
        .ok_or_else(|| format!("{} has no parent folder", spec.kind))?;
    let document = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let sidecar = match spec.sidecar {
        SidecarSpec::None => None,
        SidecarSpec::Required(ext) => {
            let sidecar_path = path.with_extension(ext);
            Some(
                std::fs::read(&sidecar_path)
                    .map_err(|e| format!("missing sidecar {}: {e}", sidecar_path.display()))?,
            )
        }
        SidecarSpec::Optional(ext) => {
            let sidecar_path = path.with_extension(ext);
            match std::fs::read(&sidecar_path) {
                Ok(bytes) => Some(bytes),
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
                Err(err) => return Err(format!("{}: {err}", sidecar_path.display())),
            }
        }
    };
    let name = super::file_name_of(path);
    let read = |rel: &str| read_relative(dir, rel);
    compile(BundleInput {
        name: &name,
        document: &document,
        sidecar: sidecar.as_deref(),
        read: &read,
    })
}

pub(super) fn read_relative(root: &Path, relative: &str) -> Result<Vec<u8>, String> {
    if relative.is_empty() || relative.contains('\0') {
        return Err(format!("refused unsafe relative path `{relative}`"));
    }
    let mut joined = PathBuf::from(root);
    let mut has_normal = false;
    for component in Path::new(&relative.replace('\\', "/")).components() {
        match component {
            Component::Normal(part) => {
                has_normal = true;
                joined.push(part);
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("refused unsafe relative path `{relative}`"));
            }
        }
    }
    if !has_normal {
        return Err(format!("refused unsafe relative path `{relative}`"));
    }
    std::fs::read(&joined).map_err(|e| format!("{}: {e}", joined.display()))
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
            let siblings: Vec<PathBuf> = names.iter().map(|n| dir.join(n)).collect();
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

fn read_texture_inputs(paths: &[PathBuf]) -> Result<Vec<TextureInput>, String> {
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
                let sidecar_path = PathBuf::from(sidecar_name);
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

pub(super) fn deliver_ok(items: Vec<export_io::StagedImport>, opener: &Opener) {
    for item in items {
        opener.imported_edit(item.key, item.class, item.label, item.bytes);
    }
}

pub(super) fn deliver_staged(
    result: Result<Vec<export_io::StagedImport>, String>,
    opener: &Opener,
) {
    match result {
        Ok(items) => deliver_ok(items, opener),
        Err(why) => opener.edit_io(Err(why)),
    }
}
