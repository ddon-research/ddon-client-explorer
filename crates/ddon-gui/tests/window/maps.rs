//! The maps: a stage's map named by its stage info, a tile's archive name, the floors a setting
//! has, a world position on the map, a map planned from its archives found by their tags (its
//! floors, tiles, spots and points, and what is missing), the marks of a floor and the one
//! under the pointer, and a map chosen in the Objects pane drawn in the 2D tab.

use crate::common::{at_once, client_of, no_repaint, records_of, stage_client};
use ddon_client::Layout;
use ddon_client::Text;
use ddon_client::archive_list::{
    ArchiveList, ArchiveListArray, ArchiveListNode, ArchiveListTag, ListBlock, SPLIT_MASK, tag_id,
};
use ddon_client::core::{JAMCRC, RelOffset, Resource};
use ddon_client::dti::{ResPathId, type_id_of_class};
use ddon_client::gui_message::{GuiMessage, Index, Package};
use ddon_client::map::spot::{MapSpotData, MapSpotStageList, Spot, SpotStage, SpotStages, Spots};
use ddon_client::map::{
    FieldMapData, FieldMapPoint, FieldMapPoints, GuiMapSetting, MapData, MapSetting,
};
use ddon_client::stage_info::{Info, Sbc};
use ddon_client::tbl2::types::{Array, Bool, F32, List, ResPtr, ResourceRef};
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::{archive, texture};
use ddon_client_test::fixture::stage::{STAGE, STAGE_NAME};
use ddon_gui::field_map::{
    self, IdTexture, LANDS, MapPlan, Screen, TileAt, floor_count, map_name, map_point, tile_name,
};
use ddon_gui::objects::{self, Kind};
use ddon_gui::state::MapFocusPin;
use ddon_gui::ui::Explorer;
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rstest::rstest;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The fixture stage's map: its scheduler's file name.
const MAP: &str = "m00";

/// The map setting: two columns and one row of tiles, floors 0 and 1, its centre at
/// (512, 256).
fn setting(floors: &[u32]) -> MapSetting {
    MapSetting {
        center: Array([F32(512.0), F32(256.0)]),
        floor_base_id: 0,
        floor_base_size_id: 0,
        texture_num_x: 2,
        texture_num_y: 1,
        rect: [0; 4],
        foundation_scale: F32(0.0),
        offset_pos_x: F32(0.0),
        offset_pos_y: F32(0.0),
        use_id_tex: Bool(false),
        data: List(
            floors
                .iter()
                .map(|&floor_id| MapData {
                    shape: None,
                    floor_id,
                })
                .collect(),
        ),
    }
}

fn spot(mess_id: u32, pos: [f32; 3], floor: Option<i32>) -> Spot {
    Spot {
        pos: Array(pos.map(F32)),
        mess_id,
        floor_no: floor.unwrap_or(0),
        group_no: 0,
        floor_check: Bool(floor.is_some()),
    }
}

/// The spot names: `SPOT_NAME_3` "Gate" and `SPOT_NAME_5` "Well".
fn spot_names() -> Vec<u8> {
    let key = |name: &str, index| Index {
        index,
        same_hash_different_name: None,
        hash_a: None,
        hash_b: None,
        name: Text::from(name),
        link: None,
    };
    GuiMessage::V10302(Package {
        language_id: 0,
        update_time: 0,
        package_name: Text::from("spot_name"),
        hash_table: None,
        indices: vec![key("SPOT_NAME_3", 0), key("SPOT_NAME_5", 1)],
        messages: vec![Text::from("Gate"), Text::from("Well")],
    })
    .write(Layout::Pc)
    .expect("the spot names write")
}

/// One archive of the map's files: its name (its tag's), its path under `rom` without `.arc`,
/// and its resources, each a `RES_ID_` name, a path, a class and the bytes.
struct MapArchive {
    name: String,
    path: String,
    resources: Vec<(&'static str, String, &'static str, Vec<u8>)>,
}

fn class(name: &str) -> u32 {
    type_id_of_class(name).expect("a class the DTI table holds")
}

