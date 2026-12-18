//! A model exported to glTF, imported into Blender and written back by it, then imported with
//! its sidecar: the model reads back with every primitive, the one the normal view does not
//! draw as stored, a moved mesh moved, and its counts, indices and bounds agreeing. Blender is
//! the program `BLENDER` names, or `blender` on the path; without it the test reports
//! `unavailable` and checks nothing.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]
#![expect(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "the test runs Blender, the real importer, over a scratch folder"
)]

use crate::model_two_primitives;
use ddon_client_test::fixture::model as model_fixture;

use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::model::vertex::Format;
use ddon_client::model::{Model, ModelFile};
use ddon_client::shader::Effect;
use ddon_export::model::{Container, ImportSource, Source, export, import};
use model_fixture::{effect, element, extra, model};
use model_two_primitives::two_primitives;
use rstest::rstest;
use std::path::PathBuf;
use std::process::Command;

/// Blender's command: import the first file's glTF, move every vertex of each primitive's mesh
/// by the third argument along x, and write it as the second file, with the meshes' `extras`
/// and the three options an import needs: the custom attributes, the tangents and every joint
/// influence.
const ROUND_TRIP: &str = "import bpy, sys
args = sys.argv[sys.argv.index('--') + 1:]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=args[0])
for o in bpy.data.objects:
    if o.type == 'MESH' and o.name.startswith('primitive_'):
        for v in o.data.vertices:
            v.co.x += float(args[2])
        o.data.update()
bpy.ops.export_scene.gltf(filepath=args[1], export_format='GLB', export_extras=True, \
export_attributes=True, export_tangents=True, export_all_influences=True)";

fn blender() -> Option<PathBuf> {
    std::env::var_os("BLENDER")
        .map(PathBuf::from)
        .filter(|path| path.is_file())
        .or_else(|| which::which("blender").ok())
}

/// The positions of primitive `index` of `model`.
fn positions(model: &Model, index: usize, layouts: &Effect) -> Vec<Vec<f32>> {
    let vertices = model
        .vertices(index, layouts, Layout::Pc)
        .expect("the vertices decode");
    (0..vertices.count)
        .map(|vertex| {
            vertices
                .semantic("Position", 0, vertex)
                .expect("a position")
        })
        .collect()
}

