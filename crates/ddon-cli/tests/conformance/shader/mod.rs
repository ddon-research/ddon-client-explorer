//! The shader files beside `rom`: the effect file (`nativePC/usershader`) and the shader
//! packages in `nativePC/sa/DX9`'s archives read and write back byte for byte, with their
//! counts, their programs extract to files and pack back byte for byte, and the models'
//! input-layout handles resolve through the effect file's layouts.
//! The PS4 client's (`DDON_PS4_CLIENT_DIR`, its `nativePS4`) read through the PS4 layout.

mod hlsl_verify;

use crate::support::{run_cli, walked};
use ddon_client::container::{Archive, Cipher};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::index::ByteSource;
use ddon_client::model::ModelFile;
use ddon_client::shader::{Effect, ObjectBody, Shader};
use ddon_client::shader_package::ShaderPackage;
use ddon_client_fs::{ClientDirs, ClientFolder};
use rayon::prelude::*;
use rstest::rstest;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Shared PC effect + `root.spkg` fixture for non-destructive conformance rows.
pub(crate) struct PcShaderInputs {
    pub(crate) rom: PathBuf,
    pub(super) effect_path: PathBuf,
    pub(crate) effect: Effect,
    pub(crate) package: ddon_client::shader_package::Package,
    pub(super) root_spkg_bytes: Vec<u8>,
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

/// The effect file's path under a client's native folder.
const EFFECT: &str = "usershader/DDOShaderPackage.mfx";

#[test]
#[ignore = "milestone: every model's input layouts"]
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
        check_packages(&packages(&path, Layout::Pc), Layout::Pc);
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
        check_packages(&packages(&path, Layout::Ps4), Layout::Ps4);
    }
}

/// Each package reported, its programs extracted and packed back and, on the PC, decompiled
/// to HLSL. The packages are checked in parallel; their reports and failures follow the
/// archive's order, so the first failure is the first package's in it.
fn check_packages(files: &[PackageFile], layout: Layout) {
    let checked: Vec<(Checked, Option<Checked>)> = files
        .par_iter()
        .map(|file| {
            let programs = programs_round_trip(file, layout);
            let hlsl = (layout == Layout::Pc).then(|| hlsl_proof(file));
            (programs, hlsl)
        })
        .collect();
    for (file, (programs, hlsl)) in files.iter().zip(checked) {
        report(&file.name, &file.package, layout);
        replay(&programs);
        if let Some(hlsl) = &hlsl {
            replay(hlsl);
        }
    }
}

/// A check's report lines, or the message it fails with.
type Checked = Result<Vec<String>, String>;

