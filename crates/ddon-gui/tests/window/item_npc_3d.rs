//! Window and unit tests for item icon `ii*.arc` decoding, item/equipment 3D assembly with
//! `color_no` and `model_parts`, enemy-backed `Skeleton (525)` NPC looks and `.lmt` motion
//! cycling, and `view3d` Day/Night + Interior 2-sided + NPC pose controls.

use crate::common::{at_once, client_of, no_repaint, records_of};
use ddon_client::archive_list::{
    ArchiveList, ArchiveListArray, ArchiveListNode, ArchiveListTag, ListBlock, tag_id,
};
use ddon_client::core::{RelOffset, Resource};
use ddon_client::dti::{ResPathId, type_id_of_class};
use ddon_client::enemy;
use ddon_client::item_list::{ITEM_CATEGORY_EQUIP, ItemList, ItemParam, Items, WeaponParam};
use ddon_client::material::Material;
use ddon_client::model::{ModelFile, vertex::Format};
use ddon_client::montage::color::ColorInfo;
use ddon_client::montage::parts::{MontageRecord, Part};
use ddon_client::montage::{BodyInfo, ExpressionInfo, ModelMontage, Montage, OtherInfo, SeInfo};
use ddon_client::montage_em::{ModelMontageEm, MontageEm};
use ddon_client::motion_list::codec::TrackType as MotionTrackType;
use ddon_client::npc_ledger_list::{Item as LedgerItem, Ledger, NpcLedgerList};
use ddon_client::shader::{CBUFFER, Shader};
use ddon_client::tbl2::types::List;
use ddon_client::tbl2::{CWeaponResTable, Tbl2Body, WeaponResTable};
use ddon_client::texture::{Header, Image, Texture};
use ddon_client::{Layout, Text};
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_client_test::fixture::colour::{
    ALBEDO, MASK, colour_effect, colour_materials, texture as colour_texture,
};
use ddon_client_test::fixture::model::{effect, element, extra, model};
use ddon_client_test::fixture::motion_lists::{MotionSpec, keyed, lmt};
use ddon_gui::model3d::EFFECT_FILE;
use ddon_gui::objects::item_npc_3d::{
    NpcMotionState, build_equip_mesh, build_item_mesh, build_npc_mesh, open_npc_preview,
};
use ddon_gui::objects::{self, Kind, Object};
use ddon_gui::state::State;
use ddon_gui::ui::Explorer;
use ddon_render::plan::LightingTime;
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::sync::Arc;

fn entry<'a>(path: &'a str, class: &'a str, bytes: Vec<u8>) -> ArchiveEntry<'a> {
    ArchiveEntry { path, class, bytes }
}

fn rgba_tex(width: u16, height: u16, rgba: [u8; 4]) -> Vec<u8> {
    let count = usize::from(width) * usize::from(height);
    let pixels: Vec<u8> = std::iter::repeat_n(rgba, count).flatten().collect();
    Texture::V209d(Image {
        header: Header {
            attr: 0,
            prebias: 0,
            kind: 2,
            level_count: 1,
            width,
            height,
            array_count: 1,
            format: 7,
            depth: 1,
            auto_resize: false,
            render_target: false,
            use_vtf: false,
        },
        sh_factor: None,
        subresources: vec![pixels],
    })
    .write(Layout::Pc)
    .expect("tex writes")
}

fn open_state(client: &SyntheticClient) -> State {
    let mut state = State::new(at_once(), no_repaint()).expect("state builds");
    state.open(client_of(
        Arc::new(client.source()),
        VersionList::Absent,
        None,
    ));
    state.receive();
    state
}

fn item_param(item_id: u32, icon_no: u16, weapon: Option<WeaponParam>) -> ItemParam {
    ItemParam {
        item_id,
        name_id: 0,
        category2: 1,
        price: 100,
        sort_no: 1,
        name_sort_no: 1,
        attack_status: 0,
        is_use_job: 1,
        flag: 0,
        icon_no,
        is_use_lv: 1,
        category: if weapon.is_some() {
            ITEM_CATEGORY_EQUIP
        } else {
            1
        },
        stack_max: 1,
        rank: 1,
        grade: 0,
        icon_col_no: 0,
        params: List(vec![]),
        vs_enemy: List(vec![]),
        weapon,
        protector: None,
    }
}

