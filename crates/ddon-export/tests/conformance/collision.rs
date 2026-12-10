//! rCollision and rObjCollision: every `.sbc` and `.col` exports through `collision export` as
//! a glTF document that reads back, its parts' triangles resolved inside their parts and its
//! triangle count the file's; the White Dragon Temple's (stage 200's) four stage meshes export
//! with their vertices, triangles and extent.

use crate::support::{rom, shown, walked};
use ddon_export::collision::{self, Container, ExportSource, Kind, Layer, Summary};
use ddon_client::Layout;
use ddon_client::collision::{Collision, CollisionVersion};
use ddon_client::core::Resource;
use ddon_client::obj_collision::ObjCollision;
use gltf::mesh::Semantic;
use crate::support::rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// A file exported, its summary and its document's triangles and positions.
struct Outcome {
    summary: Summary,
    triangles: usize,
    min: [f32; 3],
    max: [f32; 3],
}

fn exported(path: &Path, kind: Kind) -> Result<Outcome, String> {
    let bytes = crate::support::read(path).map_err(|error| error.to_string())?;
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default();
    let exported = collision::export(&ExportSource {
        bytes: &bytes,
        kind,
        layout: Layout::Pc,
        stem,
        container: Container::Glb,
        name: "collision",
    })
    .map_err(|error| error.0)?;
    let document = gltf::Gltf::from_slice(&exported.document).map_err(|error| error.to_string())?;
    let blob = document.blob.clone().unwrap_or_default();
    let mut triangles = 0;
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for mesh in document.meshes() {
        for primitive in mesh.primitives() {
            let reader = primitive.reader(|_| Some(&blob));
            let positions = reader
                .read_positions()
                .ok_or("a primitive has no positions")?;
            let mut corners = 0;
            for position in positions {
                corners += 1;
                for axis in 0..3 {
                    min[axis] = min[axis].min(position[axis]);
                    max[axis] = max[axis].max(position[axis]);
                }
            }
            let named = |name: &str| primitive.get(&Semantic::Extras(name.to_owned()));
            let counted = |name: &str| named(name).map(|accessor| accessor.count());
            if counted("MATERIAL") != Some(corners) || counted("ATTRIBUTE") != Some(corners) {
                return Err("`_MATERIAL` or `_ATTRIBUTE` does not count the corners".to_owned());
            }
            triangles += corners / 3;
        }
    }
    Ok(Outcome {
        summary: exported.summary,
        triangles,
        min,
        max,
    })
}

fn of_extension<'p>(paths: &'p [PathBuf], extension: &str) -> Vec<&'p PathBuf> {
    paths
        .iter()
        .filter(|path| path.extension().is_some_and(|found| found == extension))
        .collect()
}

#[test]
#[ignore = "milestone: every collision mesh"]
fn every_collision_mesh_resolves_its_parts() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let files = of_extension(paths, "sbc");
    let (mut parts, mut triangles, mut vertices) = (0, 0, 0);
    let mut refused = Vec::new();
    let mut materials = BTreeSet::new();
    let mut past_materials = 0;
    let mut attributes = BTreeMap::<u32, usize>::new();
    let mut vertex_attributes = BTreeSet::new();
    let mut other_versions = 0;
    for path in &files {
        let bytes = crate::support::read(path).expect("the file reads");
        let collision = Collision::read(&bytes, Layout::Pc).expect("reads");
        let CollisionVersion::V2011120600(mesh) = &collision.version else {
            other_versions += 1;
            continue;
        };
        vertex_attributes.extend(mesh.vertices.iter().map(|vertex| vertex.attribute));
        match mesh.parts() {
            Ok(meshes) => {
                parts += meshes.len();
                for part in &meshes {
                    vertices += part.positions.len();
                    triangles += part.triangles.len();
                    for triangle in &part.triangles {
                        materials.insert(triangle.material);
                        past_materials +=
                            usize::from(usize::from(triangle.material) >= mesh.materials.len());
                        *attributes.entry(triangle.attribute).or_default() += 1;
                    }
                }
            }
            Err(error) => refused.push(format!("{}: {error}", shown(path, &rom))),
        }
    }
    eprintln!(
        "conformance: collision: {} .sbc files ({other_versions} of another version), {parts} \
         parts, {triangles} triangles, {vertices} vertices; {} refused",
        files.len(),
        refused.len()
    );
    eprintln!(
        "conformance: collision: {} material indices ({:?} to {:?}), {past_materials} \
         triangles past their file's materials; {} triangle attribute words, {} vertex \
         attribute words",
        materials.len(),
        materials.first(),
        materials.last(),
        attributes.len(),
        vertex_attributes.len()
    );
    let mut common: Vec<(&u32, &usize)> = attributes.iter().collect();
    common.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    for (word, count) in common.iter().take(12) {
        eprintln!("conformance: collision: attribute 0x{word:08x}: {count} triangles");
    }
    assert!(refused.is_empty(), "{refused:#?}");
    assert_eq!(
        (files.len(), other_versions, parts, triangles, vertices),
        (3_350, 0, 27_840, 6_141_053, 4_299_991)
    );
    assert_eq!(past_materials, 0);
}

