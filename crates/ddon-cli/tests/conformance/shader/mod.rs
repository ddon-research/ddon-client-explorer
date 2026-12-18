//! The shader files beside `rom`: the effect file (`nativePC/usershader`) and the shader
//! packages in `nativePC/sa/DX9`'s archives read and write back byte for byte, with their
//! counts, their programs extract to files and pack back byte for byte, and the models'
//! input-layout handles resolve through the effect file's layouts.
//! The PS4 client's (`DDON_PS4_CLIENT_DIR`, its `nativePS4`) read through the PS4 layout.

mod gpu_draw;
mod hlsl_verify;
mod packages;
mod proven;
mod reach;
mod source;

use ddon_client::Layout;
use ddon_client::container::{Archive, Cipher};
use ddon_client::core::Resource;
use ddon_client::shader::{Effect, ObjectBody, Shader};
use ddon_client::shader_package::ShaderPackage;
use ddon_client_fs::{ClientDirs, ClientFolder};
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The effect file's path under a client's native folder.
pub(super) const EFFECT: &str = "usershader/DDOShaderPackage.mfx";

/// A check's report lines, or the message it fails with.
pub(super) type Checked = Result<Vec<String>, String>;

/// Shared PC effect + `root.spkg` fixture for non-destructive conformance rows.
pub(crate) struct PcShaderInputs {
    pub(crate) rom: PathBuf,
    pub(super) effect_path: PathBuf,
    pub(crate) effect: Effect,
    pub(crate) package: ddon_client::shader_package::Package,
    pub(super) root_spkg_bytes: Vec<u8>,
}

/// A shader package of an archive: its entry's path, its bytes and its model.
pub(crate) struct PackageFile {
    pub(crate) name: String,
    pub(super) bytes: Vec<u8>,
    pub(crate) package: ShaderPackage,
}

/// Reads and caches the PC client's `DDOShaderPackage.mfx` and `root.spkg` once per test binary.
pub(crate) fn pc_shader_inputs() -> Option<&'static PcShaderInputs> {
    static INPUTS: OnceLock<Option<PcShaderInputs>> = OnceLock::new();
    INPUTS
        .get_or_init(|| {
            let ClientFolder::Available(ClientDirs { rom, native }) = ClientFolder::from_env() else {
                eprintln!(
                    "conformance: shader inputs unavailable (DDON_CLIENT_DIR names no folder)"
                );
                return None;
            };
            let effect_path = native.join(EFFECT);
            let effect_bytes = std::fs::read(&effect_path).ok()?;
            let shader = Shader::read(&effect_bytes, Layout::Pc).expect("the effect file reads");
            let effect = shader.effect().expect("version 33").clone();
            let root = archive_package(&native.join("sa/DX9/root.arc"), "root", Layout::Pc);
            let package = root.package.package().expect("version 36").clone();
            Some(PcShaderInputs {
                rom,
                effect_path,
                effect,
                package,
                root_spkg_bytes: root.bytes,
            })
        })
        .as_ref()
}

/// Reads and round-trips only the package entry matching `needle` from `path`.
pub(super) fn archive_package(path: &Path, needle: &str, layout: Layout) -> PackageFile {
    let bytes = std::fs::read(path).expect("the archive reads");
    let cipher = Cipher::pc().expect("the PC key");
    let archive = match Archive::read(&bytes, &cipher).expect("the archive opens") {
        Archive::Resources(archive) => Some(archive),
        Archive::Ids(_) => None,
    };
    let archive = archive.expect("an archive of resources");
    let entry = archive
        .entries
        .iter()
        .find(|entry| entry.info().path_text().to_ascii_lowercase().contains(needle))
        .expect("matching .spkg in archive");
    let inflated = entry.inflate().expect("the entry inflates");
    let package = ShaderPackage::read(&inflated.data, layout).expect("the package reads");
    let written = package.write(layout).expect("and writes");
    same(&written, &inflated.data, "a package");
    PackageFile {
        name: entry.info().path_text(),
        bytes: inflated.data,
        package,
    }
}

/// Prints a check's report lines, or fails with its message.
pub(super) fn replay(checked: &Checked) {
    match checked {
        Ok(lines) => lines.iter().for_each(|line| eprintln!("{line}")),
        Err(message) => assert!(checked.is_ok(), "{message}"),
    }
}

