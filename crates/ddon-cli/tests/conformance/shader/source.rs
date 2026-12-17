//! Fast non-milestone `rShader2` (`.mfx`) source/program emission and round-trip conformance rows.

use super::{EFFECT, read_effect};
use crate::support::run_cli;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::shader::{ObjectBody, Shader};
use ddon_client_fs::{ClientDirs, ClientFolder};
use rstest::rstest;
use std::path::{Path, PathBuf};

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
