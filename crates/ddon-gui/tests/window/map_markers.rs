//! Map marker export kinds, `disp_wide_map` land filtering, OBB `-9999` floor matching, and
//! `data_areas` `MapFocusPin` world-to-map projection & world warp routing.

use crate::common::records_of;
use ddon_client::Layout;
use ddon_client::Text;
use ddon_client::archive_list::{
    ArchiveList, ArchiveListArray, ArchiveListNode, ArchiveListTag, ListBlock, SPLIT_MASK, tag_id,
};
use ddon_client::core::{JAMCRC, RelOffset, Resource};
use ddon_client::dti::{ResPathId, type_id_of_class};
use ddon_client::framed::{
    AreaInfo, AreaInfoStage, AreaInfoStageV2, AreaInfoV2, LandInfo, LandInfoV2, RAreaInfoCAreaInfo,
    RAreaInfoStageCAreaInfoStage, RLandInfoCLandInfo, RLandInfoCLandInfoCLandAreaInfo,
};
use ddon_client::gui_message::{GuiMessage, Index, Package};
use ddon_client::layout_group::AreaHitShape;
use ddon_client::map::spot::{MapSpotData, Spot, Spots};
use ddon_client::map::{
    FieldMapData, FieldMapPoint, FieldMapPoints, GuiMapSetting, MapData, MapSetting,
};
use ddon_client::stage_info::{Info, Sbc, StageInfo};
use ddon_client::tbl2::types::{Array, Bool, F32, List, ResPtr, ResourceRef};
use ddon_client::tbl2::{CWarpLocation, Tbl2Body, WarpLocation};
use ddon_client::zone::{Obb, Shape, ShapeKind};
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::{ArchiveEntry, archive, texture};
use ddon_client_test::fixture::start_pos::two_positions;
use ddon_export::map_stitch::MarkerKind;
use ddon_gui::export_io::markers_for_floor;
use ddon_gui::field_map::{self, Screen, map_point};
use ddon_gui::objects::{self, Kind};
use ddon_gui::objects_panel::data_areas;
use std::collections::BTreeMap;

#[derive(Clone)]
struct AlaSpec<'a> {
    name: &'a str,
    arc_path: &'a str,
    resources: Vec<(&'a str, &'a str, &'a str)>,
}

fn class(name: &str) -> u32 {
    type_id_of_class(name).expect("DTI class")
}