/// Prints a check's report lines, or fails with its message.
fn replay(checked: &Checked) {
    match checked {
        Ok(lines) => lines.iter().for_each(|line| eprintln!("{line}")),
        Err(message) => assert!(checked.is_ok(), "{message}"),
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
    pub(super) bytes: Vec<u8>,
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

/// The package's programs decompiled to HLSL through the CLI and, with the `fxc` `DDON_FXC`
/// names or the one on PATH, compiled back and compared: the counts and the classes of
/// difference, as `shader hlsl` prints them.
fn hlsl_proof(file: &PackageFile) -> Checked {
    let folder = tempfile::TempDir::new().map_err(|error| format!("a temporary folder: {error:?}"))?;
    let input = folder.path().join("in.spkg");
    std::fs::write(&input, &file.bytes).map_err(|error| format!("the package writes: {error:?}"))?;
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
    if result.is_err() {
        return Err(format!("{}: {result:?}", file.name));
    }
    let lines = printed.lines().filter(|line| !line.starts_with("wrote"));
    Ok(lines
        .take(40)
        .map(|line| format!("conformance: shader hlsl {}: {line}", file.name))
        .collect())
}

/// The package's programs extracted to files and packed back through the CLI, byte for byte,
/// counted by stage; on the PC, how many disassemble with the `fxc` `DDON_FXC` names or the
/// one on PATH.
fn programs_round_trip(file: &PackageFile, layout: Layout) -> Checked {
    let folder = tempfile::TempDir::new().map_err(|error| format!("a temporary folder: {error:?}"))?;
    let input = folder.path().join("in.spkg");
    std::fs::write(&input, &file.bytes).map_err(|error| format!("the package writes: {error:?}"))?;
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
    if result.is_err() {
        return Err(format!("{}: {result:?}", file.name));
    }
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
    if result.is_err() {
        return Err(format!("{}: {result:?}", file.name));
    }
    difference(
        &std::fs::read(&packed).map_err(|error| format!("the package was written: {error:?}"))?,
        &file.bytes,
        "a package packed from its programs",
    )?;
    let counts: Vec<&str> = printed
        .lines()
        .filter(|line| !line.starts_with("wrote"))
        .collect();
    Ok(vec![format!(
        "conformance: shader extract ({layout}) {}: {}; packed back byte for byte",
        file.name,
        counts.join(", ")
    )])
}

/// Fails with the first byte where `written` differs from `read`.
fn same(written: &[u8], read: &[u8], what: &str) {
    replay(&difference(written, read, what).map(|()| Vec::new()));
}

/// The message naming the first byte where `written` differs from `read`, when it does.
fn difference(written: &[u8], read: &[u8], what: &str) -> Result<(), String> {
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
    // The models are read in parallel; their counts are summed in the paths' order, so the
    // first that does not read is the first in path order.
    let counted: Vec<std::io::Result<(usize, usize)>> = paths
        .par_iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "mod"))
        .map(|path| std::fs::read(path).map(|bytes| resolved_in(effect, &bytes)))
        .collect();
    let (mut resolved, mut primitives) = (0, 0);
    for counts in counted {
        let (model_resolved, model_primitives) = counts.expect("the model reads");
        resolved += model_resolved;
        primitives += model_primitives;
    }
    (resolved, primitives)
}

/// How many of one model's primitives resolve through `effect`, of how many; none for a model
/// of another version.
fn resolved_in(effect: &Effect, bytes: &[u8]) -> (usize, usize) {
    let Ok(ModelFile::V210(model)) = ModelFile::read(bytes, Layout::Pc) else {
        return (0, 0);
    };
    let resolved = model.primitives.iter().filter(|primitive| {
        let slot = usize::try_from(primitive.inputlayout & 0xfff).expect("12 bits");
        let layout = effect.objects.get(slot).and_then(Option::as_ref);
        let layout = layout.and_then(|object| match &object.body {
            ObjectBody::InputLayout(layout) => Some(layout),
            _ => None,
        });
        layout.is_some_and(|layout| layout.stride == u16::from(primitive.vertex_stride))
    });
    (resolved.count(), model.primitives.len())
}

