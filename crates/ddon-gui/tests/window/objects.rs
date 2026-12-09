//! The game objects: the catalogue of a stage client and the reason each kind gives, an
//! object's search and label, a stage's files, its plan, the mesh its shown places combine
//! into, a click picking a place, and the Objects pane driven in the window.

use crate::common::{at_once, client_of, no_repaint, records_of, stage_client};
use crate::drawn::type_into;
use ddon_client::{Layout, Text, core::Resource};
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::stage::{SCENERY, STAGE, STAGE_NAME};
use ddon_export::stage::Layer;
use ddon_gui::objects::{self, Kind, Object};
use ddon_gui::stage_scene::{self, Showing, StagePlan};
use ddon_gui::ui::Explorer;
use ddon_render::glam::Vec2;
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rstest::rstest;
use std::collections::BTreeSet;
use std::sync::Arc;

#[test]
fn the_catalogue_names_the_stage_and_says_why_a_kind_is_unread() {
    let (records, tree) = records_of(&stage_client());
    let catalogue = objects::catalogue(&records, &tree);
    let stages: Vec<&Object> = catalogue
        .objects
        .iter()
        .filter(|o| o.kind == Kind::Stage)
        .collect();
    assert_eq!(stages.len(), 1);
    assert_eq!(
        (stages[0].id.as_str(), stages[0].name.as_str()),
        (&STAGE.to_string() as &str, STAGE_NAME)
    );
    let unread: BTreeSet<Kind> = catalogue.unread.iter().map(|(kind, _)| *kind).collect();
    assert!(
        unread.contains(&Kind::Item) && unread.contains(&Kind::Event),
        "{:?}",
        catalogue.unread
    );
    assert!(!unread.contains(&Kind::Stage), "{:?}", catalogue.unread);
    for kind in Kind::ALL {
        let actual = catalogue.objects.iter().filter(|o| o.kind == kind).count();
        assert_eq!(catalogue.count(kind), actual, "{kind:?}");
    }
}

#[rstest]
#[case::a_stage(Kind::Stage, false)]
#[case::an_enemy(Kind::Enemy, false)]
#[case::a_map(Kind::Map, false)]
#[case::a_quest(Kind::Quest, false)]
#[case::a_dialog(Kind::Dialog, false)]
#[case::an_item(Kind::Item, false)]
#[case::an_equipment(Kind::Equipment, false)]
#[case::an_npc(Kind::Npc, false)]
#[case::a_job_skill(Kind::JobSkill, false)]
#[case::an_area(Kind::Area, false)]
#[case::a_shop_craft(Kind::ShopCraft, false)]
#[case::an_achievement(Kind::Achievement, false)]
#[case::an_effect(Kind::Effect, true)]
#[case::an_audio(Kind::Audio, true)]
#[case::an_event(Kind::Event, true)]
#[case::a_scene(Kind::Scene, true)]
#[case::a_screen(Kind::Gui, true)]
fn each_kind_not_named_or_not_followed_gives_its_reason(#[case] kind: Kind, #[case] reason: bool) {
    assert_eq!(kind.reason().is_some(), reason);
}

#[rstest]
#[case::by_name("test stage", true)]
#[case::by_id("7", true)]
#[case::by_detail("lestrade", true)]
#[case::in_any_case("THE TEST", true)]
#[case::the_empty_search("", true)]
#[case::no_part_of_it("cave", false)]
fn an_object_matches_its_id_name_and_detail(#[case] query: &str, #[case] matches: bool) {
    let object = Object::new(
        Kind::Stage,
        "7".into(),
        "The Test Stage".into(),
        "Lestrade".into(),
    );
    assert_eq!(object.matches(&query.to_lowercase()), matches);
}

#[rstest]
#[case::named_with_detail("The Test Stage", "Lestrade", "The Test Stage (7, Lestrade)")]
#[case::named("The Test Stage", "", "The Test Stage (7)")]
#[case::unnamed("", "", "7")]
fn an_object_is_labelled_by_its_name_then_its_id(
    #[case] name: &str,
    #[case] detail: &str,
    #[case] label: &str,
) {
    let object = Object::new(Kind::Stage, "7".into(), name.to_owned(), detail.to_owned());
    assert_eq!(object.label(), label);
}