fn ala_archive_bytes(archives: &[AlaSpec<'_>]) -> Vec<u8> {
    let mut by_split: BTreeMap<u32, Vec<&AlaSpec<'_>>> = BTreeMap::new();
    for spec in archives {
        by_split
            .entry(tag_id(spec.name) & SPLIT_MASK)
            .or_default()
            .push(spec);
    }
    let entries: Vec<(&'static str, u32, Vec<u8>)> = by_split
        .into_iter()
        .map(|(num, specs)| {
            let (mut tags, mut blocks, mut offset) = (Vec::new(), Vec::new(), 0_u32);
            for spec in specs {
                let nodes: Vec<ArchiveListNode> = spec
                    .resources
                    .iter()
                    .map(|(res_id, path, cls)| ArchiveListNode {
                        search_id: JAMCRC.checksum(res_id.as_bytes()),
                        tag_id: tag_id(spec.name),
                        res_id: ResPathId::of(class(cls), path.as_bytes()).0,
                        dbg_res_data: 0,
                    })
                    .collect();
                let plen = u32::try_from(spec.arc_path.len() + 1).expect("short");
                tags.push(ArchiveListTag {
                    arc_path: RelOffset(Some(offset)),
                    tag_id: tag_id(spec.name),
                    group: 0,
                    kind: 0,
                    node_num: u32::try_from(nodes.len()).expect("few"),
                    node_array: RelOffset(Some(offset + plen)),
                });
                offset += plen + 0x18 * u32::try_from(nodes.len()).expect("few");
                blocks.push(ListBlock::Path(Text::from(spec.arc_path)));
                blocks.push(ListBlock::Nodes(nodes));
            }
            let bytes = ArchiveListArray::V11(ArchiveList {
                magic_no: 0,
                conv_hash: 0,
                target_tag_no: u16::try_from(num).expect("u16"),
                tags,
                data: blocks,
            })
            .write(Layout::Pc)
            .expect("ala writes");
            let path: &'static str = Box::leak(format!("ala\\{num:02x}").into_boxed_str());
            (path, class("rArchiveListArray"), bytes)
        })
        .collect();
    archive(&entries)
}

fn gmd(lines: &[&str], keys: &[(&str, u32)]) -> Vec<u8> {
    GuiMessage::V10302(Package {
        language_id: 0,
        update_time: 0,
        package_name: Text::from("spot_name"),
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
    })
    .write(Layout::Pc)
    .expect("gmd")
}

fn simple_setting(center: [f32; 2], nx: u32, ny: u32, data: Vec<MapData>) -> MapSetting {
    MapSetting {
        center: Array(center.map(F32)),
        floor_base_id: 0,
        floor_base_size_id: 0,
        texture_num_x: nx,
        texture_num_y: ny,
        rect: [0; 4],
        foundation_scale: F32(0.0),
        offset_pos_x: F32(0.0),
        offset_pos_y: F32(0.0),
        use_id_tex: Bool(false),
        data: List(data),
    }
}

fn obb_shape(center: [f32; 3], extent: [f32; 3]) -> AreaHitShape {
    AreaHitShape {
        name: Text::from("floor"),
        check_angle: 0.0,
        check_range: 0.0,
        check_toward: 0.0,
        angle_flag: Bool(false),
        toward_flag: Bool(false),
        shape_type: 9,
        zone: Some(Shape {
            decay: 1.0,
            is_native_data: 0,
            kind: ShapeKind::Obb(Obb {
                obb: [
                    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, center[0],
                    center[1], center[2], 1.0, extent[0], extent[1], extent[2], 0.0,
                ],
                decay_y: 1.0,
                decay_z: 1.0,
                is_enable_extended_decay: 0,
            }),
        }),
    }
}

fn stage_info_bytes(stage_no: i32, model_path: &str) -> Vec<u8> {
    let none = || ResPtr(None);
    let sbc = || Sbc {
        scr: none(),
        eff: none(),
    };
    StageInfo::V81(Box::new(Info {
        stage_no,
        model: ResPtr(Some(ResourceRef {
            class: Text::from("rScheduler"),
            path: Text::from(model_path),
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
        another_map_name: Text::from(""),
    }))
    .write(Layout::Pc)
    .expect("sti")
}

fn land_and_dungeon_fmd() -> Vec<u8> {
    FieldMapData::V18(FieldMapPoints {
        data: List(vec![
            FieldMapPoint {
                kind: 7,
                mess_id: 1,
                id: 10,
                stage_no: -1,
                point: Array([F32(0.0), F32(0.0)]),
                world_pos: Array([F32(-10000.0), F32(0.0), F32(-10000.0)]),
                disp_wide_map: Bool(true),
                quest_id: 0,
            },
            FieldMapPoint {
                kind: 12,
                mess_id: 2,
                id: 11,
                stage_no: -1,
                point: Array([F32(0.0), F32(0.0)]),
                world_pos: Array([F32(5000.0), F32(0.0), F32(5000.0)]),
                disp_wide_map: Bool(false),
                quest_id: 0,
            },
        ]),
    })
    .write(Layout::Pc)
    .expect("fmd")
}

fn land_and_dungeon_specs() -> Vec<AlaSpec<'static>> {
    vec![
        AlaSpec {
            name: "sfield000_m00",
            arc_path: "ui\\02_map\\map\\sfield000\\sfield000_m00",
            resources: vec![(
                "RES_ID_SFIELD000_M00_GMP",
                "ui\\02_map\\map\\sfield000\\sfield000_m00",
                "rGUIMapSetting",
            )],
        },
        AlaSpec {
            name: "sfield000_m00_0000_0000",
            arc_path: "ui\\02_map\\map\\sfield000\\sfield000_m00_0000_0000",
            resources: vec![
                (
                    "RES_ID_MAP00_TEX",
                    "ui\\02_map\\map\\sfield000\\sfield000_m00_0000_0000",
                    "rTexture",
                ),
                (
                    "RES_ID_MAP00_FMD",
                    "ui\\02_map\\map\\sfield000\\sfield000_m00_0000_0000",
                    "rFieldMapData",
                ),
            ],
        },
        AlaSpec {
            name: "field000_m00",
            arc_path: "ui\\02_map\\map\\field000\\field000_m00",
            resources: vec![(
                "RES_ID_FIELD000_M00_GMP",
                "ui\\02_map\\map\\field000\\field000_m00",
                "rGUIMapSetting",
            )],
        },
        AlaSpec {
            name: "field000_m00_0000_0000",
            arc_path: "ui\\02_map\\map\\field000\\field000_m00_0000_0000",
            resources: vec![
                (
                    "RES_ID_MAP00_TEX",
                    "ui\\02_map\\map\\field000\\field000_m00_0000_0000",
                    "rTexture",
                ),
                (
                    "RES_ID_MAP00_FMD",
                    "ui\\02_map\\map\\field000\\field000_m00_0000_0000",
                    "rFieldMapData",
                ),
            ],
        },
        AlaSpec {
            name: "rm110_m01",
            arc_path: "ui\\02_map\\map\\rm110\\rm110_m01",
            resources: vec![(
                "RES_ID_RM110_M01_GMP",
                "ui\\02_map\\map\\rm110\\rm110_m01",
                "rGUIMapSetting",
            )],
        },
        AlaSpec {
            name: "rm110_m01_0000_0000",
            arc_path: "ui\\02_map\\map\\rm110\\rm110_m01_0000_0000",
            resources: vec![(
                "RES_ID_MAP00_TEX",
                "ui\\02_map\\map\\rm110\\rm110_m01_0000_0000",
                "rTexture",
            )],
        },
        AlaSpec {
            name: "rm110_m01_0000_0100",
            arc_path: "ui\\02_map\\map\\rm110\\rm110_m01_0000_0100",
            resources: vec![(
                "RES_ID_MAP00_TEX",
                "ui\\02_map\\map\\rm110\\rm110_m01_0000_0100",
                "rTexture",
            )],
        },
        AlaSpec {
            name: "st0418_msd",
            arc_path: "scr\\msd\\st0418",
            resources: vec![("RES_ID_SPOT_NAME_MSD", "scr\\msd\\st0418", "rMapSpotData")],
        },
    ]
}

fn add_field_archives(
    client: SyntheticClient,
    folder: &str,
    gmp: &[u8],
    fmd: &[u8],
) -> SyntheticClient {
    let base = format!("ui/02_map/map/{folder}");
    let win_base = base.replace('/', "\\");
    let tile_arc = format!("{base}_0000_0000.arc");
    let tile_path = Box::leak(format!("{win_base}_0000_0000").into_boxed_str());
    let gmp_path = Box::leak(win_base.into_boxed_str());
    client
        .archive(
            &format!("{base}.arc"),
            &[ArchiveEntry {
                path: gmp_path,
                class: "rGUIMapSetting",
                bytes: gmp.to_vec(),
            }],
        )
        .archive(
            &tile_arc,
            &[
                ArchiveEntry {
                    path: tile_path,
                    class: "rTexture",
                    bytes: texture(),
                },
                ArchiveEntry {
                    path: tile_path,
                    class: "rFieldMapData",
                    bytes: fmd.to_vec(),
                },
            ],
        )
}

fn add_dungeon_archives(client: SyntheticClient) -> SyntheticClient {
    let gmp_dungeon = GuiMapSetting::V6(simple_setting(
        [512.0, 512.0],
        1,
        1,
        vec![
            MapData {
                shape: Some(obb_shape([0.0, 100.0, 0.0], [500.0, 100.0, 500.0])),
                floor_id: 0,
            },
            MapData {
                shape: Some(obb_shape([0.0, 1000.0, 0.0], [500.0, 100.0, 500.0])),
                floor_id: 1,
            },
        ],
    ))
    .write(Layout::Pc)
    .expect("gmp");
    let msd = MapSpotData::V0(Spots {
        data: List(vec![
            Spot {
                pos: Array([F32(0.0), F32(120.0), F32(0.0)]),
                mess_id: 1,
                floor_no: -9999,
                group_no: -9999,
                floor_check: Bool(true),
            },
            Spot {
                pos: Array([F32(0.0), F32(1020.0), F32(0.0)]),
                mess_id: 2,
                floor_no: -9999,
                group_no: -9999,
                floor_check: Bool(true),
            },
        ]),
    })
    .write(Layout::Pc)
    .expect("msd");
    client
        .archive(
            "ui/02_map/map/rm110/rm110_m01.arc",
            &[ArchiveEntry {
                path: "ui\\02_map\\map\\rm110\\rm110_m01",
                class: "rGUIMapSetting",
                bytes: gmp_dungeon,
            }],
        )
        .archive(
            "ui/02_map/map/rm110/rm110_m01_0000_0000.arc",
            &[ArchiveEntry {
                path: "ui\\02_map\\map\\rm110\\rm110_m01_0000_0000",
                class: "rTexture",
                bytes: texture(),
            }],
        )
        .archive(
            "ui/02_map/map/rm110/rm110_m01_0000_0100.arc",
            &[ArchiveEntry {
                path: "ui\\02_map\\map\\rm110\\rm110_m01_0000_0100",
                class: "rTexture",
                bytes: texture(),
            }],
        )
        .archive(
            "scr/msd/st0418.arc",
            &[ArchiveEntry {
                path: "scr\\msd\\st0418",
                class: "rMapSpotData",
                bytes: msd,
            }],
        )
}

fn land_and_dungeon_client() -> SyntheticClient {
    let fmd = land_and_dungeon_fmd();
    let gmp_field = GuiMapSetting::V6(simple_setting(
        [512.0, 512.0],
        1,
        1,
        vec![MapData {
            shape: None,
            floor_id: 0,
        }],
    ))
    .write(Layout::Pc)
    .expect("gmp");
    let spot_names = gmd(
        &["Major Hub", "Hidden Cave"],
        &[("SPOT_NAME_1", 0), ("SPOT_NAME_2", 1)],
    );
    let client = SyntheticClient::pc(None)
        .archive_bytes(
            "system/ala.arc",
            ala_archive_bytes(&land_and_dungeon_specs()),
        )
        .archive(
            "ui/gui_cmn.arc",
            &[ArchiveEntry {
                path: "ui\\00_message\\common\\spot_name",
                class: "rGUIMessage",
                bytes: spot_names,
            }],
        );
    let client = add_field_archives(client, "sfield000/sfield000_m00", &gmp_field, &fmd);
    let client = add_field_archives(client, "field000/field000_m00", &gmp_field, &fmd);
    add_dungeon_archives(client)
}

#[test]
fn plan_filters_land_disp_wide_map_hits_obb_floors_and_tags_marker_kinds() {
    let client = land_and_dungeon_client();
    let (records, tree) = records_of(&client);

    // Land map (`sfield000_m00`) filters `!disp_wide_map` and tags `.fmd` points as FieldPoint.
    let sfield_plan = field_map::plan(&records, &tree, "sfield000_m00", &[]).expect("sfield plan");
    assert_eq!(sfield_plan.marks.len(), 1);
    assert_eq!(sfield_plan.marks[0].name, "Major Hub");
    assert_eq!(sfield_plan.marks[0].kind, MarkerKind::FieldPoint);
    let exported = markers_for_floor(&sfield_plan, 0);
    assert_eq!(exported.len(), 1);
    assert_eq!(exported[0].kind, MarkerKind::FieldPoint);

    // Field map (`field000_m00`) keeps both `.fmd` points.
    let field_plan = field_map::plan(&records, &tree, "field000_m00", &[]).expect("field plan");
    assert_eq!(field_plan.marks.len(), 2);

    // OBB `-9999` floor hit-testing places each spot on its matching floor only.
    let dungeon_plan = field_map::plan(&records, &tree, "rm110_m01", &[418]).expect("rm110 plan");
    assert_eq!(dungeon_plan.marks[0].kind, MarkerKind::Spot);
    assert_eq!(dungeon_plan.marks_on(0).len(), 1);
    assert_eq!(
        dungeon_plan.marks[dungeon_plan.marks_on(0)[0]].name,
        "Major Hub"
    );
    assert_eq!(dungeon_plan.marks_on(1).len(), 1);
    assert_eq!(
        dungeon_plan.marks[dungeon_plan.marks_on(1)[0]].name,
        "Hidden Cave"
    );
}

fn warp_tables() -> [Vec<u8>; 5] {
    let world_wal = WarpLocation::V352(Tbl2Body {
        head: (),
        records: vec![CWarpLocation {
            id: 1,
            sort_no: 10,
            area_id: 1,
            spot_id: 450,
            stage_no: 200,
            pos_no: 7,
            map_pos_x: 134,
            map_pos_y: 226,
            icon_type: 1,
        }],
    })
    .write(Layout::Pc)
    .expect("world wal");
    let lobby_wal = WarpLocation::V352(Tbl2Body {
        head: (),
        records: vec![CWarpLocation {
            id: 1,
            sort_no: 0,
            area_id: 0,
            spot_id: 999,
            stage_no: 200,
            pos_no: 1,
            map_pos_x: 69,
            map_pos_y: 207,
            icon_type: 0,
        }],
    })
    .write(Layout::Pc)
    .expect("lobby wal");
    let ari = AreaInfo::V2(Box::new(AreaInfoV2 {
        area_info: List(vec![RAreaInfoCAreaInfo {
            area_id: 1,
            pos_x: -55,
            pos_y: -15,
        }]),
    }))
    .write(Layout::Pc)
    .expect("ari");
    let ars = AreaInfoStage::V2(Box::new(AreaInfoStageV2 {
        area_info_stage: List(vec![RAreaInfoStageCAreaInfoStage {
            stage_no: 200,
            area_id: 1,
        }]),
    }))
    .write(Layout::Pc)
    .expect("ars");
    let lai = LandInfo::V2(Box::new(LandInfoV2 {
        land_info: List(vec![RLandInfoCLandInfo {
            land_id: 1,
            area_array: List(vec![RLandInfoCLandInfoCLandAreaInfo { area_id: 1 }]),
        }]),
    }))
    .write(Layout::Pc)
    .expect("lai");
    [world_wal, lobby_wal, ari, ars, lai]
}

fn add_warp_maps(
    client: SyntheticClient,
    field_setting: &MapSetting,
    lobby_setting: &MapSetting,
) -> SyntheticClient {
    let fmd = FieldMapData::V18(FieldMapPoints {
        data: List(vec![FieldMapPoint {
            kind: 17,
            mess_id: 450,
            id: 0,
            stage_no: 200,
            point: Array([F32(0.0), F32(0.0)]),
            world_pos: Array([F32(-152_462.55), F32(5302.734), F32(-113_014.76)]),
            disp_wide_map: Bool(true),
            quest_id: 1,
        }]),
    })
    .write(Layout::Pc)
    .expect("fmd");
    client
        .archive(
            "ui/02_map/map/field000/field000_m00.arc",
            &[ArchiveEntry {
                path: "ui\\02_map\\map\\field000\\field000_m00",
                class: "rGUIMapSetting",
                bytes: GuiMapSetting::V6(field_setting.clone())
                    .write(Layout::Pc)
                    .expect("gmp"),
            }],
        )
        .archive(
            "ui/02_map/map/sfield000/sfield000_m00_0100_0000.arc",
            &[ArchiveEntry {
                path: "ui\\02_map\\map\\sfield000\\sfield000_m00_0100_0000",
                class: "rFieldMapData",
                bytes: fmd,
            }],
        )
        .archive(
            "ui/02_map/map/lb000/lb000_m00.arc",
            &[ArchiveEntry {
                path: "ui\\02_map\\map\\lb000\\lb000_m00",
                class: "rGUIMapSetting",
                bytes: GuiMapSetting::V6(lobby_setting.clone())
                    .write(Layout::Pc)
                    .expect("gmp"),
            }],
        )
}

fn warp_ala() -> Vec<u8> {
    ala_archive_bytes(&[
        AlaSpec {
            name: "field000_m00",
            arc_path: "ui\\02_map\\map\\field000\\field000_m00",
            resources: vec![(
                "RES_ID_FIELD000_M00_GMP",
                "ui\\02_map\\map\\field000\\field000_m00",
                "rGUIMapSetting",
            )],
        },
        AlaSpec {
            name: "lb000_m00",
            arc_path: "ui\\02_map\\map\\lb000\\lb000_m00",
            resources: vec![(
                "RES_ID_LB000_M00_GMP",
                "ui\\02_map\\map\\lb000\\lb000_m00",
                "rGUIMapSetting",
            )],
        },
    ])
}

fn warps_and_area_client(
    field_setting: &MapSetting,
    lobby_setting: &MapSetting,
) -> SyntheticClient {
    let [world_wal, lobby_wal, ari, ars, lai] = warp_tables();
    let client = SyntheticClient::pc(None)
        .archive_bytes("system/ala.arc", warp_ala())
        .archive(
            "stage/st0100/st0100.arc",
            &[ArchiveEntry {
                path: "scr\\fd\\st0100",
                class: "rStageInfo",
                bytes: stage_info_bytes(100, "scr\\fd\\sdl\\fd000_m00"),
            }],
        )
        .archive(
            "stage/st0200/st0200.arc",
            &[
                ArchiveEntry {
                    path: "scr\\lb\\st0200",
                    class: "rStageInfo",
                    bytes: stage_info_bytes(200, "scr\\lb\\lb000\\sdl\\lb000_m00"),
                },
                ArchiveEntry {
                    path: "scr\\st0200\\etc\\st0200",
                    class: "rStartPos",
                    bytes: two_positions().write(Layout::Pc).expect("stp"),
                },
            ],
        )
        .archive(
            "game_common.arc",
            &[
                ArchiveEntry {
                    path: "scr\\area_list",
                    class: "rAreaInfo",
                    bytes: ari,
                },
                ArchiveEntry {
                    path: "scr\\area_stage_list",
                    class: "rAreaInfoStage",
                    bytes: ars,
                },
                ArchiveEntry {
                    path: "scr\\land_list",
                    class: "rLandInfo",
                    bytes: lai,
                },
            ],
        )
        .archive(
            "ui/gui_cmn.arc",
            &[
                ArchiveEntry {
                    path: "ui\\03_warp\\warpLocationList",
                    class: "rWarpLocation",
                    bytes: world_wal,
                },
                ArchiveEntry {
                    path: "ui\\00_message\\common\\spot_name",
                    class: "rGUIMessage",
                    bytes: gmd(&["White Dragon Temple"], &[("SPOT_NAME_450", 0)]),
                },
            ],
        )
        .archive(
            "ui/uGUIRimWarp.arc",
            &[ArchiveEntry {
                path: "ui\\03_warp\\lobbyWarpLocationList",
                class: "rWarpLocation",
                bytes: lobby_wal,
            }],
        );
    add_warp_maps(client, field_setting, lobby_setting)
}

#[test]
fn data_areas_projects_world_warps_lobby_warps_and_areas_with_map_point() {
    let field_setting = simple_setting(
        [3072.0, 3584.0],
        9,
        11,
        vec![MapData {
            shape: None,
            floor_id: 0,
        }],
    );
    let lobby_setting = simple_setting(
        [512.0, 512.0],
        2,
        3,
        vec![MapData {
            shape: None,
            floor_id: 0,
        }],
    );
    let client = warps_and_area_client(&field_setting, &lobby_setting);
    let (records, tree) = records_of(&client);
    let cat = objects::catalogue(&records, &tree);

    let world_warp = cat
        .objects
        .iter()
        .find(|o| o.kind == Kind::Area && o.id == "warp:warpLocationList:1")
        .expect("world warp");
    let world_detail =
        data_areas::load_area_warp(&records, &tree, Some(&cat), world_warp).expect("world detail");
    assert_eq!(world_detail.map_id.as_deref(), Some("field000_m00"));
    let expected_field = map_point(
        &field_setting,
        Screen::Field,
        [-152_462.55, 5302.734, -113_014.76],
    );
    assert_eq!(world_detail.map_pos_x, Some(expected_field[0]));
    assert_eq!(world_detail.map_pos_y, Some(expected_field[1]));

    let lobby_warp = cat
        .objects
        .iter()
        .find(|o| o.kind == Kind::Area && o.id == "warp:lobbyWarpLocationList:1")
        .expect("lobby warp");
    let lobby_detail =
        data_areas::load_area_warp(&records, &tree, Some(&cat), lobby_warp).expect("lobby detail");
    assert_eq!(lobby_detail.map_id.as_deref(), Some("lb000_m00"));
    let expected_lobby = map_point(&lobby_setting, Screen::Stage, [-3.0, 0.0, 7.0]);
    assert_eq!(lobby_detail.map_pos_x, Some(expected_lobby[0]));
    assert_eq!(lobby_detail.map_pos_y, Some(expected_lobby[1]));

    let area = cat
        .objects
        .iter()
        .find(|o| o.kind == Kind::Area && o.id == "area:1")
        .expect("area");
    let area_detail =
        data_areas::load_area_warp(&records, &tree, Some(&cat), area).expect("area detail");
    assert_eq!(area_detail.map_id.as_deref(), Some("field000_m00"));
    assert_eq!(area_detail.map_pos_x, Some(expected_field[0]));
    assert_eq!(area_detail.map_pos_y, Some(expected_field[1]));
}