#[test]
fn item_icon_archive_decodes_varying_stems_and_skips_atlas_fallback() {
    let items = ItemList::V58(Items {
        items: vec![item_param(1, 1, None), item_param(2, 999, None)],
    })
    .write(Layout::Pc)
    .expect("items");

    let client = SyntheticClient::pc(None)
        .archive("base.arc", &[entry("etc\\itemlist", "rItemList", items)])
        .archive(
            "ui/00_common/Item/ii000001.arc",
            &[entry(
                "ui\\00_common\\Item\\icon_aa200000_0_ID",
                "rTexture",
                rgba_tex(4, 4, [20, 140, 220, 255]),
            )],
        )
        .archive(
            "ui/ui_cmn.arc",
            &[entry(
                "ui\\00_common\\icon_item_ID",
                "rTexture",
                rgba_tex(8, 8, [255, 0, 0, 255]),
            )],
        );

    let mut state = open_state(&client);
    state.request_item_icon(1);
    state.receive();
    let decoded = state
        .game
        .item_icons
        .get(&1)
        .and_then(|v| v.as_ref())
        .expect("ii000001.arc icon decoded");
    assert_eq!((decoded.width, decoded.height), (4, 4));

    state.request_item_icon(999);
    state.receive();
    assert_eq!(
        state.game.item_icons.get(&999),
        Some(&None),
        "missing icon must not fall back to uncropped icon_item_ID.tex atlas"
    );

    let (records, tree) = records_of(&client);
    let f1 = objects::files(
        &records,
        &tree,
        &Object::new(Kind::Item, "1".to_owned(), String::new(), String::new()),
    )
    .expect("item 1 files");
    assert!(
        f1.files
            .iter()
            .any(|f| f.label.contains("icon_aa200000_0_ID") && f.entry.is_some()),
        "{:?}",
        f1.files
    );

    let f2 = objects::files(
        &records,
        &tree,
        &Object::new(Kind::Item, "2".to_owned(), String::new(), String::new()),
    )
    .expect("item 2 files");
    assert!(
        f2.files
            .iter()
            .any(|f| f.label.contains("icon_item000999_ID") && f.entry.is_none()),
        "{:?}",
        f2.files
    );
}

fn equip_montage_bytes() -> Vec<u8> {
    let mut kind1 = [0u8; 32];
    kind1[1] = 255; // 255 hides parts of type 1 (part 1)
    let montage = Montage {
        model_type: 0,
        color_num: 2,
        material_num: 1,
        other: OtherInfo {
            swing: false,
            dummy: 0,
        },
        parts: vec![Part {
            no: 1,
            part_type: 1,
            group: 1,
            flg: 0,
        }],
        mindex: vec![Some(0), Some(1)],
        montages: vec![
            MontageRecord {
                kind: [0; 32],
                id: 0,
                model_color: 0,
            },
            MontageRecord {
                kind: kind1,
                id: 1,
                model_color: 1,
            },
        ],
        color: vec![
            ColorInfo::new(0, [0.1, 0.1, 0.1], [0.0; 3], [[1.0; 4]; 3]),
            ColorInfo::new(0, [0.9, 0.2, 0.2], [0.0; 3], [[0.2, 0.8, 0.3, 1.0]; 3]),
        ],
        hide: vec![0, 0],
        se: vec![SeInfo { sound_type: 0 }; 2],
        body: vec![BodyInfo { shake_bust: false }; 2],
        expression: vec![
            ExpressionInfo {
                play_expression: false,
            };
            2
        ],
    };
    assert_eq!(
        montage.visible(1).expect("visible").0.get(&1).copied(),
        Some(false)
    );
    ModelMontage::V10(montage).write(Layout::Pc).expect("mtg")
}

