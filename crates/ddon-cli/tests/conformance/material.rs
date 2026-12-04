//! The materials named by the effect file (`nativePC/usershader`): every model's primitives
//! (the models in `rom` and beside it) counted by their material's class, with the texture
//! slots each class sets and the functions it chooses; every material file's materials named,
//! or refused and counted by class, with the states no name covers; one armour's material
//! named member by member; every material file's document with its named view imports back
//! byte for byte; and one armour's state blocks and animation list as fields, written back in
//! both layouts.

use crate::support::{FamilyInfo, cross, format_of, rom, shown, walked};
use ddon_cli::document::{self, TextForm};
use ddon_client::Layout;
use ddon_client::catalog;
use ddon_client::core::Resource;
use ddon_client::material::{
    EffectNames, Material, MaterialClass, Materials, NamedMaterial, TextureRef,
};
use ddon_client::model::{ModelFile, Primitive};
use ddon_client::shader::{Effect, Shader};
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(crate) const FAMILY: FamilyInfo = FamilyInfo::NONE;

/// The effect file's path under a client's native folder.
const EFFECT: &str = "usershader/DDOShaderPackage.mfx";

/// The models' primitives by their material's class, with how many models draw each.
const CLASSES: [(&str, usize, usize); 7] = [
    ("nDraw::DDMrlStdEstScr (TDDMaterialStdEstScr)", 80_213, 4050),
    ("nDraw::DDMrlStdEstVfx (TDDMaterialStdEstVfx)", 55_760, 6243),
    ("nDraw::DDMrlStdEstObj (TDDMaterialStdEstObj)", 35_910, 3212),
    ("nDraw::MaterialNull (TMaterialNull)", 12_357, 716),
    (
        "nDraw::DDMrlStdEstScrVtxAlpBld (TDDMaterialStdScrVtxAlpBld)",
        3581,
        775,
    ),
    (
        "nDraw::DDMrlStdEstScrWater (TDDMaterialStdEstScrWater)",
        1095,
        242,
    ),
    ("nDraw::MaterialStd (TMaterialStd)", 4, 2),
];

/// The armour whose material file holds an animation list beside its state blocks.
const ANIMATED: &str = "armor/lt280000/obj/lt/lt280000/model/lt280000.mrl";

/// The armour whose first material the test names member by member.
const ARMOUR: &str = "armor/ab210000_00/obj/ab/ab210000/model/ab210000_00.mrl";

#[test]
#[ignore = "milestone: every material"]
fn every_material_is_named_by_the_effect_file() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let native = rom.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let Ok(bytes) = std::fs::read(native.join(EFFECT)) else {
        eprintln!("conformance: materials unavailable (no {EFFECT} beside rom)");
        return;
    };
    let shader = Shader::read(&bytes, Layout::Pc).expect("the effect file reads");
    let effect = shader.effect().expect("the effect file is version 33");
    let names = EffectNames::new(effect);
    census(&native, &rom, paths, &names);
    every_material(&rom, paths, &names, effect);
    armour(&rom, &names);
}

/// A material's class as the census names it.
fn label(class: &MaterialClass) -> String {
    match class {
        MaterialClass::Named(name) => format!("{} ({})", name.class, name.technique),
        MaterialClass::Unnamed(dti) => format!("dti {dti:#x}"),
    }
}

/// What one primitive adds to the census.
struct Drawn {
    class: String,
    slots: Vec<String>,
    functions: Vec<String>,
}

