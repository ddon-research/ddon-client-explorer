//! Black-box unit tests for derived inline enrichment rules: 1-based levels, 0-based
//! indices, category2 unpacking, stage_id, DTI names, NpcFunctionIdType/NpcFunctionType,
//! SetInfoOmCtrl controls_key_door_mechanism, rTexture pitch_or_linear_size,
//! rReplaceWardGmdList/rArchiveListArray path_crc/type_name, and rMagicCommandWord decoding.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::archive_list::{
    ArchiveList, ArchiveListArray, ArchiveListNode, ArchiveListTag, ListBlock,
};
use ddon_client::core::{RelOffset, Resource};
use ddon_client::dti::{ResPathId, type_id_of_class};
use ddon_client::enrich::{DerivedValue, Enricher, STAGE_NAMES};
use ddon_client::gui_message::{GuiMessage, Index, Package};
use ddon_client::item_list::{ItemList, ItemParam, Items, ProtectorParam};
use ddon_client::npc_ledger_list::{
    Institution, InstitutionOpenData, Item as NpcItem, Ledger, NpcLedgerList,
};
use ddon_client::om_param::{OmParam, OmParamTable, Table as OmTable};
use ddon_client::scheduler::{MetaText, Name as TrackName, Schedule, Scheduler, Track};
use ddon_client::stage_layout::set_info::{LinkParam, Om, OmCtrl};
use ddon_client::stage_layout::{Info, SetInfo, SetInfos, StageLayout};
use ddon_client::stage_list::{Info as StageInfo, StageList, Stages};
use ddon_client::tbl2::types::{Array, Bool, F32, List};
use ddon_client::tbl2::{
    CCraftElementExpData, CCraftUpGradeExpData, CEmBaseInfoSv, CMagicCommandWord, CPlayerExpTable,
    CReplaceWardGmdList, CraftElementExp, CraftUpGradeExp, EmBaseInfoSv, MagicCommandWord,
    PlayerExpTable, ReplaceWardGmdList, Tbl2Body,
};
use ddon_client::texture::{Header as TexHeader, Image as TexImage, Texture};
use ddon_client::{Layout, Text};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

struct OrderedMap<'a>(&'a [(&'a str, Value)]);

impl Serialize for OrderedMap<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (key, value) in self.0 {
            map.serialize_entry(key, value)?;
        }
        map.end()
    }
}

fn keyed_gmd(texts: &[&str], keys: &[(&str, u32)]) -> Vec<u8> {
    GuiMessage::V10302(Package {
        language_id: 1,
        update_time: 0,
        package_name: Text::from("names"),
        indices: keys
            .iter()
            .map(|&(name, index)| Index {
                index,
                same_hash_different_name: None,
                hash_a: None,
                hash_b: None,
                name: Text::from(name),
                link: None,
            })
            .collect(),
        hash_table: None,
        messages: texts.iter().copied().map(Text::from).collect(),
    })
    .write(Layout::Pc)
    .expect("writes gmd")
}

fn base_item(
    item_id: u32,
    category: u8,
    category2: u32,
    protector: Option<ProtectorParam>,
) -> ItemParam {
    ItemParam {
        item_id,
        name_id: 10,
        category2,
        price: 0,
        sort_no: 0,
        name_sort_no: 0,
        attack_status: 0,
        is_use_job: 0,
        flag: 0,
        icon_no: 0,
        is_use_lv: 0,
        category,
        stack_max: 1,
        rank: 0,
        grade: 0,
        icon_col_no: 0,
        params: List(vec![]),
        vs_enemy: List(vec![]),
        weapon: None,
        protector,
    }
}

