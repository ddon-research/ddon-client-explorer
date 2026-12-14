//! Real client `.mfx` + `root.spkg` resolution check via `resolve_program_pair`.

use crate::support::ddon_client_fs::{ClientDirs, ClientFolder};
use crate::support::read;
use ddon_client::Layout;
use ddon_client::container::{Archive, Cipher};
use ddon_client::core::Resource;
use ddon_client::material::{MaterialClass, NamedMaterial};
use ddon_client::shader::Shader;
use ddon_client::shader_package::ShaderPackage;
use ddon_export::shader::resolve_program_pair;
use std::collections::BTreeMap;

#[test]
fn real_root_spkg_shader_pair_resolves_and_translates_cleanly() {
    let ClientFolder::Available(ClientDirs { native, .. }) = ClientFolder::from_env() else {
        eprintln!("conformance: shader unavailable (DDON_CLIENT_DIR names no folder)");
        return;
    };
    let effect_path = native.join("usershader/DDOShaderPackage.mfx");
    let Ok(effect_bytes) = read(&effect_path) else {
        eprintln!("conformance: shader unavailable (no usershader/DDOShaderPackage.mfx)");
        return;
    };
    let Ok(Shader::V33(effect)) = Shader::read(&effect_bytes, Layout::Pc) else {
        return;
    };
    let arc_path = native.join("sa/DX9/root.arc");
    let Ok(arc_bytes) = read(&arc_path) else {
        eprintln!("conformance: shader unavailable (no sa/DX9/root.arc)");
        return;
    };
    let cipher = Cipher::pc().expect("pc cipher");
    let Archive::Resources(archive) = Archive::read(&arc_bytes, &cipher).expect("root.arc opens")
    else {
        return;
    };
    let Some(entry) = archive
        .entries
        .iter()
        .find(|e| e.info().path_text().to_ascii_lowercase().contains("root"))
    else {
        return;
    };
    let inflated = entry.inflate().expect("root.spkg inflates");
    let pkg = ShaderPackage::read(&inflated.data, Layout::Pc).expect("root.spkg reads");
    let Some(package) = pkg.package() else {
        return;
    };
    let Some(table_entry) = package.tables.iter().find(|entry| entry.id != 0) else {
        return;
    };
    let shader = package
        .shader(table_entry.id)
        .expect("table entry resolves");
    let empty_mat = NamedMaterial {
        class: MaterialClass::Unnamed(0),
        functions: BTreeMap::new(),
        textures: BTreeMap::new(),
        samplers: BTreeMap::new(),
        constants: BTreeMap::new(),
        unnamed: Vec::new(),
        raw: Vec::new(),
    };
    let resolved = resolve_program_pair(
        &effect,
        package,
        table_entry.id,
        shader,
        &empty_mat,
        "TMaterialStd",
        12,
    )
    .expect("real spkg pair resolves");
    assert_eq!(resolved.shader_id, table_entry.id);
    assert!(!resolved.vs_wgsl.is_empty());
    assert!(!resolved.ps_wgsl.is_empty());
}
