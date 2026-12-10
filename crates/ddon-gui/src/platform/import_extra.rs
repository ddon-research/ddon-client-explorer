use super::file_name_of;
use super::import::{deliver_staged, pick};
use ddon_gui::edit::EditKey;
use ddon_gui::export_io::{self, ImportRequest, StageImportContext, StagedImport};
use ddon_gui::state::Opener;
use std::path::{Component, Path, PathBuf};

pub(super) fn dispatch_extra(request: ImportRequest, opener: &Opener) {
    match request {
        ImportRequest::Motion { key, layout } => import_motion(key, layout, opener),
        ImportRequest::Camera { key, layout } => import_camera(key, layout, opener),
        ImportRequest::Navmesh {
            key,
            layout,
            original,
        } => {
            if let Some(p) = pick(
                "Import Navmesh glTF / GLB",
                "glTF Navmesh",
                &["gltf", "glb"],
            ) {
                let res = parent_of(&p, "navmesh").and_then(|dir| {
                    let doc = std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))?;
                    let sc = std::fs::read(p.with_extension("ddon-navmesh.json")).ok();
                    export_io::import_navmesh_files(
                        key,
                        layout,
                        &original,
                        &file_name_of(&p),
                        &doc,
                        sc.as_deref(),
                        &|r| read_relative(dir, r),
                    )
                });
                deliver_staged(res.map(|s| vec![s]), opener);
            }
        }
        ImportRequest::GuiDocument {
            key,
            layout,
            original,
        } => import_gui_document(key, layout, &original, opener),
        ImportRequest::Stage(ctx) => import_stage(&ctx, opener),
        ImportRequest::ShaderReplace {
            key,
            layout,
            original,
            program_index,
        } => import_shader_replace(key, layout, &original, program_index, opener),
        ImportRequest::ShaderPack {
            key,
            layout,
            original,
        } => import_shader_pack(key, layout, &original, opener),
        ImportRequest::TableDelimited {
            key,
            class,
            slashed_path,
            document,
            translation,
        } => import_table_delimited(
            key,
            class,
            &slashed_path,
            &document,
            translation.as_deref(),
            opener,
        ),
        ImportRequest::Texture { .. }
        | ImportRequest::Font(_)
        | ImportRequest::Model { .. }
        | ImportRequest::Collision { .. }
        | ImportRequest::Sound { .. } => {}
    }
}

pub(super) fn import_motion(key: EditKey, layout: ddon_client::Layout, opener: &Opener) {
    let Some(path) = pick("Import Motion glTF / GLB", "glTF Motion", &["gltf", "glb"]) else {
        return;
    };
    deliver_staged(
        read_and_import_motion(key, layout, &path).map(|s| vec![s]),
        opener,
    );
}

pub(super) fn import_camera(key: EditKey, layout: ddon_client::Layout, opener: &Opener) {
    let Some(path) = pick("Import Camera glTF / GLB", "glTF Camera", &["gltf", "glb"]) else {
        return;
    };
    deliver_staged(
        read_and_import_camera(key, layout, &path).map(|s| vec![s]),
        opener,
    );
}

pub(super) fn import_gui_document(
    key: EditKey,
    layout: ddon_client::Layout,
    original: &[u8],
    opener: &Opener,
) {
    let Some(path) = pick(
        "Import GUI Document",
        "GUI Document",
        &["json", "yaml", "yml"],
    ) else {
        return;
    };
    let result = std::fs::read(&path)
        .map_err(|e| format!("{}: {e}", path.display()))
        .and_then(|bytes| {
            let name = file_name_of(&path);
            export_io::import_gui_document_bytes(key, layout, original, &name, &bytes)
        })
        .map(|staged| vec![staged]);
    deliver_staged(result, opener);
}

pub(super) fn import_stage(ctx: &StageImportContext, opener: &Opener) {
    let Some(path) = pick("Import Stage glTF / GLB", "glTF Stage", &["gltf", "glb"]) else {
        return;
    };
    match read_and_import_stage(ctx, &path) {
        Ok(outcome) => opener.stage_import_ready(outcome),
        Err(why) => opener.edit_io(Err(why)),
    }
}

pub(super) fn import_shader_replace(
    key: EditKey,
    layout: ddon_client::Layout,
    original: &[u8],
    program_index: usize,
    opener: &Opener,
) {
    let Some(path) = pick(
        "Replace Shader Program",
        "Compiled Shader / FXO",
        &["vso", "pso", "gso", "fxo", "bin", "hlsl"],
    ) else {
        return;
    };
    let result = std::fs::read(&path)
        .map_err(|e| format!("{}: {e}", path.display()))
        .and_then(|bytes| {
            let name = file_name_of(&path);
            export_io::import_shader_replace_bytes(
                key,
                layout,
                original,
                program_index,
                &name,
                &bytes,
            )
        })
        .map(|staged| vec![staged]);
    deliver_staged(result, opener);
}

