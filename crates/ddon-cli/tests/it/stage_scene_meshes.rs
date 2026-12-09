//! Skinned-mesh edit detection in `stage import`: a skinned primitive rewritten in armature
//! space with matching inverse bind matrices (even after moving its instance node) is accepted,
//! while a vertex edit made to a skinned primitive inside the scene document is refused by name.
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
use serde_json::{Value, json};
use stage_client::{Collision, OBJECT_MODEL, PLACES, STAGE, client};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

struct ExportedStage {
    root: TempDir,
    rom: PathBuf,
    scene: PathBuf,
}

fn run_cli(rom: &Path, args: &[&str]) -> (Result<(), Failure>, Vec<String>) {
    let context = Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: ClientFolder::resolve(Some(rom.as_os_str().to_owned()), Path::is_dir),
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    };
    let argv = std::iter::once("ddon-client-explorer").chain(args.iter().copied());
    let mut output = Vec::new();
    let result = run(argv, &context, &mut output);
    let lines = String::from_utf8(output)
        .expect("UTF-8")
        .lines()
        .map(str::to_owned)
        .collect();
    (result, lines)
}

fn export_stage() -> ExportedStage {
    let root = tempfile::tempdir().expect("tempdir");
    let rom = client(root.path(), Collision::None);
    let out = root.path().join("export");
    let (result, lines) = run_cli(
        &rom,
        &[
            "stage",
            "export",
            &STAGE.to_string(),
            "--out",
            &out.display().to_string(),
        ],
    );
    assert!(result.is_ok(), "{lines:?}");
    ExportedStage {
        scene: out.join(format!("st{STAGE:04}.gltf")),
        root,
        rom,
    }
}

fn node_at(scene: &Value, name: &str) -> usize {
    scene["nodes"]
        .as_array()
        .expect("nodes")
        .iter()
        .position(|node| node["name"] == name)
        .expect("node")
}

/// Packed binary buffer of a skinned primitive's positions (in armature space), `JOINTS_0`,
/// `WEIGHTS_0`, and `inverseBindMatrices`, together with its bounds and byte ranges.
struct SkinnedBuffer {
    bytes: Vec<u8>,
    count: usize,
    min: [f32; 3],
    max: [f32; 3],
    pos: (usize, usize),
    joints: (usize, usize),
    weights: (usize, usize),
    ibm: (usize, usize),
}