/// The archive lists that tag `archives`: each list file `ala\NN` holding the tags whose id
/// `NN` is, each tag its archive's path and a node a resource.
fn lists(archives: &[MapArchive]) -> Vec<(String, u32, Vec<u8>)> {
    let mut by_list: BTreeMap<u32, Vec<&MapArchive>> = BTreeMap::new();
    for each in archives {
        by_list
            .entry(tag_id(&each.name) & SPLIT_MASK)
            .or_default()
            .push(each);
    }
    by_list
        .into_iter()
        .map(|(number, archives)| {
            let (mut tags, mut data, mut offset) = (Vec::new(), Vec::new(), 0_u32);
            for each in archives {
                let nodes: Vec<ArchiveListNode> = each
                    .resources
                    .iter()
                    .map(|(res_id, path, kind, _)| ArchiveListNode {
                        search_id: JAMCRC.checksum(res_id.as_bytes()),
                        tag_id: tag_id(&each.name),
                        res_id: ResPathId::of(class(kind), path.as_bytes()).0,
                        dbg_res_data: 0,
                    })
                    .collect();
                let path_length = u32::try_from(each.path.len() + 1).expect("short");
                tags.push(ArchiveListTag {
                    arc_path: RelOffset(Some(offset)),
                    tag_id: tag_id(&each.name),
                    group: 0,
                    kind: 0,
                    node_num: u32::try_from(nodes.len()).expect("few"),
                    node_array: RelOffset(Some(offset + path_length)),
                });
                offset += path_length + 0x18 * u32::try_from(nodes.len()).expect("few");
                data.push(ListBlock::Path(Text::from(each.path.as_str())));
                data.push(ListBlock::Nodes(nodes));
            }
            let list = ArchiveListArray::V11(ArchiveList {
                magic_no: 0,
                conv_hash: 0,
                target_tag_no: u16::try_from(number).expect("below 128"),
                tags,
                data,
            })
            .write(Layout::Pc)
            .expect("the list writes");
            (
                format!("ala\\{number:02x}"),
                class("rArchiveListArray"),
                list,
            )
        })
        .collect()
}

/// The map's archives: its setting; tiles (0, 0) and (0, 1) of floor 0, the first with a
/// point named `SPOT_NAME_5`; tile (0, 0) of floor 1 alone; and the stage's spots, one named
/// `SPOT_NAME_3` on every floor and one of no name on floor 1.
fn map_archives(floors: &[u32]) -> Vec<MapArchive> {
    let folder = format!("ui\\02_map\\map\\{MAP}");
    let gmp = GuiMapSetting::V6(setting(floors))
        .write(Layout::Pc)
        .expect("the setting writes");
    let points = FieldMapData::V18(FieldMapPoints {
        data: List(vec![FieldMapPoint {
            kind: 7,
            mess_id: 5,
            id: 1,
            stage_no: -1,
            point: Array([F32(0.0), F32(0.0)]),
            world_pos: Array([F32(-1000.0), F32(0.0), F32(0.0)]),
            disp_wide_map: Bool(true),
            quest_id: 0,
        }]),
    })
    .write(Layout::Pc)
    .expect("the points write");
    let spots = MapSpotData::V0(Spots {
        data: List(vec![
            spot(3, [1000.0, 50.0, 2000.0], None),
            spot(9, [0.0, 0.0, 0.0], Some(1)),
        ]),
    })
    .write(Layout::Pc)
    .expect("the spots write");
    let tile = |suffix: &str, with_points: bool| {
        let name = format!("{MAP}_{suffix}");
        let path = format!("{folder}\\{name}");
        let mut resources = vec![("RES_ID_MAP00_TEX", path.clone(), "rTexture", texture())];
        if with_points {
            resources.push((
                "RES_ID_MAP00_FMD",
                path.clone(),
                "rFieldMapData",
                points.clone(),
            ));
        }
        MapArchive {
            name,
            path,
            resources,
        }
    };
    vec![
        MapArchive {
            name: MAP.to_owned(),
            path: format!("{folder}\\{MAP}"),
            resources: vec![(
                "RES_ID_M00_GMP",
                format!("{folder}\\{MAP}"),
                "rGUIMapSetting",
                gmp,
            )],
        },
        tile("0000_0000", true),
        tile("0001_0000", false),
        tile("0000_0100", false),
        MapArchive {
            name: format!("st{STAGE:04}_msd"),
            path: format!("ui\\gui_cmn\\msd\\st{STAGE:04}_msd"),
            resources: vec![(
                "RES_ID_SPOT_NAME_MSD",
                format!("ui\\gui_cmn\\msd\\st{STAGE:04}"),
                "rMapSpotData",
                spots,
            )],
        },
    ]
}

