//! Exhaustive file-resolution, error-handling, and UI-control coverage for the 7 domains.

use crate::common::{at_once, client_of, no_repaint, records_of};
use crate::objects_domains::find_obj;
use crate::objects_domains_fixture::domains_client;
use ddon_client_fs::VersionList;
use ddon_gui::objects::{self, Kind, Object};
use ddon_gui::state::Viewing;
use ddon_gui::ui::Explorer;
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rstest::rstest;
use std::sync::Arc;

#[rstest]
#[case::equip_armor(Kind::Equipment, "101", "aa200000_00")]
#[case::job(Kind::JobSkill, "job:01", "jobMasterCtrl")]
#[case::normal_skill(Kind::JobSkill, "nsd:01:0", "normal_skill_data_01")]
#[case::custom_skill(Kind::JobSkill, "csd:01:5", "costom_skill_data_01")]
#[case::ability(Kind::JobSkill, "abd:9", "abilityinfo")]
#[case::effect_epv(Kind::Effect, "effect_common:epv", "[epv]")]
#[case::effect_ev(Kind::Effect, "effect_event:ev", "[ean]")]
#[case::effect_job(Kind::Effect, "job:job01", "[e2d]")]
#[case::effect_gc(Kind::Effect, "game_common:effect", "[efs]")]
#[case::effect_gui(Kind::Effect, "ui_guifield:effect", "[efl]")]
#[case::audio_stream(Kind::Audio, "stream:bgm/bgm_battle", "[sngw]")]
#[case::audio_wep(Kind::Audio, "wep:wep300", "[xsew]")]
#[case::audio_gc_se(Kind::Audio, "gc_se:player", "[xsew]")]
#[case::audio_ui_se(Kind::Audio, "ui_se:gui_cmn", "[xsew]")]
#[case::shop_gmd(Kind::ShopCraft, "shop_gmd:shop", "shop.gmd")]
#[case::craft_ccp(Kind::ShopCraft, "craft:ccp:craf_cap", "craf_cap")]
#[case::craft_cee(Kind::ShopCraft, "craft:cee:craft_element", "craft_element")]
#[case::craft_cuex(Kind::ShopCraft, "craft:cuex:craft_upgrade", "craft_upgrade")]
#[case::craft_ckc(Kind::ShopCraft, "craft:ckc:craft_cost", "craft_cost")]
#[case::craft_cks(Kind::ShopCraft, "craft:cks:craft_spd", "craft_spd")]
#[case::area(Kind::Area, "area:10", "area_list")]
#[case::land(Kind::Area, "land:1", "land_list")]
#[case::field(Kind::Area, "field:1", "field_area_list")]
#[case::spot(Kind::Area, "spot:20", "spot_name")]
#[case::achievement(Kind::Achievement, "acv:3", "achievement_name")]
#[case::emote(Kind::Achievement, "emote:1", "emote_text")]
fn every_domain_variant_resolves_its_files(
    #[case] kind: Kind,
    #[case] id: &str,
    #[case] needle: &str,
) {
    let (records, tree) = records_of(&domains_client());
    let cat = objects::catalogue(&records, &tree);
    let obj = find_obj(&cat, kind, id);
    let files = objects::files(&records, &tree, obj).expect("files resolve");
    assert!(
        files.files.iter().any(|f| f.label.contains(needle)),
        "{kind:?} {id}: expected {needle} in {:?}",
        files.files
    );
}

#[rstest]
#[case::bad_equip(Kind::Equipment, "not_num")]
#[case::missing_equip(Kind::Equipment, "102")]
#[case::bad_job(Kind::JobSkill, "unknown:1")]
#[case::bad_job_num(Kind::JobSkill, "job:bad")]
#[case::missing_nsd(Kind::JobSkill, "nsd:01:999")]
#[case::bad_effect(Kind::Effect, "missing_group")]
#[case::bad_audio(Kind::Audio, "missing_audio")]
#[case::bad_shop(Kind::ShopCraft, "shop:missing")]
#[case::bad_craft(Kind::ShopCraft, "craft:unknown:x")]
#[case::bad_area(Kind::Area, "bad:1")]
#[case::bad_warp(Kind::Area, "warp:warpLocationList:999")]
#[case::bad_award(Kind::Achievement, "acv:999")]
#[case::bad_tut(Kind::Achievement, "tut:missing")]
fn invalid_domain_ids_return_clear_errors(#[case] kind: Kind, #[case] id: &str) {
    let (records, tree) = records_of(&domains_client());
    let obj = Object::new(kind, id.to_owned(), String::new(), String::new());
    assert!(
        objects::files(&records, &tree, &obj).is_err(),
        "{kind:?} {id}"
    );
}

#[test]
fn window_controls_cover_equipment_toggle_audio_preview_and_remaining_tabs() {
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("cipher");
    explorer.state.open(client_of(
        Arc::new(domains_client().source()),
        VersionList::Absent,
        None,
    ));
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1200.0, 900.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, explorer: &mut Explorer| explorer.ui(ui), explorer);
    harness.run_steps(8);
    harness.get_by_role_and_label(Role::Tab, "Objects").click();
    harness.run_steps(6);

    // Equipment: open linked .mod file, then click "Show equipment in 3D"
    harness.get_by_label_contains("Equipment ").click();
    harness.run_steps(4);
    harness.get_by_label_contains("Iron Sword").click();
    harness.run_steps(8);
    harness.state_mut().state.select_equipment_model(0);
    harness.run_steps(4);
    harness
        .get_by_label_contains("model obj\\wp\\wp300000")
        .click();
    harness.run_steps(6);
    assert_eq!(harness.state().state.game.viewing, Viewing::File);
    harness.get_by_label("Show equipment in 3D").click();
    harness.run_steps(6);
    assert_eq!(harness.state().state.game.viewing, Viewing::Stage);

    // Audio: click "Preview in Sound"
    harness.get_by_label_contains("Audio ").click();
    harness.run_steps(4);
    harness.get_by_label_contains("Weapon Sound wep300").click();
    harness.run_steps(6);
    harness.get_by_label("Preview in Sound").click();
    harness.run_steps(6);
    assert!(harness.state().state.selected.is_some());

    // Browse remaining domain tabs so UI draws them cleanly
    for (tab, item) in [
        ("Jobs & Skills ", "job:01"),
        ("Effects ", "effect_common:efl"),
        ("Shops & Craft ", "Craft Quality"),
        ("Awards & Guides ", "First Steps"),
    ] {
        harness.get_by_label_contains(tab).click();
        harness.run_steps(4);
        harness.get_by_label_contains(item).click();
        harness.run_steps(6);
    }
}
