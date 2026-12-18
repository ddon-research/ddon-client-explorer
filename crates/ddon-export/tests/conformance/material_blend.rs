//! Materials exported as their blend and depth states draw them: the player body's alpha modes
//! by material, the makeup layer drawn over the face with the depth test and no depth write, and
//! an additive material listed as not applied.

use ddon_export::model::{Container, Exported, Source, TextureLookup, export};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::material::Material;
use ddon_client::model::ModelFile;
use ddon_client::shader::{Effect, Shader};
use crate::support::ddon_client_fs::{ClientDirs, ClientFolder};
use gltf::material::AlphaMode;
use std::path::Path;

/// The effect file's path under a client's native folder.
const EFFECT: &str = "usershader/DDOShaderPackage.mfx";
/// The male player body with its face, under `rom`.
const BODY: &str = "Human/obj/pl/pl000000/model/pl000000_00";
/// A makeup layer drawn over the face.
const MAKEUP: &str = "character_edit_common/obj/mk/mk120000/model/mk120000";
/// An enemy with an additive material.
const ADDITIVE: &str = "EM/EM022000/obj/em/em022000/model/em022000";

/// The model at `stem` under `rom` exported with its material file.
fn exported(rom: &Path, stem: &str, effect: &Effect) -> Exported {
    let path = rom.join(stem);
    let bytes = crate::support::read(path.with_extension("mod")).expect("the model reads");
    let model = match ModelFile::read(&bytes, Layout::Pc) {
        Ok(ModelFile::V210(model)) => Some(model),
        _ => None,
    }
    .expect("a version 210 model");
    let bytes = crate::support::read(path.with_extension("mrl")).expect("the material file reads");
    let materials = match Material::read(&bytes, Layout::Pc) {
        Ok(Material::V34(materials)) => Some(materials),
        _ => None,
    }
    .expect("a version 34 material file");
    let no_texture = |_: &str| {
        TextureLookup::from(Err(ddon_client::resolve::LookupError::Missing(
            "not read here".to_owned(),
        )))
    };
    let source = Source {
        model: &model,
        layout: Layout::Pc,
        effect,
        materials: Some(&materials),
        texture: &no_texture,
    };
    export(&source, Container::Glb, "model").expect("the model exports")
}

/// Each material's alpha mode and cutoff, in slot order.
fn alpha_modes(exported: &Exported) -> Vec<(AlphaMode, Option<f32>)> {
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("the document validates");
    gltf.document
        .materials()
        .take(exported.sidecar.materials.len())
        .map(|material| (material.alpha_mode(), material.alpha_cutoff()))
        .collect()
}

/// Material `slot`'s `extras.draw`.
fn draw(exported: &Exported, slot: usize) -> serde_json::Value {
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("the document validates");
    let material = gltf.document.materials().nth(slot).expect("the material");
    let extras = material.extras().as_ref().expect("the material's extras");
    let extras: serde_json::Value = serde_json::from_str(extras.get()).expect("JSON extras");
    extras.get("draw").cloned().expect("the draw states")
}

#[test]
fn materials_export_as_their_blend_and_depth_states_draw_them() {
    let ClientFolder::Available(ClientDirs { rom, .. }) = ClientFolder::from_env() else {
        eprintln!("conformance: material blend unavailable (DDON_CLIENT_DIR names no folder)");
        return;
    };
    let native = rom.parent().expect("rom's parent").to_path_buf();
    let Ok(bytes) = crate::support::read(native.join(EFFECT)) else {
        eprintln!("conformance: material blend unavailable (no {EFFECT} beside rom)");
        return;
    };
    let shader = Shader::read(&bytes, Layout::Pc).expect("the effect file reads");
    let effect = shader.effect().expect("version 33");

    let body = exported(&rom, BODY, effect);
    let modes = alpha_modes(&body);
    assert_eq!(modes.len(), 19, "the body's materials");
    for (slot, mode) in modes.iter().enumerate() {
        let expected = match slot {
            14..=17 => (AlphaMode::Blend, None),
            13 => (AlphaMode::Mask, Some(96.0 / 255.0)),
            _ => (AlphaMode::Opaque, None),
        };
        assert_eq!(*mode, expected, "the body's material {slot}");
    }
    let over = draw(&body, 14);
    assert_eq!(over["blend"]["state"], "BSBlendAlpha");
    assert_eq!(over["pass"], "PASS_OVERLAP");

    let makeup = exported(&rom, MAKEUP, effect);
    assert_eq!(alpha_modes(&makeup).first(), Some(&(AlphaMode::Blend, None)));
    let layer = draw(&makeup, 0);
    assert_eq!(layer["blend"]["state"], "BSBlendAlpha");
    assert_eq!(
        layer["blend"]["color"],
        serde_json::json!({"src": "SrcAlpha", "dest": "OneMinusSrcAlpha", "op": "Add"})
    );
    assert_eq!(
        layer["depth"],
        serde_json::json!({"state": "DSZTest", "test": "LessEqual", "write": false})
    );
    assert_eq!(layer["draw_pass"], 15);

    let additive = exported(&rom, ADDITIVE, effect);
    let modes = alpha_modes(&additive);
    let added: Vec<usize> = additive
        .sidecar
        .materials
        .iter()
        .enumerate()
        .filter(|(_, map)| {
            map.not_applied
                .iter()
                .any(|why| why.starts_with("blend state BSAddAlpha: SrcAlpha"))
        })
        .map(|(slot, _)| slot)
        .collect();
    assert!(!added.is_empty(), "an additive material");
    for slot in added {
        assert_ne!(modes[slot].0, AlphaMode::Blend, "additive material {slot}");
        assert_eq!(draw(&additive, slot)["blend"]["state"], "BSAddAlpha");
    }
}
