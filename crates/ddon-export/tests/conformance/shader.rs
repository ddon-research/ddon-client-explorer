//! Real client `.mfx` + `root.spkg` resolution checks via `resolve_program_pair` and
//! `resolve_spkg_binding_with_textures` (texture CRC + half-pixel offset zeroing).

use crate::support::ddon_client_fs::{ClientDirs, ClientFolder};
use crate::support::read;
use ddon_client::Layout;
use ddon_client::container::{Archive, Cipher};
use ddon_client::core::Resource;
use ddon_client::material::{EffectNames, Material, MaterialClass, NamedMaterial, TextureRef};
use ddon_client::shader::{Effect, Shader};
use ddon_client::shader_package::ShaderPackage;
use ddon_client::shader_package::key::TextureUsage;
use ddon_export::shader::{
    SpkgTextureFormat, TechniqueSelector, draw_state_for_material_info, resolve_program_pair,
    resolve_spkg_binding_with_textures,
};
use std::collections::BTreeMap;
use std::path::Path;

fn load_pc_effect_and_root_spkg() -> Option<(ClientDirs, Effect, ShaderPackage)> {
    let ClientFolder::Available(dirs) = ClientFolder::from_env() else {
        eprintln!("conformance: shader unavailable (DDON_CLIENT_DIR names no folder)");
        return None;
    };
    let effect_path = dirs.native.join("usershader/DDOShaderPackage.mfx");
    let Ok(effect_bytes) = read(&effect_path) else {
        eprintln!("conformance: shader unavailable (no usershader/DDOShaderPackage.mfx)");
        return None;
    };
    let Shader::V33(effect) = Shader::read(&effect_bytes, Layout::Pc).ok()? else {
        return None;
    };
    let arc_path = dirs.native.join("sa/DX9/root.arc");
    let Ok(arc_bytes) = read(&arc_path) else {
        eprintln!("conformance: shader unavailable (no sa/DX9/root.arc)");
        return None;
    };
    let cipher = Cipher::pc().expect("pc cipher");
    let Archive::Resources(archive) = Archive::read(&arc_bytes, &cipher).expect("root.arc opens")
    else {
        return None;
    };
    let entry = archive
        .entries
        .iter()
        .find(|e| e.info().path_text().to_ascii_lowercase().contains("root"))?;
    let inflated = entry.inflate().expect("root.spkg inflates");
    let pkg = ShaderPackage::read(&inflated.data, Layout::Pc).expect("root.spkg reads");
    Some((dirs, effect, pkg))
}

fn read_tex_format(rom: &Path, mrl_dir: &Path, path_text: &str) -> Option<SpkgTextureFormat> {
    let mut rel = std::path::PathBuf::from(path_text.replace('\\', "/"));
    if rel.extension().is_none() {
        rel.set_extension("tex");
    }
    let mut bytes = None;
    let mut dir = Some(mrl_dir);
    while let Some(d) = dir {
        let candidate = d.join(&rel);
        if let Ok(read_bytes) = read(&candidate) {
            bytes = Some(read_bytes);
            break;
        }
        if d == rom {
            break;
        }
        dir = d.parent();
    }
    let bytes = bytes?;
    let head = bytes.get(..0x10)?;
    if &head[..4] != b"TEX\0" {
        return None;
    }
    let version = u16::from_le_bytes([head[4], head[5]]);
    if version != 0x209d && version != 0xa09d {
        return None;
    }
    let render_target = version == 0xa09d || (head[0x0f] & 0x40) != 0;
    Some(SpkgTextureFormat {
        format: head[0x0d],
        usage: if render_target {
            TextureUsage::RENDER_TARGET
        } else {
            TextureUsage::DEFAULT
        },
    })
}

#[test]
fn real_root_spkg_shader_pair_resolves_and_translates_cleanly() {
    let Some((_, effect, pkg)) = load_pc_effect_and_root_spkg() else {
        return;
    };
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

#[test]
fn real_material_resolves_texture_crcs_and_zeros_half_pixel_offset() {
    let Some((dirs, effect, pkg)) = load_pc_effect_and_root_spkg() else {
        return;
    };
    let mrl_path = dirs
        .rom
        .join("effect_event/effect/mod/cm/m_cm09_07/m_cm09_07_00.mrl");
    let Ok(mrl_bytes) = read(&mrl_path) else {
        eprintln!(
            "conformance: shader unavailable (no {})",
            mrl_path.display()
        );
        return;
    };
    let materials = match Material::read(&mrl_bytes, Layout::Pc).expect("mrl reads") {
        Material::V34(materials) => Some(materials),
        Material::Unknown { .. } => None,
    }
    .expect("expected v34 mrl");
    let names = EffectNames::new(&effect);
    let named = materials.named(0, &names).expect("material 0 named");
    let class = match &named.class {
        MaterialClass::Named(class) => Some(class),
        MaterialClass::Unnamed(_) => None,
    }
    .expect("expected named material class");
    let mrl_dir = mrl_path.parent().expect("mrl parent");
    let mut texture_formats = BTreeMap::new();
    for (slot, tref) in &named.textures {
        if let TextureRef::Path(path_text) = tref {
            let text = String::from_utf8_lossy(path_text.as_bytes());
            if let Some(fmt) = read_tex_format(&dirs.rom, mrl_dir, &text) {
                texture_formats.insert(slot.clone(), fmt);
            }
        }
    }
    assert!(
        !texture_formats.is_empty(),
        "expected real .tex headers beside {}",
        mrl_path.display()
    );

    let draw_state = draw_state_for_material_info(&materials.materials[0], 0, 0);
    let binding = resolve_spkg_binding_with_textures(
        &effect,
        &pkg,
        TechniqueSelector::Name(&class.technique),
        &named,
        &draw_state,
        &texture_formats,
    )
    .expect("m_cm09_07_00.mrl[0] resolves with real .tex CRCs");

    let core = pkg.package().expect("v36 package");
    assert!(core.shader(binding.shader_id).is_ok());
    assert!(!binding.vs_wgsl.is_empty());
    assert!(!binding.ps_wgsl.is_empty());
    assert!(
        binding.samplers.iter().any(|s| s.texture_ref.is_some()),
        "expected bound sampler texture ref"
    );
    let half_pixel_reg = binding
        .matrix_slots
        .half_pixel_offset
        .expect("expected fScreenHalfPixelOffset register in CTAB");
    let half_pixel_val = binding
        .vs_float_constants
        .iter()
        .find(|(reg, _)| *reg == half_pixel_reg)
        .map(|(_, val)| *val);
    assert_eq!(
        half_pixel_val,
        Some([0.0, 0.0, 0.0, 0.0]),
        "fScreenHalfPixelOffset register c{half_pixel_reg} must be zeroed"
    );
    eprintln!(
        "conformance: ddon-export shader: m_cm09_07_00.mrl[0] ({}) resolved id={:#018x} with {} .tex CRCs and c{half_pixel_reg} zeroed",
        class.technique,
        binding.shader_id,
        texture_formats.len(),
    );
}
