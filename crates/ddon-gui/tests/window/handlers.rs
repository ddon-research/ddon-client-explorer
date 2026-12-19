//! Headless window and unit tests for specialized format handlers: interactive message &
//! parameter tables (`.gmd`, `.mss`, `.qtd`, `.tbl2`, XFS), shader & material inspectors
//! (`.spkg`, `.mfx`, `.mrl`), 3D motion/camera players & collision/nav/model overlays (`.lmt`,
//! `.lcm`, `.col`, `.nav`, `.sbc`, `.mod`), browser fonts (`.bft`), GUI screen sequence/node
//! controls, sound loop/mute/volume controls, and effect summary trees (`.efl`, `.epv`, `.ean`,
//! `.e2d`, `.efs`).

use crate::common::{BUILD, at_once, client_of, no_repaint};
use ddon_client::{
    BuildNumber, Layout, Text, browser_font as bft,
    core::Resource,
    effect_2d as e2d, effect_anim as ean, effect_list as efl, effect_provider as epv,
    effect_strip as efs, gui_message as gmd,
    material::Material,
    model::ModelFile,
    msg_set as mss, navigation as nav, obj_collision as col,
    pose::RootMode,
    quest_text as qtd, shader as mfx, shader_package as spkg,
    tbl2::{self, types::F32},
};
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::{
    archive::{ArchiveEntry, texture},
    camera_lists::two_cuts,
    collision::{PartSpec, sbc},
    colour::{colour_effect, colour_materials},
    gui_screen::{ScreenBuilder, blend_alpha_effect},
    model::{effect as model_effect, extra as model_extra, model},
    motion_lists::{lmt, motion, travelling, turning},
    start_pos::two_positions,
};
use ddon_export::sound::Pcm;
use ddon_gui::handlers::{
    self, LedgerBadge, geom3d, material, motion3d, shader,
    table::{self, CellKind, SortDir, TableData},
};
use ddon_gui::model3d::{self, Kind};
use ddon_gui::orbit::{Framing, Orbit};
use ddon_gui::picture::{self, Picture, render_sample_text};
use ddon_gui::sound::{Audio, Player, Sound, Speaker, Status};
use ddon_gui::tabs::{self, Family};
use ddon_gui::ui::{Explorer, Pane};
use ddon_render::glam::{Vec2, Vec3};
use eframe::egui::accesskit::Role;
use egui_kittest::{Harness, kittest::Queryable};
use serde::de::DeserializeOwned;
use std::sync::{Arc, Mutex};

const GMD_JSON: &str = r#"{"V10302":{"language_id":0,"update_time":0,"package_name":"stage_list","indices":[{"index":0,"name":"ST_WHITE_DRAGON"},{"index":1,"name":"ST_HYDRIA"}],"messages":["White Dragon Temple","Hydria Plains"]}}"#;
const QTD_JSON: &str =
    r#"{"V2":{"texts":[{"kind":1,"msg_gmd_idx":0},{"kind":2,"msg_gmd_idx":1}]}}"#;
