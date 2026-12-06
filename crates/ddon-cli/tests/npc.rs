//! `npc export` over a fake client folder (`npc_client`). Each row checks the scene the command
//! writes, or its refusal.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::fixture::model as model_fixture;
#[path = "../../ddon-client/tests/montage_builder/mod.rs"]
mod montage_builder;
mod npc_client;

use ddon_cli::{Context, Failure, run};
use ddon_client_fs::ClientFolder;
use ddon_client_fs::verify::Files;
use npc_client::{BODY_ONLY, Fake, HIDE_HAND, NPC, client};
use rstest::rstest;
use serde_json::Value;
use std::path::Path;

/// An attachment node: the name of the node it hangs under, and its matrix in thousandths.
type Attachment = (String, Vec<i64>);

/// What a scene holds: its parts, the body's mesh nodes by part number, the joint nodes, and
/// each attachment.
#[derive(Debug, PartialEq, Eq)]
struct Scene {
    parts: Vec<String>,
    body_parts: Vec<u64>,
    joints: usize,
    attachments: Vec<Attachment>,
}

fn summary(document: &Value) -> Scene {
    let nodes = document["nodes"].as_array().cloned().unwrap_or_default();
    let meshes = document["meshes"].as_array().cloned().unwrap_or_default();
    let name = |node: &Value| node["name"].as_str().unwrap_or_default().to_owned();
    let parts = document["extras"]["parts"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|part| part["name"].as_str().unwrap_or_default().to_owned())
        .collect();
    let body_parts = nodes
        .iter()
        .filter(|node| name(node).starts_with("body_"))
        .filter_map(|node| node["mesh"].as_u64())
        .filter_map(|mesh| meshes.get(usize::try_from(mesh).ok()?))
        .filter_map(|mesh| mesh["extras"]["parts_no"].as_u64())
        .collect();
    let joints = nodes
        .iter()
        .filter(|node| name(node).contains("/joint_"))
        .count();
    let under = |at: usize| {
        nodes
            .iter()
            .find(|node| {
                node["children"].as_array().is_some_and(|children| {
                    children
                        .iter()
                        .any(|child| child.as_u64() == u64::try_from(at).ok())
                })
            })
            .map_or_default(name)
    };
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a matrix element in thousandths fits an i64"
    )]
    let thousandths = |node: &Value| -> Vec<i64> {
        node["matrix"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_f64)
            .map(|value| (value * 1000.0).round() as i64)
            .collect()
    };
    let attachments = nodes
        .iter()
        .enumerate()
        .filter(|(_, node)| name(node).ends_with("/attachment"))
        .map(|(at, node)| (under(at), thousandths(node)))
        .collect();
    Scene {
        parts,
        body_parts,
        joints,
        attachments,
    }
}

/// What `npc export` did: the scene it wrote, or its refusal (in a row, a part of it).
#[derive(Debug)]
enum Outcome {
    Written(Scene),
    Refused(String),
}

fn refused(named: &str) -> Outcome {
    Outcome::Refused(named.to_owned())
}

/// `npc export <npc>` of a fake client with `fake`.
fn export(fake: Fake, npc: u32) -> Outcome {
    let root = tempfile::tempdir().expect("a temporary folder");
    let rom = client(root.path(), fake);
    let context = Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: ClientFolder::resolve(Some(rom.into_os_string()), Path::is_dir),
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    };
    let out = root.path().join("out");
    let args = [
        "ddon-client-explorer".to_owned(),
        "npc".to_owned(),
        "export".to_owned(),
        npc.to_string(),
        "--out".to_owned(),
        out.display().to_string(),
    ];
    let mut output = Vec::new();
    match run(args, &context, &mut output) {
        Ok(()) => {}
        Err(Failure::Refused(why)) => return Outcome::Refused(why),
        Err(other) => return Outcome::Refused(format!("{other}")),
    }
    let text = String::from_utf8(output).expect("UTF-8");
    assert!(
        text.lines().any(|line| line.starts_with("completeness\t")),
        "{text}"
    );
    let document = std::fs::read(out.join("n0005_00.gltf")).expect("the scene is written");
    Outcome::Written(summary(
        &serde_json::from_slice(&document).expect("the scene reads"),
    ))
}

