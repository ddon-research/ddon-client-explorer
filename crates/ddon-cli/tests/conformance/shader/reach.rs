//! `shader_reach` and `shader_enum` conformance rows against PC client archives and `root.spkg`.

use super::pc_shader_inputs;
use crate::support::run_cli;
use ddon_client::Layout;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::index::ByteSource;
use ddon_client_fs::{ClientDirs, ClientFolder};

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
    let index = ddon_client_fs::ArchiveIndex::build(&source, &names, &cipher, sample_build);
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