const TBL2_JSON: &str = r#"{"V3":{"head":null,"records":[{"rr":255,"gg":128,"bb":64,"aa":255},{"rr":32,"gg":64,"bb":192,"aa":255}]}}"#;
const EPV_JSON: &str = r#"{"V20":{"effect_indices":[{"elements":[{"effect_release_ver":0,"effect_lists":["effect\\fire\\f01","","","","","","",""],"effect_2d":"effect\\ui\\e01","resource_type":0,"effect_type":0,"set_type":0,"end_type":0,"group_flag":0,"material_flag":0,"position":[0.0,0.0,0.0],"cam_ofs":[0.0,0.0,0.0],"direction":[0.0,0.0,1.0],"direction_amp":[0.0,0.0,0.0],"axis_type":0,"order":0,"parent_no":0,"joint_no":0,"pos_type":0,"rot_type":0,"default_color":4294967295,"default_color_rate":1.0,"default_color_mode":0,"alpha_scale":1.0,"light_priority":0,"scale":1.0,"scale_amp":0.0,"delta_time_coef":1.0,"incidence_angle_enable":false,"land_set_enable":false,"land_dir_enable":false,"om_material_enable":false,"zone_correct_type":0,"loop_frame":0,"e2d_type":0,"land_length":0.0,"custom_flag":0,"parent_relation_flag":0,"adhesion_divide_max":0,"weather_on_bit":[0],"zone_on_bit":0,"quake_type":0,"create_cost":0,"finish_fade_out_frame":0.0}]}],"mot_syncs":[],"events":[]}}"#;
const COL_JSON: &str = r#"{"V110":{"dmy":0,"index":{"V110":{"head":null,"records":[]}},"nodes":{"V110":{"head":null,"records":[{"geometry":{"V110":{"head":null,"records":[{"shape":0,"option":0,"scale_option":0,"priority":0,"layer":0,"dmy0":0,"index":0,"jnt0":0,"jnt1":1,"region_no":0,"range_check_base_jnt":-1,"radius":12.0,"angle0_x":0.0,"angle0_y":0.0,"angle1_x":0.0,"angle1_y":0.0,"offset0":[0.0,0.0,0.0],"offset1":[0.0,0.0,0.0],"extent":[0.0,0.0,0.0],"is_use_data":true},{"shape":1,"option":0,"scale_option":0,"priority":0,"layer":0,"dmy0":0,"index":0,"jnt0":0,"jnt1":1,"region_no":0,"range_check_base_jnt":-1,"radius":15.0,"angle0_x":0.0,"angle0_y":0.0,"angle1_x":0.0,"angle1_y":0.0,"offset0":[0.0,10.0,0.0],"offset1":[0.0,50.0,0.0],"extent":[0.0,0.0,0.0],"is_use_data":true},{"shape":2,"option":0,"scale_option":0,"priority":0,"layer":0,"dmy0":0,"index":0,"jnt0":0,"jnt1":1,"region_no":0,"range_check_base_jnt":-1,"radius":5.0,"angle0_x":0.0,"angle0_y":0.0,"angle1_x":0.0,"angle1_y":0.0,"offset0":[20.0,0.0,0.0],"offset1":[0.0,0.0,0.0],"extent":[10.0,12.0,8.0],"is_use_data":true}]}},"attr":0,"node_id":7,"index":0,"col_node_flag":0,"hit_collision_flag":0}]}},"attack":{"V110":{"head":null,"records":[]}}}}"#;
const MSS_JSON: &str = r#"{"V3":{"groups":[{"group_serial":1,"npc_id":42,"group_name_serial":0,"group_type":0,"name_disp_off":false,"messages":[{"msg_serial":10,"gmd_index":1,"msg_type":0,"jump_group_serial":0,"disp_type":0,"disp_time":120,"set_motion":0,"voice_req_no":-1,"talk_face_type":0}]}]}}"#;
const NAV_JSON: &str = r#"{"V33":{"kind":0,"name":"test_nav","vertices":{"positions":[[0.0,0.0,0.0],[100.0,0.0,0.0],[0.0,0.0,100.0]]},"nodes":[{"index":0,"attributes":[],"connect":true,"dir":[0.0,1.0,0.0],"length":1.0,"c_attributes":[],"polygon":[0,1,2],"links":[]}],"path_base":{"areas":[]},"node_infos":[],"quad_tree":{"nest":0,"region":[0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0],"nodes":[]}}}"#;
const EFL_JSON: &str = r#"{"V20120306":{"base_fps":60.0,"unit_generator_type":0,"unit_move_type":0,"joint_share":0,"header_0415":0,"header_1616":0,"header_3218":0,"header_321c":0,"offsets":[0,0,0,0],"params":{"index":[{"generator":{"joint_index":0,"offset":0},"particle":{"particle_type":0,"offset":0},"life":{"generator_type":0,"life_type":0,"offset":0},"moves":{"move_type":0,"particle_alternative_flag":0,"offset":0}}],"joints":[],"records":[]}}}"#;
const EAN_JSON: &str = r#"{"V20120224":{"option_flag":1,"sequences":[{"index":{"default_anim_flag":0,"default_pat_center":[32,32],"con_pat_base_point":[0,0],"con_pat_col_num":1,"con_pat_total_num":1,"con_pat_size_w":64,"con_pat_size_h":64},"pats":[{"u":0,"v":0,"w":64,"h":64,"u0":0.0,"v0":0.0,"u1":0.5,"v1":0.5}]}]}}"#;

fn json_res<T: DeserializeOwned + Resource>(json: &str) -> Vec<u8> {
    serde_json::from_str::<T>(json)
        .expect("fixture json")
        .write(Layout::Pc)
        .expect("fixture writes")
}

fn entry(path: &'static str, class: &'static str, bytes: Vec<u8>) -> ArchiveEntry<'static> {
    ArchiveEntry { path, class, bytes }
}