#[test]
#[ignore = "milestone: every object collision"]
fn every_object_collision_lists_its_shapes() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let files = of_extension(paths, "col");
    let mut kinds = BTreeMap::<u8, usize>::new();
    let mut refused = Vec::new();
    for path in &files {
        let bytes = crate::support::read(path).expect("the file reads");
        let collision = ObjCollision::read(&bytes, Layout::Pc).expect("reads");
        match collision.shapes() {
            Ok(shapes) => {
                for shape in shapes {
                    *kinds.entry(shape.kind).or_default() += 1;
                }
            }
            Err(error) => refused.push(format!("{}: {error}", shown(path, &rom))),
        }
    }
    eprintln!(
        "conformance: collision: {} .col files, {} shapes; {} refused",
        files.len(),
        kinds.values().sum::<usize>(),
        refused.len()
    );
    for (kind, count) in &kinds {
        eprintln!("conformance: collision: shape kind {kind}: {count}");
    }
    assert!(refused.is_empty(), "{refused:#?}");
    assert_eq!(files.len(), 1_383);
    assert_eq!(
        kinds.into_iter().collect::<Vec<_>>(),
        [(0, 20_478), (1, 20_455), (2, 15)]
    );
}

#[test]
#[ignore = "milestone: every collision file"]
fn every_collision_file_exports_as_gltf() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let files: Vec<(&PathBuf, Kind)> = paths
        .iter()
        .filter_map(|path| {
            let extension = path.extension()?.to_string_lossy();
            Some((path, Kind::of_extension(&extension)?))
        })
        .collect();
    let outcomes: Vec<(&PathBuf, Kind, Result<Outcome, String>)> = files
        .par_iter()
        .map(|&(path, kind)| (path, kind, exported(path, kind)))
        .collect();
    let mut failures = Vec::new();
    let mut counts = BTreeMap::<&str, (usize, usize)>::new();
    for (path, kind, outcome) in &outcomes {
        let name = match kind {
            Kind::Mesh => ".sbc",
            Kind::Object => ".col",
        };
        let entry = counts.entry(name).or_default();
        entry.0 += 1;
        match outcome {
            Ok(outcome) if outcome.triangles == outcome.summary.triangles => {
                entry.1 += outcome.summary.triangles + outcome.summary.shapes;
            }
            Ok(outcome) => failures.push(format!(
                "{}: {} triangles in the document, {} in the file",
                shown(path, &rom),
                outcome.triangles,
                outcome.summary.triangles
            )),
            Err(why) => failures.push(format!("{}: {why}", shown(path, &rom))),
        }
    }
    for (name, (files, held)) in &counts {
        eprintln!(
            "conformance: collision: export: {files} {name} files, {held} triangles or shapes"
        );
    }
    eprintln!(
        "conformance: collision: export: {} files through glTF: {} failures",
        outcomes.len(),
        failures.len()
    );
    let shown_failures = &failures[..failures.len().min(20)];
    assert!(
        failures.is_empty(),
        "{} failed: {shown_failures:#?}",
        failures.len()
    );
    assert!(counts.get(".sbc").is_some_and(|(files, _)| *files > 0));
    assert!(counts.get(".col").is_some_and(|(files, _)| *files > 0));
}