/// Every function of the PC effect file writes as HLSL from its statement tree through
/// `shader source`, none naming what the tree does not resolve, in both the tree dialect and
/// Direct3D 9.
#[rstest]
#[case::tree("tree", "1815 written (0 naming what the tree does not resolve), 0 refused\n")]
#[case::direct3d9("d3d9", "1815 written (0 naming what the tree does not resolve), 0 refused\n")]
fn every_function_of_the_effect_file_writes_as_hlsl(#[case] dialect: &str, #[case] counts: &str) {
    let ClientFolder::Available(ClientDirs { rom, .. }) = ClientFolder::from_env() else {
        eprintln!("conformance: shader source unavailable (DDON_CLIENT_DIR names no folder)");
        return;
    };
    let effect = rom
        .parent()
        .map_or_else(PathBuf::new, Path::to_path_buf)
        .join(EFFECT);
    let folder = tempfile::TempDir::new().expect("a temporary folder");
    let out = folder.path().join("functions.hlsl");
    let (result, output) = run_cli(&[
        "shader",
        "source",
        &effect.display().to_string(),
        "--out",
        &out.display().to_string(),
        "--dialect",
        dialect,
    ]);
    assert!(result.is_ok(), "{result:?}: {output}");
    eprintln!("conformance: shader source ({dialect}): {output}");
    let first = output.lines().next().unwrap_or_default();
    assert_eq!(format!("{first}\n"), format!("1815 functions: {counts}"));
    let refused = output.lines().skip(1);
    assert!(
        refused.clone().all(|line| line.contains("has no Direct3D 9 form")),
        "{output}"
    );
    let written = std::fs::read_to_string(&out).expect("functions.hlsl reads");
    if dialect == "tree" {
        assert!(written.contains(": ScreenPosition;"), "tree preserves MFX semantics");
        assert!(written.contains(": UV_Primary;"), "tree preserves MFX semantics");
    } else {
        assert!(!written.contains(": ScreenPosition;"), "d3d9 lowers ScreenPosition");
        assert!(!written.contains(": UV_Primary;"), "d3d9 lowers UV_Primary");
    }
}

/// Every pass's vertex and pixel stage of the PC effect file writes as one program through
/// `shader programs`, its function slots at their defaults: the 496 pass stages name 300
/// programs, and every one writes.
#[test]
fn every_pass_stage_writes_as_a_program() {
    let ClientFolder::Available(ClientDirs { rom, .. }) = ClientFolder::from_env() else {
        eprintln!("conformance: shader programs unavailable (DDON_CLIENT_DIR names no folder)");
        return;
    };
    let effect = rom
        .parent()
        .map_or_else(PathBuf::new, Path::to_path_buf)
        .join(EFFECT);
    let folder = tempfile::TempDir::new().expect("a temporary folder");
    let (result, output) = run_cli(&[
        "shader",
        "programs",
        &effect.display().to_string(),
        "--out",
        &folder.path().display().to_string(),
    ]);
    assert!(result.is_ok(), "{result:?}: {output}");
    eprintln!("conformance: shader programs: {output}");
    let first = output.lines().next().unwrap_or_default();
    assert_eq!(first, "496 pass stages: 300 programs written, 0 refused");
    assert_eq!(output.lines().count(), 1, "{output}");
    let listing = std::fs::read_to_string(folder.path().join("programs.tsv")).expect("the list");
    assert_eq!(listing.lines().count(), 496);

    // Custom MFX semantics and pixel SV_Position are lowered to SM3 semantics in pass programs.
    let ps_stencil =
        std::fs::read_to_string(folder.path().join("1073_ps.hlsl")).expect("1073_ps.hlsl");
    assert!(ps_stencil.contains(": VPOS"), "{ps_stencil}");
    assert!(!ps_stencil.contains(": POSITION"), "{ps_stencil}");

    let vs_filter =
        std::fs::read_to_string(folder.path().join("1239_vs.hlsl")).expect("1239_vs.hlsl");
    assert!(!vs_filter.contains("ScreenPosition"), "{vs_filter}");
    assert!(vs_filter.contains(": POSITION;"), "{vs_filter}");

    let ps_dummy =
        std::fs::read_to_string(folder.path().join("1578_ps.hlsl")).expect("1578_ps.hlsl");
    assert!(!ps_dummy.contains("UV_Primary"), "{ps_dummy}");
    assert!(!ps_dummy.contains("WorldNormal"), "{ps_dummy}");
}

