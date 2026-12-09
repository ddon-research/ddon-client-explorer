//! `render`: a model file or a glTF document drawn into a PNG image. Without a graphics device
//! a drawing row prints `unavailable` with the reason and checks nothing.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::fixture::model as model_fixture;

use ddon_cli::{Context, Failure, run};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::model::ModelFile;
use ddon_client::shader::Shader;
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use ddon_render::Renderer;
use model_fixture::{effect, extra, model};
use rstest::rstest;
use std::path::Path;
use std::sync::OnceLock;
use tempfile::TempDir;

/// One device per process, reopened per call so D3D12 WARP's process-wide singleton device is
/// never dropped mid-run while another test is using it.
fn shared_renderer() -> Result<Renderer, ddon_render::Unavailable> {
    static SHARED: OnceLock<Result<Renderer, String>> = OnceLock::new();
    match SHARED.get_or_init(|| Renderer::new().map_err(|why| why.to_string())) {
        Ok(renderer) => renderer.reopen(),
        Err(why) => Err(ddon_render::Unavailable(why.clone())),
    }
}

/// The system's renderer on the shared test device.
fn run_args(args: &[&str]) -> (Result<(), Failure>, String) {
    run_on(args, shared_renderer)
}

/// A renderer whose adapter request finds none.
fn no_adapter() -> Result<Renderer, ddon_render::Unavailable> {
    Renderer::with_adapter(|| None)
}

fn run_on(
    args: &[&str],
    renderer: fn() -> Result<Renderer, ddon_render::Unavailable>,
) -> (Result<(), Failure>, String) {
    let context = Context {
        renderer,
        client_from_env: ClientFolder::Unavailable(Unavailable::NotNamed),
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    };
    let mut out = Vec::new();
    let argv = std::iter::once("ddon-client-explorer").chain(args.iter().copied());
    let result = run(argv, &context, &mut out);
    (result, String::from_utf8(out).expect("UTF-8"))
}

fn text(path: &Path) -> &str {
    path.to_str().expect("a UTF-8 temporary path")
}

/// A quad from (-1, -1, 0) to (1, 1, 0) facing +Z: its document naming `mesh.bin`, and the
/// buffer of its positions and `u16` indices.
fn quad(mode: u32) -> (String, Vec<u8>) {
    let mut buffer = Vec::new();
    for value in [
        -1.0f32, -1.0, 0.0, 1.0, -1.0, 0.0, 1.0, 1.0, 0.0, -1.0, 1.0, 0.0,
    ] {
        buffer.extend(value.to_le_bytes());
    }
    for index in [0u16, 1, 2, 0, 2, 3] {
        buffer.extend(index.to_le_bytes());
    }
    let document = format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0}}],
"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1,"mode":{mode}}}]}}],
"buffers":[{{"byteLength":60,"uri":"mesh.bin"}}],
"bufferViews":[{{"buffer":0,"byteLength":48}},{{"buffer":0,"byteOffset":48,"byteLength":12}}],
"accessors":[
 {{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3","min":[-1,-1,0],"max":[1,1,0]}},
 {{"bufferView":1,"componentType":5123,"count":6,"type":"SCALAR"}}]}}"#
    );
    (document, buffer)
}

/// The run's result, or `None` after printing `unavailable` when there is no device.
fn drawn(result: Result<(), Failure>, out: &str) -> Option<()> {
    match result {
        Err(Failure::Refused(why)) if why.starts_with("no usable graphics adapter") => {
            eprintln!("render: unavailable ({why})");
            None
        }
        result => {
            assert!(result.is_ok(), "{result:?}\n{out}");
            Some(())
        }
    }
}

fn png(path: &Path) -> image::RgbaImage {
    image::open(path).expect("the PNG decodes").to_rgba8()
}

/// The quad's document and buffer written into `folder`: the input's arguments.
fn gltf_input(folder: &Path) -> Vec<String> {
    let (document, buffer) = quad(4);
    let input = folder.join("quad.gltf");
    std::fs::write(&input, document).expect("a file");
    std::fs::write(folder.join("mesh.bin"), buffer).expect("a file");
    vec![text(&input).to_owned()]
}

