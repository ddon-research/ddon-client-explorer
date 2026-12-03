//! The shader files beside `rom`: the effect file (`nativePC/usershader`) and the shader
//! packages in `nativePC/sa/DX9`'s archives read and write back byte for byte, with their
//! counts, their programs extract to files and pack back byte for byte, and the models'
//! input-layout handles resolve through the effect file's layouts.
//! The PS4 client's (`DDON_PS4_CLIENT_DIR`, its `nativePS4`) read through the PS4 layout.

use crate::support::{FamilyInfo, run_cli, walked};
use ddon_client::container::{Archive, Cipher};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::model::ModelFile;
use ddon_client::shader::{Effect, ObjectBody, Shader};
use ddon_client::shader_package::ShaderPackage;
use std::path::{Path, PathBuf};

/// The shader classes' files lie beside `rom`, and this module reads them.
pub(crate) const FAMILY: FamilyInfo = FamilyInfo {
    beside_rom: &["rShader2", "rShaderPackage"],
    ..FamilyInfo::NONE
};

/// The effect file's path under a client's native folder.
const EFFECT: &str = "usershader/DDOShaderPackage.mfx";

#[test]
fn the_shader_files_round_trip_and_the_models_layouts_resolve() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let native = rom.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let Ok(bytes) = std::fs::read(native.join(EFFECT)) else {
        eprintln!("conformance: shaders unavailable (no {EFFECT} beside rom)");
        return;
    };
    let effect = read_effect(&bytes, Layout::Pc);
    for archive in ["root", "launcher"] {
        let path = native.join(format!("sa/DX9/{archive}.arc"));
        for file in packages(&path, Layout::Pc) {
            report(&file.name, &file.package, Layout::Pc);
            programs_round_trip(&file, Layout::Pc);
            hlsl_proof(&file);
        }
    }
    let (resolved, primitives) = resolve(&effect, paths);
    eprintln!(
        "conformance: rModel: {resolved} of {primitives} primitives' input layouts resolve \
         through the effect file's by their handle's low 12 bits, with the primitive's stride"
    );
    let ps4 = std::env::var_os("DDON_PS4_CLIENT_DIR").map(PathBuf::from);
    let Some(ps4) = ps4.filter(|folder| folder.is_dir()) else {
        eprintln!("conformance: PS4 shaders unavailable (DDON_PS4_CLIENT_DIR names no folder)");
        return;
    };
    let bytes = std::fs::read(ps4.join(EFFECT)).expect("the PS4 effect file reads");
    let ps4_effect = read_effect(&bytes, Layout::Ps4);
    assert_eq!(ps4_effect.kinds(), effect.kinds());
    for archive in ["root", "launcher"] {
        let path = ps4.join(format!("sa/PS4/{archive}.arc"));
        for file in packages(&path, Layout::Ps4) {
            report(&file.name, &file.package, Layout::Ps4);
            programs_round_trip(&file, Layout::Ps4);
        }
    }
}

