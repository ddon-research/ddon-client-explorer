//! The 7 high-level game domains in Objects: Equipment (3D preview), Jobs & Skills, Effects,
//! Audio (Sound wiring), Shops & Crafting, Areas/Spots/Warps (Stage/Map cross-links), and
//! Achievements/Emotes/Tutorials, plus window tab navigation and keyboard controls.

use crate::common::{at_once, client_of, no_repaint, records_of};
use crate::drawn::type_into;
use crate::objects_domains_fixture::domains_client;
use ddon_client_fs::VersionList;
use ddon_gui::objects::{self, Kind, Object};
use ddon_gui::state::{Asked, Viewing};
use ddon_gui::ui::Explorer;
use eframe::egui::Key;
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::sync::Arc;

pub(super) fn find_obj<'a>(cat: &'a objects::Catalogue, kind: Kind, id: &str) -> &'a Object {
    cat.objects
        .iter()
        .find(|o| o.kind == kind && o.id == id)
        .expect("object present")
}

#[test]
fn catalogue_counts_equipment_and_jobs() {
    let (records, tree) = records_of(&domains_client());
    let cat = objects::catalogue(&records, &tree);

    for kind in [
        Kind::Stage,
        Kind::Map,
        Kind::Equipment,
        Kind::JobSkill,
        Kind::Area,
        Kind::ShopCraft,
        Kind::Effect,
        Kind::Audio,
        Kind::Achievement,
    ] {
        assert!(cat.count(kind) > 0, "expected objects for {kind:?}");
    }
    for kind in Kind::ALL {
        let actual = cat.objects.iter().filter(|o| o.kind == kind).count();
        assert_eq!(cat.count(kind), actual);
    }

    let eq = find_obj(&cat, Kind::Equipment, "100");
    assert_eq!(eq.name, "Iron Sword");
    assert!(eq.detail.contains("Sword") && eq.detail.contains("wp300000"));
    assert!(
        !cat.objects
            .iter()
            .any(|o| o.kind == Kind::Equipment && o.id == "102")
    );
    let eq_files = objects::files(&records, &tree, eq).expect("equip files");
    assert!(
        eq_files
            .details
            .iter()
            .any(|d| d.contains("sturdy iron blade"))
    );
    assert!(
        eq_files
            .files
            .iter()
            .any(|f| f.label.contains("wp300000_00") && f.entry.is_some())
    );
    assert!(
        eq_files
            .links
            .iter()
            .any(|l| l.kind == Kind::Item && l.id == "100")
    );
}

#[test]
fn catalogue_resolves_jobs_effects_and_audio() {
    let (records, tree) = records_of(&domains_client());
    let cat = objects::catalogue(&records, &tree);

    let job = find_obj(&cat, Kind::JobSkill, "job:01");
    assert_eq!(job.name, "Fighter");
    let job_files = objects::files(&records, &tree, job).expect("job files");
    assert!(
        job_files
            .links
            .iter()
            .any(|l| l.kind == Kind::Area && l.id == "area:10")
    );
    assert_eq!(find_obj(&cat, Kind::JobSkill, "nsd:01:0").name, "Slash");
    assert_eq!(
        find_obj(&cat, Kind::JobSkill, "csd:01:5").name,
        "Burst Strike"
    );
    let abd = find_obj(&cat, Kind::JobSkill, "abd:9");
    assert_eq!(abd.name, "Ferocity");
    let abd_files = objects::files(&records, &tree, abd).expect("abd files");
    assert!(
        abd_files
            .details
            .iter()
            .any(|d| d.contains("Increases attack power"))
    );

    let efl_grp = find_obj(&cat, Kind::Effect, "effect_common:efl");
    assert!(efl_grp.detail.contains("1 efl"));
    let efl_files = objects::files(&records, &tree, efl_grp).expect("efl files");
    assert!(efl_files.files.iter().any(|f| f.label.contains("[efl]")));
    assert!(
        cat.objects
            .iter()
            .any(|o| o.kind == Kind::Effect && o.id == "ui_guifield:effect")
    );

    let voice = find_obj(&cat, Kind::Audio, "voice:pl_voice_f01");
    assert!(voice.detail.contains("1 xsew"));
    assert!(
        cat.objects
            .iter()
            .any(|o| o.kind == Kind::Audio && o.id == "wep:wep300")
    );
    assert!(
        cat.objects
            .iter()
            .any(|o| o.kind == Kind::Audio && o.id == "ui_se:gui_cmn")
    );
    assert!(
        cat.objects
            .iter()
            .any(|o| o.kind == Kind::Audio && o.id.starts_with("stream:bgm/"))
    );
}