/// The stage client with the map's archives, its archive lists and the spot names.
fn map_client(floors: &[u32]) -> SyntheticClient {
    let archives = map_archives(floors);
    let mut client = stage_client();
    for each in &archives {
        let entries: Vec<(&str, u32, Vec<u8>)> = each
            .resources
            .iter()
            .map(|(_, path, kind, bytes)| (path.as_str(), class(kind), bytes.clone()))
            .collect();
        client = client.archive_bytes(
            &format!("{}.arc", each.path.replace('\\', "/")),
            archive(&entries),
        );
    }
    let lists = lists(&archives);
    let entries: Vec<(&str, u32, Vec<u8>)> = lists
        .iter()
        .map(|(path, kind, bytes)| (path.as_str(), *kind, bytes.clone()))
        .collect();
    client
        .archive_bytes("system/ala.arc", archive(&entries))
        .archive_bytes(
            "ui/spot_names.arc",
            archive(&[(
                "ui\\00_message\\common\\spot_name",
                class("rGUIMessage"),
                spot_names(),
            )]),
        )
}

#[rstest]
#[case::plain(TileAt { row: 0, column: 3, floor: 0, variant: 0 }, IdTexture::Plain, "rm000_m00_0003_0000")]
#[case::an_id_texture(TileAt { row: 1, column: 0, floor: 6, variant: 0 }, IdTexture::Id, "rm000_m00_0100_0600_ID")]
#[case::a_variant(TileAt { row: 10, column: 8, floor: 0, variant: 8 }, IdTexture::Plain, "rm000_m00_1008_0008")]
fn a_tile_s_archive_is_named_by_its_row_column_floor_and_variant(
    #[case] at: TileAt,
    #[case] texture: IdTexture,
    #[case] name: &str,
) {
    assert_eq!(tile_name("rm000_m00", at, texture), name);
}

#[rstest]
#[case::no_floor(&[], 0)]
#[case::one(&[0], 1)]
#[case::many_with_repeats(&[0, 1, 1, 1, 5, 2], 6)]
fn a_setting_has_a_floor_for_each_number_to_its_largest(
    #[case] floors: &[u32],
    #[case] count: u32,
) {
    assert_eq!(floor_count(&setting(floors)), count);
}

#[rstest]
#[case::a_stage_s_map(Screen::Stage, 0.028_444_444)]
#[case::a_land_s_field_map(Screen::Field, 0.008_982_456)]
#[case::a_land_s_other_map(Screen::Land, 0.002_245_614)]
fn a_world_position_falls_on_the_map_by_its_scale_from_the_centre(
    #[case] screen: Screen,
    #[case] scale: f64,
) {
    assert!(
        (screen.scale() - scale).abs() < 1.0e-7,
        "{}",
        screen.scale()
    );
    let at = map_point(&setting(&[0]), screen, [1000.0, 99.0, -2000.0]);
    let expected = [512.0 + 1000.0 * scale, 256.0 - 2000.0 * scale];
    assert!((f64::from(at[0]) - expected[0]).abs() < 1.0e-3, "{at:?}");
    assert!((f64::from(at[1]) - expected[1]).abs() < 1.0e-3, "{at:?}");
}

fn info(another: &str, model: Option<&str>) -> Info {
    let none = || ResPtr(None);
    let sbc = || Sbc {
        scr: none(),
        eff: none(),
    };
    Info {
        stage_no: 200,
        model: ResPtr(model.map(|path| ResourceRef {
            class: Text::from("rScheduler"),
            path: Text::from(path),
        })),
        filter: none(),
        sbc: Array([sbc(), sbc(), sbc()]),
        navi_mesh: none(),
        way_point: none(),
        occ: none(),
        start_pos: none(),
        cmr_prm_lst_fld: none(),
        cmr_prm_lst_evt: none(),
        pos: Array([F32(0.0); 3]),
        ang: F32(0.0),
        sce_load_flag: 0,
        flag: 0,
        weather_stage_info: none(),
        weather_param_info_tbl: none(),
        weather_param_efc_info: none(),
        wep: none(),
        stage_light_schdl: none(),
        epv: none(),
        epv_index_always: 0,
        epv_index_day: 0,
        epv_index_night: 0,
        zone_list: Array([none(), none(), none(), none()]),
        zone_indoor_scr: none(),
        zone_indoor_efc: none(),
        day_night_light_chg_frame: F32(0.0),
        day_night_fog_chg_frame: F32(0.0),
        sky_infinite_light_group_type: 0,
        zone_unit_ctrl: Array([none(), none(), none()]),
        zone_status: none(),
        sound_zone: Array([none(), none(), none()]),
        eq_length: Array([F32(0.0); 4]),
        sound_info: none(),
        effect_schdl: none(),
        lantern_schdl: none(),
        is_craft_stage: Bool(false),
        location: none(),
        grass_visible_percent_mul_value: F32(0.0),
        grass_fade_begin_distance: F32(0.0),
        grass_fade_end_distance: F32(0.0),
        performance_flag: 0,
        another_map_name: Text::from(another),
    }
}

