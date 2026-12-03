//! A model exported to glTF, imported into Blender and written back by it, then imported with
//! its sidecar: the model reads back with its counts, indices and bounds agreeing. Blender is
//! the program `BLENDER` names, or `blender` on the path; without it the test reports
//! `unavailable` and checks nothing.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod model_fixture;

use ddon_cli::model::{Container, ImportSource, Source, export, import};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::model::vertex::Format;
use ddon_client::model::{Model, ModelFile};
use ddon_client::shader::Effect;
use model_fixture::{effect, element, extra, model};
use std::path::PathBuf;
use std::process::Command;

/// Blender's command: import the first file's glTF and write it as the second, with the
/// meshes' `extras`, the custom attributes and every joint influence.
const ROUND_TRIP: &str = "import bpy, sys
args = sys.argv[sys.argv.index('--') + 1:]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=args[0])
bpy.ops.export_scene.gltf(filepath=args[1], export_format='GLB', export_extras=True, \
export_attributes=True, export_all_influences=True)";

fn blender() -> Option<PathBuf> {
    std::env::var_os("BLENDER")
        .map(PathBuf::from)
        .filter(|path| path.is_file())
        .or_else(|| which::which("blender").ok())
}

#[test]
fn a_model_written_back_by_blender_imports_through_the_readers_invariants() {
    let Some(blender) = blender() else {
        eprintln!("blender: unavailable (BLENDER names no program and none is on the path)");
        return;
    };
    let vertex = extra(
        vec![
            element("Joint", 0, Format::U8, 4, 12),
            element("Weight", 0, Format::U8N, 4, 16),
            element("Normal", 0, Format::S8N, 3, 20),
            element("TexCoord", 0, Format::F16, 2, 24),
        ],
        &[0, 1, 0, 0, 128, 127, 0, 0, 0, 0, 127, 0, 0, 0x38, 0, 0x3c],
    );
    let mut original = model(&vertex, 2);
    // Bounds that hold every vertex, as the invariant checks.
    original.bounding_box = [-1.0, -1.0, -1.0, 0.0, 2.0, 1.0, 1.0, 0.0];
    original.bounding_sphere = [0.0, 0.0, 0.0, 3.0];
    let layouts = effect(&vertex);
    let no_texture =
        |path: &str| ddon_cli::model::TextureLookup::from(Err(format!("no {path}.tex")));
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
        .output()
        .expect("blender runs");
    assert!(
        status.status.success() && back.is_file(),
        "blender failed: {}",
        String::from_utf8_lossy(&status.stderr)
    );
    let document = std::fs::read(&back).expect("blender's document reads");
    let no_buffer = |uri: &str| Err(format!("no {uri}"));
    let imported = import(&ImportSource {
        document: &document,
        sidecar: &exported.sidecar,
        effect: &layouts,
        buffer: &no_buffer,
    })
    .expect("blender's document imports");
    eprintln!("blender: {:?}", imported.notes);
    let bytes = ModelFile::V210(imported.model)
        .write(Layout::Pc)
        .expect("the model writes");
    let unedited = ModelFile::V210(original.clone())
        .write(Layout::Pc)
        .expect("the original writes");
    eprintln!("blender: byte for byte: {}", bytes == unedited);
    let read = match ModelFile::read(&bytes, Layout::Pc) {
        Ok(ModelFile::V210(model)) => Some(model),
        _ => None,
    }
    .expect("the imported model reads back");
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
        assert!(
            indices
                .iter()
                .all(|pair| u16::from_le_bytes(*pair) < primitive.vertex_num),
            "every index names a vertex"
        );
        eprintln!(
            "blender: primitive {index}: {} vertices, {} indices",
            primitive.vertex_num, primitive.index_num
        );
    }
}
