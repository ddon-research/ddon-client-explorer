//! Synthetic client fixture covering all 7 high-level game domains.

use ddon_client::ability_list::{Abilities, AbilityData, AbilityList, AbilityParam, ParamData};
use ddon_client::core::{Resource, Rest};
use ddon_client::field_area::{FieldAreaInfo, FieldAreaList, FieldAreas};
use ddon_client::framed::{
    AreaInfo, AreaInfoStage, AreaInfoStageV2, AreaInfoV2, LandInfo, LandInfoV2, RAreaInfoCAreaInfo,
    RAreaInfoStageCAreaInfoStage, RLandInfoCLandInfo, RLandInfoCLandInfoCLandAreaInfo,
    RTutorialDialogMessageCDialogPage, TutorialDialogMessage, TutorialDialogMessageV2,
};
use ddon_client::gui_message::{GuiMessage, Index, Package};
use ddon_client::item_list::{
    ITEM_CATEGORY_EQUIP, ItemList, ItemParam, Items, ProtectorParam, WeaponParam,
};
use ddon_client::map::spot::{MapSpotStageList, SpotStage, SpotStages};
use ddon_client::model::{ModelFile, vertex::Format};
use ddon_client::shader::{CBUFFER, Shader};
use ddon_client::tbl2::types::{F32, List};
use ddon_client::tbl2::{
    Achievement, AcquirementAbilityData, AcquirementCustomSkillData, AcquirementNormalSkillData,
    CAchievementData, CCraftCapPassData, CCraftElementExpData, CCraftQualityData,
    CCraftSkillCostData, CCraftSkillSpdData, CCraftUpGradeExpData, CJobMasterCtrl, CShopGoods,
    CWarpLocation, CWeaponResTable, CraftCapPass, CraftElementExp, CraftQuality, CraftSkillCost,
    CraftSkillSpd, CraftUpGradeExp, JobMasterCtrl, RAcquirementCAbilityData,
    RAcquirementCCustomSkillData, RAcquirementCNormalSkillData, RAcquirementCSkillLevelData,
    ShopGoods, ShopGoodsHead, Tbl2Body, WarpLocation, WeaponResTable,
};
use ddon_client::xfs::{TblMenuComm, XfsFile};
use ddon_client::{Layout, Text};
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_client_test::fixture::model::{effect, element, extra, model};
use ddon_client_test::fixture::stage::{STAGE, STAGE_NAME};

macro_rules! rec {
    ($t:ident; $($f:ident = $v:expr),* $(,)?) => {
        $t { $($f: $v),* }
    };
}

fn entry<'a>(path: &'a str, class: &'a str, bytes: Vec<u8>) -> ArchiveEntry<'a> {
    ArchiveEntry { path, class, bytes }
}

