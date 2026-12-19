//! Material variant selector and posed skinning tests for the 3D viewport.

use crate::common::{at_once, no_repaint};
use crate::model3d::{shown_in_3d, window};
use ddon_gui::handlers::motion3d::{Active3d, MotionPlayer};
use ddon_gui::model3d::{Kind, Mesh};
use ddon_gui::state::Asked;
use ddon_gui::ui::Explorer;
use ddon_render::glam::{Mat4, Vec3};
use ddon_render::{Bounds, Draw, DrawSkin, Material, Scene, Skin, SkinVertex, Vertex};
use egui_kittest::kittest::Queryable;
use std::collections::BTreeMap;
use std::sync::Arc;

fn variant_and_skinned_mesh() -> Arc<Mesh> {
    let v = |x: f32, y: f32| Vertex {
        position: [x, y, 0.0],
        normal: [0.0, 0.0, 1.0],
        tangent: [1.0, 0.0, 0.0, 1.0],
        uv: [0.0, 0.0],
        uv1: [0.0, 0.0],
        color: [1.0; 4],
    };
    let mut scene = Scene {
        draws: vec![Draw {
            vertices: vec![v(-1.0, -1.0), v(1.0, -1.0), v(1.0, 1.0), v(-1.0, 1.0)],
            indices: vec![0, 1, 2, 0, 2, 3],
            material: 0,
            mesh: 0,
            ..Draw::default()
        }],
        materials: vec![
            Material {
                name: Some("base".to_owned()),
                base_color: [1.0, 0.0, 0.0, 1.0],
                ..Material::default()
            },
            Material {
                name: Some("alt".to_owned()),
                base_color: [0.0, 1.0, 0.0, 1.0],
                ..Material::default()
            },
        ],
        ..Scene::default()
    };
    scene.set_variants(
        vec!["color 0".to_owned()],
        vec![BTreeMap::from([(0usize, 1usize)])],
    );
    scene.set_skins(
        vec![Skin {
            joints: vec![0],
            joint_names: vec![Some("root".to_owned())],
            inverse_bind_matrices: vec![Mat4::IDENTITY],
            bind_worlds: vec![Mat4::IDENTITY],
        }],
        vec![Some(DrawSkin {
            skin: 0,
            vertices: vec![
                SkinVertex {
                    joints: [0, 0, 0, 0],
                    weights: [1.0, 0.0, 0.0, 0.0],
                };
                4
            ],
        })],
    );
    let bounds = scene.bounds().expect("bounds");
    Arc::new(Mesh {
        kind: Kind::Model,
        scene,
        bounds,
        framed: bounds,
        summary: "1 primitives, 2 triangles, 2 materials, 0 images".to_owned(),
    })
}

#[test]
fn variant_selector_switches_material_variant_in_3d_view() {
    let mut harness = window();
    shown_in_3d(&mut harness, "obj/m02/m02.mod");
    let mesh = variant_and_skinned_mesh();
    {
        let state = &mut harness.state_mut().state;
        state.mesh = Asked::Built(Some(Ok(Arc::clone(&mesh))));
        state.orbit = Some(ddon_gui::model3d::Orbit::fitting(mesh.framing()));
    }
    harness.run();
    assert_eq!(harness.state().state.material_variant, None);

    harness.get_by_label("Variant").click();
    harness.run();
    harness.get_by_label("color 0").click();
    harness.run();
    assert_eq!(harness.state().state.material_variant, Some(0));

    harness.get_by_label("Variant").click();
    harness.run();
    harness.get_by_label("Default").click();
    harness.run();
    assert_eq!(harness.state().state.material_variant, None);
}

#[test]
fn motion_player_bound_mesh_poses_with_active_clip() {
    use ddon_client::Layout;
    use ddon_client::core::Resource;
    use ddon_client::model::{Joint, ModelFile};
    use ddon_client_test::fixture::model::{extra, model};
    use ddon_client_test::fixture::motion_lists::{lmt, motion, travelling};

    let bytes = lmt(&[motion(travelling())], &[Some(0)]);
    let mut player = MotionPlayer::from_bytes("pl000", &bytes).expect("lmt");
    let ModelFile::V210(parsed_mod) = ModelFile::read(
        &ModelFile::V210(model(&extra(vec![], &[]), 1))
            .write(Layout::Pc)
            .expect("mod"),
        Layout::Pc,
    )
    .expect("read") else {
        return;
    };
    let joints: Vec<Joint> = parsed_mod.joints;
    let bound = variant_and_skinned_mesh();
    player.bind_model(0, "test.mod".to_owned(), joints, Some(Arc::clone(&bound)));

    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("explorer");
    explorer.handlers.scene3d.active = Some(Active3d::Motion(Box::new(player)));

    let worlds = explorer
        .handlers
        .scene3d
        .active_pose()
        .expect("pose worlds");
    assert!(!worlds.is_empty());
    let effective = explorer.handlers.scene3d.effective_mesh(&bound);
    assert!(Arc::ptr_eq(&effective, &bound));
    let posed = effective.scene.posed(&worlds);
    assert_eq!(posed.draws.len(), 1);
    let _ = Bounds::of([Vec3::ZERO]);
}