/// A scene of `parts`, whose body draws `body_parts`, with `joints` joint nodes and each weapon
/// attached under a node by a column-major matrix, `attachments`.
fn scene(
    parts: &[&str],
    body_parts: &[u64],
    joints: usize,
    attachments: &[(&str, [f32; 16])],
) -> Outcome {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a matrix element in thousandths fits an i64"
    )]
    let thousandths = |matrix: &[f32; 16]| {
        matrix
            .iter()
            .map(|value| (f64::from(*value) * 1000.0).round() as i64)
            .collect()
    };
    Outcome::Written(Scene {
        parts: parts.iter().map(|part| (*part).to_owned()).collect(),
        body_parts: body_parts.to_vec(),
        joints,
        attachments: attachments
            .iter()
            .map(|(under, matrix)| ((*under).to_owned(), thousandths(matrix)))
            .collect(),
    })
}

/// A matrix that moves by `offset` and turns by the columns `x`, `y` and `z`.
const fn placed(x: [f32; 3], y: [f32; 3], z: [f32; 3], offset: [f32; 3]) -> [f32; 16] {
    [
        x[0], x[1], x[2], 0.0, y[0], y[1], y[2], 0.0, z[0], z[1], z[2], 0.0, offset[0], offset[1],
        offset[2], 1.0,
    ]
}

/// The sword's place at joint 1, unturned.
const SWORD_AT: [f32; 16] = placed(
    [1.0, 0.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, 0.0, 1.0],
    [1.0, 2.0, 3.0],
);
/// The sword's place turned by 90 degrees about X, then 90 about Z: X goes to Y, Y to Z and Z
/// to X.
const SWORD_TURNED: [f32; 16] = placed(
    [0.0, 1.0, 0.0],
    [0.0, 0.0, 1.0],
    [1.0, 0.0, 0.0],
    [1.0, 2.0, 3.0],
);
/// The shield's place at joint 0, by the primary offsets' row 2.
const SHIELD_AT: [f32; 16] = placed(
    [1.0, 0.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, 0.0, 1.0],
    [4.0, 5.0, 6.0],
);

const ARMOURED: Fake = Fake {
    armour: Some(0),
    ..BODY_ONLY
};
const HIDING: Fake = Fake {
    armour: Some(HIDE_HAND),
    ..BODY_ONLY
};
const BENT: Fake = Fake {
    armour: Some(0),
    armour_shift: 0.5,
    ..BODY_ONLY
};
const ARMED: Fake = Fake {
    sword: true,
    ..BODY_ONLY
};
const TURNED_AND_SHIELDED: Fake = Fake {
    sword: true,
    shield: true,
    sword_rotation: [90.0, 0.0, 90.0],
    ..BODY_ONLY
};
const NO_BODY: Fake = Fake {
    body: false,
    ..BODY_ONLY
};
const NO_EYE_PRESET: Fake = Fake {
    eye_preset: 9,
    ..BODY_ONLY
};

#[rstest]
#[case::one_part(BODY_ONLY, NPC, scene(&["body_pl000000_01"], &[1, 7], 2, &[]))]
#[case::two_parts_on_one_skeleton(ARMOURED, NPC, scene(&["body_pl000000_01", "armorarm_aa200000_00"], &[1, 7], 2, &[]))]
#[case::a_part_hidden_by_a_hide_word(HIDING, NPC, scene(&["body_pl000000_01", "armorarm_aa200000_00"], &[1], 2, &[]))]
#[case::a_weapon_attached(ARMED, NPC, scene(&["body_pl000000_01", "wepmain_wp300014"], &[1, 7], 4, &[("body_pl000000_01/joint_1", SWORD_AT)]))]
#[case::a_weapon_turned_about_x_then_z_and_a_shield_by_the_primary_offsets(
    TURNED_AND_SHIELDED,
    NPC,
    scene(
        &["body_pl000000_01", "wepmain_wp300014", "wepsub_wp301010"],
        &[1, 7],
        6,
        &[("body_pl000000_01/joint_1", SWORD_TURNED), ("body_pl000000_01/joint_0", SHIELD_AT)],
    )
)]
#[case::a_joint_off_the_skeleton(
    BENT,
    NPC,
    refused("joint 1's matrix differs from the skeleton's")
)]
#[case::an_unknown_npc(BODY_ONLY, 6, refused("NPC 6: the NPC ledger"))]
#[case::a_missing_part(NO_BODY, NPC, refused("obj\\pl\\pl000000\\model\\pl000000_01.mod"))]
#[case::a_face_preset_with_no_file(
    NO_EYE_PRESET,
    NPC,
    refused("obj\\pl\\pl000000\\edit\\preset\\face\\eye9")
)]
fn npc_export_writes_the_look_as_the_game_draws_it(
    #[case] fake: Fake,
    #[case] npc: u32,
    #[case] expected: Outcome,
) {
    match (export(fake, npc), expected) {
        (Outcome::Written(got), Outcome::Written(expected)) => assert_eq!(got, expected),
        (Outcome::Refused(why), Outcome::Refused(named)) => {
            assert!(why.contains(&named), "{why}");
        }
        (got, expected) => assert_eq!(format!("{got:?}"), format!("{expected:?}")),
    }
}

