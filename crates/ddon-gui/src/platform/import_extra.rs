use super::file_name_of;
use super::import::{
    BundleSpec, SidecarSpec, deliver_ok, deliver_staged, pick, pick_and_import_bundle,
    read_relative,
};
use ddon_gui::edit::EditKey;
use ddon_gui::export_io::{self, ImportRequest, StageImportContext};
use ddon_gui::state::Opener;

pub(super) fn dispatch_extra(request: ImportRequest, opener: &Opener) {
    match request {
        ImportRequest::Motion { key, layout } => import_motion(key, layout, opener),
        ImportRequest::Camera { key, layout } => import_camera(key, layout, opener),
        ImportRequest::Navmesh {
            key,
            layout,
            original,
        } => pick_and_import_bundle(
            &BundleSpec {
                title: "Import Navmesh glTF / GLB",
                filter: "glTF Navmesh",
                exts: &["gltf", "glb"],
                kind: "navmesh",
                sidecar: SidecarSpec::Optional("ddon-navmesh.json"),
            },
            opener,
            deliver_ok,
            |input| {
                export_io::import_navmesh_files(
                    key,
                    layout,
                    &original,
                    input.name,
                    input.document,
                    input.sidecar,
                    input.read,
                )
                .map(|s| vec![s])
            },
        ),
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
    pick_and_import_bundle(
        &BundleSpec {
            title: "Import Motion glTF / GLB",
            filter: "glTF Motion",
            exts: &["gltf", "glb"],
            kind: "motion document",
            sidecar: SidecarSpec::Required("ddon-motion.json"),
        },
        opener,
        deliver_ok,
        |input| {
            let sidecar = input.sidecar.unwrap_or_default();
            export_io::import_motion_files(
                key,
                layout,
                input.name,
                input.document,
                sidecar,
                input.read,
            )
            .map(|s| vec![s])
        },
    );
}

pub(super) fn import_camera(key: EditKey, layout: ddon_client::Layout, opener: &Opener) {
    pick_and_import_bundle(
        &BundleSpec {
            title: "Import Camera glTF / GLB",
            filter: "glTF Camera",
            exts: &["gltf", "glb"],
            kind: "camera document",
            sidecar: SidecarSpec::Required("ddon-camera.json"),
        },
        opener,
        deliver_ok,
        |input| {
            let sidecar = input.sidecar.unwrap_or_default();
            export_io::import_camera_files(
                key,
                layout,
                input.name,
                input.document,
                sidecar,
                input.read,
            )
            .map(|s| vec![s])
        },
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
    pick_and_import_bundle(
        &BundleSpec {
            title: "Import Stage glTF / GLB",
            filter: "glTF Stage",
            exts: &["gltf", "glb"],
            kind: "stage scene",
            sidecar: SidecarSpec::Required("ddon-stage.json"),
        },
        opener,
        |outcome, opener| opener.stage_import_ready(outcome),
        |input| {
            let sidecar = input.sidecar.unwrap_or_default();
            export_io::import_stage_files(ctx, input.name, input.document, sidecar, input.read)
        },
    );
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
    let listing_path = folder.join("programs.json");
    let result = std::fs::read(&listing_path)
        .map_err(|e| format!("missing {}: {e}", listing_path.display()))
        .and_then(|listing| {
            let reader = |rel: &str| read_relative(&folder, rel);
            export_io::import_shader_pack_files(key, layout, original, &listing, &reader)
        })
        .map(|s| vec![s]);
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
