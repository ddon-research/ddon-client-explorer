//! `stage export` over a fake client folder (`stage_client`): the scene's layers, each model
//! written once and drawn at each record's place, the collision mesh as a layer of its own,
//! and a placement whose model is missing named in a not-applied line.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use crate::stage_client;

use ddon_cli::{Context, Failure, run};
use ddon_client_fs::ClientFolder;
use ddon_client_fs::verify::Files;
use glam::{Mat4, Quat, Vec3};
use rstest::rstest;
use serde_json::Value;
use stage_client::{COLLISION, Collision, OBJECT_MODEL, PLACES, STAGE, client};
use std::path::Path;
use tempfile::TempDir;

/// An export of the fake stage: its folder, its result and its output lines.
struct Exported {
    out: TempDir,
    result: Result<(), Failure>,
    lines: Vec<String>,
}

impl Exported {
    /// The scene's document.
    fn scene(&self) -> Value {
        let path = self.out.path().join(format!("st{STAGE:04}.gltf"));
        let bytes = std::fs::read(&path).expect("the scene is written");
        serde_json::from_slice(&bytes).expect("the scene reads")
    }
}

/// `stage export` of the fake stage, its stage info naming `collision`.
fn export(collision: Collision) -> Exported {
    let root = tempfile::tempdir().expect("a temporary folder");
    let rom = client(root.path(), collision);
    let out = tempfile::tempdir().expect("a temporary folder");
    let context = Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: ClientFolder::resolve(Some(rom.into_os_string()), Path::is_dir),
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    };
    let args = [
        "ddon-client-explorer",
        "stage",
        "export",
        &STAGE.to_string(),
        "--out",
        &out.path().display().to_string(),
    ]
    .map(str::to_owned);
    let mut output = Vec::new();
    let result = run(args.to_vec(), &context, &mut output);
    let lines = String::from_utf8(output)
        .expect("UTF-8")
        .lines()
        .map(str::to_owned)
        .collect();
    Exported { out, result, lines }
}

/// The scene's node named `name`.
fn node<'a>(scene: &'a Value, name: &str) -> &'a Value {
    scene["nodes"]
        .as_array()
        .expect("the scene has nodes")
        .iter()
        .find(|node| node["name"] == name)
        .expect("the scene has the node")
}

/// The meshes the nodes under `node` draw, by index.
fn meshes_under(scene: &Value, node: &Value) -> Vec<u64> {
    let mut meshes: Vec<u64> = node["mesh"].as_u64().into_iter().collect();
    for child in node["children"].as_array().into_iter().flatten() {
        let at = usize::try_from(child.as_u64().expect("an index")).expect("fits");
        meshes.extend(meshes_under(scene, &scene["nodes"][at]));
    }
    meshes
}

/// The column-major matrix of a place: `T · Ry · Rx · Rz · S`, built by hand.
fn expected(position: [f32; 3], angle: [f32; 3], scale: [f32; 3]) -> Mat4 {
    let [x, y, z] = angle;
    Mat4::from_translation(Vec3::from_array(position))
        * Mat4::from_quat(Quat::from_rotation_y(y))
        * Mat4::from_quat(Quat::from_rotation_x(x))
        * Mat4::from_quat(Quat::from_rotation_z(z))
        * Mat4::from_scale(Vec3::from_array(scale))
}

#[rstest]
#[case::turned_about_y(0, [0.0, 0.0, -1.0])]
#[case::z_then_x(1, [0.0, 0.0, 2.0])]
fn a_record_s_place_is_its_instance_s_matrix(#[case] place: usize, #[case] x_axis: [f32; 3]) {
    let exported = export(Collision::None);
    assert!(exported.result.is_ok(), "{:?}", exported.lines);
    let scene = exported.scene();
    let place = &PLACES[place];
    let instance = node(&scene, place.name);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a matrix element is an f32 written as a JSON number"
    )]
    let values: Vec<f32> = instance["matrix"]
        .as_array()
        .expect("a matrix")
        .iter()
        .map(|value| value.as_f64().expect("a number") as f32)
        .collect();
    let matrix = Mat4::from_cols_slice(&values);
    let want = expected(place.position, place.angle, place.scale);
    assert!(matrix.abs_diff_eq(want, 1e-4), "{matrix} against {want}");
    assert!(
        matrix
            .x_axis
            .truncate()
            .abs_diff_eq(Vec3::from_array(x_axis), 1e-4),
        "{matrix}"
    );
    assert_eq!(
        instance["extras"]["unit"], 1,
        "the instance names its unit: {instance}"
    );
}

