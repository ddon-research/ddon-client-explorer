//! Placed-part scene assembly: 0, 1 and many instances over nested child nodes and skins.
#![expect(
    clippy::expect_used,
    reason = "the test helper assertions fail the test through expect"
)]

use ddon_export::scene::{self, Frame, Instance, Part, Placement};
use serde_json::{Value, json};

fn placed_part_gltf() -> Vec<u8> {
    let doc = json!({
        "asset": { "version": "2.0" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [
            { "name": "root", "children": [1, 2] },
            { "name": "mesh_node", "mesh": 0, "skin": 0, "extras": { "tag": "kept" } },
            { "name": "joint_0" }
        ],
        "skins": [
            { "joints": [2], "skeleton": 2 }
        ],
        "meshes": [
            { "primitives": [{ "attributes": { "POSITION": 0 } }] }
        ],
        "accessors": [
            { "componentType": 5126, "count": 3, "type": "VEC3" }
        ]
    });
    serde_json::to_vec(&doc).expect("serializes")
}

fn identity() -> [f32; 16] {
    [
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ]
}

fn translated(x: f32) -> [f32; 16] {
    let mut m = identity();
    m[12] = x;
    m
}

fn assert_multi_layer_instances(nodes: &[Value], skins: &[Value], expected: &[Instance]) {
    let layer_idx = nodes
        .iter()
        .position(|n| n["name"] == "st0001 multi_layer")
        .expect("layer exists");
    let layer_children = nodes[layer_idx]["children"]
        .as_array()
        .expect("layer children");
    assert_eq!(layer_children.len(), expected.len());

    let mut copied_mesh_nodes = Vec::new();
    let mut copied_skins = Vec::new();
    for (idx, child) in layer_children.iter().enumerate() {
        let inst_idx = usize::try_from(child.as_u64().expect("idx")).expect("fits");
        let inst = &nodes[inst_idx];
        assert_eq!(inst["name"], expected[idx].name);
        if idx < 2 {
            assert_eq!(inst["extras"]["id"], idx + 1);
        } else {
            assert!(inst.get("extras").is_none());
        }
        let root_idx = usize::try_from(inst["children"][0].as_u64().expect("root")).expect("fits");
        let root = &nodes[root_idx];
        assert_eq!(root["name"], "multi/root");
        let root_children = root["children"].as_array().expect("root children");
        assert_eq!(root_children.len(), 2);
        let mesh_idx = usize::try_from(root_children[0].as_u64().expect("mesh")).expect("fits");
        let joint_idx = usize::try_from(root_children[1].as_u64().expect("joint")).expect("fits");
        copied_mesh_nodes.push(mesh_idx);
        let mesh_node = &nodes[mesh_idx];
        assert_eq!(mesh_node["extras"]["tag"], "kept");
        let skin_idx = usize::try_from(mesh_node["skin"].as_u64().expect("skin")).expect("fits");
        copied_skins.push(skin_idx);
        let skin = &skins[skin_idx];
        assert_eq!(skin["joints"], json!([joint_idx]));
        assert_eq!(skin["skeleton"], json!(joint_idx));
    }
    copied_mesh_nodes.sort_unstable();
    copied_mesh_nodes.dedup();
    assert_eq!(copied_mesh_nodes.len(), expected.len());
    copied_skins.sort_unstable();
    copied_skins.dedup();
    assert_eq!(copied_skins.len(), expected.len());
}

#[test]
fn placed_instances_preserve_children_skins_and_extras_across_counts() {
    let doc = placed_part_gltf();
    let one = [Instance {
        name: "only".to_owned(),
        matrix: translated(1.0),
        extras: Some(json!({ "id": 1 })),
    }];
    let many = [
        Instance {
            name: "first".to_owned(),
            matrix: translated(1.0),
            extras: Some(json!({ "id": 1 })),
        },
        Instance {
            name: "second".to_owned(),
            matrix: translated(2.0),
            extras: Some(json!({ "id": 2 })),
        },
        Instance {
            name: "third".to_owned(),
            matrix: translated(3.0),
            extras: None,
        },
    ];
    let parts = [
        Part {
            name: "empty",
            folder: "empty",
            document: &doc,
            placement: Placement::Placed {
                layer: "empty_layer",
                instances: &[],
            },
            drawn: None,
        },
        Part {
            name: "single",
            folder: "single",
            document: &doc,
            placement: Placement::Placed {
                layer: "single_layer",
                instances: &one,
            },
            drawn: None,
        },
        Part {
            name: "multi",
            folder: "multi",
            document: &doc,
            placement: Placement::Placed {
                layer: "multi_layer",
                instances: &many,
            },
            drawn: None,
        },
    ];
    let frame = Frame {
        name: "st0001".to_owned(),
        matrix: identity(),
    };
    let bytes = scene::assemble_in(&parts, &|_| Vec::new(), Some(frame)).expect("assembles");
    let scene: Value = serde_json::from_slice(&bytes).expect("parses");

    let nodes = scene["nodes"].as_array().expect("nodes");
    let skins = scene["skins"].as_array().expect("skins");
    // 4 (empty: 3 part + 1 layer) + 5 (single: 3 part + 1 layer + 1 inst)
    // + 13 (multi: 3 part + 1 layer + 2*3 copied + 3 inst) = 22.
    assert_eq!(nodes.len(), 22);
    // 1 skin (empty) + 1 skin (single) + 3 skins (multi: original + 2 copies) = 5.
    assert_eq!(skins.len(), 5);
    assert_multi_layer_instances(nodes, skins, &many);
}

#[test]
fn stage_assemble_combines_all_five_layers_under_one_gltf_scene() {
    use ddon_export::stage::{self, Layer};

    let doc = placed_part_gltf();
    let one = [Instance {
        name: "placed".to_owned(),
        matrix: translated(10.0),
        extras: None,
    }];
    let parts: Vec<Part<'_>> = Layer::ALL
        .iter()
        .map(|layer| Part {
            name: layer.name(),
            folder: layer.name(),
            document: &doc,
            placement: Placement::Placed {
                layer: layer.name(),
                instances: &one,
            },
            drawn: None,
        })
        .collect();
    let mut scale_cm = identity();
    scale_cm[0] = 0.01;
    scale_cm[5] = 0.01;
    scale_cm[10] = 0.01;
    let frame = Frame {
        name: "st0200".to_owned(),
        matrix: scale_cm,
    };
    let bytes = stage::assemble(&parts, &|_| Vec::new(), frame).expect("assembles");
    let root: Value = serde_json::from_slice(&bytes).expect("parses");
    assert_eq!(root["scene"], 0);
    let scenes = root["scenes"].as_array().expect("scenes");
    assert_eq!(scenes.len(), 1);
    assert_eq!(scenes[0]["name"], "st0200");
    let scene_nodes = scenes[0]["nodes"].as_array().expect("scene nodes");
    let nodes = root["nodes"].as_array().expect("nodes");
    let layer_names: Vec<&str> = scene_nodes
        .iter()
        .map(|idx| {
            let at = usize::try_from(idx.as_u64().expect("index")).expect("fits");
            nodes[at]["name"].as_str().expect("name")
        })
        .collect();
    assert_eq!(
        layer_names,
        [
            "st0200 scenery",
            "st0200 objects",
            "st0200 object collision",
            "st0200 scroll collision",
            "st0200 effect collision",
        ]
    );
}

#[test]
fn plan_with_draw_modes_separates_shadow_proxies_from_scenery() {
    use ddon_client::core::Resource;
    use ddon_client::deps::{Edge, ResourceKey};
    use ddon_client::model::ModelFile;
    use ddon_client::resolve::{Node, Origin};
    use ddon_client::scheduler::Scheduler;
    use ddon_export::stage::{self, Layer};
    use std::collections::BTreeMap;

    let origin = Origin::Loose {
        file: "test".to_owned(),
    };
    let node = |edge: Edge, key: ResourceKey, children: Vec<Node>| Node {
        edge: Some(edge),
        key,
        origin: origin.clone(),
        unreadable: None,
        not_applied: Vec::new(),
        children,
    };
    let sched_key = ResourceKey::of_class(Scheduler::CLASS, "scr\\test").expect("scheduler");
    let visible_key = ResourceKey::of_class(ModelFile::CLASS, "scr\\vis").expect("model");
    let proxy_key = ResourceKey::of_class(ModelFile::CLASS, "scr\\proxy").expect("model");
    let mut tree = Node {
        edge: None,
        key: ResourceKey::File("stage".to_owned()),
        origin: origin.clone(),
        unreadable: None,
        not_applied: Vec::new(),
        children: vec![node(
            Edge::Scheduler {
                role: "model".to_owned(),
            },
            sched_key,
            vec![
                node(
                    Edge::SchedulerUnit {
                        name: "vis_unit".to_owned(),
                        prop: "mpModel".to_owned(),
                    },
                    visible_key.clone(),
                    Vec::new(),
                ),
                node(
                    Edge::SchedulerUnit {
                        name: "shadow_unit".to_owned(),
                        prop: "mpModel".to_owned(),
                    },
                    proxy_key.clone(),
                    Vec::new(),
                ),
            ],
        )],
    };
    let planned = stage::plan_with_draw_modes(
        &mut tree,
        &|_| -> stage::LayoutRead<()> { Err(stage::StageError::Skipped("no layout".to_owned())) },
        &|_| BTreeMap::from([("shadow_unit".to_owned(), 0x2008)]),
    );
    assert!(planned.drawn.contains_key(&(Layer::Scenery, visible_key)));
    assert!(planned.drawn.contains_key(&(Layer::ShadowProxy, proxy_key)));
    assert!(!Layer::ALL.contains(&Layer::ShadowProxy));
    assert!(Layer::ALL_WITH_PROXIES.contains(&Layer::ShadowProxy));
}

#[test]
fn plan_separates_auxiliary_non_geometry_from_not_applied() {
    use ddon_client::core::Resource;
    use ddon_client::deps::{Edge, ResourceKey};
    use ddon_client::grass::Grass;
    use ddon_client::navigation::NavigationMesh;
    use ddon_client::resolve::{Node, Origin};
    use ddon_client::scheduler::Scheduler;
    use ddon_export::stage::{self, PlacementSkipKind};

    let origin = Origin::Loose {
        file: "test".to_owned(),
    };
    let node = |edge: Edge, key: ResourceKey, children: Vec<Node>| Node {
        edge: Some(edge),
        key,
        origin: origin.clone(),
        unreadable: None,
        not_applied: Vec::new(),
        children,
    };
    let sched_key = ResourceKey::of_class(Scheduler::CLASS, "scr\\test").expect("scheduler");
    let grass_key = ResourceKey::of_class(Grass::CLASS, "scr\\grass00").expect("grass");
    let nav_key = ResourceKey::of_class(NavigationMesh::CLASS, "scr\\nav").expect("nav");
    let om_res_key = ResourceKey::File("obj\\om\\aux.mot".to_owned());
    let mut tree = Node {
        edge: None,
        key: ResourceKey::File("stage".to_owned()),
        origin: origin.clone(),
        unreadable: None,
        not_applied: Vec::new(),
        children: vec![
            node(
                Edge::Scheduler {
                    role: "model".to_owned(),
                },
                sched_key,
                vec![node(
                    Edge::SchedulerUnit {
                        name: "SkyGrass".to_owned(),
                        prop: "mpGrass".to_owned(),
                    },
                    grass_key,
                    Vec::new(),
                )],
            ),
            node(Edge::NaviMesh, nav_key, Vec::new()),
            node(
                Edge::LayoutFile {
                    archive: "lot.arc".to_owned(),
                },
                ResourceKey::File("lot.lot".to_owned()),
                vec![node(
                    Edge::LayoutUnit { id: 1 },
                    ResourceKey::File("pmparam.omp #1".to_owned()),
                    vec![node(
                        Edge::OmResource {
                            member: "mrMotionList".to_owned(),
                        },
                        om_res_key,
                        Vec::new(),
                    )],
                )],
            ),
        ],
    };

    let planned = stage::plan(&mut tree, &|_| -> stage::LayoutRead<()> {
        Ok((Vec::new(), ()))
    });
    assert_eq!(planned.auxiliary_count(), 3);
    assert_eq!(planned.missing_count(), 0);
    assert!(
        planned
            .skipped
            .iter()
            .all(|s| s.kind == PlacementSkipKind::AuxiliaryNonGeometry)
    );
    assert!(
        tree.walk()
            .iter()
            .all(|placed| placed.node.not_applied.is_empty()),
        "auxiliary entries must not pollute node.not_applied"
    );
}

#[test]
fn stage_assemble_combines_multi_layer_parts_into_one_named_scene() {
    let doc = placed_part_gltf();
    let inst_a = [Instance {
        name: "terrain_0".to_owned(),
        matrix: identity(),
        extras: None,
    }];
    let inst_b = [Instance {
        name: "prop_0".to_owned(),
        matrix: translated(2.0),
        extras: None,
    }];
    let parts = [
        Part {
            name: "terrain",
            folder: "terrain",
            document: &doc,
            placement: Placement::Placed {
                layer: "terrain",
                instances: &inst_a,
            },
            drawn: None,
        },
        Part {
            name: "props",
            folder: "props",
            document: &doc,
            placement: Placement::Placed {
                layer: "objects",
                instances: &inst_b,
            },
            drawn: None,
        },
    ];
    let frame = Frame {
        name: "st0001".to_owned(),
        matrix: identity(),
    };
    let bytes = ddon_export::stage::assemble(
        &parts,
        &|joints| joints.iter().map(|j| j.local).collect(),
        frame,
    )
    .expect("stage::assemble succeeds");
    let gltf: Value = serde_json::from_slice(&bytes).expect("valid gltf json");
    assert_eq!(gltf["scene"], 0);
    let scenes = gltf["scenes"].as_array().expect("scenes array");
    assert_eq!(scenes.len(), 1);
    assert_eq!(scenes[0]["name"], "st0001");
    let roots = scenes[0]["nodes"].as_array().expect("root nodes");
    let mut unique = roots.clone();
    unique.sort_by_key(Value::as_u64);
    unique.dedup();
    assert_eq!(roots.len(), unique.len());
    assert_eq!(roots.len(), 2);
}
