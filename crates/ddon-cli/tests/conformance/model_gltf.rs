//! Models as glTF: every model exports as a `.glb` with the material file beside it, and the
//! document passes the glTF crate's validation; the primitives that are not exported are
//! counted by reason. Textures are not read here (each is listed as missing), so the count is
//! of the geometry, skins and materials.

use crate::support::{FamilyInfo, walked};
use ddon_cli::model::{Container, ImportSource, Sidecar, Source, export, import};
use ddon_schema::Layout;
use ddon_schema::core::Resource;
use ddon_schema::material::Material;
use ddon_schema::model::{Model, ModelFile};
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

/// What the round trips gave.
#[derive(Default)]
struct Trips {
    models: usize,
    identical: usize,
    vertices: usize,
    kept: usize,
    /// The models that did not come back byte for byte, by class, with the first few.
    failed: BTreeMap<String, (usize, Vec<String>)>,
}

impl Trips {
    fn fail(&mut self, class: String, shown: String) {
        let entry = self.failed.entry(class).or_default();
        entry.0 += 1;
        if entry.1.len() < 3 {
            entry.1.push(shown);
        }
    }

    fn add(mut self, other: Self) -> Self {
        self.models += other.models;
        self.identical += other.identical;
        self.vertices += other.vertices;
        self.kept += other.kept;
        for (class, (count, shown)) in other.failed {
            let entry = self.failed.entry(class).or_default();
            entry.0 += count;
            for shown in shown {
                if entry.1.len() < 3 {
                    entry.1.push(shown);
                }
            }
        }
        self
    }
}

/// Where two models first differ.
fn differs(original: &Model, imported: &Model) -> &'static str {
    if original.vertices != imported.vertices {
        "the vertex buffer differs"
    } else if original.indices != imported.indices {
        "the index buffer differs"
    } else if original.primitives != imported.primitives {
        "a primitive differs"
    } else if original.joints != imported.joints {
        "a joint differs"
    } else if original.bounding_box.map(f32::to_bits) != imported.bounding_box.map(f32::to_bits) {
        "the bounding box differs"
    } else if original.bounding_sphere.map(f32::to_bits) != imported.bounding_sphere.map(f32::to_bits) {
        "the bounding sphere differs"
    } else if original != imported {
        "a model value differs"
    } else {
        "the written bytes differ"
    }
}

#[test]
fn every_model_round_trips_through_gltf_byte_for_byte() {
    use rayon::prelude::*;
    let Some((rom, paths)) = walked() else {
        return;
    };
    let native = rom.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let Ok(bytes) = std::fs::read(native.join(EFFECT)) else {
        eprintln!("conformance: glTF round trip unavailable (no {EFFECT} beside rom)");
        return;
    };
    let shader = Shader::read(&bytes, Layout::Pc).expect("the effect file reads");
    let effect = shader.effect().expect("version 33");
    let models: Vec<&PathBuf> = paths
        .iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "mod"))
        .collect();
    let no_texture = |_: &str| Err("not read here".to_owned());
    let no_buffer = |uri: &str| Err(format!("no {uri}"));
    let trips = models
        .par_iter()
        .map(|path| {
            let mut trips = Trips {
                models: 1,
                ..Trips::default()
            };
            let shown = path.strip_prefix(&rom).unwrap_or(path).display().to_string();
            let bytes = std::fs::read(path).expect("the model reads");
            let Ok(ModelFile::V210(model)) = ModelFile::read(&bytes, Layout::Pc) else {
                trips.fail("does not read".to_owned(), shown);
                return trips;
            };
            let source = Source {
                model: &model,
                layout: Layout::Pc,
                effect,
                materials: None,
                texture: &no_texture,
            };
            let exported = match export(&source, Container::Glb, "model") {
                Ok(exported) => exported,
                Err(error) => {
                    trips.fail(format!("export: {}", class(&error.0)), shown);
                    return trips;
                }
            };
            let json = serde_json::to_vec(&exported.sidecar).expect("the sidecar writes");
            let sidecar: Sidecar = serde_json::from_slice(&json).expect("the sidecar reads");
            for primitive in &sidecar.primitives {
                trips.kept += primitive.kept.len();
            }
            trips.vertices += model
                .primitives
                .iter()
                .map(|primitive| usize::from(primitive.vertex_num))
                .sum::<usize>();
            let imported = match import(&ImportSource {
                document: &exported.document,
                sidecar: &sidecar,
                effect,
                buffer: &no_buffer,
            }) {
                Ok(imported) => imported.model,
                Err(error) => {
                    trips.fail(format!("import: {}", class(&error.0)), shown);
                    return trips;
                }
            };
            let written = ModelFile::V210(imported.clone()).write(Layout::Pc);
            match written {
                Ok(written) if written == bytes => trips.identical = 1,
                Ok(_) => trips.fail(differs(&model, &imported).to_owned(), shown),
                Err(error) => trips.fail(format!("write: {}", class(&error.to_string())), shown),
            }
            trips
        })
        .reduce(Trips::default, Trips::add);
    eprintln!(
        "conformance: glTF round trip: {} of {} models byte for byte; {} of {} vertices kept \
         in the sidecar",
        trips.identical, trips.models, trips.kept, trips.vertices
    );
    for (class, (count, shown)) in &trips.failed {
        eprintln!("conformance: glTF round trip: {count}: {class}: {shown:?}");
    }
    assert!(trips.failed.is_empty(), "{} classes failed", trips.failed.len());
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