pub(super) fn import_shader_pack(
    key: EditKey,
    layout: ddon_client::Layout,
    original: &[u8],
    opener: &Opener,
) {
    let Some(folder) = rfd::FileDialog::new()
        .set_title("Pack Shader Folder (programs.json)")
        .pick_folder()
    else {
        return;
    };
    let result = read_and_import_shader_pack(key, layout, original, &folder).map(|s| vec![s]);
    deliver_staged(result, opener);
}

fn import_table_delimited(
    key: EditKey,
    class: &'static str,
    slashed_path: &str,
    document: &serde_json::Value,
    translation: Option<&ddon_client::enrich::Translation>,
    opener: &Opener,
) {
    let Some(path) = pick("Import CSV / TSV Table", "CSV / TSV Table", &["csv", "tsv"]) else {
        return;
    };
    let name = file_name_of(&path);
    let result = std::fs::read(&path)
        .map_err(|e| format!("{}: {e}", path.display()))
        .and_then(|bytes| {
            export_io::import_table_delimited_bytes(
                class,
                slashed_path,
                document,
                translation,
                &name,
                &bytes,
            )
        });
    match result {
        Ok((label, json)) => opener.imported_edit(key, class, label, json.into_bytes()),
        Err(why) => opener.edit_io(Err(why)),
    }
}

fn read_and_import_motion(
    key: EditKey,
    layout: ddon_client::Layout,
    path: &Path,
) -> Result<StagedImport, String> {
    let dir = parent_of(path, "motion document")?;
    let sidecar_path = path.with_extension("ddon-motion.json");
    let document = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let sidecar = std::fs::read(&sidecar_path)
        .map_err(|e| format!("missing sidecar {}: {e}", sidecar_path.display()))?;
    let name = file_name_of(path);
    let reader = |rel: &str| read_relative(dir, rel);
    export_io::import_motion_files(key, layout, &name, &document, &sidecar, &reader)
}

fn read_and_import_camera(
    key: EditKey,
    layout: ddon_client::Layout,
    path: &Path,
) -> Result<StagedImport, String> {
    let dir = parent_of(path, "camera document")?;
    let sidecar_path = path.with_extension("ddon-camera.json");
    let document = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let sidecar = std::fs::read(&sidecar_path)
        .map_err(|e| format!("missing sidecar {}: {e}", sidecar_path.display()))?;
    let name = file_name_of(path);
    let reader = |rel: &str| read_relative(dir, rel);
    export_io::import_camera_files(key, layout, &name, &document, &sidecar, &reader)
}

fn read_and_import_stage(
    ctx: &StageImportContext,
    path: &Path,
) -> Result<export_io::StageImportOutcome, String> {
    let dir = parent_of(path, "stage scene")?;
    let sidecar_path = path.with_extension("ddon-stage.json");
    let scene = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let sidecar = std::fs::read(&sidecar_path)
        .map_err(|e| format!("missing sidecar {}: {e}", sidecar_path.display()))?;
    let name = file_name_of(path);
    let reader = |rel: &str| read_relative(dir, rel);
    export_io::import_stage_files(ctx, &name, &scene, &sidecar, &reader)
}

fn read_and_import_shader_pack(
    key: EditKey,
    layout: ddon_client::Layout,
    original: &[u8],
    folder: &Path,
) -> Result<StagedImport, String> {
    let listing_path = folder.join("programs.json");
    let listing = std::fs::read(&listing_path)
        .map_err(|e| format!("missing {}: {e}", listing_path.display()))?;
    let reader = |rel: &str| read_relative(folder, rel);
    export_io::import_shader_pack_files(key, layout, original, &listing, &reader)
}

fn parent_of<'a>(path: &'a Path, kind: &str) -> Result<&'a Path, String> {
    path.parent()
        .ok_or_else(|| format!("{kind} has no parent folder"))
}

fn read_relative(root: &Path, relative: &str) -> Result<Vec<u8>, String> {
    let mut joined = PathBuf::from(root);
    for component in Path::new(&relative.replace('\\', "/")).components() {
        match component {
            Component::Normal(part) => joined.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("refused unsafe relative path `{relative}`"));
            }
        }
    }
    std::fs::read(&joined).map_err(|e| format!("{}: {e}", joined.display()))
}