#[rstest]
#[case::another_map_s_name("rm000_m01", Some("scr\\lb\\lb000\\sdl\\lb000_m00"), Some("rm000_m01"))]
#[case::the_model_s_file_name("", Some("scr\\lb\\lb000\\sdl\\lb000_m00"), Some("lb000_m00"))]
#[case::lestania_fd000_alias("", Some("scr\\fd\\sdl\\fd000_m00"), Some("field000_m00"))]
#[case::lestania_sfd000_m00("", Some("scr\\sfd\\sfd000\\sdl\\sfd000_m00"), Some("sfield000_m00"))]
#[case::lestania_sfd000_m01("", Some("scr\\sfd\\sfd000\\sdl\\sfd000_m01"), Some("sfield000_m00"))]
#[case::lestania_sfd000_m02("", Some("scr\\sfd\\sfd000\\sdl\\sfd000_m02"), Some("sfield000_m00"))]
#[case::neither("", None, None)]
fn a_stage_s_map_is_its_other_map_or_its_model_s_name(
    #[case] another: &str,
    #[case] model: Option<&str>,
    #[case] map: Option<&str>,
) {
    assert_eq!(map_name(&info(another, model)).as_deref(), map);
}

#[test]
fn the_catalogue_lists_each_stage_s_map_and_each_land_s() {
    let (records, tree) = records_of(&map_client(&[0, 1]));
    let catalogue = objects::catalogue(&records, &tree);
    let maps: Vec<(String, String, String)> = catalogue
        .objects
        .iter()
        .filter(|object| object.kind == Kind::Map)
        .map(|object| {
            (
                object.id.clone(),
                object.name.clone(),
                object.detail.clone(),
            )
        })
        .collect();
    assert_eq!(
        maps.first(),
        Some(&(
            MAP.to_owned(),
            STAGE_NAME.to_owned(),
            format!("stage {STAGE}")
        ))
    );
    assert_eq!(maps.len(), 1 + 2 * LANDS.len());
    assert_eq!(catalogue.map_stages.get(MAP), Some(&vec![STAGE]));
}

fn planned(floors: &[u32]) -> MapPlan {
    let (records, tree) = records_of(&map_client(floors));
    field_map::plan(&records, &tree, MAP, &[STAGE]).expect("the map is planned")
}

#[test]
fn a_map_s_floors_tiles_spots_and_points_are_planned() {
    let plan = planned(&[0, 1]);
    let floors: Vec<(String, usize)> = plan
        .floors
        .iter()
        .map(|floor| (floor.label(), floor.tiles.len()))
        .collect();
    assert_eq!(
        floors,
        [("floor 0".to_owned(), 2), ("floor 1".to_owned(), 1)]
    );
    assert!(
        plan.notes
            .iter()
            .any(|note| note == "Floor 1: 1/2 client tiles present"),
        "{:?}",
        plan.notes
    );
    assert!(plan.lines.is_empty(), "{:?}", plan.lines);
    let names: Vec<&str> = plan.marks.iter().map(|mark| mark.name.as_str()).collect();
    assert_eq!(names, ["Well", "Gate", "spot 9"]);
    let gate = &plan.marks[1];
    let scale = Screen::Stage.scale();
    #[expect(clippy::cast_possible_truncation, reason = "the test's pixels")]
    let expected = [
        (512.0 + 1000.0 * scale) as f32,
        (256.0 + 2000.0 * scale) as f32,
    ];
    assert_eq!(gate.at, expected);
    assert!(plan.files.files.iter().all(|file| file.entry.is_some()));
    assert!(
        plan.files.summary.starts_with("6 files found, 0 missing"),
        "{}",
        plan.files.summary
    );
}

