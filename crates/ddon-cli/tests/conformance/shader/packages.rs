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

#[test]
fn launcher_spkg_round_trips_and_resolves_default_requests() {
    let Some(inputs) = super::pc_shader_inputs() else {
        return;
    };
    let native = inputs
        .rom
        .parent()
        .map_or_else(PathBuf::new, Path::to_path_buf);
    let file = archive_package(&native.join("sa/DX9/launcher.arc"), "launcher", Layout::Pc);
    let core = file.package.package().expect("version 36");
    assert_eq!(core.shaders.len(), 25, "launcher shader count");
    assert_eq!(core.vertex.len(), 12, "launcher VS count");
    assert_eq!(core.pixel.len(), 24, "launcher PS count");
    assert_eq!(core.inputs.len(), 9, "launcher ia_list count");
    assert_eq!(core.tables.len(), 27, "launcher request table count");

    let states = ddon_client::shader_package::key::States::defaults(&inputs.effect);
    for (tech_name, pass_idx, layout, encode_targets, expected_shader) in [
        ("TSystem", 24usize, 2_884_521_984u32, 0u32, 3usize),
        ("TDummy", 0usize, 3_435_610_112u32, 5u32, 10usize),
        ("TSystem", 14usize, 2_141_671_424u32, 0u32, 15usize),
    ] {
        let tech = inputs
            .effect
            .object_by_handle(ddon_client::shader::object_id(tech_name.as_bytes()) << 12)
            .expect("technique in DDOShaderPackage.mfx");
        let passes = tech.passes().expect("technique passes");
        let head = ddon_client::shader_package::key::RequestHead {
            layouts: [layout, 0, 0, 0],
            encode_targets,
        };
        let words = ddon_client::shader_package::key::request_words(
            &inputs.effect,
            &passes[pass_idx],
            &states,
            &head,
        )
        .expect("request words");
        let id = ddon_client::shader_package::key::shader_id(&words);
        let shader = core.shader(id).expect("request resolves in launcher.spkg");
        let idx = core
            .shaders
            .iter()
            .position(|candidate| std::ptr::eq(candidate, shader));
        assert_eq!(idx, Some(expected_shader), "{tech_name}:{pass_idx}");
    }
}

fn verify_solved_hit(
    effect: &Effect,
    core: &ddon_client::shader_package::Package,
    hit: &serde_json::Value,
) {
    let req_id = hit["request_id"].as_u64().expect("request_id");
    let tech_name = hit["technique"].as_str().expect("technique");
    let pass_idx = usize::try_from(hit["pass"].as_u64().expect("pass")).expect("pass usize");
    let encode_targets =
        u32::try_from(hit["encode_targets"].as_u64().expect("encode_targets")).expect("et u32");
    let layout_arr = hit["layouts"].as_array().expect("layouts");
    assert_eq!(layout_arr.len(), 4, "layouts must hold 4 streams");
    let mut layouts = [0u32; 4];
    for (dst, val) in layouts.iter_mut().zip(layout_arr) {
        *dst = u32::try_from(val.as_u64().expect("layout")).expect("layout u32");
    }
    let expected_shader_index =
        usize::try_from(hit["shader_index"].as_u64().expect("shader_index")).expect("usize");
    let mut states = ddon_client::shader_package::key::States::defaults(effect);
    for key in ["fn_choices", "tex_choices"] {
        for pair in hit[key].as_array().expect(key) {
            let slot = usize::try_from(pair[0].as_u64().expect("slot")).expect("slot usize");
            let crc = u32::try_from(pair[1].as_u64().expect("crc")).expect("crc u32");
            states.set(slot, crc).expect("set state");
        }
    }
    let tech = effect
        .object_by_handle(ddon_client::shader::object_id(tech_name.as_bytes()) << 12)
        .expect("technique in effect");
    let passes = tech.passes().expect("passes");
    let head = ddon_client::shader_package::key::RequestHead {
        layouts,
        encode_targets,
    };
    let words =
        ddon_client::shader_package::key::request_words(effect, &passes[pass_idx], &states, &head)
            .expect("request_words");
    assert_eq!(ddon_client::shader_package::key::shader_id(&words), req_id);
    let shader = core
        .shader(req_id)
        .expect("solved request_id exists in launcher.spkg");
    let resolved_index = core
        .shaders
        .iter()
        .position(|candidate| std::ptr::eq(candidate, shader));
    assert_eq!(resolved_index, Some(expected_shader_index));
}

#[test]
fn shader_solve_launcher_spkg_cryptographically_verifies_hit() {
    let Some(inputs) = super::pc_shader_inputs() else {
        return;
    };
    let native = inputs
        .rom
        .parent()
        .map_or_else(PathBuf::new, Path::to_path_buf);
    let file = archive_package(&native.join("sa/DX9/launcher.arc"), "launcher", Layout::Pc);
    let dir = tempfile::TempDir::new().expect("tempdir");
    let spkg_path = dir.path().join("launcher.spkg");
    let out_dir = dir.path().join("solve");
    std::fs::write(&spkg_path, &file.bytes).expect("write launcher.spkg");
    let spkg_arg = spkg_path.display().to_string();
    let effect_arg = native.join(EFFECT).display().to_string();
    let out_arg = out_dir.display().to_string();
    let (res, printed) = run_cli(&[
        "shader",
        "solve",
        &spkg_arg,
        "--effect",
        &effect_arg,
        "--tier",
        "small",
        "--budget",
        "5000",
        "-o",
        &out_arg,
    ]);
    assert!(res.is_ok(), "shader solve failed: {res:?}\n{printed}");
    let solved_bytes = std::fs::read(out_dir.join("solved.json")).expect("solved.json exists");
    let solved: serde_json::Value = serde_json::from_slice(&solved_bytes).expect("valid json");
    let proven = solved["summary"]["proven_requests"]
        .as_u64()
        .expect("proven_requests count");
    assert!(proven > 0, "expected proven requests on launcher.spkg");
    let hit = solved["hits"]
        .as_array()
        .and_then(|arr| arr.first())
        .expect("at least one solved hit");
    let core = file.package.package().expect("version 36");
    verify_solved_hit(&inputs.effect, core, hit);
}