fn stage_object() -> Object {
    Object::new(Kind::Stage, STAGE.to_string(), String::new(), String::new())
}

#[test]
fn a_stage_s_files_are_its_tree_with_each_missing_part() {
    let (records, tree) = records_of(&stage_client());
    let files = objects::files(&records, &tree, &stage_object()).expect("the stage resolves");
    assert!(
        files
            .files
            .iter()
            .any(|f| f.entry.is_some() && f.label.contains(SCENERY))
    );
    assert!(
        files
            .files
            .iter()
            .any(|f| f.entry.is_none() && f.label.contains("md02"))
    );
    assert!(files.summary.contains("missing"), "{}", files.summary);
}

#[rstest]
#[case::an_item(Kind::Item, "itemlist.ipa")]
#[case::an_npc(Kind::Npc, "n0001_<look>.ned")]
fn missing_item_or_npc_tables_report_clear_error(#[case] kind: Kind, #[case] needle: &str) {
    let (records, tree) = records_of(&stage_client());
    let object = Object::new(kind, "1".to_owned(), String::new(), String::new());
    let refused = objects::files(&records, &tree, &object).expect_err("refused");
    assert!(refused.contains(needle), "{refused}");
}

/// The fixture's stage planned, each file built.
fn built() -> StagePlan {
    let client = stage_client();
    let (records, tree) = records_of(&client);
    let effect = ddon_gui::model3d::effect(&records).ok();
    let (mut plan, _) =
        stage_scene::plan(&records, &tree, effect.as_ref(), &STAGE.to_string()).expect("planned");
    let own = plan.own.clone();
    for file in &mut plan.files {
        file.built = Some(stage_scene::build(&records, &own, effect.as_ref(), file).map(Arc::new));
    }
    plan
}

#[test]
fn a_stage_is_planned_as_stage_export_places_it() {
    let plan = built();
    let places = |layer: Layer| plan.placed.iter().filter(|p| p.layer == layer).count();
    assert_eq!(
        (
            places(Layer::Scenery),
            places(Layer::Objects),
            places(Layer::ScrollCollision)
        ),
        (1, 2, 1)
    );
    assert_eq!(plan.layouts, ["scr\\st0007\\etc\\st0007_s00"]);
    let records: BTreeSet<Option<i64>> = plan
        .placed
        .iter()
        .filter(|p| p.layer == Layer::Objects)
        .map(|p| p.record)
        .collect();
    assert_eq!(records, BTreeSet::from([Some(10), Some(14)]));
    assert!(
        plan.lines.iter().any(|line| line.contains("md02")),
        "{:?}",
        plan.lines
    );
    for file in &plan.files {
        assert!(matches!(file.built, Some(Ok(_))), "{}", file.key);
    }
    assert_eq!(plan.files.len(), 3);
}

fn showing(layers: &[Layer], layout: Option<&str>) -> Showing {
    Showing {
        layers: layers.iter().copied().collect(),
        layout: layout.map(str::to_owned),
    }
}

#[rstest]
#[case::the_default(Showing::default(), 3)]
#[case::the_scenery_alone(showing(&[Layer::Scenery], None), 1)]
#[case::the_objects_of_their_layout(showing(&[Layer::Objects], Some("scr\\st0007\\etc\\st0007_s00")), 2)]
#[case::the_objects_of_another_layout(showing(&[Layer::Objects], Some("another")), 0)]
#[case::every_layer(showing(&Layer::ALL, None), 4)]
fn the_places_shown_are_drawn(#[case] showing: Showing, #[case] places: usize) {
    let plan = built();
    assert_eq!(stage_scene::shown(&plan, &showing).count(), places);
    let mesh = stage_scene::combine(&plan, &showing);
    let drawn = mesh.map(|mesh| mesh.summary);
    if places == 0 {
        assert!(drawn.is_err(), "{drawn:?}");
    } else {
        let summary = drawn.expect("drawn");
        assert!(
            summary.contains(&format!("{places} places drawn")),
            "{summary}"
        );
    }
}