fn gmd(lines: &[&str], keys: &[(&str, u32)]) -> Vec<u8> {
    let pkg = Package {
        language_id: 0,
        update_time: 0,
        package_name: Text::from("Test"),
        hash_table: None,
        indices: keys
            .iter()
            .map(|(name, index)| Index {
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

fn res_id(class: &str, path: &[u8]) -> u64 {
    let tid = ddon_client::dti::type_id_of_class(class).expect("DTI");
    ddon_client::dti::ResPathId::of(tid, path).0
}

fn wave_file(channels: u16, samples: &[i16]) -> Vec<u8> {
    let mut format = Vec::new();
    for half in [1u16, channels] {
        format.extend(half.to_le_bytes());
    }
    for word in [8_000u32, 16_000 * u32::from(channels)] {
        format.extend(word.to_le_bytes());
    }
    for half in [2 * channels, 16] {
        format.extend(half.to_le_bytes());
    }
    let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    let mut body = b"WAVE".to_vec();
    for (id, chunk) in [(*b"fmt ", format), (*b"data", data)] {
        body.extend(id);
        body.extend(u32::try_from(chunk.len()).expect("len").to_le_bytes());
        body.extend(chunk);
    }
    let mut out = b"RIFF".to_vec();
    out.extend(u32::try_from(body.len()).expect("len").to_le_bytes());
    out.extend(body);
    out
}

fn sample_model() -> (Vec<u8>, Vec<u8>) {
    let ex = extra(vec![element("TexCoord", 0, Format::F32, 2, 12)], &[0; 8]);
    let mut eff = effect(&ex);
    if let Some(Some(obj)) = eff.objects.get_mut(2) {
        obj.kind = CBUFFER;
    }
    let mfx = Shader::V33(eff).write(Layout::Pc).expect("mfx");
    let mdl = ModelFile::V210(model(&ex, 2))
        .write(Layout::Pc)
        .expect("mdl");
    (mfx, mdl)
}

fn equip_tables() -> (Vec<u8>, Vec<u8>) {
    let weapon = Some(rec!(WeaponParam;
        model_tag_id = 88, power_rev = 0, chance = 0, defense = 0, magic_defense = 0,
        durability = 100, wep_category = 1, attack = 120, magic_attack = 0,
        shield_stagger = 10, weight = 12, max_hp_rev = 0, max_st_rev = 0,
        color_no = 0, sex = 0, model_parts = 0, ele_slot = 0, physical_type = 0,
        element_type = 0, equip_params = vec![],
    ));
    let armor = Some(rec!(ProtectorParam;
        model_tag_id = 77, power_rev = 0, chance = 0, defense = 45, magic_defense = 20,
        durability = 100, attack = 0, magic_attack = 0, weight = 8, max_hp_rev = 0,
        max_st_rev = 0, color_no = 1, sex = 0, model_parts = 1, ele_slot = 0,
        equip_params = vec![],
    ));
    let items = vec![
        rec!(ItemParam;
            item_id = 100, name_id = 1, category2 = 1, price = 500, sort_no = 1,
            name_sort_no = 1, attack_status = 0, is_use_job = 1, flag = 0, icon_no = 1,
            is_use_lv = 5, category = ITEM_CATEGORY_EQUIP, stack_max = 1, rank = 1,
            grade = 0, icon_col_no = 0, params = List(vec![]), vs_enemy = List(vec![]),
            weapon = weapon, protector = None,
        ),
        rec!(ItemParam;
            item_id = 101, name_id = 2, category2 = 4, price = 400, sort_no = 2,
            name_sort_no = 2, attack_status = 0, is_use_job = 1, flag = 0, icon_no = 2,
            is_use_lv = 4, category = ITEM_CATEGORY_EQUIP, stack_max = 1, rank = 1,
            grade = 0, icon_col_no = 0, params = List(vec![]), vs_enemy = List(vec![]),
            weapon = None, protector = armor,
        ),
        rec!(ItemParam;
            item_id = 102, name_id = 3, category2 = 0, price = 25, sort_no = 3,
            name_sort_no = 3, attack_status = 0, is_use_job = 0, flag = 0, icon_no = 3,
            is_use_lv = 1, category = 1, stack_max = 99, rank = 0,
            grade = 0, icon_col_no = 0, params = List(vec![]), vs_enemy = List(vec![]),
            weapon = None, protector = None,
        ),
    ];
    let ipa = ItemList::V58(Items { items })
        .write(Layout::Pc)
        .expect("ipa");
    let wp_res = res_id("rModel", b"obj\\wp\\wp300000\\model\\wp300000_00");
    let aa_res = res_id("rModel", b"obj\\aa\\aa200000\\model\\aa200000_00");
    let wrt = WeaponResTable::V9(Tbl2Body {
        head: (),
        records: vec![
            rec!(CWeaponResTable;
                m_tag = 88, arc_tag = Text::from("wp300000"), sex = 0,
                mp_model_res = wp_res, mp_model_res2 = 0, mp_deform_weight_map_res = 0,
                mp_eff_res = 0, mp_snd_res = 0, mp_montage_res = 0, mp_montage_res2 = 0,
            ),
            rec!(CWeaponResTable;
                m_tag = 77, arc_tag = Text::from("aa200000"), sex = 0,
                mp_model_res = aa_res, mp_model_res2 = 0, mp_deform_weight_map_res = 0,
                mp_eff_res = 0, mp_snd_res = 0, mp_montage_res = 0, mp_montage_res2 = 0,
            ),
        ],
    })
    .write(Layout::Pc)
    .expect("wrt");
    (ipa, wrt)
}

fn skill_tables() -> [Vec<u8>; 5] {
    let nsd = AcquirementNormalSkillData::V5(Tbl2Body {
        head: (),
        records: vec![rec!(RAcquirementCNormalSkillData;
            need_jp = 50, need_lv = 2, skill_no = 11, icon_id = 3,
            index = 0, msg_index = 1, category = 1, pre_skill_index = 0, slot_no = 1,
        )],
    })
    .write(Layout::Pc)
    .expect("nsd");
    let csd = AcquirementCustomSkillData::V1(Tbl2Body {
        head: (),
        records: vec![rec!(RAcquirementCCustomSkillData;
            id = 5, msg_name_index = 1, icon_id = 4,
            lv_array = List(vec![RAcquirementCSkillLevelData {
                msg_exp_index: 1, need_lv: 3, need_jp: 100,
            }]),
        )],
    })
    .write(Layout::Pc)
    .expect("csd");
    let abd = AcquirementAbilityData::V3(Tbl2Body {
        head: (),
        records: vec![rec!(RAcquirementCAbilityData;
            id = 9, msg_name_index = 1, msg_exp_index = 1, icon_id = 5,
            cost = 4, sort_no = 1, is_pawn_disable = ddon_client::tbl2::types::Bool(false),
        )],
    })
    .write(Layout::Pc)
    .expect("abd");
    let abl = AbilityList::V8(Abilities {
        buffer_need_size: 64,
        abilities: List(vec![AbilityData {
            params: List(vec![AbilityParam {
                param_type: 1,
                correct_type: 0,
                data: List(vec![ParamData { lv: 1, param: 10 }]),
            }]),
        }]),
    })
    .write(Layout::Pc)
    .expect("abl");
    let jmc = JobMasterCtrl::V256(Tbl2Body {
        head: (),
        records: vec![rec!(CJobMasterCtrl;
            job_id = 1, start_job_level = 1, first_talk_grp_serial = 0,
            traning_talk_grp_serial = 0, first_order_talk_grp_serial = 0,
            job_tutorial_quest_id = 1, job_master_tutorial_quest_id = 2,
            area_id = 10, area_rank = 1,
        )],
    })
    .write(Layout::Pc)
    .expect("jmc");
    [nsd, csd, abd, abl, jmc]
}

fn add_job_and_skill_archives(mut c: SyntheticClient) -> SyntheticClient {
    let [nsd, csd, abd, abl, jmc] = skill_tables();
    for (arc, path, cls, bytes) in [
        (
            "skill/normal_skill_data_01.arc",
            "ui\\00_param\\skill_ability\\normal_skill_data_01",
            "rAcquirement-rNormalSkillData",
            nsd,
        ),
        (
            "skill/custom_skill_data_01.arc",
            "ui\\00_param\\skill_ability\\costom_skill_data_01",
            "rAcquirement-rCustomSkillData",
            csd,
        ),
        (
            "ui/uGUIJobMaster.arc",
            "ui\\00_message\\skill\\ability_info",
            "rGUIMessage",
            gmd(&["", "Increases attack power."], &[]),
        ),
        (
            "skill/ability.arc",
            "ui\\00_param\\skill_ability\\ability_data",
            "rAcquirement-rAbilityData",
            abd,
        ),
        (
            "base_abl.arc",
            "obj\\pl\\pl000000\\param\\etc\\abilityinfo",
            "rAbilityList",
            abl,
        ),
    ] {
        c = c.archive(arc, &[entry(path, cls, bytes)]);
    }
    c.archive(
        "job01.arc",
        &[
            entry("ui\\00_param\\jobMasterCtrl", "rJobMasterCtrl", jmc),
            entry("effect\\job01_slash", "rEffect2D", vec![0; 16]),
        ],
    )
}

fn add_shop_and_craft(c: SyntheticClient) -> SyntheticClient {
    let spg = ShopGoods::V259(Tbl2Body {
        head: ShopGoodsHead { dmy: 0 },
        records: vec![rec!(CShopGoods;
            category = 1, id = 100, price = 500, gold_type = 0, sale_type = 0,
            requied_favorite = 0, start_date_year = 0, start_date_month = 0, start_date_day = 0,
            end_date_year = 0, end_date_month = 0, end_date_day = 0, stock_num = 1,
            max_stock_num = 5, replenish_rate = 0, replenish_type = 0, in_game_days = 0,
            real_date_year = 0, real_date_month = 0, real_date_day = 0,
        )],
    })
    .write(Layout::Pc)
    .expect("spg");
    let ccp = CraftCapPass::V2(Tbl2Body {
        head: (),
        records: vec![rec!(CCraftCapPassData;
            recipe_id = 7, start_lv = 1, lv_cap = 10, ver = 1, round = 0, type_ = 1,
        )],
    })
    .write(Layout::Pc)
    .expect("ccp");
    let cee = CraftElementExp::V1(Tbl2Body {
        head: (),
        records: vec![CCraftElementExpData {
            exp: 50,
            price: 100,
        }],
    })
    .write(Layout::Pc)
    .expect("cee");
    let cuex = CraftUpGradeExp::V1(Tbl2Body {
        head: (),
        records: vec![CCraftUpGradeExpData { exp_max: 200 }],
    })
    .write(Layout::Pc)
    .expect("cuex");
    let ckc = CraftSkillCost::V2(Tbl2Body {
        head: (),
        records: vec![CCraftSkillCostData {
            total: 10,
            cost_rate1: F32(1.0),
            cost_rate2: F32(1.0),
            cost_rate3: F32(1.0),
            cost_rate4: F32(1.0),
        }],
    })
    .write(Layout::Pc)
    .expect("ckc");
    let cks = CraftSkillSpd::V3(Tbl2Body {
        head: (),
        records: vec![CCraftSkillSpdData {
            spd_rate1: 100,
            spd_rate2: 120,
        }],
    })
    .write(Layout::Pc)
    .expect("cks");
    c.archive(
        "sg300000.arc",
        &[entry("etc\\goods_001", "rShopGoods", spg)],
    )
    .archive(
        "craft_common.arc",
        &[
            entry("craft\\craf_cap", "rCraftCapPass", ccp),
            entry("craft\\craft_element", "rCraftElementExp", cee),
            entry("craft\\craft_upgrade", "rCraftUpGradeExp", cuex),
            entry("craft\\craft_cost", "rCraftSkillCost", ckc),
            entry("craft\\craft_spd", "rCraftSkillSpd", cks),
        ],
    )
}

fn area_tables() -> [Vec<u8>; 6] {
    let ari = AreaInfo::V2(Box::new(AreaInfoV2 {
        area_info: List(vec![RAreaInfoCAreaInfo {
            area_id: 10,
            pos_x: 100,
            pos_y: 200,
        }]),
    }))
    .write(Layout::Pc)
    .expect("ari");
    let ars = AreaInfoStage::V2(Box::new(AreaInfoStageV2 {
        area_info_stage: List(vec![RAreaInfoStageCAreaInfoStage {
            stage_no: STAGE,
            area_id: 10,
        }]),
    }))
    .write(Layout::Pc)
    .expect("ars");
    let lai = LandInfo::V2(Box::new(LandInfoV2 {
        land_info: List(vec![RLandInfoCLandInfo {
            land_id: 1,
            area_array: List(vec![RLandInfoCLandInfoCLandAreaInfo { area_id: 10 }]),
        }]),
    }))
    .write(Layout::Pc)
    .expect("lai");
    let fal = FieldAreaList::V2(FieldAreas {
        areas: List(vec![FieldAreaInfo {
            field_area_id: 1,
            gmd_idx: 0,
            land_id: 1,
            area_id: 10,
            stage_no_list: List(vec![7]),
            belong_stage_no_list: List(vec![]),
        }]),
    })
    .write(Layout::Pc)
    .expect("fal");
    let wal = WarpLocation::V352(Tbl2Body {
        head: (),
        records: vec![rec!(CWarpLocation;
            id = 50, sort_no = 1, area_id = 10, spot_id = 20,
            stage_no = 7, pos_no = 0, map_pos_x = 12, map_pos_y = 34, icon_type = 1,
        )],
    })
    .write(Layout::Pc)
    .expect("wal");
    let msl = MapSpotStageList::V0(SpotStages {
        data: List(vec![SpotStage { stage_no: 7 }]),
    })
    .write(Layout::Pc)
    .expect("msl");
    [ari, ars, lai, fal, wal, msl]
}

fn add_areas_and_game_common(c: SyntheticClient) -> SyntheticClient {
    let cqr = CraftQuality::V1(Tbl2Body {
        head: (),
        records: vec![CCraftQualityData {
            item_no: 100,
            bonus: 3,
            rank_limit: 5,
            lv: 2,
        }],
    })
    .write(Layout::Pc)
    .expect("cqr");
    let [ari, ars, lai, fal, wal, msl] = area_tables();
    c.archive(
        "game_common.arc",
        &[
            entry("craft\\craft_quality", "rCraftQuality", cqr),
            entry("scr\\area_list", "rAreaInfo", ari),
            entry("scr\\area_stage_list", "rAreaInfoStage", ars),
            entry("scr\\land_list", "rLandInfo", lai),
            entry("etc\\FieldArea\\field_area_list", "rFieldAreaList", fal),
            entry("scr\\mapSpotStageList", "rMapSpotStageList", msl),
            entry(
                "ui\\00_message\\common\\field_area_name",
                "rGUIMessage",
                gmd(&["Hidell Plains"], &[]),
            ),
            entry("effect\\gc_spark", "rEffectStrip", vec![0; 16]),
            entry(
                "sound\\se\\player\\step",
                "rSoundSourceMSADPCM",
                wave_file(1, &[0, 4096, 8192, 0]),
            ),
        ],
    )
    .archive(
        "ui/uGUIRimWarp.arc",
        &[entry("ui\\03_warp\\warpLocationList", "rWarpLocation", wal)],
    )
}

fn add_vfx_and_audio(c: SyntheticClient) -> SyntheticClient {
    c.archive(
        "effect_common.arc",
        &[
            entry("effect\\efl\\fire", "rEffectList", vec![0; 16]),
            entry("effect\\epv\\hit", "rEffectProvider", vec![0; 16]),
        ],
    )
    .archive(
        "effect_event.arc",
        &[entry("effect\\ev\\flash", "rEffectAnim", vec![0; 16])],
    )
    .archive(
        "ui/GUIField.arc",
        &[entry("effect\\field_ping", "rEffectList", vec![0; 16])],
    )
    .loose("sound/stream/bgm/bgm_battle/wave/battle01.sngw", vec![0; 8])
    .archive(
        "sound/voice/pl_voice_f01.arc",
        &[entry(
            "sound\\voice\\f01_hi",
            "rSoundSourceMSADPCM",
            wave_file(1, &[0, 2048, -2048, 0]),
        )],
    )
    .archive(
        "sound/wep/wep300.arc",
        &[entry(
            "sound\\wep\\slash",
            "rSoundSourceMSADPCM",
            wave_file(1, &[0, 1024, -1024, 0]),
        )],
    )
}

fn add_awards_and_tutorials(c: SyntheticClient) -> SyntheticClient {
    let acv = Achievement::V2(Tbl2Body {
        head: (),
        records: vec![rec!(CAchievementData;
            id = 3, target_num = 10, message_index = 0, category = 1, trophy = 2,
        )],
    })
    .write(Layout::Pc)
    .expect("acv");
    let tmc = TblMenuComm(XfsFile::Unknown {
        version: 1,
        bytes: Rest(vec![0; 4]),
    })
    .write(Layout::Pc)
    .expect("tmc");
    let tdm = TutorialDialogMessage::V2(Box::new(TutorialDialogMessageV2 {
        title_gmd_idx: 5,
        category_gmd_idx: 0,
        page_info: List(vec![RTutorialDialogMessageCDialogPage {
            text_gmd_idx: 0,
            image_id: 1,
        }]),
    }))
    .write(Layout::Pc)
    .expect("tdm");
    c.archive(
        "tguide/tutorial_guide_97.arc",
        &[
            entry(
                "ui\\00_param\\tutorial_guide\\tutorial_guide_97",
                "rTutorialDialogMessage",
                tdm,
            ),
            entry(
                "ui\\00_message\\tutorial_guide\\steps\\tutorial_guide_step97",
                "rGUIMessage",
                gmd(&["Open the crafting bench."], &[]),
            ),
        ],
    )
    .archive(
        "tutorial_guide.arc",
        &[entry(
            "ui\\00_message\\tutorial_guide\\tutorial_guide",
            "rGUIMessage",
            gmd(&["", "Crafting Basics"], &[("TUTORIAL_5", 1)]),
        )],
    )
    .archive(
        "achievement.arc",
        &[
            entry("etc\\achievement", "rAchievement", acv),
            entry("etc\\emotion_text", "rTblMenuComm", tmc),
        ],
    )
}

fn gui_cmn_entries() -> Vec<ArchiveEntry<'static>> {
    let mut list: Vec<ArchiveEntry<'static>> = [
        (
            "ui\\00_message\\common\\stage_list",
            gmd(&["First", STAGE_NAME], &[]),
        ),
        (
            "ui\\00_message\\common\\item_name",
            gmd(&["", "Iron Sword", "Iron Helm", "Herb"], &[]),
        ),
        (
            "ui\\00_message\\common\\weapon_ctgr",
            gmd(&["None", "Sword"], &[]),
        ),
        (
            "ui\\00_message\\common\\job_name",
            gmd(&["", "Fighter"], &[("JOB_NAME_1", 1)]),
        ),
        (
            "ui\\00_message\\common\\job_info",
            gmd(&["", "Balanced sword and shield."], &[]),
        ),
        (
            "ui\\00_message\\skill\\normal_skill_name_01",
            gmd(&["", "Slash"], &[]),
        ),
        (
            "ui\\00_message\\skill\\custom_skill_name_01",
            gmd(&["", "Burst Strike"], &[]),
        ),
        (
            "ui\\00_message\\skill\\ability_name",
            gmd(&["", "Ferocity"], &[]),
        ),
        (
            "ui\\00_message\\common\\area_list",
            gmd(&["", "Hidell"], &[("AREA_NAME_10", 1)]),
        ),
        (
            "ui\\00_message\\common\\land_name",
            gmd(&["Lestania"], &[("LAND_NAME_1", 0)]),
        ),
        (
            "ui\\00_message\\common\\spot_name",
            gmd(&["", "White Dragon Temple"], &[("SPOT_NAME_20", 1)]),
        ),
        (
            "ui\\00_message\\achievement\\achievement_name",
            gmd(&["First Steps"], &[]),
        ),
        ("ui\\00_message\\emote\\emote_text", gmd(&["", "Wave"], &[])),
        ("ui\\00_message\\shop\\shop", gmd(&["Buy goods."], &[])),
        (
            "ui\\00_message\\shop\\item_strage_box",
            gmd(&["Storage Box"], &[]),
        ),
        ("ui\\00_message\\shop\\shop_title", gmd(&["Armory"], &[])),
    ]
    .into_iter()
    .map(|(p, b)| entry(p, "rGUIMessage", b))
    .collect();
    list.push(entry(
        "sound\\se\\ui_click",
        "rSoundSourceMSADPCM",
        wave_file(1, &[0, 512, -512, 0]),
    ));
    list
}

pub(super) fn domains_client() -> SyntheticClient {
    let (mfx, mdl) = sample_model();
    let (ipa, wrt) = equip_tables();
    let gui_cmn = gui_cmn_entries();
    let mut client = crate::common::stage_client()
        .loose("usershader/DDOShaderPackage.mfx", mfx)
        .archive(
            "base_items.arc",
            &[
                entry("etc\\itemlist", "rItemList", ipa),
                entry("etc\\wepResTable", "rWeaponResTable", wrt.clone()),
            ],
        )
        .archive(
            "wep_res_table.arc",
            &[entry("etc\\wepResTable", "rWeaponResTable", wrt)],
        )
        .archive("ui/gui_cmn.arc", &gui_cmn)
        .archive(
            "ui/item_info.arc",
            &[entry(
                "ui\\00_message\\common\\item_info",
                "rGUIMessage",
                gmd(
                    &["", "A sturdy iron blade.", "Solid iron helm.", "Heals HP."],
                    &[],
                ),
            )],
        )
        .archive(
            "wp/wp300000.arc",
            &[entry(
                "obj\\wp\\wp300000\\model\\wp300000_00",
                "rModel",
                mdl.clone(),
            )],
        )
        .archive(
            "armor/aa200000_00.arc",
            &[entry(
                "obj\\aa\\aa200000\\model\\aa200000_00",
                "rModel",
                mdl,
            )],
        );
    client = add_job_and_skill_archives(client);
    client = add_shop_and_craft(client);
    client = add_areas_and_game_common(client);
    client = add_vfx_and_audio(client);
    add_awards_and_tutorials(client)
}
