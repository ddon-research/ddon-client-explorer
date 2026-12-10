//! Unit and `egui_kittest` tests for Navmesh glTF export/import, Stitched Map PNG
//! export, and 3D Effect emitter/billboard preview (`BillboardBatch` + play/scrub controls).

use crate::common::{BUILD, at_once, client_of, no_repaint, records_of, stage_client};
use ddon_client::archive_list::{
    ArchiveList, ArchiveListArray, ArchiveListNode, ArchiveListTag, ListBlock, SPLIT_MASK, tag_id,
};
use ddon_client::core::{JAMCRC, RelOffset, Resource};
use ddon_client::dti::{ResPathId, type_id_of_class};
use ddon_client::effect_2d::Effect2D;
use ddon_client::effect_anim::EffectAnim;
use ddon_client::effect_list::EffectList;
use ddon_client::effect_provider::EffectProvider;
use ddon_client::effect_strip::{EffectStrip, IndexParam, PartParam, Parts, Strip, VertexParam};
use ddon_client::map::{GuiMapSetting, MapData, MapSetting};
use ddon_client::navigation::NavigationMesh;
use ddon_client::tbl2::types::{Array, Bool, F32, List};
use ddon_client::{BuildNumber, Layout, Text};
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::{ArchiveEntry, archive, texture};
use ddon_gui::export_io::{
    ExportPayload, ModelContainer, export_navmesh, export_stitched_map_png, import_navmesh_files,
    prepare_navmesh_import, stitch_map_view_png,
};
use ddon_gui::handlers::effects_3d::{EffectPlayer, build_effect_preview};
use ddon_gui::model3d::{self, Kind};
use ddon_gui::objects::Kind as ObjKind;
use ddon_gui::palette::{ExportAction, FileShown, ImportAction, Selection};
use ddon_gui::state::State;
use ddon_gui::tabs;
use ddon_gui::ui::{Explorer, Pane};
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;
use std::sync::Arc;

const NAV_JSON: &str = r#"{"V33":{"kind":0,"name":"test_nav","vertices":{"positions":[[0.0,0.0,0.0],[100.0,0.0,0.0],[0.0,0.0,100.0]]},"nodes":[{"index":0,"attributes":[],"connect":true,"dir":[0.0,1.0,0.0],"length":1.0,"c_attributes":[],"polygon":[0,1,2],"links":[]}],"path_base":{"areas":[]},"node_infos":[],"quad_tree":{"nest":0,"region":[0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0],"nodes":[]}}}"#;
const EFL_JSON: &str = r#"{"V20120306":{"base_fps":60.0,"unit_generator_type":0,"unit_move_type":0,"joint_share":0,"header_0415":0,"header_1616":0,"header_3218":0,"header_321c":0,"offsets":[0,0,0,0],"params":{"index":[{"generator":{"joint_index":0,"offset":0},"particle":{"particle_type":0,"offset":0},"life":{"generator_type":0,"life_type":0,"offset":0},"moves":{"move_type":0,"particle_alternative_flag":0,"offset":0}}],"joints":[],"records":[]}}}"#;
const EPV_JSON: &str = r#"{"V20":{"effect_indices":[{"elements":[{"effect_release_ver":0,"effect_lists":["effect\\fire\\f01","","","","","","",""],"effect_2d":"effect\\ui\\e01","resource_type":0,"effect_type":0,"set_type":0,"end_type":0,"group_flag":0,"material_flag":0,"position":[100.0,0.0,0.0],"cam_ofs":[0.0,0.0,0.0],"direction":[0.0,0.0,1.0],"direction_amp":[0.0,0.0,0.0],"axis_type":0,"order":0,"parent_no":0,"joint_no":0,"pos_type":0,"rot_type":0,"default_color":4294967295,"default_color_rate":1.0,"default_color_mode":0,"alpha_scale":1.0,"light_priority":0,"scale":1.0,"scale_amp":0.0,"delta_time_coef":1.0,"incidence_angle_enable":false,"land_set_enable":false,"land_dir_enable":false,"om_material_enable":false,"zone_correct_type":0,"loop_frame":0,"e2d_type":0,"land_length":0.0,"custom_flag":0,"parent_relation_flag":0,"adhesion_divide_max":0,"weather_on_bit":[0],"zone_on_bit":0,"quake_type":0,"create_cost":0,"finish_fade_out_frame":0.0}]}],"mot_syncs":[],"events":[]}}"#;
const EAN_JSON: &str = r#"{"V20120224":{"option_flag":1,"sequences":[{"index":{"default_anim_flag":0,"default_pat_center":[32,32],"con_pat_base_point":[0,0],"con_pat_col_num":1,"con_pat_total_num":1,"con_pat_size_w":64,"con_pat_size_h":64},"pats":[{"u":0,"v":0,"w":64,"h":64,"u0":0.0,"v0":0.0,"u1":0.5,"v1":0.5}]}]}}"#;