#[test]
fn nothing_is_drawn_before_a_file_is_built() {
    let client = stage_client();
    let (records, tree) = records_of(&client);
    let (plan, _) = stage_scene::plan(&records, &tree, None, &STAGE.to_string()).expect("planned");
    let refused = stage_scene::combine(&plan, &Showing::default()).expect_err("nothing built");
    assert!(refused.contains("3 places to build"), "{refused}");
}

#[rstest]
#[case::the_place_under_the_cursor(true)]
#[case::a_corner_with_nothing(false)]
fn a_click_picks_the_place_under_it(#[case] on_it: bool) {
    let plan = built();
    let showing = showing(&[Layer::Objects], None);
    let mesh = stage_scene::combine(&plan, &showing).expect("drawn");
    let orbit = ddon_gui::orbit::Orbit::framing(mesh.bounds);
    let first = stage_scene::shown(&plan, &showing).next().expect("a place");
    let at = if on_it {
        let placed = &plan.placed[first];
        let built = plan.files[placed.file].built.as_ref().expect("built");
        let local = built
            .as_ref()
            .expect("read")
            .bounds()
            .expect("drawn")
            .center();
        let projected = orbit
            .project(1.0, placed.matrix.transform_point3(local))
            .expect("front");
        Vec2::new(projected.x, projected.y)
    } else {
        Vec2::new(-0.999, 0.999)
    };
    let picked = stage_scene::pick(&plan, &showing, &orbit, 1.0, at);
    if on_it {
        let picked = picked.expect("a place is picked");
        assert_eq!(plan.placed[picked].layer, Layer::Objects);
    } else {
        assert_eq!(picked, None);
    }
}

fn window_of(client: &SyntheticClient) -> Harness<'static, Explorer> {
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("the cipher keys");
    explorer.state.open(client_of(
        Arc::new(client.source()),
        VersionList::Absent,
        None,
    ));
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1200.0, 900.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, explorer: &mut Explorer| explorer.ui(ui), explorer);
    harness.run_steps(8);
    harness
}

fn stage_window() -> Harness<'static, Explorer> {
    window_of(&stage_client())
}

#[test]
fn a_stage_chosen_in_the_objects_pane_is_drawn_whole_and_its_files_open() {
    let mut harness = stage_window();
    harness.get_by_role_and_label(Role::Tab, "Objects").click();
    harness.run_steps(8);
    assert!(harness.state().state.game.chosen.is_none());
    harness.key_press(eframe::egui::Key::ArrowDown);
    harness.run_steps(4);
    assert!(harness.state().state.game.cursor.is_some());
    harness.key_press(eframe::egui::Key::Enter);
    harness.run_steps(8);
    assert!(harness.state().state.game.chosen.is_some());
    harness.get_by_label_contains("Stages 1");
    type_into(&mut harness, "Find object", "test");
    let btn = format!("{STAGE_NAME} ({STAGE})");
    harness.get_by_role_and_label(Role::Button, &btn).click();
    harness.run_steps(8);
    harness.get_by_label_contains("completeness:");
    harness.get_by_label_contains("stage 7: 3 places drawn");
    harness.get_by_label_contains("scenery 1");
    harness
        .get_by_label_contains(&format!("unit md01 mpModel {SCENERY}"))
        .click();
    harness.run_steps(8);
    let selected = harness
        .state()
        .state
        .selected
        .as_ref()
        .expect("a file is open");
    assert_eq!(selected.entry.path, SCENERY);
    harness.get_by_label("Show the stage in 3D").click();
    harness.run_steps(8);
    harness.get_by_label("Jump to Map: m00").click();
    harness.run_steps(8);
    assert_eq!(harness.state().state.game.kind(), Kind::Map);
    harness.get_by_label("Jump to Stage st0007").click();
    harness.run_steps(8);
    assert_eq!(harness.state().state.game.kind(), Kind::Stage);
    harness.get_by_label_contains("stage 7: 3 places drawn");
}