fn equip_item_client(model_path: &str, mfx: Vec<u8>) -> SyntheticClient {
    let ex = extra(
        vec![element("TexCoord", 0, Format::F16, 2, 12)],
        &[0, 0x38, 0, 0x3c],
    );
    let mut mdl_data = model(&ex, 2);
    let mut second_prim = mdl_data.primitives[0].clone();
    second_prim.parts_no = 1;
    mdl_data.primitives.push(second_prim);
    let mdl = ModelFile::V210(mdl_data).write(Layout::Pc).expect("mdl");
    let mat_bytes = Material::V34(colour_materials())
        .write(Layout::Pc)
        .expect("mrl");
    let weapon = WeaponParam {
        model_tag_id: 88,
        power_rev: 0,
        chance: 0,
        defense: 0,
        magic_defense: 0,
        durability: 100,
        wep_category: 1,
        attack: 120,
        magic_attack: 0,
        shield_stagger: 10,
        weight: 12,
        max_hp_rev: 0,
        max_st_rev: 0,
        color_no: 1,
        sex: 0,
        model_parts: 1,
        ele_slot: 0,
        physical_type: 0,
        element_type: 0,
        equip_params: vec![],
    };
    let items = ItemList::V58(Items {
        items: vec![item_param(100, 1, Some(weapon))],
    })
    .write(Layout::Pc)
    .expect("items");
    let model_tid = type_id_of_class("rModel").expect("rModel tid");
    let mtg_tid = type_id_of_class("rDDOModelMontage").expect("mtg tid");
    let wrt = WeaponResTable::V9(Tbl2Body {
        head: (),
        records: vec![CWeaponResTable {
            m_tag: 88,
            arc_tag: Text::from("wp300000"),
            sex: 0,
            mp_model_res: ResPathId::of(model_tid, model_path.as_bytes()).0,
            mp_model_res2: 0,
            mp_deform_weight_map_res: 0,
            mp_eff_res: 0,
            mp_snd_res: 0,
            mp_montage_res: ResPathId::of(mtg_tid, model_path.as_bytes()).0,
            mp_montage_res2: 0,
        }],
    })
    .write(Layout::Pc)
    .expect("wrt");
    SyntheticClient::pc(None)
        .loose(EFFECT_FILE, mfx)
        .archive(
            "base.arc",
            &[
                entry("etc\\itemlist", "rItemList", items),
                entry("etc\\wepResTable", "rWeaponResTable", wrt),
            ],
        )
        .archive(
            "wp/wp300000.arc",
            &[
                entry(model_path, "rModel", mdl),
                entry(model_path, "rMaterial", mat_bytes),
                entry(model_path, "rDDOModelMontage", equip_montage_bytes()),
                entry(ALBEDO, "rTexture", colour_texture()),
                entry(MASK, "rTexture", colour_texture()),
            ],
        )
}

#[test]
fn build_item_mesh_and_equip_mesh_apply_color_no_and_model_parts() {
    let model_path = "obj\\wp\\wp300000\\model\\wp300000_00";
    let ex = extra(
        vec![element("TexCoord", 0, Format::F16, 2, 12)],
        &[0, 0x38, 0, 0x3c],
    );
    let eff = colour_effect();
    let mut mfx_eff = effect(&ex);
    if let Some(Some(obj)) = mfx_eff.objects.get_mut(2) {
        obj.kind = CBUFFER;
    }
    let mfx = Shader::V33(mfx_eff).write(Layout::Pc).expect("mfx");
    let client = equip_item_client(model_path, mfx);

    let (records, tree) = records_of(&client);
    let (plan, files, mesh) = build_item_mesh(&records, &tree, Some(&eff), 100).expect("item mesh");
    assert_eq!(plan.number, 100);
    assert!(files.files.iter().any(|f| f.label.contains("wp300000_00")));
    assert!(
        mesh.summary.contains("parts 1, color 1"),
        "expected parts/color summary, got {}",
        mesh.summary
    );
    assert_eq!(
        mesh.scene.draws.len(),
        1,
        "model_parts=1 should hide primitive with parts_no=1"
    );
    assert_eq!(
        mesh.scene.variants.len(),
        2,
        "montage color variants should be populated"
    );

    let entry_idx = tree
        .entries
        .iter()
        .position(|e| e.class == "rModel")
        .expect("rModel entry");
    let equip_mesh =
        build_equip_mesh(&records, &tree, Some(&eff), 100, entry_idx).expect("equip mesh");
    assert_eq!(equip_mesh.scene.draws.len(), 1);
}

