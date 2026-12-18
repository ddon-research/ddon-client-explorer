//! Models as glTF: every model exports as a `.glb` with the material file beside it, and the
//! document passes the glTF crate's validation; the primitives that are not exported are
//! counted by reason. Each document is read back: every skin's `W · IBM` is the identity, the
//! bind pose skinned on the CPU lies inside the model's box, and every normal is of unit length
//! and near its triangle's; the alpha modes, draw modes and normal formats are counted. Textures are not read here (each is listed as missing), so the count is
//! of the geometry, skins and materials.

mod colors;

use crate::support::walked;
use ddon_client_test::scene::{self, Census, Scene};
use ddon_export::model::{Container, ImportSource, Sidecar, Source, export, import};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::material::Material;
use ddon_client::model::{Model, ModelFile};
use ddon_client::shader::Shader;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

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
    /// What the documents draw.
    scene: Scene,
    /// What the exports decided from the models' data.
    census: Census,
}

impl Tally {
    fn add(mut self, other: Self) -> Self {
        self.scene = self.scene.add(other.scene);
        self.census = self.census.add(other.census);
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
#[ignore = "milestone: every model"]
fn every_model_round_trips_through_gltf_byte_for_byte() {
    use crate::support::rayon::prelude::*;
    let Some((rom, paths)) = walked() else {
        return;
    };
    let native = rom.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let Ok(bytes) = crate::support::read(native.join(EFFECT)) else {
        eprintln!("conformance: glTF round trip unavailable (no {EFFECT} beside rom)");
        return;
    };
    let shader = Shader::read(&bytes, Layout::Pc).expect("the effect file reads");
    let effect = shader.effect().expect("version 33");
    let models: Vec<&PathBuf> = paths
        .iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "mod"))
        .collect();
    let trips = models
        .par_iter()
        .map(|path| round_trip_one_model(&rom, path, effect))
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

fn round_trip_one_model(rom: &Path, path: &Path, effect: &ddon_client::shader::Effect) -> Trips {
    let no_texture = |_: &str| {
        ddon_export::model::TextureLookup::from(Err(ddon_client::resolve::LookupError::Missing(
            "not read here".to_owned(),
        )))
    };
    let no_buffer = |uri: &str| {
        Err(ddon_export::gltf_builder::BufferError::Missing(format!(
            "no {uri}"
        )))
    };
    let mut trips = Trips {
        models: 1,
        ..Trips::default()
    };
    let shown = path.strip_prefix(rom).unwrap_or(path).display().to_string();
    let bytes = crate::support::read(path).expect("the model reads");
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
            trips.fail(format!("export: {}", class(&error.to_string())), shown);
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
            trips.fail(format!("import: {}", class(&error.to_string())), shown);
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
}

/// `nDraw::MODE_DEFAULT`, the normal view's `draw_mode` bit.
const MODE_DEFAULT: u16 = 1;
/// The bound on the share of corners whose normal lies more than 60 degrees off their
/// triangle's, in percent, by the normal's stored format: cards drawn from both sides and hard
/// edges keep some, vertex-coloured content more.
const CORNERS_OFF_BOUNDS: [(&str, f64); 2] = [("S8N", 10.0), ("Scmp3N", 15.0)];

/// Each exported mesh's normal format, by the mesh's index.
fn normal_formats(sidecar: &Sidecar) -> BTreeMap<usize, String> {
    sidecar
        .primitives
        .iter()
        .filter_map(|primitive| {
            let normal = primitive.elements.iter().find(|e| e.sname == "Normal")?;
            Some((primitive.mesh?, normal.format.clone()))
        })
        .collect()
}

/// The census of one model and its materials, and the document's alpha modes.
fn census(
    model: &Model,
    materials: Option<&ddon_client::material::Materials>,
    effect: &ddon_client::shader::Effect,
    exported: &ddon_export::model::Exported,
) -> Census {
    let mut census = Census::default();
    for primitive in &model.primitives {
        if primitive.draw_mode & MODE_DEFAULT == 0 {
            *census
                .not_default
                .entry((primitive.draw_mode, primitive.lod))
                .or_default() += 1;
        } else {
            *census.default_lods.entry(primitive.lod).or_default() += 1;
        }
    }
    for primitive in &exported.sidecar.primitives {
        if let Some(hidden) = primitive.hidden {
            *census.hidden.entry(format!("{hidden:?}")).or_default() += 1;
        }
        for element in &primitive.elements {
            if matches!(element.sname.as_str(), "Normal" | "Tangent") {
                *census
                    .direction_formats
                    .entry((element.sname.clone(), element.format.clone()))
                    .or_default() += 1;
            }
        }
    }
    for map in &exported.sidecar.materials {
        census.materials += 1;
        census.emission += usize::from(map.textures.iter().any(|t| t.slot == "tEmissionMap"));
        let Some(info) = map
            .material
            .and_then(|index| materials?.materials.get(index))
        else {
            continue;
        };
        if map.alpha_warning.is_some() {
            *census
                .alpha_warnings
                .entry(info.alphatest_func)
                .or_default() += 1;
        }
        if info.alphatest {
            *census
                .alphatest
                .entry((info.alphatest_func, info.alphatest_ref))
                .or_default() += 1;
        }
        // `nDraw::BLEND_DESC::blend_enable`'s first render target: bit 1 of the desc's word.
        let blend = usize::try_from(info.bsstate & 0xfff)
            .ok()
            .and_then(|index| effect.objects.get(index)?.as_ref())
            .and_then(|object| match &object.body {
                ddon_client::shader::ObjectBody::Kept(kept) => kept.bytes.first_chunk::<4>(),
                _ => None,
            })
            .is_some_and(|word| u32::from_le_bytes(*word) & 2 != 0);
        census.blending += usize::from(blend);
    }
    if let Ok(gltf) = gltf::Gltf::from_slice(&exported.document) {
        for material in gltf.document.materials() {
            *census
                .alpha_modes
                .entry(format!("{:?}", material.alpha_mode()))
                .or_default() += 1;
        }
    }
    census
}

#[test]
#[ignore = "milestone: every model"]
fn every_model_exports_to_gltf_that_validates() {
    use crate::support::rayon::prelude::*;
    let Some((rom, paths)) = walked() else {
        return;
    };
    let native = rom.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let Ok(bytes) = crate::support::read(native.join(EFFECT)) else {
        eprintln!("conformance: glTF unavailable (no {EFFECT} beside rom)");
        return;
    };
    let shader = Shader::read(&bytes, Layout::Pc).expect("the effect file reads");
    let effect = shader.effect().expect("version 33");
    let models: Vec<&PathBuf> = paths
        .iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "mod"))
        .collect();
    let no_texture = |_: &str| {
        ddon_export::model::TextureLookup::from(Err(ddon_client::resolve::LookupError::Missing(
            "not read here".to_owned(),
        )))
    };
    let tally = models
        .par_iter()
        .map(|path| {
            let mut tally = Tally {
                models: 1,
                ..Tally::default()
            };
            let shown = path.strip_prefix(&rom).unwrap_or(path).display().to_string();
            let bytes = crate::support::read(path).expect("the model reads");
            let Ok(ModelFile::V210(model)) = ModelFile::read(&bytes, Layout::Pc) else {
                tally.failures.push(format!("{shown}: does not read"));
                return tally;
            };
            let materials = crate::support::read(path.with_extension("mrl"))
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
            let formats = normal_formats(&exported.sidecar);
            tally.scene = scene::check(&exported.document, &model, &formats, &shown);
            tally.census = census(&model, materials.as_ref(), effect, &exported);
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
    report(&tally.scene, &tally.census);
    let shown = &tally.failures[..tally.failures.len().min(20)];
    assert!(tally.failures.is_empty(), "{} failures: {shown:#?}", tally.failures.len());
    assert_drawn(&tally.scene);
}

/// The documents' skins, bind poses and normals hold their rules.
fn assert_drawn(scene: &Scene) {
    assert_eq!(scene.joints_off, 0, "W · IBM is not I: {:?}", scene.models_off);
    assert_eq!(scene.outside, 0, "bind pose outside the box: {:?}", scene.models_outside);
    assert_eq!(scene.not_unit, 0, "normals not of unit length");
    for (format, bound) in CORNERS_OFF_BOUNDS {
        let (corners, off) = scene.by_format.get(format).copied().unwrap_or_default();
        assert!(
            scene::percent(off, corners) <= bound,
            "too many {format} corners off their faces"
        );
    }
}

/// The conformance lines of the documents' checks and the census.
fn report(scene: &Scene, census: &Census) {
    eprintln!(
        "conformance: glTF skins: {} of {} joints with W · IBM = I; {} models otherwise {:?}",
        scene.joints - scene.joints_off,
        scene.joints,
        scene.models_off.0,
        scene.models_off.1
    );
    eprintln!(
        "conformance: glTF bind pose: {} of {} drawn vertices inside the model's box; {} models \
         otherwise {:?}",
        scene.vertices - scene.outside,
        scene.vertices,
        scene.models_outside.0,
        scene.models_outside.1
    );
    eprintln!(
        "conformance: glTF normals: {} of {} of unit length; {} of {} corners ({:.1}%) more \
         than 60 degrees off their triangle",
        scene.normals - scene.not_unit,
        scene.normals,
        scene.corners_off,
        scene.corners,
        scene::percent(scene.corners_off, scene.corners)
    );
    for (format, (corners, off)) in &scene.by_format {
        eprintln!(
            "conformance: glTF normals stored as {format:?}: {off} of {corners} corners ({:.1}%) \
             more than 60 degrees off their triangle",
            scene::percent(*off, *corners)
        );
    }
    for ((draw_mode, lod), count) in &census.not_default {
        eprintln!(
            "conformance: glTF draw_mode without MODE_DEFAULT: 0x{draw_mode:04x} lod 0x{lod:02x}: \
             {count} primitives"
        );
    }
    for (lod, count) in &census.default_lods {
        eprintln!("conformance: glTF drawn primitives by lod: 0x{lod:02x}: {count}");
    }
    for (reason, count) in &census.hidden {
        eprintln!("conformance: glTF primitives with no node: {reason}: {count}");
    }
    for ((func, reference), count) in &census.alphatest {
        eprintln!(
            "conformance: glTF materials with alphatest: alphatest_func {func} alphatest_ref \
             {reference}: {count}"
        );
    }
    eprintln!(
        "conformance: glTF materials: {} in all; {} whose bsstate blends the first target; {} \
         with a tEmissionMap",
        census.materials, census.blending, census.emission
    );
    for (mode, count) in &census.alpha_modes {
        eprintln!("conformance: glTF alpha mode {mode}: {count} materials");
    }
    for (func, count) in &census.alpha_warnings {
        eprintln!(
            "conformance: glTF materials drawn opaque, alphatest_func {func} has no glTF alpha \
             mode: {count}"
        );
    }
    for ((sname, format), count) in &census.direction_formats {
        eprintln!("conformance: glTF {sname} elements in {format}: {count}");
    }
}

/// Loads a model file from `rom`, preferring the loose path and falling back to `archive`.
fn read_stage_model(rom: &Path, loose: &str, archive: &str, entry_path: &str) -> Vec<u8> {
    let path = rom.join(loose);
    if let Ok(bytes) = crate::support::read(&path) {
        return bytes;
    }
    let source = crate::support::ddon_client_fs::FsSource::archives(rom);
    let cipher = ddon_client::container::Cipher::pc().expect("the PC key suits Blowfish");
    let names = [ddon_client::index::SourceName::Archive(archive.to_owned())];
    let index = ddon_client::index::ArchiveIndex::build(&source, &names, &cipher, crate::support::PC);
    let resolver = ddon_client::resolve::Resolver {
        archives: Some(ddon_client::resolve::ClientArchives {
            index: &index,
            source: &source,
            cipher: &cipher,
            own: Some(archive),
        }),
        ..ddon_client::resolve::Resolver::default()
    };
    let key = ddon_client::deps::ResourceKey::of_class("rModel", entry_path)
        .expect("rModel is a known class");
    resolver
        .lookup(&key)
        .bytes
        .expect("the stage model reads from its archive")
}

/// Checks that `model`'s primitive vertex ranges cover `model.vertices` with zero overlaps or gaps.
fn check_vertex_ranges(model: &Model, exported: &ddon_export::model::Exported, label: &str) {
    let mut ranges: Vec<(usize, usize)> = model
        .primitives
        .iter()
        .map(|prim| {
            let range = prim.vertex_range().expect("primitive vertex_range");
            assert!(
                range.end <= model.vertices.len(),
                "{label}: range {range:?} exceeds buffer {}",
                model.vertices.len()
            );
            (range.start, range.end)
        })
        .collect();
    ranges.sort_unstable();
    let mut cursor = 0usize;
    for (start, end) in ranges {
        assert!(start >= cursor, "{label}: overlap at {start} < {cursor}");
        assert_eq!(start, cursor, "{label}: gap between {cursor} and {start}");
        cursor = end;
    }
    assert_eq!(cursor, model.vertices.len(), "{label}: trailing gap");
    assert!(
        exported.sidecar.vertex_gaps.is_empty(),
        "{label}: unexpected sidecar vertex gaps: {:?}",
        exported.sidecar.vertex_gaps
    );
}

/// Checks vertex bounds in `exported` against `model`'s box and each primitive's own boundary
/// AABB (joint 255), and returns the longest triangle edge in centimetres.
fn max_triangle_edge(model: &Model, exported: &ddon_export::model::Exported, label: &str) -> f32 {
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("exported glb validates");
    let blob = gltf.blob.as_deref();
    let data = |buffer: gltf::Buffer<'_>| match buffer.source() {
        gltf::buffer::Source::Bin => blob,
        gltf::buffer::Source::Uri(_) => None,
    };
    let mut max_edge = 0.0f32;
    let [min_x, min_y, min_z, _, max_x, max_y, max_z, _] = model.bounding_box;
    let margin = 1e-2;
    for (mesh_idx, mesh) in gltf.document.meshes().enumerate() {
        let prim_aabb = model
            .primitives
            .get(mesh_idx)
            .and_then(|p| p.boundaries.iter().find(|b| b.joint == 255))
            .map(|b| b.aabb);
        for prim in mesh.primitives() {
            let reader = prim.reader(data);
            let positions: Vec<[f32; 3]> = reader
                .read_positions()
                .expect("exported primitive has positions")
                .collect();
            for p in &positions {
                assert!(
                    p.iter().all(|v| v.is_finite())
                        && p[0] >= min_x - margin
                        && p[0] <= max_x + margin
                        && p[1] >= min_y - margin
                        && p[1] <= max_y + margin
                        && p[2] >= min_z - margin
                        && p[2] <= max_z + margin,
                    "{label} mesh {mesh_idx}: vertex {p:?} out of model bounds"
                );
                if let Some([ax0, ay0, az0, _, ax1, ay1, az1, _]) = prim_aabb {
                    assert!(
                        p[0] >= ax0 - margin
                            && p[0] <= ax1 + margin
                            && p[1] >= ay0 - margin
                            && p[1] <= ay1 + margin
                            && p[2] >= az0 - margin
                            && p[2] <= az1 + margin,
                        "{label} mesh {mesh_idx}: vertex {p:?} out of primitive AABB [{ax0}, {ay0}, {az0}]..[{ax1}, {ay1}, {az1}]"
                    );
                }
            }
            let indices: Vec<usize> = match reader.read_indices() {
                Some(indices) => indices
                    .into_u32()
                    .map(|i| usize::try_from(i).expect("index fits usize"))
                    .collect(),
                None => (0..positions.len()).collect(),
            };
            max_edge = max_edge.max(longest_edge(prim.mode(), &positions, &indices));
        }
    }
    max_edge
}

