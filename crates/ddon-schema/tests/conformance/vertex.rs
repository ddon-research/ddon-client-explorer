//! rModel's vertices: every primitive's vertices decode through the effect file's input layout
//! its handle names and encode back byte for byte, and every weighted joint of a skinned
//! vertex is one of its model's joints, and the normals as stored lie near unit length; the
//! primitives are counted by input layout.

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

/// The bound on the mean of a stored normal's `|length - 1|`, by its format.
const LENGTH_BOUNDS: [(&str, f64); 2] = [("S8N", 0.01), ("Scmp3N", 0.01)];

/// What the primitives' vertices gave.
#[derive(Default)]
struct Tally {
    /// The primitives and those that encode back byte for byte, by input layout name.
    layouts: BTreeMap<String, (usize, usize)>,
    /// Each failure, with the file it was in.
    failures: Vec<String>,
    /// The weighted joints of skinned vertices.
    influences: usize,
    /// The stored normals and the sum of their `|length - 1|`, by format.
    lengths: BTreeMap<String, (usize, f64)>,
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
        for (format, (normals, sum)) in other.lengths {
            let entry = self.lengths.entry(format).or_default();
            entry.0 += normals;
            entry.1 += sum;
        }
        self
    }
}

#[test]
#[ignore = "milestone: every model's primitives"]
fn every_primitive_decodes_and_encodes_back() {
    use ddon_client_test::conformance::rayon::prelude::*;
    let Some((rom, paths)) = walked() else {
        return;
    };
    let native = rom.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let Ok(bytes) = crate::support::read(native.join(EFFECT)) else {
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
            let bytes = crate::support::read(path).expect("the model reads");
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
    for (format, (normals, sum)) in &tally.lengths {
        eprintln!(
            "conformance: rModel normals stored as {format}: {normals}, mean |length - 1| {:.4}",
            mean(*sum, *normals)
        );
    }
    let shown = &tally.failures[..tally.failures.len().min(20)];
    assert!(tally.failures.is_empty(), "{} failures: {shown:#?}", tally.failures.len());
    for (format, bound) in LENGTH_BOUNDS {
        let (normals, sum) = tally.lengths.get(format).copied().unwrap_or_default();
        assert!(
            mean(sum, normals) <= bound,
            "{format} normals lie too far from unit length"
        );
    }
}

/// `sum / count`, 0 for none.
fn mean(sum: f64, count: usize) -> f64 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a count of normals, far below 2^52"
    )]
    let count = count as f64;
    if count == 0.0 { 0.0 } else { sum / count }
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
    let vertices = model.vertices(index, effect, Layout::Pc)?;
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
    for element in &vertices.elements {
        if element.element.sindex != 0
            || element.element.sname.as_ref().map(ddon_schema::Text::as_bytes) != Some(b"Normal")
        {
            continue;
        }
        let entry = tally
            .lengths
            .entry(format!("{:?}", element.format))
            .or_default();
        for vertex in 0..vertices.count {
            let Some([x, y, z, ..]) = element.vertex(vertex) else {
                continue;
            };
            let length = (x * x + y * y + z * z).sqrt();
            entry.0 += 1;
            entry.1 += f64::from((length - 1.0).abs());
        }
    }
    Ok(())
}