/// The fixture's model file and its effect file written into `folder`: the input's arguments.
fn model_input(folder: &Path) -> Vec<String> {
    let fixture = extra(vec![], &[]);
    let model_file = ModelFile::V210(model(&fixture, 0))
        .write(Layout::Pc)
        .expect("the model writes");
    // The fixture's texture object holds a constant buffer's body: written as one.
    let mut effect = effect(&fixture);
    if let Some(Some(object)) = effect.objects.get_mut(2) {
        object.kind = ddon_client::shader::CBUFFER;
    }
    let effect_file = Shader::V33(effect)
        .write(Layout::Pc)
        .expect("the effect file writes");
    let input = folder.join("triangle.mod");
    let effect_path = folder.join("effect.mfx");
    std::fs::write(&input, model_file).expect("a file");
    std::fs::write(&effect_path, effect_file).expect("a file");
    vec![
        text(&input).to_owned(),
        "--effect".to_owned(),
        text(&effect_path).to_owned(),
    ]
}

#[rstest]
#[case::a_gltf_document(gltf_input)]
#[case::a_model_file(model_input)]
fn without_a_usable_adapter_a_render_is_refused(#[case] input: fn(&Path) -> Vec<String>) {
    let folder = TempDir::new().expect("a temporary folder");
    let output = folder.path().join("out.png");
    let mut args = vec!["render".to_owned()];
    args.extend(input(folder.path()));
    args.extend(["--out".to_owned(), text(&output).to_owned()]);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (result, out) = run_on(&args, no_adapter);
    assert!(
        matches!(&result, Err(Failure::Refused(why))
            if why == "no usable graphics adapter: none on Direct3D 12 or Vulkan"),
        "{result:?}"
    );
    assert_eq!(out, "");
    assert!(!output.exists());
}

#[rstest]
#[case::a_size(&["--size", "40"], 40)]
fn a_gltf_document_is_drawn(#[case] options: &[&str], #[case] size: u32) {
    let folder = TempDir::new().expect("a temporary folder");
    let input = gltf_input(folder.path());
    let output = folder.path().join("out/quad.png");
    let mut args = vec!["render", input[0].as_str(), "--out", text(&output)];
    args.extend(options);
    let (result, out) = run_args(&args);
    let Some(()) = drawn(result, &out) else {
        return;
    };
    assert!(
        out.contains("drawn\t1 primitives, 2 triangles, 1 materials, 0 images"),
        "{out}"
    );
    let image = png(&output);
    assert_eq!(image.dimensions(), (size, size));
    assert_ne!(image.get_pixel(size / 2, size / 2), image.get_pixel(0, 0));
}

#[test]
fn a_model_file_is_exported_in_memory_and_drawn() {
    let folder = TempDir::new().expect("a temporary folder");
    let output = folder.path().join("triangle.png");
    let mut args = vec!["render".to_owned()];
    args.extend(model_input(folder.path()));
    args.extend(["--out", text(&output), "--size", "16"].map(str::to_owned));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (result, out) = run_args(&args);
    let Some(()) = drawn(result, &out) else {
        return;
    };
    assert!(out.contains("drawn\t1 primitives, 1 triangles"), "{out}");
    assert_eq!(png(&output).dimensions(), (16, 16));
}

#[rstest]
#[case::no_input_file("absent.gltf", None, "absent.gltf")]
#[case::nothing_to_draw(
    "points.gltf",
    Some(0),
    "nothing to draw (mesh 0 primitive 0: drawn as Points"
)]
#[case::not_a_document("broken.gltf", Some(u32::MAX), "not a glTF document")]
fn a_document_that_cannot_be_drawn_is_refused(
    #[case] name: &str,
    #[case] mode: Option<u32>,
    #[case] reason: &str,
) {
    let folder = TempDir::new().expect("a temporary folder");
    let input = folder.path().join(name);
    match mode {
        Some(u32::MAX) => std::fs::write(&input, "{").expect("a file"),
        Some(mode) => {
            let (document, buffer) = quad(mode);
            std::fs::write(&input, document).expect("a file");
            std::fs::write(folder.path().join("mesh.bin"), buffer).expect("a file");
        }
        None => {}
    }
    let output = folder.path().join("out.png");
    let (result, out) = run_args(&["render", text(&input), "--out", text(&output)]);
    assert!(
        matches!(&result, Err(Failure::Refused(why)) if why.contains(reason)),
        "{result:?}"
    );
    assert_eq!(out, "");
    assert!(!output.exists());
}