/// The PC effect file reads and writes back byte for byte, with every object other than a
/// function read field by field.
#[test]
fn the_effect_file_round_trips_with_every_non_function_object_typed() {
    let ClientFolder::Available(ClientDirs { rom, .. }) = ClientFolder::from_env() else {
        eprintln!("conformance: rShader2 unavailable (DDON_CLIENT_DIR names no folder)");
        return;
    };
    let path = rom
        .parent()
        .map_or_else(PathBuf::new, Path::to_path_buf)
        .join(EFFECT);
    let bytes = std::fs::read(path).expect("the PC effect file reads");
    let effect = read_effect(&bytes, Layout::Pc);
    let mut bodies: std::collections::BTreeMap<&'static str, usize> =
        std::collections::BTreeMap::new();
    let mut kept_non_function: std::collections::BTreeMap<&'static str, usize> =
        std::collections::BTreeMap::new();
    for object in effect.objects.iter().flatten() {
        let name = match &object.body {
            ObjectBody::InputLayout(_) => "input_layout",
            ObjectBody::ConstantBuffer(_) => "constant_buffer",
            ObjectBody::Blend(_) => "blend",
            ObjectBody::DepthStencil(_) => "depth_stencil",
            ObjectBody::Structure(_) => "structure",
            ObjectBody::Technique(_) => "technique",
            ObjectBody::Texture(_) => "texture",
            ObjectBody::Sampler(_) => "sampler",
            ObjectBody::SamplerCmp(_) => "sampler_cmp",
            ObjectBody::Rasterizer(_) => "rasterizer",
            ObjectBody::Function(_) => "function",
            ObjectBody::Kept(_) => {
                if object.kind != ddon_client::shader::FUNCTION {
                    let kind = object.kind_name().unwrap_or("other");
                    *kept_non_function.entry(kind).or_default() += 1;
                }
                "kept"
            }
        };
        *bodies.entry(name).or_default() += 1;
    }
    eprintln!(
        "conformance: rShader2 (pc): bodies {bodies:?}, string_pool {} texts, kept non-function \
         {kept_non_function:?}",
        effect.string_pool.len()
    );
    assert!(
        kept_non_function.is_empty(),
        "non-function objects kept as bytes: {kept_non_function:?}"
    );
}

/// The PC effect file reads and writes back byte for byte with every object typed (zero kept
/// objects and zero kept bytes), round-trips through JSON, and relays out pointers when a
/// function is edited past its original length.
#[test]
fn the_effect_file_round_trips_with_every_object_typed_and_zero_kept_bytes() {
    let ClientFolder::Available(ClientDirs { rom, .. }) = ClientFolder::from_env() else {
        eprintln!("conformance: rShader2 unavailable (DDON_CLIENT_DIR names no folder)");
        return;
    };
    let path = rom
        .parent()
        .map_or_else(PathBuf::new, Path::to_path_buf)
        .join(EFFECT);
    let bytes = std::fs::read(path).expect("the PC effect file reads");
    assert_eq!(bytes.len(), 1_315_517);
    let effect = read_effect(&bytes, Layout::Pc);
    let mut function_objects = 0usize;
    let mut kept_objects = 0usize;
    let mut kept_bytes = 0usize;
    for object in effect.objects.iter().flatten() {
        match &object.body {
            ObjectBody::Function(_) => function_objects += 1,
            ObjectBody::Kept(kept) => {
                kept_objects += 1;
                kept_bytes += kept.bytes.len();
            }
            _ => {}
        }
    }
    eprintln!(
        "conformance: rShader2 (pc): {function_objects} functions typed, {kept_objects} kept \
         objects, {kept_bytes} kept bytes"
    );
    assert_eq!(function_objects, 1815);
    assert_eq!(kept_objects, 0);
    assert_eq!(kept_bytes, 0);

    let shader = Shader::V33(effect);
    let json = serde_json::to_string(&shader).expect("serializes to JSON");
    let from_json: Shader = serde_json::from_str(&json).expect("deserializes from JSON");
    assert_eq!(
        from_json.write(Layout::Pc).expect("rewrites after JSON"),
        bytes
    );

    let mut edited = shader;
    let effect_mut = edited.effect_mut().expect("version 33");
    let first_fn = effect_mut
        .objects
        .iter_mut()
        .flatten()
        .find_map(|object| match &mut object.body {
            ObjectBody::Function(function) => Some(function),
            _ => None,
        })
        .expect("at least one function");
    let new_local_index =
        u16::try_from(first_fn.body.locals.len()).expect("local index fits u16");
    let mut extra_local = first_fn.body.ret.clone();
    extra_local.name = Some(ddon_client::Text::from("EditedRelayoutLocal"));
    extra_local.annotations.clear();
    extra_local.initial_values = None;
    first_fn.body.locals.push(extra_local);
    first_fn.body.immediates.push(0x3f80_0000);
    first_fn.objects.push(1);
    first_fn.depends.push(2);
    if let Some(ddon_client::shader::Statement::Block { statements, .. }) =
        &mut first_fn.body.statement
    {
        statements.push(ddon_client::shader::Statement::Declaration {
            variable: new_local_index,
            initializer: None,
        });
    }
    let edited_bytes = edited.write(Layout::Pc).expect("edited effect writes");
    assert!(edited_bytes.len() > bytes.len());
    let reread = Shader::read(&edited_bytes, Layout::Pc).expect("edited effect rereads");
    assert_eq!(
        reread.effect().map(|e| &e.objects),
        edited.effect().map(|e| &e.objects)
    );
}