fn select_and_tab(h: &mut Harness<'_, Explorer>, class: &str, tab: &str) {
    let idx = h
        .state()
        .state
        .tree
        .entries
        .iter()
        .position(|e| e.class == class)
        .expect("entry");
    h.state_mut().state.select(idx);
    h.run();
    h.get_by_role_and_label(Role::Tab, tab).click();
    h.run();
}

fn build_harness(client: &SyntheticClient) -> Harness<'static, Explorer> {
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("cipher keys");
    explorer.state.open(client_of(
        Arc::new(client.source()),
        VersionList::Absent,
        None,
    ));
    let mut h = Harness::builder()
        .with_size(eframe::egui::vec2(1280.0, 840.0))
        .with_accessibility_check(false)
        .with_max_steps(128)
        .build_ui_state(|ui, explorer: &mut Explorer| explorer.ui(ui), explorer);
    h.run();
    h
}

fn valid_mfx() -> (Vec<u8>, u32, u32) {
    let mut fx = model_effect(&model_extra(vec![], &[]));
    if let Some(Some(obj)) = fx.objects.get_mut(2) {
        obj.kind = mfx::CBUFFER;
    }
    let blend_fx = mfx::Shader::read(&blend_alpha_effect(), Layout::Pc).expect("blend");
    let blend_obj = blend_fx.effect().expect("fx").objects[0]
        .clone()
        .expect("blend");
    let bs_idx = fx.objects.len();
    fx.objects.push(Some(mfx::Object {
        index: u16::try_from(bs_idx).expect("fits"),
        ..blend_obj
    }));
    let rs_idx = fx.objects.len();
    let mk = |name: &str, kind: u8, idx: usize, body: mfx::ObjectBody| {
        Some(mfx::Object {
            name: Some(Text::from(name)),
            sname: None,
            kind,
            attr: 0,
            sindex: 0,
            index: u16::try_from(idx).expect("fits"),
            hash: u32::MAX,
            body,
        })
    };
    let rast = mfx::Rasterizer {
        fill_mode: 0,
        cull_mode: 2,
        switches: mfx::RasterizerSwitches::default(),
        reserved: 0,
        dbias: 0,
        dbias_clamp: 0.0,
        dbias_slope: 0.0,
        annotations: Vec::new(),
    };
    fx.objects.push(mk(
        "RSCullBack",
        mfx::RASTERIZER,
        rs_idx,
        mfx::ObjectBody::Rasterizer(rast),
    ));
    let tech_idx = fx.objects.len();
    let states = u32::try_from((bs_idx & 0x3ff) | ((rs_idx & 0x3ff) << 10)).expect("fits");
    let tech = mfx::Technique {
        segmentation: true,
        reserved: 0,
        passes: vec![mfx::TechniquePass {
            pass: mfx::Pass {
                states,
                ..Default::default()
            },
            name: Some(Text::from("Pass0")),
            annotations: Vec::new(),
        }],
        annotations: Vec::new(),
    };
    fx.objects.push(mk(
        "TechMain",
        mfx::TECHNIQUE,
        tech_idx,
        mfx::ObjectBody::Technique(tech),
    ));
    (
        mfx::Shader::V33(fx).write(Layout::Pc).expect("mfx"),
        u32::try_from(bs_idx).expect("fits"),
        u32::try_from(rs_idx).expect("fits"),
    )
}

/// Direct3D 9 `vs_3_0` token stream with a `CTAB` (`D3DXSHADER_CONSTANTTABLE`) comment block.
fn sample_spkg() -> Vec<u8> {
    use ddon_client_test::fixture::shader::{ctab, package, sm3};
    let comment = ctab::ctab_comment_with(
        sm3::VS_3_0,
        "fxc",
        "vs_3_0",
        0,
        &[ctab::CtabEntry::matrix("g_WVP", 0, 4, 4)],
    );
    let code = sm3::assemble_words(
        sm3::VS_3_0,
        Some(&comment),
        &[
            0x0200_001f,
            0x8000_0000,
            0x900f_0000,
            0x0200_001f,
            0x8000_0000,
            0xe00f_0000,
            0x0200_0001,
            0xe00f_0000,
            0x90e4_0000,
        ],
    );
    let mut pkg = package::empty_package();
    pkg.vertex.push(package::program(code, 2, 0x1234_5678));
    package::write_spkg(&spkg::ShaderPackage {
        shader_version: 0x0001_0021,
        data: spkg::PackageData::V36(pkg),
    })
}