#[rstest]
#[case::the_first_floor(0, &["Well", "Gate"])]
#[case::the_second_floor(1, &["Gate", "spot 9"])]
#[case::no_such_floor(5, &["Gate"])]
fn a_floor_shows_its_own_marks_and_those_of_every_floor(
    #[case] floor: usize,
    #[case] names: &[&str],
) {
    let plan = planned(&[0, 1]);
    let shown: Vec<&str> = plan
        .marks_on(floor)
        .into_iter()
        .map(|at| plan.marks[at].name.as_str())
        .collect();
    assert_eq!(shown, names);
}

#[rstest]
#[case::on_the_mark(0.0, Some("Gate"))]
#[case::within_reach(3.0, Some("Gate"))]
#[case::out_of_reach(30.0, None)]
fn the_mark_under_the_pointer_is_the_nearest_within_reach(
    #[case] off: f32,
    #[case] found: Option<&str>,
) {
    let plan = planned(&[0, 1]);
    let gate = plan.marks[1].at;
    let at = plan.mark_at(0, [gate[0] + off, gate[1]], 4.0);
    assert_eq!(at.map(|at| plan.marks[at].name.as_str()), found);
}

#[test]
fn a_map_whose_archive_is_not_tagged_is_refused_with_why() {
    let (records, tree) = records_of(&stage_client());
    let refused = field_map::plan(&records, &tree, MAP, &[STAGE]).expect_err("refused");
    assert!(refused.contains("its archive list ala\\"), "{refused}");
}

#[test]
fn a_map_chosen_in_the_objects_pane_is_drawn_in_the_2d_tab() {
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("the cipher keys");
    explorer.state.open(client_of(
        Arc::new(map_client(&[0, 1]).source()),
        VersionList::Absent,
        None,
    ));
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1200.0, 900.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, explorer: &mut Explorer| explorer.ui(ui), explorer);
    harness.run_steps(8);
    harness.get_by_role_and_label(Role::Tab, "Objects").click();
    harness.run_steps(4);
    harness.get_by_label_contains("Maps 7").click();
    harness.run_steps(4);
    harness
        .get_by_label_contains(&format!("{STAGE_NAME} ({MAP}, stage {STAGE})"))
        .click();
    harness.run_steps(8);
    harness.get_by_label_contains("2 floors, 3 marks; drawn in the 2D tab");
    harness.get_by_role_and_label(Role::Tab, "2D").click();
    harness.run_steps(8);
    harness.get_by_role_and_label(Role::Image, "Map");
    harness.get_by_label_contains("2 marks on this floor");
    let map = harness.state().state.game.map.as_ref().expect("planned");
    assert!(
        map.images
            .iter()
            .flatten()
            .all(|image| matches!(image, Some(Ok(_)))),
        "every tile decoded"
    );
    harness.state_mut().state.show_floor(1);
    harness.run_steps(4);
    harness.get_by_label_contains("2 marks on this floor");
    harness.get_by_label_contains("Floor 1: 1/2 client tiles present");
    harness.state_mut().state.pick_mark(Some(2));
    harness.run_steps(4);
    harness.get_by_label_contains("Picked: spot 9");
    harness.get_by_label_contains("mFloorNo 1");
}

#[test]
fn map_plan_ids_are_monotonic_across_reallocated_plans() {
    let (records, tree) = records_of(&map_client(&[0, 1]));
    let first = field_map::plan(&records, &tree, MAP, &[STAGE]).expect("first plan");
    let first_id = first.plan_id;
    drop(first);
    let second = field_map::plan(&records, &tree, MAP, &[STAGE]).expect("second plan");
    assert!(
        second.plan_id > first_id,
        "expected monotonic plan_id, got {} then {}",
        first_id,
        second.plan_id
    );
}