/// `shader_reach` walks a targeted sample of the PC client's archives in place, reporting
/// reached request IDs out of the package's 7,859 valid table entries, and
/// `shader extract --client` maps them into `programs.json`.
#[test]
fn shader_reach_and_extract_resolve_a_client_archive_sample() {
    let ClientFolder::Available(dirs) = ClientFolder::from_env() else {
        eprintln!("conformance: shader reach sample unavailable (DDON_CLIENT_DIR names no folder)");
        return;
    };
    let folder = tempfile::TempDir::new().expect("a temporary folder");
    let sample = folder.path().join("nativePC");
    let rom = sample.join("rom");
    let sa = sample.join("sa/DX9");
    let usershader = sample.join("usershader");
    std::fs::create_dir_all(&rom).expect("rom");
    std::fs::create_dir_all(&sa).expect("sa");
    std::fs::create_dir_all(&usershader).expect("usershader");
    std::fs::copy(dirs.effect_file(), usershader.join("DDOShaderPackage.mfx")).expect("mfx");
    std::fs::copy(dirs.native.join("sa/DX9/root.arc"), sa.join("root.arc")).expect("root.arc");
    let src = dirs.rom.join("effect_common.arc");
    if src.is_file() {
        std::fs::copy(&src, rom.join("effect_common.arc")).expect("sample arc");
    }

    let sample_dirs = ClientDirs {
        native: sample.clone(),
        rom,
    };
    let cipher = Cipher::pc().expect("pc cipher");
    let source = ddon_client_fs::FsSource::client(&sample_dirs);
    let names = source.names().expect("sample archive names");
    let sample_build = sample_dirs
        .build(|p| std::fs::read(p), None)
        .expect("sample client build");
    let index = ddon_client_fs::ArchiveIndex::build(
        &source,
        &names,
        &cipher,
        sample_build,
    );
    let effect = ddon_client::shader_reach::read_effect(&source).expect("effect");
    let shader_package =
        ddon_client::shader_reach::find_root_package(&index, &source, &cipher).expect("root.spkg");
    let package = shader_package.package().expect("v36 package");
    let report =
        ddon_client::shader_reach::reach_package(&effect, package, &index, &source, &cipher)
            .expect("reach report");
    assert_eq!(report.total_requests, 7859);
    assert!(!report.reached_requests.is_empty());

    let spkg_bytes = shader_package
        .write(Layout::Pc)
        .expect("root.spkg writes");
    let spkg_path = folder.path().join("root.spkg");
    std::fs::write(&spkg_path, &spkg_bytes).expect("write root.spkg");
    let extract_out = folder.path().join("extracted");
    let (result, output) = run_cli(&[
        "shader",
        "extract",
        &spkg_path.display().to_string(),
        "--out",
        &extract_out.display().to_string(),
        "--client",
        &sample.display().to_string(),
    ]);
    assert!(result.is_ok(), "{result:?}: {output}");
    let json_bytes = std::fs::read(extract_out.join("programs.json")).expect("programs.json");
    let listing: serde_json::Value = serde_json::from_slice(&json_bytes).expect("JSON");
    assert_ne!(listing["programs"].as_array().expect("programs").len(), 0);
}