#[test]
fn catalogue_resolves_shops_areas_warps_and_awards() {
    let (records, tree) = records_of(&domains_client());
    let cat = objects::catalogue(&records, &tree);

    let shop = find_obj(&cat, Kind::ShopCraft, "shop:goods_001");
    assert!(shop.detail.contains("1 goods") && shop.detail.contains("Iron Sword"));
    let shop_files = objects::files(&records, &tree, shop).expect("shop files");
    assert!(
        shop_files
            .links
            .iter()
            .any(|l| l.kind == Kind::Item && l.id == "100")
    );
    let cqr = find_obj(&cat, Kind::ShopCraft, "craft:cqr:craft_quality");
    let cqr_files = objects::files(&records, &tree, cqr).expect("cqr files");
    assert!(
        cqr_files
            .links
            .iter()
            .any(|l| l.kind == Kind::Item && l.id == "100")
    );

    let warp = find_obj(&cat, Kind::Area, "warp:warpLocationList:50");
    assert_eq!(warp.name, "White Dragon Temple");
    let warp_files = objects::files(&records, &tree, warp).expect("warp files");
    assert!(
        warp_files
            .links
            .iter()
            .any(|l| l.kind == Kind::Stage && l.id == "7")
    );
    assert!(
        warp_files
            .links
            .iter()
            .any(|l| l.kind == Kind::Map && l.id == "m00")
    );
    let msl = find_obj(&cat, Kind::Area, "msl:mapSpotStageList");
    let msl_files = objects::files(&records, &tree, msl).expect("msl files");
    assert!(
        msl_files
            .links
            .iter()
            .any(|l| l.kind == Kind::Stage && l.id == "7")
    );

    assert_eq!(
        find_obj(&cat, Kind::Achievement, "acv:3").name,
        "First Steps"
    );
    assert_eq!(find_obj(&cat, Kind::Achievement, "emote:1").name, "Wave");
    let tut = find_obj(&cat, Kind::Achievement, "tut:tutorial_guide_97");
    assert_eq!(tut.name, "Crafting Basics");
    let tut_files = objects::files(&records, &tree, tut).expect("tut files");
    assert!(
        tut_files
            .details
            .iter()
            .any(|d| d.contains("Open the crafting bench"))
    );
}

#[test]
fn window_drives_equipment_3d_audio_sound_and_area_jumps() {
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
    harness.run_steps(8);

    harness.get_by_label_contains("Equipment ").click();
    harness.run_steps(4);
    type_into(&mut harness, "Find object", "Sword");
    harness.run_steps(4);
    harness.key_press(Key::ArrowDown);
    harness.run_steps(2);
    harness.key_press(Key::Enter);
    harness.run_steps(8);
    assert_eq!(harness.state().state.game.viewing, Viewing::Stage);
    assert_ne!(harness.state().state.game.equipment_models.len(), 0);
    assert!(
        harness
            .state()
            .state
            .game
            .stage
            .as_ref()
            .and_then(|s| s.mesh.as_ref())
            .is_some_and(Result::is_ok)
    );

    harness.state_mut().state.game.query.clear();
    harness.get_by_label_contains("Audio ").click();
    harness.run_steps(4);
    harness.get_by_label_contains("Voice pl_voice_f01").click();
    harness.run_steps(8);
    assert!(harness.state().state.selected.is_some());
    harness.state_mut().state.want_sounds();
    harness.run_steps(4);
    assert!(matches!(
        harness.state().state.sounds,
        Asked::Built(Some(Ok(_)))
    ));

    harness.get_by_label_contains("Areas & Warps ").click();
    harness.run_steps(4);
    harness
        .get_by_label_contains("warp:warpLocationList:50")
        .click();
    harness.run_steps(8);
    assert!(harness.query_by_label("Map: m00").is_none());
    harness.state_mut().state.jump_to(Kind::Map, "m00");
    harness.run_steps(8);
    assert_eq!(harness.state().state.game.kind(), Kind::Map);
    harness.get_by_label("Jump to Stage st0007").click();
    harness.run_steps(8);
    assert_eq!(harness.state().state.game.kind(), Kind::Stage);
}