fn skeleton_525_tables() -> (Vec<u8>, Vec<u8>) {
    let ledger = NpcLedgerList::V6(Ledger {
        items: List(vec![LedgerItem {
            npc_id: 525,
            sex: 0,
            name_id: 0,
            class_name_id: 0,
            job_id: 0,
            finger: 0,
            voice_type: 0,
            unit_type: 3,
            unit_type_param: 0x01_0300,
            institutions: List(vec![]),
        }]),
    })
    .write(Layout::Pc)
    .expect("ledger");

    let em_model = b"obj\\em\\em010300\\model\\em010300";
    let em_mot = b"obj\\em\\em010300\\motion\\em010300_00";
    let res_id = |cls: &str, path: &[u8]| {
        let tid = type_id_of_class(cls).expect("tid");
        ResPathId::of(tid, path).0
    };
    let nd = |name: &str, cls: &str, path: &[u8]| ArchiveListNode {
        search_id: tag_id(name),
        tag_id: 0,
        res_id: res_id(cls, path),
        dbg_res_data: 0,
    };
    let nodes = vec![
        nd("RES_ID_MODEL", "rModel", em_model),
        nd("RES_ID_MONTAGE", "rDDOModelMontageEm", em_model),
        nd("RES_ID_MOTION_CO", "rMotionList", em_mot),
    ];
    let ala = ArchiveListArray::V11(ArchiveList {
        magic_no: 0,
        conv_hash: 0,
        target_tag_no: 0x7f,
        tags: vec![ArchiveListTag {
            arc_path: RelOffset(Some(0)),
            tag_id: enemy::tag(0x01_0300),
            group: 0,
            kind: 0,
            node_num: u32::try_from(nodes.len()).expect("len"),
            node_array: RelOffset(Some(12)),
        }],
        data: vec![
            ListBlock::Path(Text::from("EM\\EM010300")),
            ListBlock::Nodes(nodes),
        ],
    })
    .write(Layout::Pc)
    .expect("ala");
    (ledger, ala)
}

fn skeleton_525_client() -> SyntheticClient {
    let ex = extra(vec![element("TexCoord", 0, Format::F32, 2, 12)], &[0; 8]);
    let mut eff = effect(&ex);
    if let Some(Some(obj)) = eff.objects.get_mut(2) {
        obj.kind = CBUFFER;
    }
    let mfx = Shader::V33(eff).write(Layout::Pc).expect("mfx");
    let mdl = ModelFile::V210(model(&ex, 2))
        .write(Layout::Pc)
        .expect("mdl");

    let mut k0 = [0u8; 32];
    k0[1] = 0;
    let mnt = ModelMontageEm::V2(MontageEm {
        color_num: 0,
        material_num: 0,
        parts: vec![Part {
            no: 0,
            part_type: 1,
            group: 1,
            flg: 0,
        }],
        mindex: vec![Some(0)],
        montages: vec![MontageRecord {
            kind: k0,
            id: 0,
            model_color: -1,
        }],
        cindex: Vec::new(),
    })
    .write(Layout::Pc)
    .expect("mnt");

    let mot = lmt(
        &[MotionSpec {
            frame_num: 12,
            info: 0,
            tracks: vec![keyed(
                MotionTrackType::LinearKey,
                1,
                0,
                None,
                &[([0.0, 0.0, 0.0, 0.0], 5), ([2.0, 0.0, 0.0, 0.0], 0)],
            )],
        }],
        &[Some(0)],
    );
    let (ledger, ala) = skeleton_525_tables();
    let pal = enemy::list_path(enemy::tag(0x01_0300));
    SyntheticClient::pc(None)
        .loose(EFFECT_FILE, mfx)
        .archive(
            "npc/npc_common.arc",
            &[entry("etc\\npc\\npc", "rNpcLedgerList", ledger)],
        )
        .archive("ala.arc", &[entry(&pal, "rArchiveListArray", ala)])
        .archive(
            "EM/EM010300.arc",
            &[
                entry("obj\\em\\em010300\\model\\em010300", "rModel", mdl),
                entry(
                    "obj\\em\\em010300\\model\\em010300",
                    "rDDOModelMontageEm",
                    mnt,
                ),
                entry("obj\\em\\em010300\\motion\\em010300_00", "rMotionList", mot),
            ],
        )
}