/// `shader_reach` walks every archive of the PC client in place, reporting reached request
/// IDs out of the package's 7,859 valid table entries.
#[test]
#[ignore = "milestone: shader reach over every archive"]
fn shader_reach_reports_the_pc_clients_reached_requests() {
    let ClientFolder::Available(dirs) = ClientFolder::from_env() else {
        eprintln!("conformance: shader reach unavailable (DDON_CLIENT_DIR names no folder)");
        return;
    };
    let cipher = Cipher::pc().expect("pc cipher");
    let source = ddon_client_fs::FsSource::client(&dirs);
    let names = source.names().expect("client archive names");
    let build = dirs
        .build(|p| std::fs::read(p), None)
        .expect("client build");
    let index = ddon_client_fs::ArchiveIndex::build(&source, &names, &cipher, build);
    let effect = ddon_client::shader_reach::read_effect(&source).expect("effect");
    let shader_package =
        ddon_client::shader_reach::find_root_package(&index, &source, &cipher).expect("root.spkg");
    let package = shader_package.package().expect("v36 package");
    let report =
        ddon_client::shader_reach::reach_package(&effect, package, &index, &source, &cipher)
            .expect("reach report");
    eprintln!(
        "conformance: shader_reach: {} of {} requests across {} techniques",
        report.reached_requests.len(),
        report.total_requests,
        report.by_technique.len()
    );
    assert_eq!(report.total_requests, 7859);
    assert!(!report.reached_requests.is_empty());
}

/// `shader_enum` walks two fast Tier-1 techniques (`TMaterialVelocity` and `TMaterialNull`)
/// from the PC effect file against `root.spkg`, reporting exact suffix counts and verifying every
/// matched request ID.
#[test]
fn shader_enumerate_tier1_subset_matches_root_package() {
    let Some(inputs) = pc_shader_inputs() else {
        return;
    };
    let effect = &inputs.effect;
    let core = &inputs.package;

    let report = ddon_client::shader_enum::enumerate_package(
        effect,
        core,
        &ddon_client::shader_enum::EnumConfig {
            mode: ddon_client::shader_enum::FilterMode::PlayoutBloom,
            tier: None,
            techniques: vec![
                "TMaterialVelocity".to_owned(),
                "TMaterialNull".to_owned(),
            ],
            passes: None,
        },
    )
    .expect("enumerate");
    let total_suffixes: u64 = report
        .by_technique
        .values()
        .map(|summary| summary.suffixes_tested)
        .sum();
    eprintln!(
        "conformance: shader_enum tier1 subset: {} hits of {} across {} techniques, {} suffixes",
        report.reached_requests.len(),
        report.total_requests,
        report.by_technique.len(),
        total_suffixes
    );
    assert_eq!(report.total_requests, 7859);
    assert_eq!(report.by_technique.len(), 2);
    assert_eq!(total_suffixes, 1_431_820);
    assert_ne!(report.hits.len(), 0);
    for hit in &report.hits {
        assert!(
            core.shader(hit.request_id).is_ok(),
            "matched id {:016x} in root.spkg",
            hit.request_id
        );
        let words: Vec<u32> = hit
            .head_words
            .iter()
            .chain(&hit.suffix_words)
            .copied()
            .collect();
        assert_eq!(
            ddon_client::shader_package::key::shader_id(&words),
            hit.request_id
        );
    }
}