fn json_res<T: DeserializeOwned + Resource>(json: &str) -> Vec<u8> {
    serde_json::from_str::<T>(json)
        .expect("fixture json")
        .write(Layout::Pc)
        .expect("fixture writes")
}

fn open_state(client: &SyntheticClient) -> State {
    let mut state = State::new(at_once(), no_repaint()).expect("state builds");
    state.open(client_of(
        Arc::new(client.source()),
        VersionList::Recorded(BuildNumber::new(BUILD).expect("build")),
        None,
    ));
    state.receive();
    state
}

fn build_harness(client: &SyntheticClient) -> Harness<'static, Explorer> {
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("explorer builds");
    explorer.state.open(client_of(
        Arc::new(client.source()),
        VersionList::Recorded(BuildNumber::new(BUILD).expect("build")),
        None,
    ));
    let mut h = Harness::builder()
        .with_size(eframe::egui::vec2(1280.0, 840.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, app: &mut Explorer| app.ui(ui), explorer);
    h.run();
    h
}

fn class_id(name: &str) -> u32 {
    type_id_of_class(name).expect("DTI class id")
}

type ArcSpec = (
    String,
    String,
    Vec<(&'static str, String, &'static str, Vec<u8>)>,
);

fn build_ala_entries(specs: &[ArcSpec]) -> Vec<(String, u32, Vec<u8>)> {
    let mut by_list: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (idx, (tag_name, _, _)) in specs.iter().enumerate() {
        by_list
            .entry(tag_id(tag_name) & SPLIT_MASK)
            .or_default()
            .push(idx);
    }
    let mut ala_entries = Vec::new();
    for (number, idxs) in by_list {
        let (mut tags, mut data, mut offset) = (Vec::new(), Vec::new(), 0_u32);
        for idx in idxs {
            let (tag_name, arc_path, res_list) = &specs[idx];
            let nodes: Vec<ArchiveListNode> = res_list
                .iter()
                .map(|(res_id, path, kind, _)| ArchiveListNode {
                    search_id: JAMCRC.checksum(res_id.as_bytes()),
                    tag_id: tag_id(tag_name),
                    res_id: ResPathId::of(class_id(kind), path.as_bytes()).0,
                    dbg_res_data: 0,
                })
                .collect();
            let path_len = u32::try_from(arc_path.len() + 1).expect("short");
            tags.push(ArchiveListTag {
                arc_path: RelOffset(Some(offset)),
                tag_id: tag_id(tag_name),
                group: 0,
                kind: 0,
                node_num: u32::try_from(nodes.len()).expect("few"),
                node_array: RelOffset(Some(offset + path_len)),
            });
            offset += path_len + 0x18 * u32::try_from(nodes.len()).expect("few");
            data.push(ListBlock::Path(Text::from(arc_path.as_str())));
            data.push(ListBlock::Nodes(nodes));
        }
        let bytes = ArchiveListArray::V11(ArchiveList {
            magic_no: 0,
            conv_hash: 0,
            target_tag_no: u16::try_from(number).expect("below 128"),
            tags,
            data,
        })
        .write(Layout::Pc)
        .expect("list writes");
        ala_entries.push((
            format!("ala\\{number:02x}"),
            class_id("rArchiveListArray"),
            bytes,
        ));
    }
    ala_entries
}

fn map_client(map_name: &str) -> SyntheticClient {
    let folder = format!("ui\\02_map\\map\\{map_name}");
    let tile_name = format!("{map_name}_0000_0000");
    let gmp = GuiMapSetting::V6(MapSetting {
        center: Array([F32(256.0), F32(256.0)]),
        floor_base_id: 0,
        floor_base_size_id: 0,
        texture_num_x: 1,
        texture_num_y: 1,
        rect: [0; 4],
        foundation_scale: F32(0.0),
        offset_pos_x: F32(0.0),
        offset_pos_y: F32(0.0),
        use_id_tex: Bool(false),
        data: List(vec![MapData {
            shape: None,
            floor_id: 0,
        }]),
    })
    .write(Layout::Pc)
    .expect("gmp writes");
    let specs = vec![
        (
            map_name.to_owned(),
            format!("{folder}\\{map_name}"),
            vec![(
                "RES_ID_M00_GMP",
                format!("{folder}\\{map_name}"),
                "rGUIMapSetting",
                gmp,
            )],
        ),
        (
            tile_name.clone(),
            format!("{folder}\\{tile_name}"),
            vec![(
                "RES_ID_MAP00_TEX",
                format!("{folder}\\{tile_name}"),
                "rTexture",
                texture(),
            )],
        ),
    ];
    let ala_entries = build_ala_entries(&specs);
    let mut client = stage_client();
    for (_, arc_path, res_list) in &specs {
        let entries: Vec<(&str, u32, Vec<u8>)> = res_list
            .iter()
            .map(|(_, path, kind, bytes)| (path.as_str(), class_id(kind), bytes.clone()))
            .collect();
        client = client.archive_bytes(
            &format!("{}.arc", arc_path.replace('\\', "/")),
            archive(&entries),
        );
    }
    let ala_refs: Vec<(&str, u32, Vec<u8>)> = ala_entries
        .iter()
        .map(|(p, k, b)| (p.as_str(), *k, b.clone()))
        .collect();
    client.archive_bytes("system/ala.arc", archive(&ala_refs))
}

