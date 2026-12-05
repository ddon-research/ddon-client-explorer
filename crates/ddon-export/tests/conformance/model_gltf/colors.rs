//! The game's materials in the exported documents: how many of the models' materials have a
//! colour mask, a shininess and a montage of their model's path with how many colour sets; and
//! Leo's armour (ab210000, ColorNo 20) exported with its montage and textures, its default
//! variant's texels checked against the colour mask over its maps and set 20's colours.

use crate::support::walked;
use ddon_export::model::{
    Colors, Container, Exported, MaskConstants, Source, color_mask, export_colored,
};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::material::{EffectNames, Material, Materials, NamedMaterial};
use ddon_client::model::{Model, ModelFile};
use ddon_client::montage::color::ItemColor;
use ddon_client::montage::{ModelMontage, Montage};
use ddon_client::shader::{Effect, Shader};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The effect file's path under a client's native folder.
const EFFECT: &str = "usershader/DDOShaderPackage.mfx";
/// Leo's armour, its `ModelParts` and `ColorNo`.
const LEO: &str = "armor/ab210000_00/obj/ab/ab210000/model/ab210000_00";
const LEO_PARTS: u32 = 2;
const LEO_COLOR: i32 = 20;
/// Leo's accessory, the belt.
const BELT: &str = "armor/ac260000_00/obj/ac/ac260000/model/ac260000_00";

#[test]
#[ignore = "milestone: every model's materials"]
fn the_models_materials_are_counted_and_leo_s_armour_is_coloured() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let native = rom.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let Ok(bytes) = crate::support::read(native.join(EFFECT)) else {
        eprintln!("conformance: glTF colours unavailable (no {EFFECT} beside rom)");
        return;
    };
    let shader = Shader::read(&bytes, Layout::Pc).expect("the effect file reads");
    let effect = shader.effect().expect("version 33");
    count(paths, effect);
    leo(&rom, effect);
}

/// What the models' materials hold.
#[derive(Default)]
struct Counts {
    models: usize,
    materials: usize,
    named: usize,
    color_mask_map: usize,
    color_mask: usize,
    shininess: usize,
    with_montage: usize,
    color_num: BTreeMap<u32, usize>,
}

impl Counts {
    fn add(mut self, other: Self) -> Self {
        self.models += other.models;
        self.materials += other.materials;
        self.named += other.named;
        self.color_mask_map += other.color_mask_map;
        self.color_mask += other.color_mask;
        self.shininess += other.shininess;
        self.with_montage += other.with_montage;
        for (sets, count) in other.color_num {
            *self.color_num.entry(sets).or_default() += count;
        }
        self
    }
}

/// Every model's materials, reached by their names in the material file beside it, counted by
/// what they hold, and the montages beside the models by their colour sets.
fn count(paths: &[PathBuf], effect: &Effect) {
    use crate::support::rayon::prelude::*;
    let names = EffectNames::new(effect);
    let counts = paths
        .par_iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "mod"))
        .map(|path| {
            let mut counts = Counts::default();
            let Some(model) = read_model(path) else {
                return counts;
            };
            counts.models = 1;
            let materials = read_materials(&path.with_extension("mrl"));
            for name in &model.materials {
                counts.materials += 1;
                let named = materials.as_ref().and_then(|materials| {
                    let index = materials.find(name.0.as_bytes())?;
                    materials.named(index, &names).ok()
                });
                let Some(named) = named else {
                    continue;
                };
                counts.named += 1;
                counts.color_mask_map += usize::from(named.textures.contains_key("tColorMaskMap"));
                counts.color_mask += usize::from(
                    named.functions.get("FAlbedo").map(String::as_str)
                        == Some("FAlbedoMapAddColorMask"),
                );
                counts.shininess += usize::from(named.constants.contains_key("$Globals.fShininess"));
            }
            if let Some(montage) = read_montage(&path.with_extension("dmt")) {
                counts.with_montage = 1;
                counts.color_num.insert(montage.color_num, 1);
            }
            counts
        })
        .reduce(Counts::default, Counts::add);
    eprintln!(
        "conformance: glTF colours: {} models, {} material names, {} named through the .mrl: \
         {} with a tColorMaskMap, {} whose FAlbedo applies it, {} with $Globals.fShininess",
        counts.models,
        counts.materials,
        counts.named,
        counts.color_mask_map,
        counts.color_mask,
        counts.shininess
    );
    eprintln!(
        "conformance: glTF colours: {} models with a montage of their path; color_num (the \
         variants): {:?}",
        counts.with_montage, counts.color_num
    );
    assert!(counts.color_mask > 0 && counts.with_montage > 0);
}