#[test]
fn exp_tables_and_enemy_base_derive_indices() {
    let enricher = Enricher::new(|_: &str| None, None);

    let player = PlayerExpTable::V2(Tbl2Body {
        head: (),
        records: vec![
            CPlayerExpTable {
                need_exp: 0,
                gain_job_point: 0,
            },
            CPlayerExpTable {
                need_exp: 300,
                gain_job_point: 200,
            },
        ],
    });
    let res = enricher.enrich("rPlayerExpTable", &player, "data");
    assert_eq!(
        res.named["data.V2.records[0].need_exp#level"].derived,
        Some(DerivedValue::Int(1))
    );
    assert_eq!(
        res.named["data.V2.records[1].need_exp#level"].derived,
        Some(DerivedValue::Int(2))
    );

    let elem = CraftElementExp::V1(Tbl2Body {
        head: (),
        records: vec![CCraftElementExpData {
            exp: 30,
            price: 100,
        }],
    });
    let res = enricher.enrich("rCraftElementExp", &elem, "data");
    assert_eq!(
        res.named["data.V1.records[0].exp#level"].derived,
        Some(DerivedValue::Int(1))
    );

    let upgrade = CraftUpGradeExp::V1(Tbl2Body {
        head: (),
        records: vec![CCraftUpGradeExpData { exp_max: 350 }],
    });
    let res = enricher.enrich("rCraftUpGradeExp", &upgrade, "data");
    assert_eq!(
        res.named["data.V1.records[0].exp_max#level"].derived,
        Some(DerivedValue::Int(1))
    );

    let enemy = EmBaseInfoSv::V8(Tbl2Body {
        head: (),
        records: vec![
            CEmBaseInfoSv {
                enemy_id: 100,
                em_category: 0,
            },
            CEmBaseInfoSv {
                enemy_id: 200,
                em_category: 0,
            },
        ],
    });
    let res = enricher.enrich("rEmBaseInfoSv", &enemy, "data");
    assert_eq!(
        res.named["data.V8.records[0].enemy_id#enemy_no"].derived,
        Some(DerivedValue::Int(0))
    );
    assert_eq!(
        res.named["data.V8.records[1].enemy_id#enemy_no"].derived,
        Some(DerivedValue::Int(1))
    );
}

#[test]
fn item_list_derives_item_index_and_unpacked_category2() {
    let enricher = Enricher::new(|_: &str| None, None);
    let protector = ProtectorParam {
        model_tag_id: 0,
        power_rev: 0,
        chance: 0,
        defense: 0,
        magic_defense: 0,
        durability: 0,
        attack: 0,
        magic_attack: 0,
        weight: 0,
        max_hp_rev: 0,
        max_st_rev: 0,
        color_no: 0,
        sex: 0,
        model_parts: 0,
        ele_slot: 0,
        equip_params: vec![],
    };
    let list = ItemList::V58(Items {
        items: vec![
            base_item(1, 3, (0x0002 << 16) | 0x000a, Some(protector)),
            base_item(2, 2, 1, None),
        ],
    });
    let res = enricher.enrich("rItemList", &list, "data");
    assert_eq!(
        res.named["data.V58.items[0].item_id#item_index"].derived,
        Some(DerivedValue::Int(0))
    );
    assert_eq!(
        res.named["data.V58.items[0].category2#category2_name"].derived,
        Some(DerivedValue::Text("EQUIP_CATEGORY_JEWELRY".to_owned()))
    );
    assert_eq!(
        res.named["data.V58.items[0].category2#sub_category_name"].derived,
        Some(DerivedValue::Text(
            "EQUIP_SUB_CATEGORY_JEWELRY_RING".to_owned()
        ))
    );
    assert_eq!(
        res.named["data.V58.items[1].item_id#item_index"].derived,
        Some(DerivedValue::Int(1))
    );
    assert_eq!(
        res.named["data.V58.items[1].category2#category2_name"].derived,
        Some(DerivedValue::Text("MATERIAL_CATEGORY_METAL".to_owned()))
    );
    assert_eq!(
        res.named["data.V58.items[1].category2#sub_category_name"].derived,
        Some(DerivedValue::Text("EQUIP_SUB_CATEGORY_NONE".to_owned()))
    );
}