/// The effect file read in `layout`, written back identically, its counts reported.
fn read_effect(bytes: &[u8], layout: Layout) -> Effect {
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

/// A shader package of an archive: its entry's path, its bytes and its model.
pub(crate) struct PackageFile {
    pub(crate) name: String,
    bytes: Vec<u8>,
    pub(crate) package: ShaderPackage,
}

/// Each shader package in the archive at `path`, read and written back identically.
pub(crate) fn packages(path: &Path, layout: Layout) -> Vec<PackageFile> {
    let bytes = std::fs::read(path).expect("the archive reads");
    let cipher = Cipher::pc().expect("the PC key");
    let archive = match Archive::read(&bytes, &cipher).expect("the archive opens") {
        Archive::Resources(archive) => Some(archive),
        Archive::Ids(_) => None,
    };
    let archive = archive.expect("an archive of resources");
    archive
        .entries
        .iter()
        .map(|entry| {
            let data = entry.inflate().expect("the entry inflates").data;
            let package = ShaderPackage::read(&data, layout).expect("the package reads");
            same(
                &package.write(layout).expect("and writes"),
                &data,
                "a package",
            );
            PackageFile {
                name: entry.info().path_text(),
                bytes: data,
                package,
            }
        })
        .collect()
}

/// The package's programs decompiled to HLSL through the CLI and, with the `fxc` `DDON_FXC`
/// names or the one on PATH, compiled back and compared: the counts and the classes of
/// difference, as `shader hlsl` prints them.
fn hlsl_proof(file: &PackageFile) {
    let folder = tempfile::TempDir::new().expect("a temporary folder");
    let input = folder.path().join("in.spkg");
    std::fs::write(&input, &file.bytes).expect("the package writes");
    let (input, out) = (
        input.display().to_string(),
        folder.path().join("hlsl").display().to_string(),
    );
    let fxc = std::env::var("DDON_FXC").ok();
    let mut args = vec!["shader", "hlsl", &input, "--out", &out];
    if let Some(fxc) = &fxc {
        args.extend(["--fxc", fxc]);
    }
    let (result, printed) = run_cli(&args);
    assert!(result.is_ok(), "{}: {result:?}", file.name);
    for line in printed.lines().filter(|line| !line.starts_with("wrote")).take(40) {
        eprintln!("conformance: shader hlsl {}: {line}", file.name);
    }
}

/// The package's programs extracted to files and packed back through the CLI, byte for byte,
/// counted by stage; on the PC, how many disassemble with the `fxc` `DDON_FXC` names or the
/// one on PATH.
fn programs_round_trip(file: &PackageFile, layout: Layout) {
    let folder = tempfile::TempDir::new().expect("a temporary folder");
    let input = folder.path().join("in.spkg");
    std::fs::write(&input, &file.bytes).expect("the package writes");
    let (input, out, packed) = (
        input.display().to_string(),
        folder.path().join("programs").display().to_string(),
        folder.path().join("out.spkg").display().to_string(),
    );
    let fxc = std::env::var("DDON_FXC").ok();
    let layout_name = layout.to_string();
    let mut args = vec![
        "shader",
        "extract",
        &input,
        "--out",
        &out,
        "--layout",
        &layout_name,
    ];
    if layout == Layout::Pc {
        args.push("--disasm");
        if let Some(fxc) = &fxc {
            args.extend(["--fxc", fxc]);
        }
    }
    let (result, printed) = run_cli(&args);
    assert!(result.is_ok(), "{}: {result:?}", file.name);
    let (result, _) = run_cli(&[
        "shader",
        "pack",
        &input,
        &out,
        "--out",
        &packed,
        "--layout",
        &layout_name,
    ]);
    assert!(result.is_ok(), "{}: {result:?}", file.name);
    same(
        &std::fs::read(&packed).expect("the package was written"),
        &file.bytes,
        "a package packed from its programs",
    );
    let counts: Vec<&str> = printed
        .lines()
        .filter(|line| !line.starts_with("wrote"))
        .collect();
    eprintln!(
        "conformance: shader extract ({layout}) {}: {}; packed back byte for byte",
        file.name,
        counts.join(", ")
    );
}

/// Fails with the first byte where `written` differs from `read`.
fn same(written: &[u8], read: &[u8], what: &str) {
    let first = written.iter().zip(read).position(|(a, b)| a != b);
    assert!(
        written == read,
        "{what} writes back differently: {} bytes for {}, first at {first:?}",
        written.len(),
        read.len()
    );
}

fn report(name: &str, package: &ShaderPackage, layout: Layout) {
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

/// How many of the models' primitives have an input-layout handle whose low 12 bits index an
/// input layout of `effect` with the primitive's vertex stride, of how many.
fn resolve(effect: &Effect, paths: &[PathBuf]) -> (usize, usize) {
    let (mut resolved, mut primitives) = (0, 0);
    for path in paths
        .iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "mod"))
    {
        let bytes = std::fs::read(path).expect("the model reads");
        let Ok(ModelFile::V210(model)) = ModelFile::read(&bytes, Layout::Pc) else {
            continue;
        };
        for primitive in &model.primitives {
            primitives += 1;
            let slot = usize::try_from(primitive.inputlayout & 0xfff).expect("12 bits");
            let layout = effect.objects.get(slot).and_then(Option::as_ref);
            let layout = layout.and_then(|object| match &object.body {
                ObjectBody::InputLayout(layout) => Some(layout),
                _ => None,
            });
            if layout.is_some_and(|layout| layout.stride == u16::from(primitive.vertex_stride)) {
                resolved += 1;
            }
        }
    }
    (resolved, primitives)
}