/// Leo's armour exported with its montage and ColorNo 20: 21 variants, its default variant's
/// texels the colour mask over its maps with set 20's colours, its alpha cut out; and the belt's.
fn leo(rom: &Path, effect: &Effect) {
    let model_path = rom.join(format!("{LEO}.mod"));
    let Some(model) = read_model(&model_path) else {
        eprintln!("conformance: glTF colours: Leo unavailable (no {LEO}.mod)");
        return;
    };
    let materials = read_materials(&model_path.with_extension("mrl")).expect("Leo's .mrl");
    let montage = read_montage(&model_path.with_extension("dmt")).expect("Leo's .dmt");
    let exported = exported(&model, &model_path, &materials, &montage, effect);
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("the document validates");
    let variants = gltf.variants().map_or(0, Iterator::count);
    let color = exported.sidecar.color.clone().expect("the colour sets");
    assert_eq!((variants, color.sets, color.set), (21, 21, Some(20)));
    let material = gltf.materials().next().expect("material 0");
    assert_eq!(material.alpha_mode(), gltf::material::AlphaMode::Mask);
    assert_eq!(material.alpha_cutoff(), Some(121.0 / 255.0));
    let named = materials
        .named(
            materials
                .find(model.materials[0].0.as_bytes())
                .expect("material 0's name"),
            &EffectNames::new(effect),
        )
        .expect("named");
    let constants = set_20(&named, &montage);
    let image = |suffix: &str| {
        let (_, png) = exported
            .images
            .iter()
            .find(|(name, _)| name.ends_with(suffix))
            .expect(suffix);
        image::load_from_memory(png).expect("a PNG").to_rgba8()
    };
    let albedo = image("ab210000_0_NUKI.png");
    let mask = image("ab210000_0_CMM.png");
    let baked = image("ab210000_0_NUKI.color20.png");
    let (width, height) = baked.dimensions();
    let mut worst = 0u8;
    let mut checked = 0;
    for step in 0..64u32 {
        let (x, y) = (step * 37 % width, step * 53 % height);
        let mask_texel = mask
            .get_pixel(x * mask.width() / width, y * mask.height() / height)
            .0;
        let expected = color_mask(albedo.get_pixel(x, y).0, mask_texel, &constants);
        let found = baked.get_pixel(x, y).0;
        for (expected, found) in expected.iter().zip(found) {
            worst = worst.max(expected.abs_diff(found));
        }
        checked += 1;
    }
    eprintln!(
        "conformance: glTF colours: Leo's ab210000 with ColorNo 20: {variants} variants, set \
         {:?} the document's own, alpha MASK at 121/255; {checked} texels of its baked base \
         colour within {worst}/255 of the colour mask over NUKI and CMM with set 20's colours",
        color.set
    );
    assert!(worst <= 1, "{worst}");
    belt(rom, effect);
}

/// The belt's materials: those with an alpha test are cut out.
fn belt(rom: &Path, effect: &Effect) {
    let model_path = rom.join(format!("{BELT}.mod"));
    let (Some(model), Some(materials), Some(montage)) = (
        read_model(&model_path),
        read_materials(&model_path.with_extension("mrl")),
        read_montage(&model_path.with_extension("dmt")),
    ) else {
        eprintln!("conformance: glTF colours: the belt unavailable");
        return;
    };
    let exported = exported(&model, &model_path, &materials, &montage, effect);
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("the document validates");
    let modes: Vec<String> = gltf
        .materials()
        .take(model.materials.len())
        .map(|material| format!("{:?}", material.alpha_mode()))
        .collect();
    eprintln!("conformance: glTF colours: the belt ac260000's alpha modes: {modes:?}");
    assert!(modes.iter().any(|mode| mode == "Mask"));
}

/// `model` exported with its montage at Leo's numbers and its textures read under the folders
/// above it.
fn exported(
    model: &Model,
    model_path: &Path,
    materials: &Materials,
    montage: &Montage,
    effect: &Effect,
) -> Exported {
    let roots = model_path
        .ancestors()
        .skip(1)
        .map(|folder| {
            Box::new(crate::support::ddon_client_fs::FsSource::folder(folder))
                as Box<dyn ddon_client::index::ByteSource>
        })
        .collect();
    let routes = crate::support::ddon_client_fs::Resolver {
        roots,
        ..crate::support::ddon_client_fs::Resolver::default()
    };
    let texture = |path: &str| {
        let key = ddon_client::deps::ResourceKey::of_class("rTexture", path)
            .expect("rTexture has a DTI id");
        routes.lookup(&key)
    };
    let source = Source {
        model,
        layout: Layout::Pc,
        effect,
        materials: Some(materials),
        texture: &texture,
    };
    let colors = Colors {
        montage,
        item: ItemColor {
            model_parts: LEO_PARTS,
            color_no: LEO_COLOR,
        },
    };
    export_colored(&source, &colors, Container::Glb, "leo").expect("the model exports")
}

/// The colour mask's constants of material 0 with set 20's colours for slot 0.
fn set_20(named: &NamedMaterial, montage: &Montage) -> MaskConstants {
    let three = |name: &str| {
        let values = named.constants.get(name).expect(name);
        [values[0], values[1], values[2]]
    };
    let sets = montage.colors();
    let record = sets[20]
        .iter()
        .find(|record| record.index == 0)
        .expect("slot 0 in set 20");
    let rgb = |value: [f32; 4]| [value[0], value[1], value[2]];
    MaskConstants {
        albedo: three("$Globals.fAlbedoColor"),
        rate: three("CBColorMask.fColorMaskRate"),
        threshold: three("CBColorMask.fColorMaskThreshold"),
        colors: record.color_mask().map(rgb),
    }
}

fn read_model(path: &Path) -> Option<Model> {
    match ModelFile::read(&crate::support::read(path).ok()?, Layout::Pc).ok()? {
        ModelFile::V210(model) => Some(model),
        ModelFile::Unknown { .. } => None,
    }
}

fn read_materials(path: &Path) -> Option<Materials> {
    match Material::read(&crate::support::read(path).ok()?, Layout::Pc).ok()? {
        Material::V34(materials) => Some(materials),
        Material::Unknown { .. } => None,
    }
}

fn read_montage(path: &Path) -> Option<Montage> {
    match ModelMontage::read(&crate::support::read(path).ok()?, Layout::Pc).ok()? {
        ModelMontage::V10(montage) => Some(montage),
        ModelMontage::Unknown { .. } => None,
    }
}