#[test]
fn a_model_placed_twice_is_written_once_and_drawn_twice() {
    let exported = export(Collision::None);
    assert!(exported.result.is_ok(), "{:?}", exported.lines);
    let scene = exported.scene();
    let [first, second] = &PLACES;
    let first = meshes_under(&scene, node(&scene, first.name));
    let second = meshes_under(&scene, node(&scene, second.name));
    assert!(!first.is_empty(), "the first place draws a mesh");
    assert_eq!(first, second, "both places draw the same meshes");
    let folder = OBJECT_MODEL.replace('\\', "/");
    let stem = OBJECT_MODEL.rsplit('\\').next().expect("a stem");
    let drawn: Vec<&String> = exported
        .lines
        .iter()
        .filter(|line| line.starts_with("drawn\tobjects\t"))
        .collect();
    assert_eq!(drawn.len(), 1, "{:?}", exported.lines);
    assert!(drawn[0].contains(&folder) && drawn[0].ends_with("places 2"));
    assert!(
        exported
            .out
            .path()
            .join(&folder)
            .join(format!("{stem}.gltf"))
            .is_file()
    );
}

#[rstest]
#[case::without_collision(Collision::None, &["scenery", "objects"])]
#[case::with_a_scroll_mesh(Collision::Scroll, &["scenery", "objects", "scroll collision"])]
fn all_layers_are_combined_under_one_gltf_scene(
    #[case] collision: Collision,
    #[case] layers: &[&str],
) {
    let exported = export(collision);
    assert!(exported.result.is_ok(), "{:?}", exported.lines);
    let scene = exported.scene();
    assert_eq!(scene["scene"], 0);
    let scenes = scene["scenes"].as_array().expect("scenes");
    assert_eq!(scenes.len(), 1, "expected one combined scene: {scenes:?}");
    let stage_name = format!("st{STAGE:04}");
    assert_eq!(scenes[0]["name"], stage_name);
    let nodes = scene["nodes"].as_array().expect("nodes");
    let root_names: Vec<&str> = scenes[0]["nodes"]
        .as_array()
        .expect("scene nodes")
        .iter()
        .map(|index| {
            let at = usize::try_from(index.as_u64().expect("an index")).expect("fits");
            nodes[at]["name"].as_str().expect("a name")
        })
        .collect();
    let expected: Vec<String> = layers
        .iter()
        .map(|layer| format!("{stage_name} {layer}"))
        .collect();
    assert_eq!(root_names, expected);
    for layer in layers {
        let root = node(&scene, &format!("{stage_name} {layer}"));
        let scale = root["matrix"][0].as_f64().expect("a number");
        assert!((scale - 0.01).abs() < 1e-6, "{layer} is in metres: {scale}");
    }
    if matches!(collision, Collision::Scroll) {
        let stem = COLLISION.rsplit('\\').next().expect("a stem");
        let mesh = node(&scene, stem);
        assert!(!meshes_under(&scene, mesh).is_empty(), "the mesh draws");
    }
}

#[rstest]
#[case::missing_scenery_model(
    "not-applied\tscheduler model\tunit md02: not placed: scr\\md02.mod is missing"
)]
#[case::record_of_no_unit(
    "not-applied\tlayout stage/st0007/lot/st0007_00.arc\trecord 12: not placed: object 3 has no \
     object parameter record"
)]
fn a_placement_that_cannot_be_drawn_is_named(#[case] line: &str) {
    let exported = export(Collision::None);
    assert!(exported.result.is_ok(), "{:?}", exported.lines);
    assert!(
        exported.lines.iter().any(|written| written == line),
        "{:#?}",
        exported.lines
    );
    assert!(
        exported
            .lines
            .last()
            .is_some_and(|last| last.starts_with("completeness\t")),
        "{:?}",
        exported.lines.last()
    );
}