fn entry<'a>(
    path: &'a str,
    class: &'a str,
    bytes: Vec<u8>,
) -> ddon_client_test::fixture::archive::ArchiveEntry<'a> {
    ddon_client_test::fixture::archive::ArchiveEntry { path, class, bytes }
}

fn messages_bytes(lines: &[&str]) -> Vec<u8> {
    use ddon_client::gui_message::{GuiMessage, Package};
    let pkg = Package {
        language_id: 0,
        update_time: 0,
        package_name: Text::from("Test"),
        hash_table: None,
        indices: Vec::new(),
        messages: lines.iter().map(|s| Text::from(*s)).collect(),
    };
    GuiMessage::V10302(pkg).write(Layout::Pc).expect("gmd")
}

fn res_id(class: &str, path: &[u8]) -> u64 {
    let tid = ddon_client::dti::type_id_of_class(class).expect("DTI");
    ddon_client::dti::ResPathId::of(tid, path).0
}

fn has_detail(f: &objects::Files, s: &str) -> bool {
    f.details.iter().any(|d| d.contains(s))
}

fn has_file(f: &objects::Files, s: &str) -> bool {
    f.files
        .iter()
        .any(|x| x.label.contains(s) && x.entry.is_some())
}

fn has_link(f: &objects::Files, k: Kind, id: &str) -> bool {
    f.links.iter().any(|l| l.kind == k && l.id == id)
}

macro_rules! rec {
    ($t:ident; $($f:ident = $v:expr),* $(,)?) => {
        $t { $($f: $v),* }
    };
}

fn minimal_item_and_wrt() -> (Vec<u8>, Vec<u8>) {
    use ddon_client::item_list::{ITEM_CATEGORY_EQUIP, ItemList, ItemParam, Items, ProtectorParam};
    use ddon_client::tbl2::{CWeaponResTable, Tbl2Body, WeaponResTable, types::List};
    let protector = Some(rec!(ProtectorParam;
        model_tag_id = 77, power_rev = 0, chance = 0, defense = 10, magic_defense = 5,
        durability = 100, attack = 0, magic_attack = 0, weight = 10, max_hp_rev = 0,
        max_st_rev = 0, color_no = 2, sex = 0, model_parts = 1, ele_slot = 0, equip_params = vec![],
    ));
    let item = rec!(ItemParam;
        item_id = 42, name_id = 1, category2 = 5, price = 100, sort_no = 1, name_sort_no = 1,
        attack_status = 0, is_use_job = 0, flag = 0, icon_no = 7, is_use_lv = 3,
        category = ITEM_CATEGORY_EQUIP, stack_max = 1, rank = 2, grade = 0, icon_col_no = 0,
        params = List(vec![]), vs_enemy = List(vec![]), weapon = None, protector = protector,
    );
    let itm = ItemList::V58(Items { items: vec![item] })
        .write(Layout::Pc)
        .expect("itemlist");
    let mp = res_id("rModel", b"obj\\aa\\aa200000\\model\\aa200000_00");
    let row = rec!(CWeaponResTable;
        m_tag = 77, arc_tag = Text::from("aa200000"), sex = 0, mp_model_res = mp,
        mp_model_res2 = 0, mp_deform_weight_map_res = 0, mp_eff_res = 0, mp_snd_res = 0,
        mp_montage_res = 0, mp_montage_res2 = 0,
    );
    let wrt = WeaponResTable::V9(Tbl2Body {
        head: (),
        records: vec![row],
    })
    .write(Layout::Pc)
    .expect("wrt");
    (itm, wrt)
}

