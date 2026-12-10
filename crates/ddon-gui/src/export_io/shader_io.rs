//! Extract, program-replace, and folder-pack pipelines for `rShaderPackage` (`.spkg`).

use super::import::{ImportRequest, StagedImport};
use super::{ExportPayload, selected_record};
use crate::edit::{EditKey, key_of_selected};
use crate::state::State;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::shader_package::ShaderPackage;
use ddon_client::shader_package::program::{self, Listed, Stage};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Debug, Serialize)]
struct ProgramListing {
    programs: Vec<ProgramListingEntry>,
}

#[derive(Debug, Serialize)]
struct ProgramListingEntry {
    index: usize,
    stage: &'static str,
    offset: u64,
    size: usize,
    file: String,
    target: String,
}

#[derive(Debug, Deserialize)]
struct PackListing {
    programs: Vec<PackEntry>,
}

#[derive(Debug, Deserialize)]
struct PackEntry {
    index: usize,
    file: String,
}

fn program_file_name(listed: &Listed<'_>) -> String {
    let ext = match listed.stage {
        Stage::Vertex => "vso",
        Stage::Pixel => "pso",
        Stage::Geometry => "gso",
    };
    format!(
        "{:04}_{}_{:08x}.{ext}",
        listed.index,
        listed.stage.short(),
        listed.offset
    )
}

/// Extracts every compiled shader program of the selected `rShaderPackage` (`.spkg`) alongside
/// `programs.json` into a folder bundle matching `shader extract`.
pub fn export_shader_package_programs(state: &State) -> Result<ExportPayload, String> {
    let selected = selected_record(state)?;
    if selected.entry.class != "rShaderPackage" {
        return Err(format!(
            "shader extract requires rShaderPackage, not {}",
            selected.entry.class
        ));
    }
    let bytes = selected.bytes.as_ref().map_err(Clone::clone)?;
    let layout = state.client_build().layout();
    let pkg = ShaderPackage::read(bytes, layout).map_err(|error| error.to_string())?;
    let core = pkg
        .package()
        .ok_or_else(|| "this shader package version has no layout here".to_owned())?;
    let mut files = BTreeMap::new();
    let mut entries = Vec::new();
    for listed in core.listed() {
        let file = program_file_name(&listed);
        let target = match program::read_token_stream(&listed.program.code) {
            Ok(stream) => stream.version.to_string(),
            Err(_) => format!("{}_raw", listed.stage.short()),
        };
        files.insert(file.clone(), listed.program.code.clone());
        entries.push(ProgramListingEntry {
            index: listed.index,
            stage: listed.stage.short(),
            offset: listed.offset,
            size: listed.program.code.len(),
            file,
            target,
        });
    }
    let json = serde_json::to_vec_pretty(&ProgramListing { programs: entries })
        .map_err(|error| error.to_string())?;
    files.insert("programs.json".to_owned(), json);
    Ok(ExportPayload::Folder {
        title: "Extract Shader Programs + programs.json".to_owned(),
        files,
    })
}

/// Builds an [`ImportRequest::ShaderReplace`] for program `program_index` of the selected
/// `rShaderPackage`.
pub fn prepare_shader_replace(
    state: &State,
    program_index: usize,
) -> Result<ImportRequest, String> {
    let selected = selected_record(state)?;
    if selected.entry.class != "rShaderPackage" {
        return Err(format!(
            "shader replace requires rShaderPackage, not {}",
            selected.entry.class
        ));
    }
    let original = Arc::clone(selected.bytes.as_ref().map_err(Clone::clone)?);
    let layout = state.client_build().layout();
    let pkg = ShaderPackage::read(&original, layout).map_err(|error| error.to_string())?;
    let core = pkg
        .package()
        .ok_or_else(|| "this shader package version has no layout here".to_owned())?;
    let count = core.listed().len();
    if program_index >= count {
        return Err(format!(
            "the package has no program #{program_index} (count is {count})"
        ));
    }
    Ok(ImportRequest::ShaderReplace {
        key: key_of_selected(selected),
        layout,
        original,
        program_index,
    })
}

/// Replaces program `program_index` in `original` `.spkg` bytes with `replacement_code` and
/// returns a staged `rShaderPackage` import.
pub fn import_shader_replace_bytes(
    key: EditKey,
    layout: Layout,
    original: &[u8],
    program_index: usize,
    file_name: &str,
    replacement_code: &[u8],
) -> Result<StagedImport, String> {
    let mut pkg = ShaderPackage::read(original, layout).map_err(|error| error.to_string())?;
    pkg.package_mut()
        .ok_or_else(|| "this shader package version has no layout here".to_owned())?
        .replace(program_index, replacement_code.to_vec())
        .map_err(|error| format!("{file_name}: {error}"))?;
    let bytes = pkg.write(layout).map_err(|error| error.to_string())?;
    Ok(StagedImport {
        key,
        class: "rShaderPackage",
        label: format!("{file_name} -> program #{program_index}"),
        bytes,
    })
}

/// Builds an [`ImportRequest::ShaderPack`] for the currently selected `rShaderPackage`.
pub fn prepare_shader_pack(state: &State) -> Result<ImportRequest, String> {
    let selected = selected_record(state)?;
    if selected.entry.class != "rShaderPackage" {
        return Err(format!(
            "shader pack requires rShaderPackage, not {}",
            selected.entry.class
        ));
    }
    let original = Arc::clone(selected.bytes.as_ref().map_err(Clone::clone)?);
    let layout = state.client_build().layout();
    let pkg = ShaderPackage::read(&original, layout).map_err(|error| error.to_string())?;
    if pkg.package().is_none() {
        return Err("this shader package version has no layout here".to_owned());
    }
    Ok(ImportRequest::ShaderPack {
        key: key_of_selected(selected),
        layout,
        original,
    })
}

/// Packs every program listed in `programs_json` (read through `file_reader`) into `original`
/// `.spkg` and returns a staged `rShaderPackage` import.
pub fn import_shader_pack_files(
    key: EditKey,
    layout: Layout,
    original: &[u8],
    programs_json: &[u8],
    file_reader: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<StagedImport, String> {
    let mut pkg = ShaderPackage::read(original, layout).map_err(|error| error.to_string())?;
    let listing: PackListing = serde_json::from_slice(programs_json)
        .map_err(|error| format!("invalid programs.json: {error}"))?;
    let count = pkg
        .package()
        .ok_or_else(|| "this shader package version has no layout here".to_owned())?
        .listed()
        .len();
    let indexes: Vec<usize> = listing.programs.iter().map(|entry| entry.index).collect();
    if indexes != (0..count).collect::<Vec<_>>() {
        return Err(format!(
            "programs.json lists {} program(s); the package has {count}, each once in order",
            indexes.len()
        ));
    }
    let core = pkg
        .package_mut()
        .ok_or_else(|| "this shader package version has no layout here".to_owned())?;
    for entry in &listing.programs {
        let code = file_reader(&entry.file)?;
        core.replace(entry.index, code)
            .map_err(|error| format!("{}: {error}", entry.file))?;
    }
    let bytes = pkg.write(layout).map_err(|error| error.to_string())?;
    Ok(StagedImport {
        key,
        class: "rShaderPackage",
        label: format!("programs.json -> .spkg ({count} programs)"),
        bytes,
    })
}