#[test]
fn stage_list_and_om_param_derive_fields() {
    let files = BTreeMap::from([(
        STAGE_NAMES.to_owned(),
        keyed_gmd(&["", "Lestania"], &[("STAGE_NAME_42", 1)]),
    )]);
    let enricher = Enricher::new(|p: &str| files.get(p).cloned(), None);

    let stages = StageList::V34(Stages {
        stages: List(vec![StageInfo {
            stage_no: 200,
            stage_type: 1,
            recommend_level: 1,
            message_id: 1,
            version: 0,
        }]),
    });
    let res = enricher.enrich("rStageList", &stages, "data");
    assert_eq!(
        res.named["data.V34.stages[0].stage_no#stage_id"].derived,
        Some(DerivedValue::Int(42))
    );

    let r_texture_id = type_id_of_class("rTexture").expect("rTexture dti");
    let om = OmParamTable::V56(OmTable {
        records: List(vec![OmParam {
            om_id: 1,
            model: ResPathId(0),
            obj_collision: ResPathId(0),
            motion_list: ResPathId(0),
            sound_motion_se: ResPathId(0),
            unit_dti_id: r_texture_id,
            use_component: 0,
            om_set_type: 0,
            effect_provider: ResPathId(0),
            sound_request: ResPathId(0),
            req_se_flag: 0,
            fx_se_index: Array::default(),
            swing_model: ResPathId(0),
            soft_body: ResPathId(0),
            rigid_body: ResPathId(0),
            br_rigid_body: ResPathId(0),
            br_model: ResPathId(0),
            br_soft_body: ResPathId(0),
            caught: ResPathId(0),
            zone: ResPathId(0),
            om_zone: ResPathId(0),
            joint_info: ResPathId(0),
            detail_behavior: 0,
            map_icon: 0,
            kill_length: F32(0.0),
            use_night_color: Bool(false),
            night_color: Array::default(),
            rigid_time: F32(0.0),
            rigid_force: F32(0.0),
            rigid_ofs_y: F32(0.0),
            rigid_velocity: F32(0.0),
            rigid_world_ofs_y: F32(0.0),
            rigid_1_frame: F32(0.0),
            off_se_length: F32(0.0),
            key_ofs: Array::default(),
            nav: Bool(false),
            nav_obb_pos: Array::default(),
            nav_obb_extent: Array::default(),
            atk: Bool(false),
            shot_group: 0,
            wep_type: 0,
            throw_velocity: F32(0.0),
            throw_vector_y: F32(0.0),
            arc_tag_id: 0,
            target_jnt_no: 0,
            target_ofs: Array::default(),
            colli_off_frame: 0,
            blink_type: 0,
            collision: Array::default(),
            version: 0,
        }]),
    });
    let res = enricher.enrich("rOmParam", &om, "data");
    assert_eq!(
        res.named["data.V56.records[0].unit_dti_id#unit_type_name"].derived,
        Some(DerivedValue::Text("rTexture".to_owned()))
    );
}

#[test]
fn scheduler_and_npc_ledger_derive_fields() {
    let enricher = Enricher::new(|_: &str| None, None);
    let r_texture_id = type_id_of_class("rTexture").expect("rTexture dti");

    let sdl = Scheduler::V22(Schedule {
        crc: 0,
        frame_max: 60,
        floor_frame: false,
        reserved: 0,
        base_track: 0,
        meta_data: RelOffset(Some(0)),
        tracks: vec![Track {
            track_type: 2,
            prop_type: 0,
            key_num: Some(0),
            parent_index: 0,
            name: TrackName::Meta(MetaText {
                at: Some(0),
                text: Text::from("root"),
            }),
            prop_index: r_texture_id,
            unit_group: 0,
            key_frame: RelOffset(None),
            key_value: RelOffset(None),
            keys: vec![],
        }],
    });
    let res = enricher.enrich("rScheduler", &sdl, "data");
    assert_eq!(
        res.named["data.V22.tracks[0].prop_index#resource_name"].derived,
        Some(DerivedValue::Text("rTexture".to_owned()))
    );

    let nll = NpcLedgerList::V6(Ledger {
        items: List(vec![NpcItem {
            npc_id: 1,
            sex: 1,
            name_id: 0,
            class_name_id: 0,
            job_id: 0,
            finger: 0,
            voice_type: 0,
            unit_type: 1,
            unit_type_param: 0,
            institutions: List(vec![Institution {
                institution_id: 7,
                institution_param: 0,
                open_list: List(vec![InstitutionOpenData {
                    kind: 1,
                    flag_no: 0,
                }]),
            }]),
        }]),
    });
    let res = enricher.enrich("rNpcLedgerList", &nll, "data");
    assert_eq!(
        res.named["data.V6.items[0].institutions[0].institution_id#function_id_type"].derived,
        Some(DerivedValue::Text("FUNC_ID_INN".to_owned()))
    );
    assert_eq!(
        res.named["data.V6.items[0].institutions[0].open_list[0].kind"].name,
        Text::from("INST_TYPE_OPEN")
    );
}

#[test]
fn layout_om_ctrl_and_quest_om_ctrl_derive_controls_key_door_mechanism() {
    let enricher = Enricher::new(|_: &str| None, None);
    let ctrl_with_om = OmCtrl {
        key_item_no: 0,
        is_quest: Bool(false),
        quest_id: 0,
        link_params: [
            LinkParam {
                kind: 3,
                ..LinkParam::default()
            },
            LinkParam::default(),
            LinkParam::default(),
            LinkParam::default(),
        ],
        add_group_no: 0,
        add_sub_group_no: 0,
        om: Om::default(),
    };
    let lot = StageLayout::V117(SetInfos {
        need_nums: [0; 22],
        records: vec![
            SetInfo {
                id: 1,
                info: Info::OmCtrl(ctrl_with_om),
            },
            SetInfo {
                id: 2,
                info: Info::OmCtrl(OmCtrl::default()),
            },
        ],
    });
    let res = enricher.enrich("rLayout", &lot, "data");
    assert_eq!(
        res.named["data.V117.records[0].info.OmCtrl.link_params#controls_key_door_mechanism"]
            .derived,
        Some(DerivedValue::Bool(true))
    );
    assert_eq!(
        res.named["data.V117.records[1].info.OmCtrl.link_params#controls_key_door_mechanism"]
            .derived,
        Some(DerivedValue::Bool(false))
    );

    let qst_doc = OrderedMap(&[(
        "ctrl",
        json!({
            "$class": "cSetInfoOmCtrl",
            "mLinkParam": [
                { "$class": "cSetInfoOmCtrl::cLinkParam", "mKind": 3 },
                { "$class": "cSetInfoOmCtrl::cLinkParam", "mKind": 0 }
            ]
        }),
    )]);
    let enriched = enricher.enrich("rQuestList", &qst_doc, "data");
    assert_eq!(
        enriched.named["data.ctrl.mLinkParam#controls_key_door_mechanism"].derived,
        Some(DerivedValue::Bool(true))
    );
}

