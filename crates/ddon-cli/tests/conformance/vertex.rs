//! rModel's vertices: every primitive's vertices decode through the effect file's input layout
//! its handle names and encode back byte for byte, and every weighted joint of a skinned
//! vertex is one of its model's joints; the primitives are counted by input layout.

use crate::support::{FamilyInfo, walked};
use ddon_schema::Layout;
use ddon_schema::core::Resource;
use ddon_schema::model::{Model, ModelFile};
use ddon_schema::shader::{Effect, Shader};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The vertices add no class to the whole folder's checks.
pub(crate) const FAMILY: FamilyInfo = FamilyInfo::NONE;

/// The effect file's path under a client's native folder.
const EFFECT: &str = "usershader/DDOShaderPackage.mfx";

/// What the primitives' vertices gave.
#[derive(Default)]
struct Tally {
    /// The primitives and those that encode back byte for byte, by input layout name.
    layouts: BTreeMap<String, (usize, usize)>,
    /// Each failure, with the file it was in.
    failures: Vec<String>,
    /// The weighted joints of skinned vertices.
    influences: usize,
}

impl Tally {
    fn add(mut self, other: Self) -> Self {
        for (name, (primitives, identical)) in other.layouts {
            let entry = self.layouts.entry(name).or_default();
            entry.0 += primitives;
            entry.1 += identical;
        }
        self.failures.extend(other.failures);
        self.influences += other.influences;
        self
    }
}

#[test]
fn every_primitive_decodes_and_encodes_back() {
    use rayon::prelude::*;
    let Some((rom, paths)) = walked() else {
        return;
    };
    let native = rom.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let Ok(bytes) = std::fs::read(native.join(EFFECT)) else {
        eprintln!("conformance: vertices unavailable (no {EFFECT} beside rom)");
        return;
    };
    let shader = Shader::read(&bytes, Layout::Pc).expect("the effect file reads");
    let effect = shader.effect().expect("version 33");
    let models: Vec<&PathBuf> = paths
        .iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "mod"))
        .collect();
    let tally = models
        .par_iter()
        .map(|path| {
            let bytes = std::fs::read(path).expect("the model reads");
            let mut tally = Tally::default();
            if let Ok(ModelFile::V210(model)) = ModelFile::read(&bytes, Layout::Pc) {
                let shown = path.strip_prefix(&rom).unwrap_or(path).display();
                for index in 0..model.primitives.len() {
                    if let Err(error) = one(&model, index, effect, &mut tally) {
                        tally.failures.push(format!("{shown} primitive {index}: {error}"));
                    }
                }
            }
            tally
        })
        .reduce(Tally::default, Tally::add);
    let primitives: usize = tally.layouts.values().map(|(all, _)| all).sum();
    let identical: usize = tally.layouts.values().map(|(_, same)| same).sum();
    eprintln!(
        "conformance: rModel vertices: {primitives} primitives of {} input layouts, {identical} \
         decode and encode back byte for byte; {} weighted joints of skinned vertices, each one \
         of its model's",
        tally.layouts.len(),
        tally.influences
    );
    for (name, (all, same)) in &tally.layouts {
        eprintln!("conformance: rModel vertices: {name}: {all} primitives, {same} byte for byte");
    }
    let shown = &tally.failures[..tally.failures.len().min(20)];
    assert!(tally.failures.is_empty(), "{} failures: {shown:#?}", tally.failures.len());
}

/// Primitive `index` of `model` decoded, encoded and its joints checked, into `tally`.
fn one(
    model: &Model,
    index: usize,
    effect: &Effect,
    tally: &mut Tally,
) -> Result<(), ddon_schema::Error> {
    let primitive = &model.primitives[index];
    let layout = primitive.inputlayout & ddon_schema::model::vertex::HANDLE_INDEX;
    let object = usize::try_from(layout).ok().and_then(|index| effect.objects.get(index));
    let name = object
        .and_then(Option::as_ref)
        .and_then(|object| object.name.as_ref())
        .map_or_else(
            || format!("object {layout}"),
            |name| String::from_utf8_lossy(name.as_bytes()).into_owned(),
        );
    let entry = tally.layouts.entry(name).or_default();
    entry.0 += 1;
    let vertices = model.vertices(index, effect)?;
    let stored = &model.vertices[primitive.vertex_range()?];
    if vertices.encode(u16::from(primitive.vertex_stride))? != stored {
        return Err(ddon_schema::Error::Invalid {
            what: "a primitive's vertices",
            why: "they encode back to other bytes",
        });
    }
    entry.1 += 1;
    for vertex in 0..vertices.count {
        tally.influences += vertices.influences(vertex, model.joints.len())?.len();
    }
    Ok(())
}