#[test]
fn handler_routing_assigns_expected_family_and_pane() {
    let check = |classes: &[&str], fam: Family, pane: Pane| {
        for &c in classes {
            assert_eq!(Family::of(c), fam, "{c}");
            assert_eq!(tabs::main_for_class(Some(c)), pane, "{c}");
            assert!(tabs::applies_class(Some(c), pane), "{c}");
        }
    };
    check(
        &[
            "rGUIMessage",
            "rMsgSet",
            "rQuestTextData",
            "rEmblemColorTable",
            "rStartPos",
        ],
        Family::Table,
        Pane::Table,
    );
    check(
        &[
            "rShaderPackage",
            "rShader2",
            "rEffectList",
            "rEffectProvider",
            "rEffectAnim",
            "rEffect2D",
            "rEffectStrip",
        ],
        Family::Inspector,
        Pane::Inspector,
    );
    check(&["rMaterial"], Family::Other, Pane::Inspector);
    check(&["rBrowserFont", "rGUI"], Family::Picture, Pane::Picture);
    check(
        &[
            "rMotionList",
            "rCameraList",
            "rObjCollision",
            "rNavigationMesh",
        ],
        Family::Mesh,
        Pane::Model,
    );
    check(
        &["rSoundMotionSe", "rSoundSequenceSe"],
        Family::Sound,
        Pane::Sound,
    );
    assert!(handlers::res_path_key(42).is_some());
    assert!(handlers::res_path_key(0).is_none());
}

fn table_data<'a>(h: &'a Harness<'_, Explorer>) -> &'a TableData {
    h.state()
        .handlers
        .table
        .data
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .expect("table")
}

#[test]
fn table_handlers_cover_gmd_mss_qtd_tbl2_xfs_enriched_and_ui_editing() {
    let client = SyntheticClient::pc(BuildNumber::new(BUILD)).archive(
        "ui/tables.arc",
        &[
            entry(
                "ui\\stage_list",
                "rGUIMessage",
                json_res::<gmd::GuiMessage>(GMD_JSON),
            ),
            entry("ui\\npc_talk", "rMsgSet", json_res::<mss::MsgSet>(MSS_JSON)),
            entry(
                "quest\\q001",
                "rQuestTextData",
                json_res::<qtd::QuestText>(QTD_JSON),
            ),
            entry(
                "param\\emblem_color",
                "rEmblemColorTable",
                json_res::<tbl2::EmblemColorTable>(TBL2_JSON),
            ),
            entry(
                "stage\\st01\\start",
                "rStartPos",
                two_positions().write(Layout::Pc).expect("xfs"),
            ),
        ],
    );
    let mut h = build_harness(&client);
    select_and_tab(&mut h, "rGUIMessage", "Table");
    let gmd = table_data(&h).clone();
    assert_eq!(gmd.rows.len(), 2);
    assert_eq!(gmd.visible_rows("hydria", &[], None), vec![1]);
    assert!(gmd.to_csv(&[0, 1]).contains("White Dragon Temple"));
    assert!(gmd.to_tsv(&[0, 1]).contains("Hydria Plains"));
    for lbl in ["Copy CSV", "Copy TSV", "Message", "White Dragon Temple"] {
        h.get_by_label(lbl).click();
        h.run();
    }
    if let Some(ed) = h.state_mut().handlers.table.editing.as_mut() {
        ed.draft = "White Dragon Sanctum".to_owned();
    }
    h.get_by_label("Apply edit").click();
    h.run();
    assert_eq!(h.state().state.edits.stack.dirty_count(), 1);
    for (class, min) in [
        ("rMsgSet", 1),
        ("rQuestTextData", 2),
        ("rEmblemColorTable", 2),
        ("rStartPos", 2),
    ] {
        select_and_tab(&mut h, class, "Table");
        let tbl = table_data(&h);
        assert!(tbl.rows.len() >= min, "{class}");
        if class == "rEmblemColorTable" {
            let rr = tbl.columns.iter().position(|c| c == "rr").expect("rr");
            assert_eq!(
                tbl.visible_rows("", &[], Some((rr, SortDir::Asc))),
                vec![1, 0]
            );
            assert_eq!(
                tbl.visible_rows("", &[], Some((rr, SortDir::Desc))),
                vec![0, 1]
            );
        }
    }
}