#[test]
fn texture_and_magic_word_derive_fields() {
    let enricher = Enricher::new(|_: &str| None, None);

    let tex = Texture::V209d(TexImage {
        header: TexHeader {
            attr: 0,
            prebias: 0,
            kind: 2,
            level_count: 2,
            width: 8,
            height: 8,
            array_count: 1,
            format: 24,
            depth: 1,
            auto_resize: false,
            render_target: false,
            use_vtf: false,
        },
        sh_factor: None,
        subresources: vec![vec![0u8; 64], vec![0u8; 16]],
    });
    let res = enricher.enrich("rTexture", &tex, "data");
    assert_eq!(
        res.named["data.V209d.header.depth#pitch_or_linear_size"].derived,
        Some(DerivedValue::Int(64))
    );

    let mut word = [0i32; 32];
    for (idx, ch) in b"FIRE".iter().enumerate() {
        word[idx] = i32::from(ch - b'A' + 1);
    }
    let mcw = MagicCommandWord::V1(Tbl2Body {
        head: (),
        records: vec![CMagicCommandWord { word: Array(word) }],
    });
    let res = enricher.enrich("rMagicCommandWord", &mcw, "data");
    assert_eq!(
        res.named["data.V1.records[0].word#word_name"].derived,
        Some(DerivedValue::Text("FIRE".to_owned()))
    );
}

#[test]
fn replace_ward_and_archive_list_derive_crc_and_type() {
    let enricher = Enricher::new(|_: &str| None, None);
    let gmd_type = type_id_of_class("rGUIMessage").expect("rGUIMessage");
    let res_id = ResPathId::of(gmd_type, b"ui\\test");
    let rep = ReplaceWardGmdList::V1(Tbl2Body {
        head: (),
        records: vec![CReplaceWardGmdList {
            gmd_res_path: res_id.0,
        }],
    });
    let res = enricher.enrich("rReplaceWardGmdList", &rep, "data");
    assert_eq!(
        res.named["data.V1.records[0].gmd_res_path#path_crc"].derived,
        Some(DerivedValue::Int(u64::from(res_id.path_crc())))
    );
    assert_eq!(
        res.named["data.V1.records[0].gmd_res_path#type_"].derived,
        Some(DerivedValue::Int(u64::from(res_id.type_id())))
    );
    assert_eq!(
        res.named["data.V1.records[0].gmd_res_path#type_name"].derived,
        Some(DerivedValue::Text("rGUIMessage".to_owned()))
    );

    let tex_type = type_id_of_class("rTexture").expect("rTexture");
    let tex_res_id = ResPathId::of(tex_type, b"tex\\a");
    let ala = ArchiveListArray::V11(ArchiveList {
        magic_no: 0,
        conv_hash: 0,
        target_tag_no: 0,
        tags: vec![ArchiveListTag {
            arc_path: RelOffset(Some(0)),
            tag_id: 1,
            group: 0,
            kind: 0,
            node_num: 1,
            node_array: RelOffset(Some(6)),
        }],
        data: vec![
            ListBlock::Path(Text::from("a.arc")),
            ListBlock::Nodes(vec![ArchiveListNode {
                search_id: 1,
                tag_id: 1,
                res_id: tex_res_id.0,
                dbg_res_data: 0,
            }]),
        ],
    });
    let res = enricher.enrich("rArchiveListArray", &ala, "data");
    assert_eq!(
        res.named["data.V11.data[1].Nodes[0].res_id#path_crc"].derived,
        Some(DerivedValue::Int(u64::from(tex_res_id.path_crc())))
    );
    assert_eq!(
        res.named["data.V11.data[1].Nodes[0].res_id#type_name"].derived,
        Some(DerivedValue::Text("rTexture".to_owned()))
    );
}
