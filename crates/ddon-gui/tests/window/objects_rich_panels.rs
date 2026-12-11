//! Unit and GUI window tests for `Pane::ObjectDetails` across all 6 rich domain panels:
//! Dialog, Job & Skill (clickable level progression), Area/Warp (`MapFocusPin` + 2D/3D jumps),
//! Shop & Craft (untruncated catalog + category pills + icon), Awards & Guides (`ACHIEVEMENT_INFO`
//! + paginated tutorial viewer), and Quest details.

use crate::common::{at_once, client_of, no_repaint, records_of};
use crate::drawn::type_into;
use crate::objects_domains_fixture::domains_client;
use ddon_client::archive_list::{
    ArchiveList, ArchiveListArray, ArchiveListNode, ArchiveListTag, ListBlock, SPLIT_MASK, tag_id,
};
use ddon_client::core::{JAMCRC, RelOffset, Resource};
use ddon_client::dti::{ResPathId, type_id_of_class};
use ddon_client::gui_message::{GuiMessage, Index as GmdIndex, Package};
use ddon_client::map::{GuiMapSetting, MapData, MapSetting};
use ddon_client::quest_text::{QuestText, TextData, Texts};
use ddon_client::tbl2::types::{Array, Bool, F32, List};
use ddon_client::tbl2::{
    AcquirementCustomSkillData, CQuestSequence, CShopGoods, QuestSequenceList,
    RAcquirementCCustomSkillData, RAcquirementCSkillLevelData, ShopGoods, ShopGoodsHead, Tbl2Body,
};
use ddon_client::{Layout, Text};
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::{ArchiveEntry, texture};
use ddon_client_test::fixture::stage::STAGE;
use ddon_gui::objects::{self, Kind};
use ddon_gui::objects_panel::{data, data_areas, data_more, data_quest};
use ddon_gui::state::Flat;
use ddon_gui::ui::{Explorer, Pane};
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::sync::Arc;

fn gmd(lines: &[&str], keys: &[(&str, u32)]) -> Vec<u8> {
    let pkg = Package {
        language_id: 0,
        update_time: 0,
        package_name: Text::from("Test"),
        hash_table: None,
        indices: keys
            .iter()
            .map(|(name, index)| GmdIndex {
                index: *index,
                same_hash_different_name: None,
                hash_a: None,
                hash_b: None,
                name: Text::from(*name),
                link: None,
            })
            .collect(),
        messages: lines.iter().map(|s| Text::from(*s)).collect(),
    };
    GuiMessage::V10302(pkg).write(Layout::Pc).expect("gmd")
}

fn ala_entry(
    num: u32,
    name: &str,
    arc_path: &str,
    res_id: u64,
    search: &str,
) -> ArchiveEntry<'static> {
    let node = ArchiveListNode {
        search_id: JAMCRC.checksum(search.as_bytes()),
        tag_id: tag_id(name),
        res_id,
        dbg_res_data: 0,
    };
    let plen = u32::try_from(arc_path.len() + 1).expect("len");
    let bytes = ArchiveListArray::V11(ArchiveList {
        magic_no: 0,
        conv_hash: 0,
        target_tag_no: u16::try_from(num).expect("u16"),
        tags: vec![ArchiveListTag {
            arc_path: RelOffset(Some(0)),
            tag_id: node.tag_id,
            group: 0,
            kind: 0,
            node_num: 1,
            node_array: RelOffset(Some(plen)),
        }],
        data: vec![
            ListBlock::Path(Text::from(arc_path)),
            ListBlock::Nodes(vec![node]),
        ],
    })
    .write(Layout::Pc)
    .expect("ala");
    let path_str = Box::leak(format!("ala\\{num:02x}").into_boxed_str());
    ArchiveEntry {
        path: path_str,
        class: "rArchiveListArray",
        bytes,
    }
}