fn feature_tables() -> [Vec<u8>; 8] {
    use ddon_client::npc_ledger_list::{Item, Ledger, NpcLedgerList};
    use ddon_client::quest_text::{QuestText, TextData, Texts};
    use ddon_client::tbl2::types::{F32, List};
    use ddon_client::tbl2::{
        CCraftQualityData, CEnemyGroup, CEnemyGroupCEmList, CEventParam, CQuestSequence,
        CraftQuality, EnemyGroup, EventParam, QuestSequenceList, Tbl2Body,
    };
    let (itm, wrt) = minimal_item_and_wrt();
    let ledger = NpcLedgerList::V6(Ledger {
        items: List(vec![rec!(Item;
            npc_id = 5, sex = 1, name_id = 0, class_name_id = 0, job_id = 0, finger = 0,
            voice_type = 0, unit_type = 0, unit_type_param = 0, institutions = List(vec![]),
        )]),
    })
    .write(Layout::Pc)
    .expect("ledger");
    let ev = rec!(CEventParam;
        type_ = 2, stage = 100, ev_no = 10, flag = 0, quest_id = 1, light_ctrl = 0,
        fname = Text::from("event\\st0100\\ev010\\fsm\\st0100ev010"), start_fade_type = 0,
        end_fade_type = 0, sub_mixer_before = -1, sub_mixer_after = -1,
        om_aqc_scale = F32(1.0), om_list = List(vec![]),
    );
    let evp = EventParam::V18(Tbl2Body {
        head: (),
        records: vec![ev],
    })
    .write(Layout::Pc)
    .expect("evp");
    let qsq = QuestSequenceList::V256(Tbl2Body {
        head: (),
        records: vec![CQuestSequence {
            seq_no: 4,
            qst_id: 1,
        }],
    })
    .write(Layout::Pc)
    .expect("qsq");
    let qtd = QuestText::V2(Texts {
        texts: vec![TextData {
            kind: 0,
            msg_gmd_idx: 0,
        }],
    })
    .write(Layout::Pc)
    .expect("qtd");
    let eg = CEnemyGroup {
        enemy_group_id: 1,
        msg_index: 0,
        em_list: List(vec![CEnemyGroupCEmList { em_id: 0x01_0100 }]),
    };
    let emg = EnemyGroup::V1(Tbl2Body {
        head: (),
        records: vec![eg],
    })
    .write(Layout::Pc)
    .expect("emg");
    let cqr = CraftQuality::V1(Tbl2Body {
        head: (),
        records: vec![CCraftQualityData {
            item_no: 42,
            bonus: 5,
            rank_limit: 10,
            lv: 3,
        }],
    })
    .write(Layout::Pc)
    .expect("cqr");
    [itm, wrt, ledger, evp, qsq, qtd, emg, cqr]
}

