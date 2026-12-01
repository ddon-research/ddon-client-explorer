//! Models as glTF: every model exports as a `.glb` with the material file beside it, and the
//! document passes the glTF crate's validation; the primitives that are not exported are
//! counted by reason. Textures are not read here (each is listed as missing), so the count is
//! of the geometry, skins and materials.

use crate::support::{FamilyInfo, walked};
use ddon_cli::model::{Container, Source, export};
use ddon_schema::Layout;
use ddon_schema::core::Resource;
use ddon_schema::material::Material;
use ddon_schema::model::ModelFile;
use ddon_schema::shader::Shader;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The glTF export adds no class to the whole folder's checks.
pub(crate) const FAMILY: FamilyInfo = FamilyInfo::NONE;

/// The effect file's path under a client's native folder.
const EFFECT: &str = "usershader/DDOShaderPackage.mfx";

/// What the exports gave.
#[derive(Default)]
struct Tally {
    models: usize,
    exported: usize,
    primitives: usize,
    primitives_exported: usize,
    /// The primitives not exported, by the reason's class.
    refused: BTreeMap<String, usize>,
    /// The models that failed, with the reason.
    failures: Vec<String>,
}

impl Tally {
    fn add(mut self, other: Self) -> Self {
        self.models += other.models;
        self.exported += other.exported;
        self.primitives += other.primitives;
        self.primitives_exported += other.primitives_exported;
        for (class, count) in other.refused {
            *self.refused.entry(class).or_default() += count;
        }
        self.failures.extend(other.failures);
        self
    }
}

/// A reason's class: its text with the numbers left out.
fn class(reason: &str) -> String {
    reason
        .split_whitespace()
        .map(|word| {
            if word.chars().any(|c| c.is_ascii_digit()) {
                "N"
            } else {
                word
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn every_model_exports_to_gltf_that_validates() {
    use rayon::prelude::*;
    let Some((rom, paths)) = walked() else {
        return;
    };
    let native = rom.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let Ok(bytes) = std::fs::read(native.join(EFFECT)) else {
        eprintln!("conformance: glTF unavailable (no {EFFECT} beside rom)");
        return;
    };
    let shader = Shader::read(&bytes, Layout::Pc).expect("the effect file reads");
    let effect = shader.effect().expect("version 33");
    let models: Vec<&PathBuf> = paths
        .iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "mod"))
        .collect();
    let no_texture = |_: &str| Err("not read here".to_owned());
    let tally = models
        .par_iter()
        .map(|path| {
            let mut tally = Tally {
                models: 1,
                ..Tally::default()
            };
            let shown = path.strip_prefix(&rom).unwrap_or(path).display().to_string();
            let bytes = std::fs::read(path).expect("the model reads");
            let Ok(ModelFile::V210(model)) = ModelFile::read(&bytes, Layout::Pc) else {
                tally.failures.push(format!("{shown}: does not read"));
                return tally;
            };
            let materials = std::fs::read(path.with_extension("mrl"))
                .ok()
                .and_then(|bytes| match Material::read(&bytes, Layout::Pc) {
                    Ok(Material::V34(materials)) => Some(materials),
                    _ => None,
                });
            let source = Source {
                model: &model,
                layout: Layout::Pc,
                effect,
                materials: materials.as_ref(),
                texture: &no_texture,
            };
            let exported = match export(&source, Container::Glb, "model") {
                Ok(exported) => exported,
                Err(error) => {
                    tally.failures.push(format!("{shown}: {error}"));
                    return tally;
                }
            };
            if let Err(error) = gltf::Gltf::from_slice(&exported.document) {
                tally.failures.push(format!("{shown}: does not validate: {error}"));
                return tally;
            }
            tally.exported = 1;
            for primitive in &exported.sidecar.primitives {
                tally.primitives += 1;
                match &primitive.refused {
                    None => tally.primitives_exported += 1,
                    Some(why) => *tally.refused.entry(class(why)).or_default() += 1,
                }
            }
            tally
        })
        .reduce(Tally::default, Tally::add);
    eprintln!(
        "conformance: glTF: {} of {} models export and validate; {} of {} primitives exported",
        tally.exported, tally.models, tally.primitives_exported, tally.primitives
    );
    for (class, count) in &tally.refused {
        eprintln!("conformance: glTF: primitives not exported: {count}: {class}");
    }
    let shown = &tally.failures[..tally.failures.len().min(20)];
    assert!(tally.failures.is_empty(), "{} failures: {shown:#?}", tally.failures.len());
}