/// Longest non-degenerate triangle edge in a single glTF primitive.
fn longest_edge(mode: gltf::mesh::Mode, positions: &[[f32; 3]], indices: &[usize]) -> f32 {
    let triangles: Vec<[usize; 3]> = match mode {
        gltf::mesh::Mode::Triangles => indices.as_chunks::<3>().0.to_vec(),
        gltf::mesh::Mode::TriangleStrip => indices.windows(3).map(|w| [w[0], w[1], w[2]]).collect(),
        _ => Vec::new(),
    };
    let mut max_edge = 0.0f32;
    for [a, b, c] in triangles {
        if a == b || b == c || a == c {
            continue;
        }
        for (u, v) in [(a, b), (b, c), (c, a)] {
            let pu = positions[u];
            let pv = positions[v];
            let len = ((pu[0] - pv[0]).powi(2)
                + (pu[1] - pv[1]).powi(2)
                + (pu[2] - pv[2]).powi(2))
            .sqrt();
            max_edge = max_edge.max(len);
        }
    }
    max_edge
}

#[test]
fn stage_202_and_331_models_with_index_base_export_without_stretched_edges_or_gaps() {
    let Some(rom) = crate::support::rom() else {
        return;
    };
    let native = rom.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let Ok(effect_bytes) = crate::support::read(native.join(EFFECT)) else {
        eprintln!("conformance: glTF stage test unavailable (no {EFFECT} beside rom)");
        return;
    };
    let shader = Shader::read(&effect_bytes, Layout::Pc).expect("the effect file reads");
    let effect = shader.effect().expect("version 33");
    let no_texture = |_: &str| {
        ddon_export::model::TextureLookup::from(Err(ddon_client::resolve::LookupError::Missing(
            "not read here".to_owned(),
        )))
    };

    let fixtures = [
        (
            "stage 202 lb002_00_md03",
            "stage/st0202/st0202/scr/lb/lb002/model/lb002_00_md03.mod",
            "stage/st0202/st0202.arc",
            "scr\\lb\\lb002\\model\\lb002_00_md03",
        ),
        (
            "stage 331 rm000_01_md00",
            "stage/st0331/st0331/scr/rm/rm000/model/rm000_01_md00.mod",
            "stage/st0331/st0331.arc",
            "scr\\rm\\rm000\\model\\rm000_01_md00",
        ),
    ];

    for (label, loose, archive, entry) in fixtures {
        let bytes = read_stage_model(&rom, loose, archive, entry);
        let model = match ModelFile::read(&bytes, Layout::Pc).expect("model reads") {
            ModelFile::V210(model) => Some(model),
            ModelFile::Unknown { .. } => None,
        }
        .expect("V210 model");
        let nonzero_index_base = model
            .primitives
            .iter()
            .filter(|p| p.index_base != 0)
            .count();
        assert!(
            nonzero_index_base > 0,
            "{label}: expected primitives with nonzero index_base"
        );
        let source = Source {
            model: &model,
            layout: Layout::Pc,
            effect,
            materials: None,
            texture: &no_texture,
        };
        let exported = export(&source, Container::Glb, "stage").expect("model exports");
        check_vertex_ranges(&model, &exported, label);
        let max_edge = max_triangle_edge(&model, &exported, label);
        let formats = normal_formats(&exported.sidecar);
        let scene = scene::check(&exported.document, &model, &formats, label);
        assert_eq!(scene.outside, 0, "{label}: vertices outside model box");
        assert!(
            scene::percent(scene.corners_off, scene.corners) < 10.0,
            "{label}: too many corners off their triangle ({}/{})",
            scene.corners_off,
            scene.corners
        );
        eprintln!(
            "conformance: {label}: {} primitives ({nonzero_index_base} with nonzero index_base), \
             max_edge = {max_edge:.3} cm ({:.3} m), corners_off = {:.2}%",
            model.primitives.len(),
            max_edge * 0.01,
            scene::percent(scene.corners_off, scene.corners)
        );
        assert!(
            max_edge < 2500.0,
            "{label}: stretched triangle edge {max_edge:.3} cm >= 2500.0 cm"
        );
    }
}