fn enemy_fixture() -> (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>) {
    use ddon_client::archive_list::{
        ArchiveList, ArchiveListArray, ArchiveListNode, ArchiveListTag, ListBlock, tag_id,
    };
    use ddon_client::montage::parts::{MontageRecord, Part};
    use ddon_client::montage_em::{ModelMontageEm, MontageEm};
    use ddon_client::{
        core::RelOffset,
        enemy,
        model::{ModelFile, vertex::Format},
        shader::{CBUFFER, Shader},
    };
    use ddon_client_test::fixture::model::{effect, element, extra, model};

    let ex = extra(vec![element("TexCoord", 0, Format::F32, 2, 12)], &[0; 8]);
    let mut eff = effect(&ex);
    if let Some(Some(obj)) = eff.objects.get_mut(2) {
        obj.kind = CBUFFER;
    }
    let mfx = Shader::V33(eff).write(Layout::Pc).expect("mfx");
    let mdl = ModelFile::V210(model(&ex, 2))
        .write(Layout::Pc)
        .expect("mdl");
    let mut k1 = [0; 32];
    k1[1] = 1;
    let rec = |kind, id| MontageRecord {
        kind,
        id,
        model_color: -1,
    };
    let part = Part {
        no: 0,
        part_type: 1,
        group: 1,
        flg: 0,
    };
    let mnt = ModelMontageEm::V2(MontageEm {
        color_num: 0,
        material_num: 0,
        parts: vec![part],
        mindex: vec![Some(0)],
        montages: vec![rec([0; 32], 0), rec(k1, 1)],
        cindex: Vec::new(),
    })
    .write(Layout::Pc)
    .expect("mnt");
    let em = b"obj\\em\\em010100\\model\\em010100";
    let nd = |t, c, p| ArchiveListNode {
        search_id: tag_id(t),
        tag_id: 0,
        res_id: res_id(c, p),
        dbg_res_data: 0,
    };
    let tag = ArchiveListTag {
        arc_path: RelOffset(Some(0)),
        tag_id: enemy::tag(0x01_0100),
        group: 0,
        kind: 0,
        node_num: 2,
        node_array: RelOffset(Some(12)),
    };
    let nodes = vec![
        nd("RES_ID_MODEL", "rModel", em),
        nd("RES_ID_MONTAGE", "rDDOModelMontageEm", em),
    ];
    let ala = ArchiveListArray::V11(ArchiveList {
        magic_no: 0,
        conv_hash: 0,
        target_tag_no: 0x7f,
        tags: vec![tag],
        data: vec![
            ListBlock::Path(Text::from("EM\\EM010100")),
            ListBlock::Nodes(nodes),
        ],
    })
    .write(Layout::Pc)
    .expect("ala");
    (mfx, mdl, mnt, ala)
}

fn feature_arcs_tail(
    mut c: SyntheticClient,
    wrt: Vec<u8>,
    ala: Vec<u8>,
    mdl: Vec<u8>,
    mnt: Vec<u8>,
) -> SyntheticClient {
    use ddon_client_test::fixture::{
        archive::texture,
        gui::{Named, screen},
    };
    const G: &str = "rGUIMessage";
    let pal = ddon_client::enemy::list_path(ddon_client::enemy::tag(0x01_0100));
    let (m1, m2) = (
        |s: &str| messages_bytes(&[s]),
        |s: &str| messages_bytes(&["", s]),
    );
    let em = "obj\\em\\em010100\\model\\em010100";
    let tex = Named::Texture {
        rtype: 0,
        path: Some("ui\\00_test\\tex_ID"),
    };
    let it = "ui\\00_common\\Item\\icon_item000007_ID";
    c = c
        .archive(
            "EM/EM010100.arc",
            &[
                entry(em, "rModel", mdl),
                entry(em, "rDDOModelMontageEm", mnt),
            ],
        )
        .archive(
            "ui/test_screen.arc",
            &[
                entry("ui\\00_test\\screen", "rGUI", screen(&[tex])),
                entry("ui\\00_test\\tex_ID", "rTexture", texture()),
            ],
        );
    for (a, p, cls, b) in [
        (
            "wep_res_table.arc",
            "etc\\wepResTable",
            "rWeaponResTable",
            wrt,
        ),
        (
            "armor/aa200000_00.arc",
            "obj\\aa\\aa200000\\model\\aa200000_00",
            "rModel",
            vec![0; 16],
        ),
        (
            "ui/gui_cmn.arc",
            "ui\\00_message\\common\\item_name",
            G,
            m2("Iron Shield"),
        ),
        (
            "ui/item_info.arc",
            "ui\\00_message\\common\\item_info",
            G,
            m2("Iron defense"),
        ),
        ("ui/00_common/Item/ii000007.arc", it, "rTexture", texture()),
        ("ala.arc", &pal, "rArchiveListArray", ala),
        (
            "clankyoten.arc",
            "ui\\00_message\\pawn\\clan\\ppm001",
            G,
            m1("Welcome."),
        ),
        (
            "event/st0100/st0100ev010.arc",
            "ui\\00_message\\event\\st0100\\ev010",
            G,
            m1("Hi."),
        ),
    ] {
        c = c.archive(a, &[entry(p, cls, b)]);
    }
    c
}