/// The body's joint 1's local matrix in the scene `npc export` writes for `fake`.
fn joint_1(fake: Fake) -> Vec<f32> {
    let root = tempfile::tempdir().expect("a temporary folder");
    let rom = client(root.path(), fake);
    let context = Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: ClientFolder::resolve(Some(rom.into_os_string()), Path::is_dir),
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    };
    let out = root.path().join("out");
    let args = ["ddon-client-explorer", "npc", "export", "5", "--out"]
        .map(str::to_owned)
        .into_iter()
        .chain([out.display().to_string()]);
    run(args, &context, &mut Vec::new()).expect("the export runs");
    let document: Value = serde_json::from_slice(
        &std::fs::read(out.join("n0005_00.gltf")).expect("the scene is written"),
    )
    .expect("the scene reads");
    let nodes = document["nodes"].as_array().cloned().unwrap_or_default();
    let node = nodes
        .iter()
        .find(|node| node["name"] == "body_pl000000_01/joint_1")
        .expect("the body's joint 1");
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a matrix element is an f32"
    )]
    let matrix = node["matrix"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_f64)
        .map(|value| value as f32)
        .collect();
    matrix
}

/// The identity moved by `z` along Z.
fn moved_along_z(z: f32) -> Vec<f32> {
    vec![
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, z, 1.0,
    ]
}

/// The identity scaled by `x`, `y` and `z`.
fn scaled(x: f32, y: f32, z: f32) -> Vec<f32> {
    vec![
        x, 0.0, 0.0, 0.0, 0.0, y, 0.0, 0.0, 0.0, 0.0, z, 0.0, 0.0, 0.0, 0.0, 1.0,
    ]
}

/// Joint 201 is face constraint 111, which `mHitai` moves along Z by 2.172 per unit; joint 1 is
/// body constraint 1, scaled by the height (1.1 at 198) and by the body's rate of it (0.5).
#[rstest]
#[case::the_normal_face_leaves_the_joint(Fake { joint: 201, ..BODY_ONLY }, moved_along_z(0.0))]
#[case::the_forehead_slider_moves_its_joint(
    Fake { joint: 201, forehead: 1.0, ..BODY_ONLY },
    moved_along_z(2.172)
)]
#[case::a_joint_no_face_constraint_names(Fake { forehead: 1.0, ..BODY_ONLY }, moved_along_z(0.0))]
#[case::the_height_scales_a_body_joint(Fake { height: 198.0, ..BODY_ONLY }, scaled(1.05, 1.1, 1.05))]
#[case::the_head_scale_scales_a_face_joint(
    Fake { joint: 201, head_size: 1.2, ..BODY_ONLY },
    scaled(1.2, 1.2, 1.2)
)]
fn npc_export_poses_the_joints_by_the_edit(#[case] fake: Fake, #[case] expected: Vec<f32>) {
    let got = joint_1(fake);
    assert_eq!(got.len(), 16, "{got:?}");
    for (got, want) in got.iter().zip(&expected) {
        assert!((got - want).abs() < 1e-5, "{got:?} against {expected:?}");
    }
}