#[test]
fn table_from_json_handles_enriched_badges_res_path_and_all_cell_kinds() {
    let doc = serde_json::json!({
        "data": { "flag": true, "signed": -7, "ratio": 1.25, "stage_id": 100, "res": 42u64, "empty": null, "nested": { "title": "Dragon" } },
        "enriched": {
            "data.stage_id": { "kind": "stage", "english": "White Dragon", "japanese": "白竜" },
            "data.res": { "kind": "resource", "name": "obj\\m01", "class": "rModel" }
        }
    });
    let td = TableData::from_json("rTable", "param/test", doc.clone(), None);
    assert!(td.rows.len() >= 6);
    assert!(
        td.rows
            .iter()
            .any(|r| r.cells.iter().any(|c| c.badge.is_some()))
    );
    assert!(
        td.rows
            .iter()
            .any(|r| r.cells.iter().any(|c| c.jump.is_some()))
    );
    assert!(table::apply_cell_edit(&doc, "/data/flag", CellKind::Bool, "false").is_ok());
    assert!(table::apply_cell_edit(&doc, "/data/signed", CellKind::Signed, "-9").is_ok());
    assert!(table::apply_cell_edit(&doc, "/data/ratio", CellKind::Float, "2.5").is_ok());
    assert!(table::apply_cell_edit(&doc, "/data/stage_id", CellKind::Unsigned, "5").is_ok());
    assert!(table::apply_cell_edit(&doc, "/data/flag", CellKind::Bool, "bad").is_err());
    assert!(table::apply_cell_edit(&doc, "/data/missing", CellKind::Text, "x").is_err());
}

#[test]
fn spkg_mfx_and_mrl_inspectors_render_headlessly() {
    let spkg_bytes = sample_spkg();
    let parsed = shader::parse_spkg(&spkg_bytes).expect("spkg");
    assert!(parsed.programs[0].constants.is_some());
    assert_ne!(
        shader::decompile_hlsl(&parsed.programs[0].code)
            .expect("hlsl")
            .trim(),
        ""
    );
    let wgsl = shader::translate_wgsl(&parsed.programs[0].code).expect("wgsl");
    assert!(wgsl.contains("@vertex") && wgsl.contains("fn main"));

    let (mfx_bytes, bs_idx, rs_idx) = valid_mfx();
    let mut mats = colour_materials();
    if let Some(m) = mats.materials.first_mut() {
        m.bsstate = bs_idx;
        m.rsstate = rs_idx;
    }
    let mrl_bytes = Material::V34(mats).write(Layout::Pc).expect("mrl");
    assert_eq!(
        shader::parse_mfx(&mfx_bytes).expect("mfx").techniques.len(),
        1
    );
    assert_ne!(
        material::inspect(&mrl_bytes, Some(&colour_effect()))
            .expect("mrl")
            .materials
            .len(),
        0
    );
    let client = SyntheticClient::pc(BuildNumber::new(BUILD))
        .loose("usershader/DDOShaderPackage.mfx", mfx_bytes)
        .archive(
            "sa/shader.arc",
            &[
                entry("sc\\DX9\\root", "rShaderPackage", spkg_bytes),
                entry("obj\\m01\\m01", "rMaterial", mrl_bytes),
                entry("obj\\m01\\m01_BM", "rTexture", texture()),
            ],
        );
    let mut h = build_harness(&client);
    select_and_tab(&mut h, "rShaderPackage", "Inspector");
    for lbl in [
        "D3DXSHADER_CONSTANTTABLE (1 constants, target vs_3_0, creator fxc)",
        "WGSL",
        "Copy shader source",
        "HLSL",
        "VS",
    ] {
        h.get_by_label(lbl).click();
        h.run();
    }
    select_and_tab(&mut h, "rShader2", "Inspector");
    select_and_tab(&mut h, "rMaterial", "Inspector");
}