#[test]
fn navmesh_palette_export_and_roundtrip_import_work() {
    let sel_nav = Selection {
        file: Some(FileShown {
            class: "rNavigationMesh",
            path: "stage\\st01\\nav",
            archive: "st01.arc",
        }),
        ..Selection::default()
    };
    assert_eq!(ExportAction::NavmeshGltf.refusal(&sel_nav), None);
    assert_eq!(ExportAction::NavmeshGlb.refusal(&sel_nav), None);
    assert_eq!(ImportAction::NavmeshGltf.refusal(&sel_nav), None);

    let sel_model = Selection {
        file: Some(FileShown {
            class: "rModel",
            path: "obj\\m01\\m01",
            archive: "m01.arc",
        }),
        ..Selection::default()
    };
    assert!(ExportAction::NavmeshGltf.refusal(&sel_model).is_some());
    assert!(ImportAction::NavmeshGltf.refusal(&sel_model).is_some());

    let nav_bytes = json_res::<NavigationMesh>(NAV_JSON);
    let client = SyntheticClient::pc(BuildNumber::new(BUILD)).archive(
        "stage/st01.arc",
        &[ArchiveEntry {
            path: "stage\\st01\\test_nav",
            class: "rNavigationMesh",
            bytes: nav_bytes.clone(),
        }],
    );

    let mut state = open_state(&client);
    let idx = state
        .tree
        .entries
        .iter()
        .position(|e| e.class == "rNavigationMesh")
        .expect("nav entry");
    state.select(idx);
    state.receive();

    let files = match export_navmesh(&state, ModelContainer::Gltf) {
        Ok(ExportPayload::Folder { files, .. }) => Some(files),
        _ => None,
    }
    .expect("expected Folder payload");
    let doc = files.get("test_nav.gltf").expect("gltf").clone();
    let sidecar = files
        .get("test_nav.ddon-navmesh.json")
        .expect("sidecar")
        .clone();
    let bin = files.get("test_nav.bin").cloned();

    let glb_files = match export_navmesh(&state, ModelContainer::Glb) {
        Ok(ExportPayload::Folder { files, .. }) => Some(files),
        _ => None,
    }
    .expect("expected GLB Folder payload");
    assert!(glb_files.contains_key("test_nav.glb"));
    assert!(glb_files.contains_key("test_nav.ddon-navmesh.json"));

    let req = prepare_navmesh_import(&state).expect("prepare nav import");
    let (key, layout, original) = match req {
        ddon_gui::export_io::ImportRequest::Navmesh {
            key,
            layout,
            original,
        } => Some((key, layout, original)),
        _ => None,
    }
    .expect("expected Navmesh request");
    let staged = import_navmesh_files(
        key,
        layout,
        &original,
        "test_nav.gltf",
        &doc,
        Some(&sidecar),
        &|_uri| bin.clone().ok_or_else(|| "missing bin".to_owned()),
    )
    .expect("navmesh import succeeds");
    assert_eq!(staged.class, "rNavigationMesh");
    assert_eq!(staged.bytes, nav_bytes);

    let mut h = build_harness(&client);
    h.state_mut().state.select(idx);
    h.run();
    h.get_by_role_and_label(Role::Tab, "3D").click();
    h.run();
    h.get_by_label("Import Navmesh glTF / GLB...");
}