fn feature_client() -> SyntheticClient {
    use ddon_client::npc_edit::{NpcEdit, NpcEditData};
    let e = entry;
    let g = |p, l: &[&str]| e(p, "rGUIMessage", messages_bytes(l));
    let [itm, wrt, ledger, evp, qsq, qtd, emg, cqr] = feature_tables();
    let (edit, hair) = minimal_edit_and_hair();
    let (mfx, mdl, mnt, ala) = enemy_fixture();
    let ned = NpcEditData::V3(NpcEdit {
        equip: ddon_client::tbl2::types::List(vec![0; 16]),
        item: 0,
    })
    .write(Layout::Pc)
    .expect("ned");
    let (p0, p3) = (
        "obj\\np\\np400000\\edit\\n0005_00",
        "obj\\np\\np400000\\edit\\n0005_03",
    );
    let b = [
        e("event\\event_list", "rEventParam", evp),
        e("etc\\itemlist", "rItemList", itm),
        e("etc\\wepResTable", "rWeaponResTable", wrt.clone()),
        e(
            "obj\\pl\\pl000000\\edit\\palette\\np_one\\npc_one_hair",
            "rCharacterEditModelPalette",
            hair,
        ),
    ];
    let gc = [
        e("quest\\QuestSequence", "rQuestSequenceList", qsq),
        e("param\\enemy_group", "rEnemyGroup", emg),
        e("craft\\craft_quality", "rCraftQuality", cqr),
        g("ui\\00_message\\pw\\pwtlk01", &["Watch step."]),
        g("ui\\00_message\\npc_talk\\talk_item", &["Item."]),
        g("ui\\00_message\\npc\\func_select_name", &["Craft"]),
    ];
    let n5 = [
        e(p0, "rNpcEditData", ned.clone()),
        e(p0, "rCharacterEdit", edit.clone()),
        e(p3, "rNpcEditData", ned),
        e(p3, "rCharacterEdit", edit),
    ];
    let q1 = [
        g(
            "ui\\00_message\\quest_info\\q00000001_00",
            &["First", "St100"],
        ),
        e(
            "ui\\00_param\\quest_text\\q00000001_00",
            "rQuestTextData",
            qtd,
        ),
        e("quest\\00000001\\npc\\n0005", "rAIFSM", vec![0; 8]),
    ];
    let nc = [
        e("etc\\npc\\npc", "rNpcLedgerList", ledger),
        g("ui\\00_message\\npc\\base\\n0005", &["Hello."]),
    ];
    let c = SyntheticClient::pc(None)
        .loose("usershader/DDOShaderPackage.mfx", mfx)
        .archive("base.arc", &b)
        .archive("game_common.arc", &gc)
        .archive("npc/n0005.arc", &n5)
        .archive("quest/q00000001.arc", &q1)
        .archive("npc/npc_common.arc", &nc);
    feature_arcs_tail(c, wrt, ala, mdl, mnt)
}