fn add_map_m00(c: SyntheticClient) -> SyntheticClient {
    let gmp = GuiMapSetting::V6(MapSetting {
        center: Array([F32(512.0), F32(256.0)]),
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
    .expect("gmp");
    let tex_tid = type_id_of_class("rTexture").expect("rTexture");
    let gmp_tid = type_id_of_class("rGUIMapSetting").expect("rGUIMapSetting");
    let m00_path = "ui\\02_map\\map\\m00\\m00";
    let tile_path = "ui\\02_map\\map\\m00\\m00_0000_0000";
    let b1 = tag_id("m00") & SPLIT_MASK;
    let b2 = tag_id("m00_0000_0000") & SPLIT_MASK;
    let ala1 = ala_entry(
        b1,
        "m00",
        m00_path,
        ResPathId::of(gmp_tid, m00_path.as_bytes()).0,
        "RES_ID_M00_GMP",
    );
    let ala2 = ala_entry(
        if b2 == b1 { b2 ^ 1 } else { b2 },
        "m00_0000_0000",
        tile_path,
        ResPathId::of(tex_tid, tile_path.as_bytes()).0,
        "RES_ID_MAP00_TEX",
    );
    c.archive(
        "ui/02_map/map/m00/m00.arc",
        &[ArchiveEntry {
            path: m00_path,
            class: "rGUIMapSetting",
            bytes: gmp,
        }],
    )
    .archive(
        "ui/02_map/map/m00/m00_0000_0000.arc",
        &[ArchiveEntry {
            path: tile_path,
            class: "rTexture",
            bytes: texture(),
        }],
    )
    .archive("system/ala.arc", &[ala1, ala2])
}

fn add_dialog_and_skills(c: SyntheticClient) -> SyntheticClient {
    let csd_multi = AcquirementCustomSkillData::V1(Tbl2Body {
        head: (),
        records: vec![RAcquirementCCustomSkillData {
            id: 5,
            msg_name_index: 1,
            icon_id: 4,
            lv_array: List(vec![
                RAcquirementCSkillLevelData {
                    msg_exp_index: 0,
                    need_lv: 3,
                    need_jp: 100,
                },
                RAcquirementCSkillLevelData {
                    msg_exp_index: 1,
                    need_lv: 12,
                    need_jp: 450,
                },
            ]),
        }],
    })
    .write(Layout::Pc)
    .expect("csd");
    c.archive(
        "npc/n0007.arc",
        &[
            ArchiveEntry {
                path: "ui\\00_message\\npc\\base\\n0007",
                class: "rGUIMessage",
                bytes: gmd(
                    &["Welcome, Arisen!", "Farewell for now."],
                    &[("MSG_GREET", 0), ("MSG_FAREWELL", 1)],
                ),
            },
            ArchiveEntry {
                path: "npc\\n0007",
                class: "rAIFSM",
                bytes: crate::event_convo_ui::build_complex_fsm(),
            },
        ],
    )
    .archive(
        "skill/custom_skill_data_01.arc",
        &[
            ArchiveEntry {
                path: "ui\\00_param\\skill_ability\\costom_skill_data_01",
                class: "rAcquirement-rCustomSkillData",
                bytes: csd_multi,
            },
            ArchiveEntry {
                path: "ui\\00_message\\skill\\custom_skill_info_01",
                class: "rGUIMessage",
                bytes: gmd(
                    &["Dash slash Lv1.", "Dash slash Lv2 with wider cleave."],
                    &[],
                ),
            },
        ],
    )
    .archive(
        "ui/uGUISkill.arc",
        &[ArchiveEntry {
            path: "ui\\00_common\\skill\\skill_0004_ID",
            class: "rTexture",
            bytes: texture(),
        }],
    )
}

fn add_shop_30(c: SyntheticClient) -> SyntheticClient {
    let goods: Vec<CShopGoods> = (0..30)
        .map(|i| CShopGoods {
            category: u8::try_from(i % 3).expect("cat"),
            id: 100 + u32::try_from(i % 3).expect("id"),
            price: 100 + u64::try_from(i).expect("p") * 10,
            gold_type: u8::try_from(i % 2).expect("gt"),
            sale_type: 0,
            requied_favorite: 0,
            start_date_year: 0,
            start_date_month: 0,
            start_date_day: 0,
            end_date_year: 0,
            end_date_month: 0,
            end_date_day: 0,
            stock_num: 2,
            max_stock_num: 5,
            replenish_rate: 0,
            replenish_type: 0,
            in_game_days: 0,
            real_date_year: 0,
            real_date_month: 0,
            real_date_day: 0,
        })
        .collect();
    let spg30 = ShopGoods::V259(Tbl2Body {
        head: ShopGoodsHead { dmy: 0 },
        records: goods,
    })
    .write(Layout::Pc)
    .expect("spg30");
    c.archive(
        "sg300001.arc",
        &[ArchiveEntry {
            path: "etc\\goods_030",
            class: "rShopGoods",
            bytes: spg30,
        }],
    )
    .archive(
        "ui/00_common/Item/ii000001.arc",
        &[ArchiveEntry {
            path: "ui\\00_common\\Item\\icon_item000001_ID",
            class: "rTexture",
            bytes: texture(),
        }],
    )
}

fn add_awards_and_tut(c: SyntheticClient) -> SyntheticClient {
    let tdm = ddon_client::framed::TutorialDialogMessage::V2(Box::new(
        ddon_client::framed::TutorialDialogMessageV2 {
            title_gmd_idx: 5,
            category_gmd_idx: 0,
            page_info: List(vec![
                ddon_client::framed::RTutorialDialogMessageCDialogPage {
                    text_gmd_idx: 0,
                    image_id: 1,
                },
                ddon_client::framed::RTutorialDialogMessageCDialogPage {
                    text_gmd_idx: 1,
                    image_id: 0,
                },
            ]),
        },
    ))
    .write(Layout::Pc)
    .expect("tdm");
    c.archive(
        "ui/uGUIAchievement.arc",
        &[
            ArchiveEntry {
                path: "ui\\00_message\\achievement\\achievement_info",
                class: "rGUIMessage",
                bytes: gmd(&["Take your very first step in Lestania."], &[]),
            },
            ArchiveEntry {
                path: "ui\\00_message\\achievement\\achievement_category",
                class: "rGUIMessage",
                bytes: gmd(&["General", "Adventure"], &[]),
            },
        ],
    )
    .archive(
        "ui/uGUIMenuTutorial.arc",
        &[ArchiveEntry {
            path: "ui\\00_message\\tutorial_guide\\tutorial_guide_category",
            class: "rGUIMessage",
            bytes: gmd(&["Crafting & Gear"], &[]),
        }],
    )
    .archive(
        "ui/02_tutorial/image/tu000001_ID.arc",
        &[ArchiveEntry {
            path: "ui\\02_tutorial\\image\\tu000001_ID",
            class: "rTexture",
            bytes: texture(),
        }],
    )
    .archive(
        "tguide/tutorial_guide_97.arc",
        &[
            ArchiveEntry {
                path: "ui\\00_param\\tutorial_guide\\tutorial_guide_97",
                class: "rTutorialDialogMessage",
                bytes: tdm,
            },
            ArchiveEntry {
                path: "ui\\00_message\\tutorial_guide\\steps\\tutorial_guide_step97",
                class: "rGUIMessage",
                bytes: gmd(
                    &["Open the crafting bench.", "Select materials to craft."],
                    &[],
                ),
            },
        ],
    )
}

fn add_quest(c: SyntheticClient) -> SyntheticClient {
    let qtd = QuestText::V2(Texts {
        texts: vec![
            TextData {
                kind: 2,
                msg_gmd_idx: 1,
            },
            TextData {
                kind: 6,
                msg_gmd_idx: 2,
            },
        ],
    })
    .write(Layout::Pc)
    .expect("qtd");
    let qsq = QuestSequenceList::V256(Tbl2Body {
        head: (),
        records: vec![CQuestSequence {
            qst_id: 1,
            seq_no: 10,
        }],
    })
    .write(Layout::Pc)
    .expect("qsq");
    c.archive(
        "game_common/quest/QuestSequence.arc",
        &[ArchiveEntry {
            path: "quest\\QuestSequence",
            class: "rQuestSequenceList",
            bytes: qsq,
        }],
    )
    .archive(
        "quest/q00000001.arc",
        &[
            ArchiveEntry {
                path: &format!("quest\\00000001\\q00000001_st{STAGE:04}"),
                class: "rQuestList",
                bytes: vec![0; 8],
            },
            ArchiveEntry {
                path: "ui\\00_message\\quest_info\\q00000001_00",
                class: "rGUIMessage",
                bytes: gmd(
                    &[
                        "First Patrol",
                        "Defeat goblins near White Dragon Temple.",
                        "500 Gold",
                    ],
                    &[],
                ),
            },
            ArchiveEntry {
                path: "ui\\00_param\\quest_text\\q00000001_00",
                class: "rQuestTextData",
                bytes: qtd,
            },
        ],
    )
}

fn rich_panels_client() -> SyntheticClient {
    let mut c = domains_client();
    c = add_dialog_and_skills(c);
    c = add_shop_30(c);
    c = add_awards_and_tut(c);
    c = add_map_m00(c);
    add_quest(c)
}

#[test]
fn data_loaders_resolve_dialog_jobs_and_areas() {
    let client = rich_panels_client();
    let (records, tree) = records_of(&client);
    let cat = objects::catalogue(&records, &tree);

    let dlg = cat
        .objects
        .iter()
        .find(|o| o.kind == Kind::Dialog && o.id == "n0007")
        .expect("dialog n0007");
    let dlg_detail = data::load_dialog(&records, &tree, dlg);
    assert_eq!(dlg_detail.messages.len(), 2);
    assert_eq!(dlg_detail.messages[1].key, "MSG_FAREWELL");
    assert_eq!(dlg_detail.graphs.len(), 1);

    let cs = cat
        .objects
        .iter()
        .find(|o| o.kind == Kind::JobSkill && o.id == "csd:01:5")
        .expect("custom skill");
    let loaded = data::load_job_skill(&records, &tree, cs).expect("load cs");
    assert!(matches!(loaded, data::JobSkillDetail::CustomSkill { .. }));
    if let data::JobSkillDetail::CustomSkill { skill, .. } = loaded {
        assert_eq!(skill.levels.len(), 2);
        assert!(skill.icon.is_some());
        assert!(skill.levels[1].description.contains("wider cleave"));
    }

    let warp = cat
        .objects
        .iter()
        .find(|o| o.kind == Kind::Area && o.id == "warp:warpLocationList:50")
        .expect("warp");
    let warp_detail = data_areas::load_area_warp(&records, &tree, Some(&cat), warp).expect("warp");
    assert_eq!(warp_detail.map_id.as_deref(), Some("m00"));
    assert_eq!(warp_detail.map_pos_x, Some(512.0));
    assert_eq!(warp_detail.map_pos_y, Some(256.0));
}

#[test]
fn data_loaders_resolve_shops_awards_and_quests() {
    let client = rich_panels_client();
    let (records, tree) = records_of(&client);
    let cat = objects::catalogue(&records, &tree);

    let shop = cat
        .objects
        .iter()
        .find(|o| o.kind == Kind::ShopCraft && o.id == "shop:goods_030")
        .expect("shop 30");
    let loaded_shop = data_more::load_shop_craft(&records, &tree, Some(&cat), shop).expect("shop");
    assert!(matches!(
        loaded_shop,
        data_more::ShopCraftDetail::Shop { .. }
    ));
    if let data_more::ShopCraftDetail::Shop { rows, .. } = loaded_shop {
        assert_eq!(rows.len(), 30);
    }

    let acv = cat
        .objects
        .iter()
        .find(|o| o.kind == Kind::Achievement && o.id == "acv:3")
        .expect("acv");
    let loaded_acv = data_more::load_award(&records, &tree, acv).expect("acv");
    assert!(matches!(
        loaded_acv,
        data_more::AwardDetail::Achievement { .. }
    ));
    if let data_more::AwardDetail::Achievement {
        description,
        category_name,
        ..
    } = loaded_acv
    {
        assert_eq!(category_name, "Adventure");
        assert!(description.contains("Lestania"));
    }

    let tut = cat
        .objects
        .iter()
        .find(|o| o.kind == Kind::Achievement && o.id == "tut:tutorial_guide_97")
        .expect("tut");
    let loaded_tut = data_more::load_award(&records, &tree, tut).expect("tut");
    assert!(matches!(
        loaded_tut,
        data_more::AwardDetail::Tutorial { .. }
    ));
    if let data_more::AwardDetail::Tutorial {
        category, pages, ..
    } = loaded_tut
    {
        assert_eq!(category, "Crafting & Gear");
        assert_eq!(pages.len(), 2);
        assert!(pages[0].image.is_some());
    }

    let quest = cat
        .objects
        .iter()
        .find(|o| o.kind == Kind::Quest && o.id == "00000001")
        .expect("quest");
    let q_detail = data_quest::load_quest(&records, &tree, quest);
    assert_eq!(q_detail.sequences, vec![10]);
    assert!(
        q_detail
            .text_entries
            .iter()
            .any(|e| e.kind_label == "Purpose" && e.text.contains("goblins"))
    );
}

#[test]
fn window_drives_all_six_rich_object_panels() {
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("cipher");
    explorer.state.open(client_of(
        Arc::new(rich_panels_client().source()),
        VersionList::Absent,
        None,
    ));
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1280.0, 900.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, explorer: &mut Explorer| explorer.ui(ui), explorer);
    harness.run_steps(8);
    harness.get_by_role_and_label(Role::Tab, "Objects").click();
    harness.run_steps(6);

    drive_dialog_and_jobs(&mut harness);
    drive_area_and_shop(&mut harness);
    drive_awards_and_quest(&mut harness);
    assert!(
        harness
            .state()
            .dock()
            .find_tab(&Pane::ObjectDetails)
            .is_some()
    );
}

fn drive_dialog_and_jobs(harness: &mut Harness<'_, Explorer>) {
    harness.get_by_label_contains("Dialogs ").click();
    harness.run_steps(4);
    harness.get_by_label_contains("n0007").click();
    harness.run_steps(6);
    assert!(harness.query_by_label("Welcome, Arisen!").is_some());
    type_into(harness, "Search dialogue", "Farewell");
    harness.run_steps(4);
    assert!(harness.query_by_label("Welcome, Arisen!").is_none());
    assert!(harness.query_by_label("Farewell for now.").is_some());
    harness.get_by_label("Open Conversation Graph").click();
    harness.run_steps(6);
    assert!(harness.state().state.selected.is_some());

    harness.get_by_label_contains("Jobs & Skills ").click();
    harness.run_steps(4);
    harness.get_by_label_contains("job:01").click();
    harness.run_steps(6);
    harness
        .get_all_by_label("Burst Strike")
        .last()
        .expect("Burst Strike button")
        .click();
    harness.run_steps(6);
    assert!(harness.query_by_label("Dash slash Lv1.").is_some());
    harness.get_by_label("Lv 2").click();
    harness.run_steps(4);
    assert!(
        harness
            .query_by_label("Dash slash Lv2 with wider cleave.")
            .is_some()
    );
}

fn drive_area_and_shop(harness: &mut Harness<'_, Explorer>) {
    harness.get_by_label_contains("Areas & Warps ").click();
    harness.run_steps(4);
    harness
        .get_by_label_contains("warp:warpLocationList:50")
        .click();
    harness.run_steps(8);
    assert!(
        harness
            .state()
            .state
            .game
            .map
            .as_ref()
            .and_then(|m| m.focus_pin.as_ref())
            .is_some()
    );
    harness.get_by_label("Show on 2D Map").click();
    harness.run_steps(6);
    assert_eq!(harness.state().state.game.flat, Flat::Map);
    harness.get_by_role_and_label(Role::Tab, "Details").click();
    harness.run_steps(4);
    harness.get_by_label("Open in 3D Stage").click();
    harness.run_steps(6);
    assert_eq!(harness.state().state.game.kind(), Kind::Stage);

    harness.get_by_label_contains("Shops & Craft ").click();
    harness.run_steps(4);
    harness.get_by_label_contains("shop:goods_030").click();
    harness.run_steps(6);
    assert!(harness.query_by_label("Showing 30 of 30 goods").is_some());
    harness.get_by_label_contains("Weapon (10)").click();
    harness.run_steps(4);
    assert!(harness.query_by_label("Showing 10 of 30 goods").is_some());
}

fn drive_awards_and_quest(harness: &mut Harness<'_, Explorer>) {
    harness.get_by_label_contains("Awards & Guides ").click();
    harness.run_steps(4);
    harness.get_by_label_contains("acv:3").click();
    harness.run_steps(6);
    assert!(
        harness
            .query_by_label("Take your very first step in Lestania.")
            .is_some()
    );
    harness
        .get_by_label_contains("tut:tutorial_guide_97")
        .click();
    harness.run_steps(6);
    assert!(harness.query_by_label("Page 1 / 2").is_some());
    harness.get_by_label("Next").click();
    harness.run_steps(4);
    assert!(harness.query_by_label("Page 2 / 2").is_some());
    assert!(
        harness
            .query_by_label("Select materials to craft.")
            .is_some()
    );

    harness.get_by_label_contains("Quests ").click();
    harness.run_steps(4);
    harness.get_by_label_contains("00000001").click();
    harness.run_steps(6);
    assert!(
        harness
            .query_all_by_label("Defeat goblins near White Dragon Temple.")
            .next()
            .is_some()
    );
}