/// The models' primitives counted by their material's class, with the slots and functions.
fn census(native: &Path, rom: &Path, paths: &[PathBuf], names: &EffectNames<'_>) {
    let mut models: Vec<PathBuf> = paths.iter().filter(|path| is(path, "mod")).cloned().collect();
    for entry in std::fs::read_dir(native).expect("the native folder lists").flatten() {
        let path = entry.path();
        if path.is_dir() && path != rom {
            let walked = ddon_cli::verify::walk(&path).expect("the folder lists");
            models.extend(walked.into_iter().filter(|path| is(path, "mod")));
        }
    }
    let drawn: Vec<(PathBuf, usize, Vec<Option<Drawn>>)> = models
        .par_iter()
        .map(|path| {
            let bytes = std::fs::read(path).expect("the model reads");
            let ModelFile::V210(model) = ModelFile::read(&bytes, Layout::Pc).expect("it reads")
            else {
                return (path.clone(), 0, vec![]);
            };
            let materials = read_materials(&path.with_extension("mrl"));
            let drawn = model
                .primitives
                .iter()
                .map(|primitive| draw(primitive, &model.materials, materials.as_ref(), names))
                .collect();
            (path.clone(), model.primitives.len(), drawn)
        })
        .collect();
    let primitives: usize = drawn.iter().map(|(_, count, _)| count).sum();
    let mut classes = BTreeMap::<String, (usize, BTreeSet<&Path>)>::new();
    let mut slots = BTreeMap::<(String, String), usize>::new();
    let mut functions = BTreeMap::<(String, String), usize>::new();
    let mut resolved = 0;
    for (path, _, primitives) in &drawn {
        for found in primitives.iter().flatten() {
            resolved += 1;
            let class = classes.entry(found.class.clone()).or_default();
            class.0 += 1;
            class.1.insert(path);
            for slot in &found.slots {
                *slots.entry((found.class.clone(), slot.clone())).or_default() += 1;
            }
            for function in &found.functions {
                *functions.entry((found.class.clone(), function.clone())).or_default() += 1;
            }
        }
    }
    eprintln!(
        "conformance: material census: models {} primitives {primitives} resolved {resolved}",
        models.len()
    );
    let mut by_count: Vec<(&String, usize, usize)> = classes
        .iter()
        .map(|(class, (count, files))| (class, *count, files.len()))
        .collect();
    by_count.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    for (class, count, files) in &by_count {
        eprintln!("conformance: material census: {count:7} files={files:5} {class}");
    }
    for (what, counts) in [("slot", &slots), ("function", &functions)] {
        let mut rows: Vec<(&(String, String), &usize)> = counts.iter().collect();
        rows.sort_by(|a, b| a.0.0.cmp(&b.0.0).then(b.1.cmp(a.1)).then(a.0.1.cmp(&b.0.1)));
        for ((class, name), count) in rows {
            eprintln!("conformance: material census {what}: {class}: {count:7} {name}");
        }
    }
    assert_eq!((models.len(), primitives, resolved), (14_049, 188_920, 188_920));
    let expected: Vec<(String, usize, usize)> = CLASSES
        .iter()
        .map(|&(class, count, files)| (class.to_owned(), count, files))
        .collect();
    let found: Vec<(String, usize, usize)> = by_count
        .iter()
        .map(|&(class, count, files)| (class.clone(), count, files))
        .collect();
    assert_eq!(found, expected);
}

/// The class, set slots and function choices of a primitive's material, `None` where its
/// model's material name finds none.
fn draw(
    primitive: &Primitive,
    material_names: &[ddon_client::model::MaterialName],
    materials: Option<&Materials>,
    names: &EffectNames<'_>,
) -> Option<Drawn> {
    let name = material_names.get(usize::from(primitive.material_no))?;
    let materials = materials?;
    let index = materials.find(name.0.as_bytes())?;
    let named = materials.named(index, names).ok()?;
    let slots = named
        .textures
        .iter()
        .filter(|(_, texture)| **texture != TextureRef::ShaderDefault)
        .map(|(slot, _)| slot.clone())
        .collect();
    let functions = named
        .functions
        .iter()
        .map(|(switch, chosen)| format!("{switch}={chosen}"))
        .collect();
    Some(Drawn {
        class: label(&named.class),
        slots,
        functions,
    })
}

/// A material file's materials, each named or refused, and how its document with its named
/// view failed to import back, if it did.
type FileNamed = (Vec<Result<NamedMaterial, String>>, Option<String>);