fn build_skinned_buffer(
    own_positions: &[[f32; 3]],
    armature: Mat4,
    joint_local: Mat4,
    vertex_edit: Vec3,
) -> SkinnedBuffer {
    let ibm = joint_local.inverse() * armature.inverse();
    let mut bytes = Vec::new();
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    let pos_start = bytes.len();
    for (idx, &p) in own_positions.iter().enumerate() {
        let model_p = Vec3::from_array(p) + if idx == 0 { vertex_edit } else { Vec3::ZERO };
        let arm_p = armature.transform_point3(model_p).to_array();
        for axis in 0..3 {
            min[axis] = min[axis].min(arm_p[axis]);
            max[axis] = max[axis].max(arm_p[axis]);
        }
        for v in arm_p {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
    }
    let pos = (pos_start, bytes.len() - pos_start);
    let joints_start = bytes.len();
    for _ in 0..own_positions.len() {
        for j in [0u16; 4] {
            bytes.extend_from_slice(&j.to_le_bytes());
        }
    }
    let joints = (joints_start, bytes.len() - joints_start);
    let weights_start = bytes.len();
    for _ in 0..own_positions.len() {
        for w in [1.0_f32, 0.0, 0.0, 0.0] {
            bytes.extend_from_slice(&w.to_le_bytes());
        }
    }
    let weights = (weights_start, bytes.len() - weights_start);
    let ibm_start = bytes.len();
    for v in ibm.to_cols_array() {
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    let ibm = (ibm_start, bytes.len() - ibm_start);
    SkinnedBuffer {
        bytes,
        count: own_positions.len(),
        min,
        max,
        pos,
        joints,
        weights,
        ibm,
    }
}

fn append_accessors(scene: &mut Value, buf_idx: usize, data: &SkinnedBuffer) -> [usize; 4] {
    let views = scene["bufferViews"].as_array_mut().expect("views");
    let mut add_view = |(offset, len): (usize, usize)| {
        let index = views.len();
        views.push(json!({ "buffer": buf_idx, "byteOffset": offset, "byteLength": len }));
        index
    };
    let pos_view = add_view(data.pos);
    let joints_view = add_view(data.joints);
    let weights_view = add_view(data.weights);
    let ibm_view = add_view(data.ibm);
    let accessors = scene["accessors"].as_array_mut().expect("accessors");
    let pos_acc = accessors.len();
    accessors.push(json!({
        "bufferView": pos_view, "componentType": 5126, "count": data.count, "type": "VEC3",
        "min": data.min, "max": data.max,
    }));
    let joints_acc = accessors.len();
    accessors.push(json!({
        "bufferView": joints_view, "componentType": 5123, "count": data.count, "type": "VEC4"
    }));
    let weights_acc = accessors.len();
    accessors.push(json!({
        "bufferView": weights_view, "componentType": 5126, "count": data.count, "type": "VEC4"
    }));
    let ibm_acc = accessors.len();
    accessors.push(json!({
        "bufferView": ibm_view, "componentType": 5126, "count": 1, "type": "MAT4"
    }));
    [pos_acc, joints_acc, weights_acc, ibm_acc]
}

/// Rewrites the placed object's primitive 0 inside `scene` as a skinned mesh in a foreign
/// buffer whose positions are transformed into armature space by `armature` (with matching
/// `inverseBindMatrices`) and optionally displaced by `vertex_edit` in model space.
fn rewrite_object_as_skinned_in_foreign_buffer(
    stage: &ExportedStage,
    scene: &mut Value,
    armature: Mat4,
    vertex_edit: Vec3,
) {
    let stem = OBJECT_MODEL.rsplit('\\').next().expect("stem");
    let folder = stage.scene.parent().expect("folder");
    let model_folder = folder.join(OBJECT_MODEL.replace('\\', "/"));
    let own_gltf = gltf::Gltf::open(model_folder.join(format!("{stem}.gltf"))).expect("own gltf");
    let own_bin = std::fs::read(model_folder.join(format!("{stem}.bin"))).expect("own bin");
    let own_positions: Vec<[f32; 3]> = own_gltf
        .meshes()
        .next()
        .expect("mesh")
        .primitives()
        .next()
        .expect("prim")
        .reader(|_| Some(own_bin.as_slice()))
        .read_positions()
        .expect("positions")
        .collect();
    let joint_local = Mat4::from_translation(Vec3::new(0.0, 5.0, 0.0));
    let data = build_skinned_buffer(&own_positions, armature, joint_local, vertex_edit);
    std::fs::write(folder.join("skinned.bin"), &data.bytes).expect("writes foreign bin");

    let buf_idx = scene["buffers"].as_array().expect("buffers").len();
    scene["buffers"]
        .as_array_mut()
        .expect("buffers")
        .push(json!({ "uri": "skinned.bin", "byteLength": data.bytes.len() }));
    let [pos_acc, joints_acc, weights_acc, ibm_acc] = append_accessors(scene, buf_idx, &data);

    let instance_idx = node_at(scene, PLACES[0].name);
    let prim_idx = usize::try_from(
        scene["nodes"][instance_idx]["children"][0]
            .as_u64()
            .expect("prim child"),
    )
    .expect("fits");
    let joint_idx = scene["nodes"].as_array().expect("nodes").len();
    scene["nodes"].as_array_mut().expect("nodes").push(json!({
        "name": format!("{stem}/joint_0"),
        "matrix": joint_local.to_cols_array(),
    }));
    scene["nodes"][instance_idx]["children"]
        .as_array_mut()
        .expect("children")
        .push(json!(joint_idx));

    if scene.get("skins").is_none() {
        scene["skins"] = json!([]);
    }
    let skin_idx = scene["skins"].as_array().expect("skins").len();
    scene["skins"].as_array_mut().expect("skins").push(json!({
        "joints": [joint_idx],
        "inverseBindMatrices": ibm_acc,
    }));
    let mesh_idx = scene["meshes"].as_array().expect("meshes").len();
    scene["meshes"].as_array_mut().expect("meshes").push(json!({
        "primitives": [{
            "attributes": {
                "POSITION": pos_acc,
                "JOINTS_0": joints_acc,
                "WEIGHTS_0": weights_acc,
            }
        }]
    }));
    scene["nodes"][prim_idx]["mesh"] = json!(mesh_idx);
    scene["nodes"][prim_idx]["skin"] = json!(skin_idx);
}

#[rstest]
#[case::unedited_armature_space_is_accepted(Vec3::ZERO, false, None)]
#[case::moved_instance_with_unedited_skinned_mesh_is_accepted(Vec3::ZERO, true, None)]
#[case::edited_skinned_vertex_is_refused(
    Vec3::new(3.0, 0.0, 0.0),
    false,
    Some("primitive 0's mesh is edited in the scene document")
)]
fn skinned_mesh_edits_in_scene_are_detected_cleanly(
    #[case] vertex_edit: Vec3,
    #[case] move_instance: bool,
    #[case] refused: Option<&str>,
) {
    let stage = export_stage();
    let mut scene: Value =
        serde_json::from_slice(&std::fs::read(&stage.scene).expect("reads")).expect("json");
    if move_instance {
        let inst = node_at(&scene, PLACES[0].name);
        let before = Mat4::from_scale_rotation_translation(
            Vec3::from_array(PLACES[0].scale),
            Quat::from_rotation_y(PLACES[0].angle[1])
                * Quat::from_rotation_x(PLACES[0].angle[0])
                * Quat::from_rotation_z(PLACES[0].angle[2]),
            Vec3::from_array(PLACES[0].position),
        );
        let moved = Mat4::from_translation(Vec3::new(15.0, 0.0, -5.0)) * before;
        scene["nodes"][inst]["matrix"] = json!(moved.to_cols_array());
    }
    let armature = Mat4::from_scale_rotation_translation(
        Vec3::splat(0.01),
        Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
        Vec3::new(1.5, -2.0, 0.25),
    );
    rewrite_object_as_skinned_in_foreign_buffer(&stage, &mut scene, armature, vertex_edit);
    std::fs::write(&stage.scene, serde_json::to_vec(&scene).expect("json")).expect("writes");

    let mod_dir = stage.root.path().join("mod");
    let (result, lines) = run_cli(
        &stage.rom,
        &[
            "stage",
            "import",
            &stage.scene.display().to_string(),
            "--client",
            &stage.rom.display().to_string(),
            "--client-build",
            "02030004",
            "--out",
            &mod_dir.display().to_string(),
        ],
    );
    match refused {
        None => {
            assert!(result.is_ok(), "{lines:?}");
            if move_instance {
                assert!(
                    lines
                        .iter()
                        .any(|line| line.ends_with("moved records 10 (mPosition)")),
                    "{lines:?}"
                );
            }
        }
        Some(expected) => {
            assert!(matches!(result, Err(Failure::Findings(_))), "{lines:?}");
            assert!(
                lines.iter().any(|line| line.contains(expected)),
                "{lines:?}"
            );
            assert!(!mod_dir.join("mod.json").exists(), "nothing is written");
        }
    }
}