#[test]
fn enemy_backed_npc_skeleton_525_resolves_looks_mesh_and_motion_state() {
    let client = skeleton_525_client();
    let (records, tree) = records_of(&client);

    let (looks, chosen, files) =
        objects::npc_files(&records, &tree, "525", None).expect("skeleton 525 resolves");
    assert_eq!(looks, vec![0]);
    assert_eq!(chosen, 0);
    assert!(files.files.iter().any(|f| f.label.contains("em010300")));

    let mesh = build_npc_mesh(&records, 525, 0).expect("skeleton 525 mesh builds");
    assert_ne!(mesh.scene.draws.len(), 0);

    let mut motion_state = NpcMotionState::discover(&records, &tree, 525, Some(&files));
    assert_eq!(motion_state.entries.len(), 1);
    assert_eq!(motion_state.entries[0].label, "em010300_00");
    assert_ne!(motion_state.joints.len(), 0);
    assert!(
        motion_state.current_pose().is_none(),
        "default pose must remain None until motion pose is enabled"
    );

    motion_state.select_clip(0);
    motion_state.advance(0.1);
    let pose = motion_state
        .current_pose()
        .expect("pose matrices evaluate once clip selected");
    assert_eq!(pose.len(), motion_state.joints.len());
}

#[test]
fn view3d_stage_controls_wire_lighting_time_double_sided_and_npc_motion_panel() {
    let client = skeleton_525_client();
    let (records, tree) = records_of(&client);

    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("explorer");
    explorer.state.open(client_of(
        Arc::new(client.source()),
        VersionList::Absent,
        None,
    ));
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1280.0, 900.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, app: &mut Explorer| app.ui(ui), explorer);
    harness.run_steps(4);

    open_npc_preview(&mut harness.state_mut().state, &records, &tree, 525, 0)
        .expect("open skeleton 525 preview");
    harness.run_steps(4);
    harness.get_by_role_and_label(Role::Tab, "3D").click();
    harness.run_steps(4);

    assert_eq!(harness.state().state.look.lighting_time, LightingTime::Day);
    assert!(!harness.state().state.look.double_sided_override);

    harness.get_by_label("Night").click();
    harness.run_steps(2);
    assert_eq!(
        harness.state().state.look.lighting_time,
        LightingTime::Night
    );

    harness.get_by_label("Day").click();
    harness.run_steps(2);
    assert_eq!(harness.state().state.look.lighting_time, LightingTime::Day);

    harness.get_by_label("Interior 2-sided").click();
    harness.run_steps(2);
    assert!(harness.state().state.look.double_sided_override);

    harness.get_by_label("Motion pose").click();
    harness.run_steps(2);
    harness.get_by_label("Play").click();
    harness.run_steps(3);
    harness.get_by_label("Pause").click();
    harness.run_steps(2);
}

#[test]
fn load_npc_joints_prefers_body_slot_over_armor_body_when_sorted_first() {
    use ddon_client_test::fixture::model::{extra, model};
    use ddon_gui::objects::File as ObjectFile;

    let ex = extra(vec![element("TexCoord", 0, Format::F32, 2, 12)], &[0; 8]);
    let armor_bytes = ModelFile::V210(model(&ex, 3))
        .write(Layout::Pc)
        .expect("armor");
    let body_bytes = ModelFile::V210(model(&ex, 2))
        .write(Layout::Pc)
        .expect("body");
    let mot = lmt(
        &[MotionSpec {
            frame_num: 12,
            info: 0,
            tracks: vec![keyed(
                MotionTrackType::LinearKey,
                1,
                0,
                None,
                &[([0.0, 0.0, 0.0, 0.0], 5), ([2.0, 0.0, 0.0, 0.0], 0)],
            )],
        }],
        &[Some(0)],
    );
    let client = SyntheticClient::pc(None).archive(
        "npc/n0001.arc",
        &[
            entry(
                "obj\\pl\\pl000000\\model\\armor_body",
                "rModel",
                armor_bytes,
            ),
            entry("obj\\pl\\pl000000\\model\\body", "rModel", body_bytes),
            entry("obj\\pl\\pl000000\\motion\\n0001_00", "rMotionList", mot),
        ],
    );
    let (records, tree) = records_of(&client);
    let armor_entry = tree
        .entries
        .iter()
        .position(|e| e.path.ends_with("armor_body"))
        .expect("armor entry");
    let body_entry = tree
        .entries
        .iter()
        .position(|e| e.path.ends_with("\\body"))
        .expect("body entry");
    let files = objects::Files {
        files: vec![
            ObjectFile {
                label: "model armor body pl000000".to_owned(),
                entry: Some(armor_entry),
            },
            ObjectFile {
                label: "model body pl000000".to_owned(),
                entry: Some(body_entry),
            },
        ],
        details: Vec::new(),
        summary: String::new(),
        links: Vec::new(),
    };
    let state = NpcMotionState::discover(&records, &tree, 1, Some(&files));
    assert_eq!(state.joints.len(), 2);
}
