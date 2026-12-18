//! Extract, program-replace, and folder-pack pipelines for `rShaderPackage` (`.spkg`).

use super::import::{ImportRequest, StagedImport};
use super::{ExportPayload, ShaderFormat, selected_record, stem_of};
use crate::edit::{EditKey, key_of_selected};
use crate::state::State;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::shader::{Dialect, Shader};
use ddon_client::shader_package::program::{self, Listed, Stage};
use ddon_client::shader_package::{ShaderPackage, hlsl};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Write as _;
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

/// Exports shaders from the selected `rShaderPackage` (`.spkg`) as HLSL or WGSL, or an
/// `rShader2` (`.mfx`) effect file as HLSL source.
pub fn export_shader(state: &State, format: ShaderFormat) -> Result<ExportPayload, String> {
    let selected = selected_record(state)?;
    let bytes = selected.bytes.as_ref().map_err(Clone::clone)?;
    let layout = state.client_build().layout();
    let stem = stem_of(&selected.entry.path);
    match selected.entry.class {
        "rShader2" => export_mfx_shader(bytes, layout, &stem, format),
        "rShaderPackage" => export_spkg_shader(bytes, layout, format),
        other => Err(format!(
            "shader export requires rShaderPackage or rShader2, not {other}"
        )),
    }
}

fn export_mfx_shader(
    bytes: &[u8],
    layout: Layout,
    stem: &str,
    format: ShaderFormat,
) -> Result<ExportPayload, String> {
    if format == ShaderFormat::Wgsl {
        return Err(
            "WGSL export applies to rShaderPackage (.spkg), not rShader2 (.mfx)".to_owned(),
        );
    }
    let shader = Shader::read(bytes, layout).map_err(|error| error.to_string())?;
    let effect = shader
        .effect()
        .ok_or_else(|| "this effect file version has no layout here".to_owned())?;
    let source = effect.effect_source(Dialect::Tree);
    Ok(ExportPayload::SingleFile {
        title: "Export Effect HLSL".to_owned(),
        default_name: format!("{stem}.hlsl"),
        filter_name: "HLSL Shader (*.hlsl)".to_owned(),
        extensions: vec!["hlsl".to_owned()],
        bytes: source.text.into_bytes(),
        sidecars: BTreeMap::new(),
    })
}

fn export_spkg_shader(
    bytes: &[u8],
    layout: Layout,
    format: ShaderFormat,
) -> Result<ExportPayload, String> {
    let package = ShaderPackage::read(bytes, layout).map_err(|error| error.to_string())?;
    let package = package
        .package()
        .ok_or_else(|| "this shader package version has no layout here".to_owned())?;
    let ext = format.extension();
    let mut files = BTreeMap::new();
    let mut refusals = String::new();
    for listed in package.listed() {
        let stage_tag = match listed.stage {
            Stage::Vertex => "vs",
            Stage::Pixel => "ps",
            Stage::Geometry => "gs",
        };
        let file = format!("{:04}_{stage_tag}_{:#x}.{ext}", listed.index, listed.offset);
        let code = &listed.program.code;
        let output = match format {
            ShaderFormat::Hlsl => program::read_token_stream(code)
                .map_err(|error| error.to_string())
                .and_then(|_| hlsl::decompile(code).map_err(|error| error.to_string())),
            ShaderFormat::Wgsl => ddon_export::shader::translate(code)
                .and_then(|translated| translated.wgsl())
                .map_err(|error| error.to_string()),
        };
        match output {
            Ok(text) => {
                files.insert(file, text.into_bytes());
            }
            Err(why) => {
                let _ = writeln!(refusals, "{file}\t{why}");
            }
        }
    }
    if files.is_empty() {
        let first = refusals.lines().next().unwrap_or("no programs exported");
        return Err(format!("no {} programs exported: {first}", format.label()));
    }
    if !refusals.is_empty() {
        files.insert("refusals.tsv".to_owned(), refusals.into_bytes());
    }
    Ok(ExportPayload::Folder {
        title: format!("Export Shader Package {}", format.label()),
        files,
    })
}