/// The effect file read in `layout`, written back identically, its counts reported.
pub(super) fn read_effect(bytes: &[u8], layout: Layout) -> Effect {
    let shader = Shader::read(bytes, layout).expect("the effect file reads");
    same(
        &shader.write(layout).expect("and writes"),
        bytes,
        "the effect file",
    );
    let effect = shader
        .effect()
        .expect("the effect file is version 33")
        .clone();
    let kinds = effect.kinds();
    let layouts = effect.input_layouts().count();
    let buffers = effect
        .objects
        .iter()
        .flatten()
        .filter(|object| matches!(object.body, ObjectBody::ConstantBuffer(_)))
        .count();
    eprintln!(
        "conformance: rShader2 ({layout}): {} bytes round-tripped, {} objects {kinds:?}; \
         {layouts} input layouts and {buffers} constant buffers read field by field",
        bytes.len(),
        effect.objects.len()
    );
    effect
}

/// Each shader package in the archive at `path`, read and written back identically.
pub(super) fn packages(path: &Path, layout: Layout) -> Vec<PackageFile> {
    let bytes = std::fs::read(path).expect("the archive reads");
    let cipher = Cipher::pc().expect("the PC key");
    let archive = match Archive::read(&bytes, &cipher).expect("the archive opens") {
        Archive::Resources(archive) => Some(archive),
        Archive::Ids(_) => None,
    };
    let archive = archive.expect("an archive of resources");
    // The entries are read in parallel; their checks follow the archive's order.
    let read: Vec<_> = archive
        .entries
        .par_iter()
        .map(|entry| {
            let read = entry.inflate().map(|inflated| {
                let package = ShaderPackage::read(&inflated.data, layout).map(|package| {
                    let written = package.write(layout);
                    (package, written)
                });
                (inflated.data, package)
            });
            (entry.info().path_text(), read)
        })
        .collect();
    read.into_iter()
        .map(|(name, read)| {
            let (data, package) = read.expect("the entry inflates");
            let (package, written) = package.expect("the package reads");
            same(&written.expect("and writes"), &data, "a package");
            PackageFile {
                name,
                bytes: data,
                package,
            }
        })
        .collect()
}

/// Fails with the first byte where `written` differs from `read`.
pub(super) fn same(written: &[u8], read: &[u8], what: &str) {
    replay(&difference(written, read, what).map(|()| Vec::new()));
}

/// The message naming the first byte where `written` differs from `read`, when it does.
pub(super) fn difference(written: &[u8], read: &[u8], what: &str) -> Result<(), String> {
    let first = written.iter().zip(read).position(|(a, b)| a != b);
    if written == read {
        return Ok(());
    }
    Err(format!(
        "{what} writes back differently: {} bytes for {}, first at {first:?}",
        written.len(),
        read.len()
    ))
}

pub(super) fn report(name: &str, package: &ShaderPackage, layout: Layout) {
    let core = package.package().expect("version 36");
    let body: usize = core.programs().map(|program| program.code.len()).sum();
    let span = |field: fn(&ddon_client::shader_package::Shader) -> u64| {
        let values = core.shaders.iter().map(field);
        (values.clone().min().unwrap_or(0), values.max().unwrap_or(0))
    };
    let ranges = [
        ("pvs", span(|shader| shader.pvs.0), core.vertex.len()),
        ("pps", span(|shader| shader.pps.0), core.pixel.len()),
        ("playout", span(|shader| shader.playout.0), core.inputs.len()),
    ];
    for (field, (low, high), list) in ranges {
        eprintln!(
            "conformance: rShaderPackage ({layout}) {name}: SHADER {field} from {low} to {high}, \
             of a list of {list}"
        );
        if layout == Layout::Pc && !core.shaders.is_empty() {
            assert!(high < u64::try_from(list).expect("a count"), "{name}: {field} past its list");
        }
    }
    eprintln!(
        "conformance: rShaderPackage ({layout}) {name}: round-tripped; {} shaders, vs {}, ps {}, \
         gs {}, {} input sets, {} table entries, {} resources, body {body} bytes",
        core.shaders.len(),
        core.vertex.len(),
        core.pixel.len(),
        core.geometry.len(),
        core.inputs.len(),
        core.tables.len(),
        core.resources.len()
    );
}