#[test]
fn map_spot_stage_list_filters_unlisted_stages_and_reports_listed_missing() {
    let msl = MapSpotStageList::V0(SpotStages {
        data: List(vec![SpotStage {
            stage_no: i32::try_from(STAGE).expect("fits"),
        }]),
    })
    .write(Layout::Pc)
    .expect("msl writes");
    let client = map_client(&[0]).archive_bytes(
        "ui/gui_cmn.arc",
        archive(&[(
            "scr\\msd\\mapSpotStageList",
            class("rMapSpotStageList"),
            msl,
        )]),
    );
    let (records, tree) = records_of(&client);
    let plan = field_map::plan(&records, &tree, MAP, &[STAGE, 202]).expect("plan succeeds");
    assert!(
        plan.lines.is_empty(),
        "unlisted stage 202 must be skipped silently: {:?}",
        plan.lines
    );
    assert!(plan.marks.iter().any(|m| m.name == "Gate"));

    let msl_with_202 = MapSpotStageList::V0(SpotStages {
        data: List(vec![SpotStage { stage_no: 202 }]),
    })
    .write(Layout::Pc)
    .expect("msl writes");
    let client_missing =
        map_client(&[0]).loose("ui/gui_cmn/scr/msd/mapSpotStageList.msl", msl_with_202);
    let (records, tree) = records_of(&client_missing);
    let plan = field_map::plan(&records, &tree, MAP, &[202]).expect("plan succeeds");
    assert!(
        plan.lines
            .iter()
            .any(|line| line.contains("stage 202's spots")),
        "listed stage with missing msd should report: {:?}",
        plan.lines
    );
}

#[test]
fn lestania_fallback_names_merge_into_land_map_without_duplicates() {
    let mut land_names = BTreeMap::new();
    land_names.insert(1, "Lestania".to_owned());
    let stages = vec![
        (100, "fd000_m00".to_owned()),
        (101, "field000_m00".to_owned()),
        (110, "sfd000_m00".to_owned()),
        (111, "sfd000_m01".to_owned()),
        (112, "sfd000_m02".to_owned()),
    ];
    let objects = field_map::objects(&stages, &BTreeMap::new(), &land_names);
    assert_eq!(objects.len(), 2 * LANDS.len());
    assert!(objects.iter().all(|o| !o.id.contains("fd000")));
    assert!(
        objects
            .iter()
            .any(|o| o.id == "field000_m00" && o.name == "Lestania")
    );
}

#[test]
fn live_markers_toggle_and_focus_pin_center_in_2d_tab() {
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("the cipher keys");
    explorer.state.open(client_of(
        Arc::new(map_client(&[0, 1]).source()),
        VersionList::Absent,
        None,
    ));
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1200.0, 900.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, explorer: &mut Explorer| explorer.ui(ui), explorer);
    harness.run_steps(8);
    harness.get_by_role_and_label(Role::Tab, "Objects").click();
    harness.run_steps(4);
    harness.get_by_label_contains("Maps 7").click();
    harness.run_steps(4);
    harness
        .get_by_label_contains(&format!("{STAGE_NAME} ({MAP}, stage {STAGE})"))
        .click();
    harness.run_steps(8);
    harness.get_by_role_and_label(Role::Tab, "2D").click();
    harness.run_steps(6);

    assert!(
        harness
            .state()
            .state
            .game
            .map
            .as_ref()
            .expect("planned")
            .show_markers
    );
    harness.get_by_label("Show Markers").click();
    harness.run_steps(4);
    assert!(
        !harness
            .state()
            .state
            .game
            .map
            .as_ref()
            .expect("planned")
            .show_markers
    );

    harness.state_mut().state.focus_map_pin(MapFocusPin {
        map_pos_x: 120.0,
        map_pos_y: 80.0,
        label: "Warp Target".to_owned(),
    });
    harness.run_steps(6);
    let map = harness.state().state.game.map.as_ref().expect("planned");
    assert!(!map.focus_pending, "focus_pending must clear after framing");
    assert!(map.view.zoom >= 0.5, "zoom was {}", map.view.zoom);
    let expected_pan_x = (512.0 - 120.0) * map.view.zoom;
    let expected_pan_y = (256.0 - 80.0) * map.view.zoom;
    assert!(
        (map.view.pan[0] - expected_pan_x).abs() < 1.0,
        "pan x {} vs {expected_pan_x}",
        map.view.pan[0]
    );
    assert!(
        (map.view.pan[1] - expected_pan_y).abs() < 1.0,
        "pan y {} vs {expected_pan_y}",
        map.view.pan[1]
    );
}
