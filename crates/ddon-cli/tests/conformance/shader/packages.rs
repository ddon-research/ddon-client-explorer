//! Milestone package round-trip, program extract/pack, HLSL proof, and model input-layout
//! resolution checks.

use super::{
    Checked, EFFECT, PackageFile, archive_package, difference, packages, read_effect, replay,
    report,
};
use crate::support::{run_cli, walked};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::model::ModelFile;
use ddon_client::shader::{Effect, ObjectBody};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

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
    let _ = archive_package;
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