#[test]
fn features_resolve_dialogs_events_quests_gui_and_npcs() {
    let (records, tree) = records_of(&feature_client());
    let cat = objects::catalogue(&records, &tree);
    let obj = |k: Kind, id: &str| {
        cat.objects
            .iter()
            .find(|o| o.kind == k && o.id == id)
            .expect("obj")
    };
    let files = |k: Kind, id: &str| objects::files(&records, &tree, obj(k, id)).expect("files");
    let itm_f = files(Kind::Item, "42");
    assert!(
        has_detail(&itm_f, "Iron defense")
            && has_detail(&itm_f, "aa200000")
            && has_detail(&itm_f, "Craft quality")
    );
    assert!(has_file(&itm_f, "icon_item000007_ID") && has_file(&itm_f, "aa200000_00"));
    let has_dlg = |d| !files(Kind::Dialog, d).details.is_empty();
    assert!(
        has_dlg("n0005")
            && has_dlg("ui/00_message/pw/pwtlk01")
            && has_dlg("ui/00_message/pawn/clan/ppm001")
    );
    assert!(
        has_dlg("ui/00_message/npc_talk/talk_item")
            && has_dlg("ui/00_message/npc/func_select_name")
    );
    let ev_f = files(Kind::Event, "st0100ev010");
    assert!(
        has_detail(&ev_f, "Hi.")
            && has_link(&ev_f, Kind::Stage, "100")
            && has_link(&ev_f, Kind::Quest, "00000001")
    );
    assert!(obj(Kind::Quest, "00000001").detail.contains("seq 4"));
    let q_f = files(Kind::Quest, "00000001");
    let has_qf = |p| q_f.files.iter().any(|f| f.label.starts_with(p));
    assert!(has_qf("QuestText:") && has_qf("QuestSequence:") && has_link(&q_f, Kind::Npc, "5"));
    assert!(has_file(
        &files(Kind::Gui, "ui/00_test/screen.gui"),
        "tex_ID"
    ));
    let (looks, chosen, n_f) = objects::npc_files(&records, &tree, "5", Some(3)).expect("look 3");
    assert_eq!((looks, chosen), (vec![0, 3], 3));
    assert!(has_file(&n_f, "n0005_03.ned"));
    assert!(
        objects::npc_files(&records, &tree, "99", None)
            .expect_err("missing")
            .contains("n0099")
    );
}

fn minimal_edit_and_hair() -> (Vec<u8>, Vec<u8>) {
    use ddon_client::character_edit::{CharacterEdit, EditParam, EditValue, EditValues};
    use ddon_client::tbl2::{CCharacterEditModelPalette, CharacterEditModelPalette, Tbl2Body};
    let edit = CharacterEdit::V23(rec!(EditParam;
        version = 23, unit_type = 3, flag = 0, body_type = 1, hair = -1, beard = -1, makeup = -1,
        scar = -1, voice = 0, voice_pitch = 0, race = 0, personality = 0, speech_freq = 0,
        eye_preset_no = -1, nose_preset_no = -1, mouth_preset_no = -1, eyebrow_tex_no = -1,
        color_skin = 0, color_hair = 0, color_beard = 0, color_eyebrow = 0, color_r_eye = 0,
        color_l_eye = 0, color_makeup = 0, values = EditValues(Box::new([EditValue::default(); 63])),
    ))
    .write(Layout::Pc)
    .expect("edit");
    let path = res_id("rModel", b"obj\\hr\\hr101003\\model\\hr101003");
    let hair = CharacterEditModelPalette::V34(Tbl2Body {
        head: (),
        records: vec![rec!(CCharacterEditModelPalette;
            icon_no = 0, release_version = 0, flag = 0, uid = 1003, path = path, random = 0,
        )],
    })
    .write(Layout::Pc)
    .expect("hair");
    (edit, hair)
}

#[test]
fn window_drives_npc_enemy_links_and_details() {
    let mut harness = window_of(&feature_client());
    harness.get_by_role_and_label(Role::Tab, "Objects").click();
    harness.run_steps(8);

    harness.get_by_label_contains("NPCs").click();
    harness.run_steps(4);
    harness.get_by_label("5").click();
    harness.run_steps(8);
    assert!(harness.state().state.game.npc.is_some());
    harness.state_mut().state.select_npc_look(1);
    harness.run_steps(8);
    harness.get_by_label_contains("n0005_03.ned");

    harness.get_by_label_contains("Enemies").click();
    harness.run_steps(4);
    harness.get_by_label_contains("0x010100").click();
    harness.run_steps(8);
    harness.get_by_label_contains("Spawn montage");
    harness.get_by_label_contains("1 draws");
    harness.state_mut().state.select_enemy_montage(1);
    harness.run_steps(8);

    harness.get_by_label_contains("Events").click();
    harness.run_steps(4);
    harness.get_by_label_contains("st0100ev010").click();
    harness.run_steps(8);
    harness.get_by_label("Quest q00000001").click();
    harness.run_steps(8);
    assert_eq!(harness.state().state.game.kind(), Kind::Quest);
}