#[test]
fn effect_inspectors_and_resource_jumps_render_headlessly() {
    let e2d_b = e2d::Effect2D::V20120306(e2d::Header {
        base_fps: F32(30.0),
        params: e2d::Params::default(),
        ..Default::default()
    })
    .write(Layout::Pc)
    .expect("e2d");
    let part = efs::PartParam {
        word_4: 0,
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    let efs_b = efs::EffectStrip::V20080912(efs::Strip {
        joint_num: 2,
        params: efs::Parts(vec![part]),
        ..Default::default()
    })
    .write(Layout::Pc)
    .expect("efs");
    let efl_b = json_res::<efl::EffectList>(EFL_JSON);
    let epv_b = json_res::<epv::EffectProvider>(EPV_JSON);
    let ean_b = json_res::<ean::EffectAnim>(EAN_JSON);
    let client = SyntheticClient::pc(BuildNumber::new(BUILD)).archive(
        "sa/fx.arc",
        &[
            entry("effect\\fire\\f01", "rEffectList", efl_b),
            entry("effect\\epv\\p01", "rEffectProvider", epv_b),
            entry("effect\\anim\\a01", "rEffectAnim", ean_b),
            entry("effect\\ui\\e01", "rEffect2D", e2d_b),
            entry("effect\\strip\\s01", "rEffectStrip", efs_b),
        ],
    );
    let mut h = build_harness(&client);
    for class in [
        "rEffectList",
        "rEffectProvider",
        "rEffectAnim",
        "rEffect2D",
        "rEffectStrip",
    ] {
        select_and_tab(&mut h, class, "Inspector");
        let parsed = h.state().handlers.effects.parsed.as_ref();
        assert!(parsed.is_some_and(Result::is_ok), "{class}");
    }
    select_and_tab(&mut h, "rEffectList", "Inspector");
    for lbl in ["Emitters (1)", "Emitter #0"] {
        h.get_by_label(lbl).click();
        h.run();
    }
    select_and_tab(&mut h, "rEffectProvider", "Inspector");
    h.get_by_label("EffectIndex #0 (1 elements)").click();
    h.run();
    let parsed = h.state().handlers.effects.parsed.as_ref().expect("p");
    let link_lbl = format!("-> {}", parsed.as_ref().expect("ok").all_links[0].label);
    h.query_all_by_label(link_lbl.as_str())
        .next()
        .expect("link")
        .click();
    h.run();
    let sel = h.state().state.selected.as_ref().map(|s| s.entry.class);
    assert_eq!(sel, Some("rEffectList"));
}

#[test]
fn overlay_3d_painting_and_picking_cover_motion_camera_collision_and_model() {
    let mut tracks = travelling();
    tracks.push(turning());
    let lmt_bytes = lmt(&[motion(tracks)], &[Some(0)]);
    let lcm_bytes = two_cuts();
    let sbc_bytes = sbc(&[PartSpec {
        vertices: 3,
        triangles: &[([0, 1, 2], 0, 0)],
    }]);
    let mod_bytes = ModelFile::V210(model(&model_extra(vec![], &[]), 3))
        .write(Layout::Pc)
        .expect("mod");

    assert_eq!(geom3d::camera_preview_scene(&lcm_bytes).expect("cam").1, 2);
    assert_eq!(
        geom3d::obj_collision_scene(&json_res::<col::ObjCollision>(COL_JSON))
            .expect("col")
            .1,
        3
    );
    assert_eq!(
        geom3d::navigation_scene(&json_res::<nav::NavigationMesh>(NAV_JSON))
            .expect("nav")
            .1,
        1
    );

    let (sbc_scene, _) =
        model3d::collision_scene(&sbc_bytes, "st01_h00", ddon_export::collision::Kind::Mesh)
            .expect("sbc");
    let b = sbc_scene.bounds().expect("bounds");
    let cam = Orbit::fitting(Framing {
        framed: b,
        whole: b,
    })
    .camera(1.0);
    let _ = geom3d::pick_triangle(&sbc_scene, &cam, Vec2::ZERO);
    let rect = eframe::egui::Rect::from_min_max(
        eframe::egui::pos2(0.0, 0.0),
        eframe::egui::pos2(200.0, 200.0),
    );
    let _ = geom3d::project_point(cam.view_projection(), rect, Vec3::ZERO);

    let mut mp = motion3d::MotionPlayer::from_bytes("pl000", &lmt_bytes).expect("lmt");
    mp.playing = true;
    mp.advance(0.1);
    mp.root_mode = RootMode::InPlace;
    let mut cp = motion3d::CameraPlayer::from_bytes("ev001", &lcm_bytes).expect("lcm");
    cp.playing = true;
    cp.advance(0.1);
    let mut col_ov = motion3d::CollisionOverlay::from_bytes(&sbc_bytes).expect("sbc");
    col_ov.picked = Some(geom3d::TriangleHit {
        draw: 0,
        mesh: 0,
        material: 0,
        triangle: 0,
        distance: 1.0,
        corners: [Vec3::ZERO, Vec3::X, Vec3::Y],
        normal: Vec3::Z,
    });
    let mod_ov = motion3d::ModelOverlay::from_bytes(&mod_bytes).expect("mod");
    let mut s3d = motion3d::Scene3dState::default();
    for ov in [
        motion3d::Active3d::Motion(Box::new(mp)),
        motion3d::Active3d::Camera(Box::new(cp)),
        motion3d::Active3d::Collision(Box::new(col_ov)),
        motion3d::Active3d::Model(Box::new(mod_ov)),
    ] {
        s3d.active = Some(ov);
        let mut h = Harness::new_ui(|ui| s3d.paint_overlay(ui.painter(), rect, &cam));
        h.run();
    }
}

#[test]
fn motion_camera_col_nav_sbc_and_model_3d_tabs_render_headlessly() {
    let mut tracks = travelling();
    tracks.push(turning());
    let lmt_bytes = lmt(&[motion(tracks)], &[Some(0)]);
    let sbc_bytes = sbc(&[PartSpec {
        vertices: 3,
        triangles: &[([0, 1, 2], 0, 0)],
    }]);
    let mod_bytes = ModelFile::V210(model(&model_extra(vec![], &[]), 3))
        .write(Layout::Pc)
        .expect("mod");
    let client = SyntheticClient::pc(BuildNumber::new(BUILD))
        .loose("usershader/DDOShaderPackage.mfx", valid_mfx().0)
        .archive(
            "obj/anim.arc",
            &[
                entry("obj\\pl\\pl000", "rMotionList", lmt_bytes),
                entry("ev\\ev001", "rCameraList", two_cuts()),
                entry(
                    "obj\\pl\\pl000",
                    "rObjCollision",
                    json_res::<col::ObjCollision>(COL_JSON),
                ),
                entry(
                    "stage\\st01\\st01",
                    "rNavigationMesh",
                    json_res::<nav::NavigationMesh>(NAV_JSON),
                ),
                entry("stage\\st01\\st01_h00", "rCollision", sbc_bytes),
                entry("obj\\pl\\pl000", "rModel", mod_bytes),
            ],
        );
    let mut h = build_harness(&client);
    for (class, expected) in [
        ("rMotionList", Kind::Motion),
        ("rCameraList", Kind::Camera),
        ("rObjCollision", Kind::ObjCollision),
        ("rNavigationMesh", Kind::Navigation),
        ("rCollision", Kind::Collision),
        ("rModel", Kind::Model),
    ] {
        select_and_tab(&mut h, class, "3D");
        let built = match &h.state().state.mesh {
            ddon_gui::state::Asked::Built(Some(Ok(m))) => Some(m.kind),
            _ => None,
        };
        assert_eq!(built, Some(expected), "{class}");
    }
    select_and_tab(&mut h, "rCollision", "3D");
    assert!(h.query_by_label_contains("Parts (").is_none());
    h.get_by_label("Material Legend (2)").click();
    h.run();
    select_and_tab(&mut h, "rModel", "3D");
    for lbl in ["Bone Hierarchy (3)", "Show skeleton bones"] {
        h.get_by_label(lbl).click();
        h.run();
    }
    select_and_tab(&mut h, "rMotionList", "3D");
    for lbl in ["Bind .mod skeleton", "obj/pl/pl000.mod"] {
        h.get_by_label(lbl).click();
        h.run();
    }
    assert!(h.state_mut().handlers.scene3d.active_pose().is_some());
    h.get_by_label("Use synthetic").click();
    h.run();
    assert!(h.state_mut().handlers.scene3d.active_pose().is_none());
    h.get_by_label("Play").click();
    h.run_steps(2);
    h.get_by_label("In-Place").click();
    h.run_steps(2);
    select_and_tab(&mut h, "rCameraList", "3D");
    h.get_by_label("View from cut").click();
    h.run();
}

struct MockSpeaker(Arc<Mutex<Vec<usize>>>, usize, bool);

impl Speaker for MockSpeaker {
    fn play(&mut self, _sound: &Sound, from: usize) -> Result<(), String> {
        self.0.lock().map_err(|e| e.to_string())?.push(from);
        (self.1, self.2) = (0, false);
        Ok(())
    }
    fn pause(&mut self) {}
    fn resume(&mut self) {}
    fn stop(&mut self) {}
    fn played(&self) -> usize {
        self.1
    }
    fn ended(&self) -> bool {
        self.2
    }
    fn set_volume(&mut self, _volume: f32) {}
}

#[test]
fn browser_font_and_gui_2d_handlers_render_headlessly() {
    let mut texels = vec![0u8; bft::PAGES * 1024 * 1024 / 2];
    texels[0] = 0xff;
    let bft_bytes = bft::BrowserFont::V20140000(bft::BrowserFontData { texels })
        .write(Layout::Pc)
        .expect("bft");
    let pages = match picture::decode_browser_font(&bft_bytes, "fontjpn00").expect("bft") {
        Picture::Font(p) => Some(p),
        _ => None,
    }
    .expect("Picture::Font");
    assert_eq!(pages.len(), bft::PAGES);
    let ch = pages
        .iter()
        .flat_map(|p| &p.glyphs)
        .find_map(|g| char::from_u32(g.code).filter(|c| !c.is_control()))
        .expect("glyph");
    let sample = render_sample_text(&pages, &ch.to_string()).expect("sample");
    assert!(sample.width > 0 && sample.height > 0);

    let mut sb = ScreenBuilder::new();
    sb.texture(1, 8.0, 8.0);
    let _ = sb.animation(1, "root_anim", &[("DEFAULT", 4), ("OPEN", 8)]);
    sb.instance("hud_panel", "cGUIInstance", &[], None);
    let client = SyntheticClient::pc(BuildNumber::new(BUILD))
        .loose("usershader/DDOShaderPackage.mfx", blend_alpha_effect())
        .archive(
            "ui/two_d.arc",
            &[
                entry("ui\\font\\fontjpn00", "rBrowserFont", bft_bytes),
                entry("ui\\hud", "rGUI", sb.bytes()),
            ],
        );
    let mut h = build_harness(&client);
    h.state_mut().state.view.glyph_boxes = true;
    select_and_tab(&mut h, "rBrowserFont", "2D");
    let extra = &mut h.state_mut().handlers.view2d_extra;
    extra.selected_glyph = Some(0);
    extra.sample_text = ch.to_string();
    h.run();
    select_and_tab(&mut h, "rGUI", "2D");
    h.state_mut()
        .handlers
        .view2d_extra
        .gui_hidden
        .insert("hud_panel".to_owned());
    h.run();
    for lbl in ["Play", "Loop"] {
        h.get_by_label(lbl).click();
        h.run_steps(2);
    }
}

#[test]
fn sound_loop_volume_mute_and_ledger_work() {
    let starts = Arc::new(Mutex::new(Vec::new()));
    let mut player = Player::default();
    player.set_audio(Audio::Device(Box::new(MockSpeaker(
        Arc::clone(&starts),
        90,
        true,
    ))));
    let pcm = Pcm {
        encoding: "PCM",
        sample_rate: 100,
        channels: 1,
        samples: vec![1000i16; 100],
    };
    let sound = Sound::with_loop(pcm, Some((20, 80)));
    player.set_volume(0.5);
    assert!((player.effective_volume() - 0.5).abs() < 1.0e-5);
    player.set_muted(true);
    assert_eq!(player.effective_volume(), 0.0);
    assert_eq!(sound.scaled(0.0).pcm.samples[0], 0);
    player.set_muted(false);
    player.looping = true;
    player.play(&sound);
    player.seek(&sound, 80);
    player.tick(&sound);
    assert_eq!(player.status, Status::Playing);
    assert_eq!(starts.lock().expect("lock").last().copied(), Some(20));
    assert_eq!(
        handlers::ledger_for_class("rGUIMessage").badge,
        LedgerBadge::Editable
    );
}

#[test]
fn lossy_tsv_formats_empty_header_and_single_empty_row_without_quotes() {
    use ddon_gui::handlers::table::{CellKind, TableCell, TableData, TableRow};

    let empty_header = TableData {
        class: "rTbl2".to_owned(),
        columns: Vec::new(),
        col_widths: Vec::new(),
        rows: Vec::new(),
        document: serde_json::Value::Null,
        ledger: handlers::ledger_for_class("rTbl2"),
        subtitle: String::new(),
    };
    assert_eq!(empty_header.to_tsv(&[]), "\n");

    let one_empty_row = TableData {
        class: "rTbl2".to_owned(),
        columns: vec!["col".to_owned()],
        col_widths: vec![64.0],
        rows: vec![TableRow {
            index: 0,
            cells: vec![TableCell {
                raw: String::new(),
                badge: None,
                jump: None,
                pointer: None,
                kind: CellKind::Text,
            }],
        }],
        document: serde_json::Value::Null,
        ledger: handlers::ledger_for_class("rTbl2"),
        subtitle: String::new(),
    };
    assert_eq!(one_empty_row.to_tsv(&[0]), "col\n\n");
}