/// Every material file's materials named, or refused, counted by class; the states no name
/// covers counted by why; and each file's document with its named view imported back.
fn every_material(rom: &Path, paths: &[PathBuf], names: &EffectNames<'_>, effect: &Effect) {
    let format = catalog::by_class(Material::CLASS).expect("rMaterial is known");
    let files: Vec<&PathBuf> = paths.iter().filter(|path| is(path, "mrl")).collect();
    let results: Vec<FileNamed> = files
        .par_iter()
        .map(|path| {
            let bytes = std::fs::read(path).expect("the material file reads");
            let named = match Material::read(&bytes, Layout::Pc).expect("it reads") {
                Material::V34(materials) => (0..materials.materials.len())
                    .map(|index| materials.named(index, names).map_err(|e| e.to_string()))
                    .collect(),
                Material::Unknown { .. } => vec![],
            };
            let back = document::export_named(
                format,
                &bytes,
                Layout::Pc,
                TextForm::Json,
                "t.pixels",
                Some(effect),
            )
            .map_err(|error| error.to_string())
            .and_then(|exported| {
                document::import(&exported.document, TextForm::Json, None, |_| Ok(vec![]))
                    .map_err(|error| error.to_string())
            });
            let differs = match back {
                Ok(imported) if imported.bytes == bytes => None,
                Ok(_) => Some(format!("{}: differs", shown(path, rom))),
                Err(error) => Some(format!("{}: {error}", shown(path, rom))),
            };
            (named, differs)
        })
        .collect();
    report(&results);
    let differs: Vec<&String> = results.iter().filter_map(|(_, differs)| differs.as_ref()).collect();
    eprintln!(
        "conformance: material view: {} rMaterial files exported with their named view, {} \
         imported back byte for byte",
        files.len(),
        files.len() - differs.len()
    );
    let shown = &differs[..differs.len().min(20)];
    assert!(differs.is_empty(), "{shown:#?}");
}

/// The materials named counted by class; those refused, the states no name covers and the
/// class ids no technique names, counted as warnings.
fn report(results: &[FileNamed]) {
    let mut named = BTreeMap::<String, usize>::new();
    let mut refused = BTreeMap::<String, usize>::new();
    let mut unnamed = BTreeMap::<(String, String), usize>::new();
    for material in results.iter().flat_map(|(materials, _)| materials) {
        match material {
            Ok(material) => {
                let class = label(&material.class);
                for state in &material.unnamed {
                    let why = format!("{:?} {:?}", state.state.kind, state.why);
                    *unnamed.entry((class.clone(), why)).or_default() += 1;
                }
                *named.entry(class).or_default() += 1;
            }
            Err(error) => *refused.entry(error.clone()).or_default() += 1,
        }
    }
    for (class, count) in &named {
        eprintln!("conformance: material named: {count} materials of {class}");
    }
    for (error, count) in &refused {
        eprintln!("conformance: material warning: {count} materials refused: {error}");
    }
    for ((class, why), count) in &unnamed {
        eprintln!("conformance: material warning: {count} states of {class} unnamed: {why}");
    }
    let unnamed_classes = results.iter().flat_map(|(materials, _)| {
        let classes = materials.iter().flatten().filter_map(|material| match material.class {
            MaterialClass::Unnamed(dti) => Some(dti),
            MaterialClass::Named(_) => None,
        });
        classes.collect::<BTreeSet<u32>>()
    });
    let mut files_by_class = BTreeMap::<u32, usize>::new();
    for dti in unnamed_classes {
        *files_by_class.entry(dti).or_default() += 1;
    }
    for (dti, files) in &files_by_class {
        let materials = named.get(&format!("dti {dti:#x}")).copied().unwrap_or(0);
        eprintln!(
            "conformance: material warning: class id {dti:#x} is no technique's class: {materials} \
             materials in {files} files"
        );
    }
    eprintln!(
        "conformance: material warnings: {} materials refused, {} states unnamed, {} class ids \
         unnamed",
        refused.values().sum::<usize>(),
        unnamed.values().sum::<usize>(),
        files_by_class.len()
    );
}