#[rstest]
#[case::unedited(0.0)]
#[case::a_mesh_moved(1.0)]
fn a_model_written_back_by_blender_imports_whole(#[case] moved: f32) {
    let Some(blender) = blender() else {
        eprintln!("blender: unavailable (BLENDER names no program and none is on the path)");
        return;
    };
    let vertex = extra(
        vec![
            element("Joint", 0, Format::U8, 4, 12),
            element("Weight", 0, Format::U8N, 4, 16),
            element("Normal", 0, Format::S8N, 3, 20),
            element("Tangent", 0, Format::S8N, 4, 24),
            element("TexCoord", 0, Format::F16, 2, 28),
        ],
        &[
            0, 1, 0, 0, 128, 127, 0, 0, 0, 0, 127, 0, 127, 0, 0, 127, 0, 0x38, 0, 0x3c,
        ],
    );
    // The second primitive is a lower level of detail, which the normal view does not draw.
    let mut original = two_primitives(model(&vertex, 2), 1, 0x0e);
    // Bounds that hold every vertex, as the invariant checks.
    original.bounding_box = [-1.0, -1.0, -1.0, 0.0, 2.0, 1.0, 1.0, 0.0];
    original.bounding_sphere = [0.0, 0.0, 0.0, 3.0];
    // Each joint's inverse matrix as the model stores it for a joint at the origin,
    // `T(offset) · S(scale)`, so that the skin binds the mesh where its vertices are.
    let quantisation = original.quantisation();
    let [x, y, z] = quantisation.offset;
    let scale = quantisation.scale;
    for joint in &mut original.joints {
        joint.inverse = [
            scale, 0.0, 0.0, 0.0, 0.0, scale, 0.0, 0.0, 0.0, 0.0, scale, 0.0, x, y, z, 1.0,
        ];
    }
    let layouts = effect(&vertex);
    let no_texture = |path: &str| {
        ddon_export::model::TextureLookup::from(Err(ddon_client::resolve::LookupError::Missing(
            format!("no {path}.tex"),
        )))
    };
    let source = Source {
        model: &original,
        layout: Layout::Pc,
        effect: &layouts,
        materials: None,
        texture: &no_texture,
    };
    let exported = export(&source, Container::Glb, "test").expect("the model exports");
    let folder = tempfile::tempdir().expect("a folder");
    let written = folder.path().join("test.glb");
    let back = folder.path().join("blender.glb");
    std::fs::write(&written, &exported.document).expect("the document writes");
    let status = Command::new(&blender)
        .args(["-b", "--factory-startup", "--python-expr", ROUND_TRIP, "--"])
        .arg(&written)
        .arg(&back)
        .arg(moved.to_string())
        .output()
        .expect("blender runs");
    assert!(
        status.status.success() && back.is_file(),
        "blender failed: {}",
        String::from_utf8_lossy(&status.stderr)
    );
    let document = std::fs::read(&back).expect("blender's document reads");
    let no_buffer = |uri: &str| {
        Err(ddon_export::gltf_builder::BufferError::Missing(format!(
            "no {uri}"
        )))
    };
    let imported = import(&ImportSource {
        document: &document,
        sidecar: &exported.sidecar,
        effect: &layouts,
        buffer: &no_buffer,
    })
    .expect("blender's document imports");
    eprintln!("blender: {:?}", imported.notes);
    assert!(
        imported.notes.iter().any(|note| note
            == "primitive 1 (a lower level of detail, which the normal view does not draw) has \
                no mesh in the document: kept as the model stores it"),
        "{:?}",
        imported.notes
    );
    let bytes = ModelFile::V210(imported.model)
        .write(Layout::Pc)
        .expect("the model writes");
    let read = match ModelFile::read(&bytes, Layout::Pc) {
        Ok(ModelFile::V210(model)) => Some(model),
        _ => None,
    }
    .expect("the imported model reads back");
    assert_eq!(read.primitives.len(), 2, "every primitive is kept");
    let stored = |model: &Model| {
        let range = model.primitives[1].vertex_range().expect("a range");
        model.vertices[range].to_vec()
    };
    assert_eq!(stored(&read), stored(&original), "the primitive not drawn");
    let before = positions(&original, 0, &layouts);
    let after = positions(&read, 0, &layouts);
    let near = |a: &[f32], b: &[f32]| {
        (a[0] + moved - b[0]).abs() < 1e-4
            && (a[1] - b[1]).abs() < 1e-4
            && (a[2] - b[2]).abs() < 1e-4
    };
    assert!(
        before.iter().all(|a| after.iter().any(|b| near(a, b)))
            && after.iter().all(|b| before.iter().any(|a| near(a, b))),
        "{before:?} moved by {moved} along x are {after:?}"
    );
    holds_the_invariants(&read, &layouts);
}

/// Every vertex of `model` in its box and every index naming one of its primitive's vertices.
fn holds_the_invariants(read: &Model, layouts: &Effect) {
    let [min_x, min_y, min_z, _, max_x, max_y, max_z, _] = read.bounding_box;
    for (index, primitive) in read.primitives.iter().enumerate() {
        let vertices = read
            .vertices(index, layouts, Layout::Pc)
            .expect("the vertices decode");
        for vertex in 0..vertices.count {
            let position = vertices
                .semantic("Position", 0, vertex)
                .expect("a position");
            assert!(
                (min_x..=max_x).contains(&position[0])
                    && (min_y..=max_y).contains(&position[1])
                    && (min_z..=max_z).contains(&position[2]),
                "{position:?} lies in the box"
            );
        }
        let start = usize::try_from(primitive.index_ofs).expect("an index") * 2;
        let end = start + usize::try_from(primitive.index_num).expect("a count") * 2;
        let indices = read.indices[start..end].as_chunks::<2>().0;
        let first = primitive.vertex_ofs;
        assert!(
            indices.iter().all(|pair| {
                let stored = u32::from(u16::from_le_bytes(*pair));
                (first..first + u32::from(primitive.vertex_num)).contains(&stored)
            }),
            "every index names a vertex of its primitive"
        );
        eprintln!(
            "blender: primitive {index}: {} vertices, {} indices",
            primitive.vertex_num, primitive.index_num
        );
    }
}
