//! Window and panel coverage tests across the remaining `Kind::Area`, `Kind::JobSkill`,
//! `Kind::ShopCraft`, and `Kind::Achievement` variants rendered in `Pane::ObjectDetails`.

use crate::common::{at_once, client_of, no_repaint, records_of};
use crate::objects_domains_fixture::domains_client;
use ddon_client_fs::VersionList;
use ddon_gui::objects::{self, Kind};
use ddon_gui::objects_panel::{data, data_areas, data_more, data_quest};
use ddon_gui::ui::{Explorer, Pane};
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::sync::Arc;

fn explorer_on_domains() -> Explorer {
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("cipher");
    explorer.state.open(client_of(
        Arc::new(domains_client().source()),
        VersionList::Absent,
        None,
    ));
    explorer
}

#[test]
fn data_loaders_cover_all_area_job_shop_craft_and_emote_variants() {
    let client = domains_client();
    let (records, tree) = records_of(&client);
    let cat = objects::catalogue(&records, &tree);

    for obj in cat.objects.iter().filter(|o| {
        matches!(
            o.kind,
            Kind::Area
                | Kind::JobSkill
                | Kind::ShopCraft
                | Kind::Achievement
                | Kind::Dialog
                | Kind::Quest
        )
    }) {
        match obj.kind {
            Kind::Area => {
                let detail = data_areas::load_area_warp(&records, &tree, Some(&cat), obj)
                    .expect("area/warp detail");
                assert_eq!(detail.id, obj.id);
            }
            Kind::JobSkill => {
                let _ = data::load_job_skill(&records, &tree, obj).expect("job/skill detail");
            }
            Kind::ShopCraft => {
                let _ = data_more::load_shop_craft(&records, &tree, Some(&cat), obj)
                    .expect("shop/craft detail");
            }
            Kind::Achievement => {
                let _ = data_more::load_award(&records, &tree, obj).expect("award detail");
            }
            Kind::Dialog => {
                let _ = data::load_dialog(&records, &tree, obj);
            }
            Kind::Quest => {
                let _ = data_quest::load_quest(&records, &tree, obj);
            }
            _ => {}
        }
    }
}

#[test]
fn object_details_renders_job_skill_ability_craft_area_and_emote_panels() {
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1280.0, 900.0))
        .with_accessibility_check(false)
        .build_ui_state(
            |ui, explorer: &mut Explorer| explorer.ui(ui),
            explorer_on_domains(),
        );
    harness.run_steps(8);
    harness.get_by_role_and_label(Role::Tab, "Objects").click();
    harness.run_steps(6);

    // Jobs & Skills: job, normal skill, custom skill, ability
    harness.get_by_label_contains("Jobs & Skills ").click();
    harness.run_steps(4);
    for id in ["job:01", "nsd:01:0", "csd:01:5", "abd:9"] {
        harness.get_by_label_contains(id).click();
        harness.run_steps(6);
        assert!(
            harness
                .state()
                .dock()
                .find_tab(&Pane::ObjectDetails)
                .is_some()
        );
    }

    // Areas & Warps: area, land, field, spot, msl
    harness.get_by_label_contains("Areas & Warps ").click();
    harness.run_steps(4);
    for prefix in ["area:", "land:", "field:", "spot:", "msl:"] {
        let clicked = if let Some(node) = harness.query_all_by_label_contains(prefix).next() {
            node.click();
            true
        } else {
            false
        };
        if clicked {
            harness.run_steps(6);
        }
    }

    // Shops & Craft: shop, craft tables
    harness.get_by_label_contains("Shops & Craft ").click();
    harness.run_steps(4);
    for prefix in [
        "shop:",
        "shop_gmd:",
        "craft:ccp:",
        "craft:cee:",
        "craft:cuex:",
        "craft:ckc:",
        "craft:cks:",
        "craft:cqr:",
    ] {
        let clicked = if let Some(node) = harness.query_all_by_label_contains(prefix).next() {
            node.click();
            true
        } else {
            false
        };
        if clicked {
            harness.run_steps(6);
        }
    }

    // Awards & Guides: achievement & emote
    harness.get_by_label_contains("Awards & Guides ").click();
    harness.run_steps(4);
    for prefix in ["acv:", "emote:1"] {
        let clicked = if let Some(node) = harness.query_all_by_label_contains(prefix).next() {
            node.click();
            true
        } else {
            false
        };
        if clicked {
            harness.run_steps(6);
        }
    }
    assert!(
        harness
            .state()
            .dock()
            .find_tab(&Pane::ObjectDetails)
            .is_some()
    );
}