#[test]
fn the_white_dragon_temple_s_meshes_export_whole() {
    let Some(rom) = rom() else {
        return;
    };
    let folder = "stage/st0200/st0200/scr/lb/lb000/collision/";
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    let mut counts = Vec::new();
    for (stem, layer) in [
        ("lb000_00_h00", Layer::Scroll),
        ("lb000_00_h01", Layer::Scroll),
        ("lb000_00_e00", Layer::Effect),
        ("lb000_00_e01", Layer::Effect),
    ] {
        let path = rom.join(format!("{folder}{stem}.sbc"));
        let outcome = exported(&path, Kind::Mesh).expect("exports");
        assert_eq!(outcome.summary.layer, Some(layer), "{stem}");
        assert_eq!(outcome.triangles, outcome.summary.triangles, "{stem}");
        for axis in 0..3 {
            min[axis] = min[axis].min(outcome.min[axis]);
            max[axis] = max[axis].max(outcome.max[axis]);
        }
        counts.push((outcome.summary.vertices, outcome.summary.triangles));
    }
    // In metres, as the document's centimetres scaled by 0.01.
    let metres = |values: [f32; 3]| values.map(|value| (value / 10.0).round() / 10.0);
    let (low, high) = (metres(min), metres(max));
    eprintln!(
        "conformance: collision: stage 200's meshes (vertices, triangles): {counts:?}; \
         {} triangles; x {} to {}, y {} to {}, z {} to {} m",
        counts.iter().map(|(_, triangles)| triangles).sum::<usize>(),
        low[0],
        high[0],
        low[1],
        high[1],
        low[2],
        high[2]
    );
    assert_eq!(
        counts,
        [
            (3_216, 4_418),
            (7_375, 9_782),
            (14_826, 22_021),
            (9_530, 12_867)
        ]
    );
    assert_eq!((low, high), ([-154.8, 24.8, -182.0], [185.0, 237.6, 271.2]));
}

#[test]
fn real_sbc_round_trips_and_recomputes_when_vertex_moves_outside_bounds() {
    let Some(rom) = rom() else {
        return;
    };
    let path = rom.join("stage/st0200/st0200/scr/lb/lb000/collision/lb000_00_h00.sbc");
    let bytes = crate::support::read(&path).expect("the file reads");

    // 1. Unedited round-trip is byte-for-byte identical.
    let unedited = Collision::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(unedited.write(Layout::Pc), Ok(bytes.clone()));

    // 2. Moving a vertex far outside TotalAABB triggers recomputation on write.
    let mut edited = unedited.clone();
    let mesh = match &mut edited.version {
        CollisionVersion::V2011120600(mesh) => Some(mesh),
        CollisionVersion::Unknown { .. } => None,
    }
    .expect("expected version 2011120600");
    let moved_pos = [250_000.0_f32, 300_000.0, -250_000.0];
    let first_tri_vert = usize::from(mesh.triangles[0].vert_index[0]);
    mesh.vertices[first_tri_vert].x = moved_pos[0];
    mesh.vertices[first_tri_vert].y = moved_pos[1];
    mesh.vertices[first_tri_vert].z = moved_pos[2];

    let rewritten = edited.write(Layout::Pc).expect("writes recomputed");
    let reread = Collision::read(&rewritten, Layout::Pc).expect("reads recomputed");
    let re_mesh = match &reread.version {
        CollisionVersion::V2011120600(mesh) => Some(mesh),
        CollisionVersion::Unknown { .. } => None,
    }
    .expect("expected version 2011120600");
    let contains = |aabb: [f32; 8]| {
        (0..3).all(|axis| moved_pos[axis] >= aabb[axis] && moved_pos[axis] <= aabb[4 + axis])
    };
    assert!(contains(re_mesh.total_aabb));
    assert!(contains(re_mesh.parts[0].bv));
    assert!(contains(re_mesh.trees[0].aabb));
    assert!(contains(re_mesh.trees.last().expect("whole").aabb));

    // 3. Explicit rebuild_bvh preserves parts/triangles and exports through glTF.
    let mut rebuilt = unedited;
    rebuilt.rebuild_bvh().expect("rebuilds");
    let rebuilt_bytes = rebuilt.write(Layout::Pc).expect("writes rebuilt");
    let exported = collision::export(&ExportSource {
        bytes: &rebuilt_bytes,
        kind: Kind::Mesh,
        layout: Layout::Pc,
        stem: "lb000_00_h00",
        container: Container::Glb,
        name: "rebuilt",
    })
    .expect("exports rebuilt");
    assert_eq!(exported.summary.triangles, 4_418);
}