#[test]
fn stitched_map_png_export_and_objects_button() {
    let map_name = "m00";
    let client = map_client(map_name);

    let mut state = open_state(&client);
    let map_at = state
        .game
        .catalogue
        .as_ref()
        .expect("catalogue")
        .objects
        .iter()
        .position(|o| o.kind == ObjKind::Map && o.id == map_name)
        .expect("map object");
    state.choose(map_at);
    for _ in 0..8 {
        state.receive();
    }
    let (recs, _) = records_of(&client);
    let map_view = state.game.map.as_ref().expect("map planned");
    let png = stitch_map_view_png(map_view, &recs, Layout::Pc, true).expect("stitches");
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));

    let bytes = match export_stitched_map_png(&state, false) {
        Ok(ExportPayload::SingleFile { bytes, .. }) => Some(bytes),
        _ => None,
    }
    .expect("expected SingleFile PNG");
    assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));

    let sel_map = Selection {
        object: Some((ObjKind::Map, map_name)),
        ..Selection::default()
    };
    assert_eq!(ExportAction::StitchedMapPng.refusal(&sel_map), None);
    assert!(
        ExportAction::StitchedMapPng
            .refusal(&Selection::default())
            .is_some()
    );

    let mut h = build_harness(&client);
    h.state_mut().state.choose(map_at);
    h.run_steps(8);
    h.get_by_role_and_label(Role::Tab, "Objects").click();
    h.run();
    assert!(!h.state().state.game.map_export_markers);
    h.get_by_label("Export Stitched Map PNG...");
    h.get_by_label("Markers").click();
    h.run();
    assert!(h.state().state.game.map_export_markers);
}

#[test]
fn effects_3d_billboard_preview_and_tabs_routing() {
    let efl = json_res::<EffectList>(EFL_JSON);
    let epv = json_res::<EffectProvider>(EPV_JSON);
    let ean = json_res::<EffectAnim>(EAN_JSON);
    let e2d = Effect2D::V20120306(ddon_client::effect_2d::Header {
        base_fps: F32(30.0),
        ..Default::default()
    })
    .write(Layout::Pc)
    .expect("e2d writes");
    let efs = EffectStrip::V20080912(Strip {
        header_320c: 0,
        joint_num: 1,
        total_vertex_num: 3,
        total_index_num: 1,
        params: Parts(vec![PartParam {
            word_4: 0,
            vertices: vec![
                VertexParam {
                    position: Array([F32(0.0), F32(0.0), F32(0.0)]),
                    joints: [0; 4],
                    normal: Array([F32(0.0), F32(1.0), F32(0.0)]),
                    weights: [255, 0, 0, 0],
                },
                VertexParam {
                    position: Array([F32(100.0), F32(0.0), F32(0.0)]),
                    joints: [0; 4],
                    normal: Array([F32(0.0), F32(1.0), F32(0.0)]),
                    weights: [255, 0, 0, 0],
                },
                VertexParam {
                    position: Array([F32(0.0), F32(100.0), F32(0.0)]),
                    joints: [0; 4],
                    normal: Array([F32(0.0), F32(1.0), F32(0.0)]),
                    weights: [255, 0, 0, 0],
                },
            ],
            indices: vec![IndexParam {
                vertices: [0, 1, 2],
                word_6: 0,
            }],
        }]),
    })
    .write(Layout::Pc)
    .expect("efs writes");

    for (class, bytes) in [
        ("rEffectList", efl.clone()),
        ("rEffectProvider", epv),
        ("rEffectAnim", ean),
        ("rEffect2D", e2d),
        ("rEffectStrip", efs),
    ] {
        assert!(model3d::shows(class));
        assert!(tabs::applies_class(Some(class), Pane::Inspector));
        assert!(tabs::applies_class(Some(class), Pane::Model));
        assert_eq!(tabs::main_for_class(Some(class)), Pane::Inspector);

        let p0 = build_effect_preview(class, &bytes, None, 0.0).expect("effect preview t=0");
        assert_ne!(p0.scene.draws.len(), 0);
        let p1 = build_effect_preview(class, &bytes, None, 0.5).expect("effect preview t=0.5");
        assert_eq!(p0.billboards.len(), p1.billboards.len());
    }
}

#[test]
fn effects_3d_player_and_ui_toolbar_work() {
    let efl = json_res::<EffectList>(EFL_JSON);
    let mut player =
        EffectPlayer::from_bytes("rEffectList", Arc::new(efl.clone())).expect("player");
    assert!(!player.batch.is_empty());
    player.playing = true;
    assert!(player.advance(0.25, None));
    assert!((player.time_secs - 0.25).abs() < 1e-4);

    let client = SyntheticClient::pc(BuildNumber::new(BUILD)).archive(
        "effect/e01.arc",
        &[ArchiveEntry {
            path: "effect\\e01\\fire",
            class: "rEffectList",
            bytes: efl,
        }],
    );
    let state = open_state(&client);
    let mut h = build_harness(&client);
    let idx = state
        .tree
        .entries
        .iter()
        .position(|e| e.class == "rEffectList")
        .expect("efl entry");
    h.state_mut().state.select(idx);
    h.run();
    let mesh = model3d::of(
        h.state().state.selected.as_ref().expect("selected"),
        h.state().state.records.as_ref().expect("records"),
    )
    .expect("model3d builds")
    .expect("ok mesh");
    assert_eq!(mesh.kind, Kind::Effect);

    h.get_by_role_and_label(Role::Tab, "3D").click();
    h.run();
    h.get_by_label("Play");
    h.get_by_label("1 emitters, 1 billboards");
}