/// The armour's first material, named member by member.
fn armour(rom: &Path, names: &EffectNames<'_>) {
    let Some(materials) = read_materials(&rom.join(ARMOUR)) else {
        eprintln!("conformance: material armour unavailable (no {ARMOUR})");
        return;
    };
    let named = materials.named(0, names).expect("the armour's material is named");
    let constant = |name: &str| named.constants.get(name).cloned().unwrap_or_default();
    let texture = |slot: &str| match named.textures.get(slot) {
        Some(TextureRef::Path(path)) => String::from_utf8_lossy(path.as_bytes()).into_owned(),
        other => format!("{other:?}"),
    };
    let function = named.functions.get("FAlbedo").cloned().unwrap_or_default();
    eprintln!(
        "conformance: material armour {ARMOUR} 0: {}, FAlbedo={function}, tAlbedoMap={}, \
         tColorMaskMap={}, CBColorMask.fColorMaskRate={:?}, fColorMaskThreshold={:?}, \
         $Globals.fShininess={:?}, fSpecularColor={:?}, fAlbedoBlendColor={:?}, \
         alphatest_ref {}",
        label(&named.class),
        texture("tAlbedoMap"),
        texture("tColorMaskMap"),
        constant("CBColorMask.fColorMaskRate"),
        constant("CBColorMask.fColorMaskThreshold"),
        constant("$Globals.fShininess"),
        constant("$Globals.fSpecularColor"),
        constant("$Globals.fAlbedoBlendColor"),
        materials.materials[0].alphatest_ref
    );
    assert_eq!(function, "FAlbedoMapAddColorMask");
    assert!(texture("tAlbedoMap").ends_with("_NUKI"));
    assert!(texture("tColorMaskMap").ends_with("_CMM"));
    assert_eq!(constant("CBColorMask.fColorMaskRate"), [1.0, 1.0, 1.0]);
    assert_eq!(constant("CBColorMask.fColorMaskThreshold"), [1.0, 1.0, 0.9]);
    assert_eq!(constant("$Globals.fShininess"), [30.0]);
    assert_eq!(constant("$Globals.fSpecularColor").len(), 3);
    assert_eq!(constant("$Globals.fAlbedoBlendColor"), [0.2, 0.2, 0.2, 1.0]);
    assert_eq!(materials.materials[0].alphatest_ref, 120);
}

#[test]
fn an_armour_s_state_blocks_and_animation_list_are_fields_and_write_back() {
    let Some(rom) = rom() else {
        return;
    };
    let path = rom.join(ANIMATED);
    let bytes = std::fs::read(&path).expect("the armour's material file reads");
    let materials = read_materials(&path).expect("version 34");
    let states: usize = materials
        .materials
        .iter()
        .map(|material| material.states.states.len())
        .sum();
    let lists: Vec<_> = materials
        .materials
        .iter()
        .filter_map(|material| material.animation.as_ref())
        .collect();
    let shape: Vec<(usize, usize, Vec<u8>)> = lists
        .iter()
        .flat_map(|list| &list.animations)
        .map(|animation| {
            let kinds = animation.params.iter().map(|param| param.kind).collect();
            (animation.cbuffers.len(), animation.params.len(), kinds)
        })
        .collect();
    eprintln!(
        "conformance: material animated {ANIMATED}: {} materials, {states} states, {} lists, \
         animations (cbuffers, params, types) {shape:?}",
        materials.materials.len(),
        lists.len()
    );
    assert_eq!((materials.materials.len(), states, lists.len()), (1, 53, 1));
    // One animation of one constant buffer and one `PARAM_VECTOR`.
    assert_eq!(shape, [(1, 1, vec![1])]);
    let model = Material::V34(materials);
    assert_eq!(model.write(Layout::Pc).as_ref(), Ok(&bytes));
    let format = format_of(&path).expect("rMaterial is known");
    let ps4 = format
        .convert(&bytes, Layout::Pc, Layout::Ps4)
        .expect("it widens");
    assert_eq!(Material::read(&ps4, Layout::Ps4).as_ref(), Ok(&model));
    assert_eq!(model.write(Layout::Ps4).as_ref(), Ok(&ps4));
    assert_eq!(cross(format, &bytes).as_ref(), Ok(&bytes));
}

/// Whether `path` has the extension `extension`, without case.
fn is(path: &Path, extension: &str) -> bool {
    path.extension()
        .and_then(|found| found.to_str())
        .is_some_and(|found| found.eq_ignore_ascii_case(extension))
}

/// A version 34 material file, `None` without the file or for another version.
fn read_materials(path: &Path) -> Option<Materials> {
    let bytes = std::fs::read(path).ok()?;
    match Material::read(&bytes, Layout::Pc).ok()? {
        Material::V34(materials) => Some(materials),
        Material::Unknown { .. } => None,
    }
}
