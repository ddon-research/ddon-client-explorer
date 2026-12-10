#![expect(
    clippy::expect_used,
    reason = "test helpers fail the test through expect"
)]
//! `map export`: resolving stage numbers, `stNNNN`, and map names from archive lists, stitching
//! floor tiles into PNG, rendering `--markers`, and refusing missing floors/clients/stages.

use ddon_cli::{Context, Failure, run};
use ddon_client::archive_list::{
    ArchiveList, ArchiveListArray, ArchiveListNode, ArchiveListTag, ListBlock, SPLIT_MASK, tag_id,
};
use ddon_client::core::{JAMCRC, RelOffset, Resource};
use ddon_client::dti::{ResPathId, type_id_of_class};
use ddon_client::gui_message::{GuiMessage, Index, Package};
use ddon_client::map::spot::{MapSpotData, Spot, Spots};
use ddon_client::map::{
    FieldMapData, FieldMapPoint, FieldMapPoints, GuiMapSetting, MapData, MapSetting,
};
use ddon_client::tbl2::types::{Array, Bool, F32, List};
use ddon_client::{Layout, Text};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::{archive, texture};
use ddon_client_test::fixture::stage::{Collision, STAGE, files as stage_files};
use rstest::rstest;
use std::collections::BTreeMap;
use std::path::Path;
use tempfile::TempDir;

const MAP_NAME: &str = "m00";

fn class(name: &str) -> u32 {
    type_id_of_class(name).expect("DTI class")
}

struct MapArchive {
    name: String,
    path: String,
    resources: Vec<(&'static str, String, &'static str, Vec<u8>)>,
}

fn build_lists(archives: &[MapArchive]) -> Vec<(String, u32, Vec<u8>)> {
    let mut by_list: BTreeMap<u32, Vec<&MapArchive>> = BTreeMap::new();
    for each in archives {
        by_list
            .entry(tag_id(&each.name) & SPLIT_MASK)
            .or_default()
            .push(each);
    }
    by_list
        .into_iter()
        .map(|(number, items)| {
            let (mut tags, mut data, mut offset) = (Vec::new(), Vec::new(), 0_u32);
            for item in items {
                let nodes: Vec<ArchiveListNode> = item
                    .resources
                    .iter()
                    .map(|(res_id, path, kind, _)| ArchiveListNode {
                        search_id: JAMCRC.checksum(res_id.as_bytes()),
                        tag_id: tag_id(&item.name),
                        res_id: ResPathId::of(class(kind), path.as_bytes()).0,
                        dbg_res_data: 0,
                    })
                    .collect();
                let path_len = u32::try_from(item.path.len() + 1).expect("short");
                tags.push(ArchiveListTag {
                    arc_path: RelOffset(Some(offset)),
                    tag_id: tag_id(&item.name),
                    group: 0,
                    kind: 0,
                    node_num: u32::try_from(nodes.len()).expect("few"),
                    node_array: RelOffset(Some(offset + path_len)),
                });
                offset += path_len + 0x18 * u32::try_from(nodes.len()).expect("few");
                data.push(ListBlock::Path(Text::from(item.path.as_str())));
                data.push(ListBlock::Nodes(nodes));
            }
            let list = ArchiveListArray::V11(ArchiveList {
                magic_no: 0,
                conv_hash: 0,
                target_tag_no: u16::try_from(number).expect("<128"),
                tags,
                data,
            })
            .write(Layout::Pc)
            .expect("writes ala");
            (
                format!("ala\\{number:02x}"),
                class("rArchiveListArray"),
                list,
            )
        })
        .collect()
}

fn build_spot_names() -> Vec<u8> {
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
    .expect("writes spot_name")
}

fn build_map_setting() -> Vec<u8> {
    GuiMapSetting::V6(MapSetting {
        center: Array([F32(16.0), F32(8.0)]),
        floor_base_id: 0,
        floor_base_size_id: 0,
        texture_num_x: 2,
        texture_num_y: 1,
        rect: [0; 4],
        foundation_scale: F32(0.0),
        offset_pos_x: F32(0.0),
        offset_pos_y: F32(0.0),
        use_id_tex: Bool(false),
        data: List(vec![
            MapData {
                shape: None,
                floor_id: 0,
            },
            MapData {
                shape: None,
                floor_id: 1,
            },
        ]),
    })
    .write(Layout::Pc)
    .expect("writes gmp")
}

fn build_field_points() -> Vec<u8> {
    FieldMapData::V18(FieldMapPoints {
        data: List(vec![FieldMapPoint {
            kind: 7,
            mess_id: 5,
            id: 1,
            stage_no: -1,
            point: Array([F32(0.0), F32(0.0)]),
            world_pos: Array([F32(0.0), F32(0.0), F32(0.0)]),
            disp_wide_map: Bool(true),
            quest_id: 0,
        }]),
    })
    .write(Layout::Pc)
    .expect("writes fmd")
}

fn build_spots() -> Vec<u8> {
    MapSpotData::V0(Spots {
        data: List(vec![Spot {
            pos: Array([F32(200.0), F32(0.0), F32(0.0)]),
            mess_id: 3,
            floor_no: 0,
            group_no: 0,
            floor_check: Bool(false),
        }]),
    })
    .write(Layout::Pc)
    .expect("writes msd")
}

fn build_map_archives() -> Vec<MapArchive> {
    let setting = build_map_setting();
    let points = build_field_points();
    let spots = build_spots();

    let folder = format!("ui\\02_map\\map\\{MAP_NAME}");
    let tile_arc = |suffix: &str, with_points: bool| {
        let name = format!("{MAP_NAME}_{suffix}");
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
            name: MAP_NAME.to_owned(),
            path: format!("{folder}\\{MAP_NAME}"),
            resources: vec![(
                "RES_ID_M00_GMP",
                format!("{folder}\\{MAP_NAME}"),
                "rGUIMapSetting",
                setting,
            )],
        },
        tile_arc("0000_0000", true),
        tile_arc("0001_0000", false),
        tile_arc("0000_0100", false),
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

fn install_map_client() -> TempDir {
    let map_archives = build_map_archives();
    let mut client = SyntheticClient::pc(None);
    for (path, bytes) in stage_files(Collision::None).archives {
        client = client.archive_bytes(path, bytes);
    }
    for each in &map_archives {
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
    let lists = build_lists(&map_archives);
    let list_entries: Vec<(&str, u32, Vec<u8>)> = lists
        .iter()
        .map(|(path, kind, bytes)| (path.as_str(), *kind, bytes.clone()))
        .collect();
    client = client
        .archive_bytes("system/ala.arc", archive(&list_entries))
        .archive_bytes(
            "ui/spot_names.arc",
            archive(&[(
                "ui\\00_message\\common\\spot_name",
                class("rGUIMessage"),
                build_spot_names(),
            )]),
        );

    let root = TempDir::new().expect("tempdir");
    for file in client.install_files() {
        let path = root.path().join(&file.path);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        std::fs::write(path, file.bytes).expect("write");
    }
    root
}

fn run_args(args: &[&str], client_dir: Option<&Path>) -> (Result<(), Failure>, String) {
    let client_from_env = match client_dir {
        Some(dir) => ClientFolder::resolve(Some(dir.as_os_str().to_owned()), Path::is_dir),
        None => ClientFolder::Unavailable(Unavailable::NotNamed),
    };
    let context = Context {
        renderer: ddon_render::Renderer::new,
        client_from_env,
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    };
    let mut out = Vec::new();
    let argv = std::iter::once("ddon-client-explorer").chain(args.iter().copied());
    let result = run(argv, &context, &mut out);
    (result, String::from_utf8(out).expect("UTF-8"))
}

#[rstest]
#[case::by_stage_number("7", None, false, "floor 0\tvariant 0\tsize 32x16\ttiles 2\tmarkers 0")]
#[case::by_st_prefix(
    "st0007",
    Some("1"),
    false,
    "floor 1\tvariant 0\tsize 32x16\ttiles 1\tmarkers 0"
)]
#[case::by_map_name_with_markers(
    "m00",
    Some("0"),
    true,
    "floor 0\tvariant 0\tsize 32x16\ttiles 2\tmarkers 2"
)]
fn map_export_stitches_floor_and_markers(
    #[case] target: &str,
    #[case] floor: Option<&str>,
    #[case] markers: bool,
    #[case] expected_summary: &str,
) {
    let root = install_map_client();
    let rom = root.path().join("nativePC/rom");
    let out_png = root.path().join("map.png");

    let mut args = vec![
        "map",
        "export",
        target,
        "-c",
        rom.to_str().expect("UTF-8"),
        "--tile-side",
        "16",
        "-o",
        out_png.to_str().expect("UTF-8"),
    ];
    if let Some(f) = floor {
        args.push("--floor");
        args.push(f);
    }
    if markers {
        args.push("--markers");
    }

    let (res, printed) = run_args(&args, None);
    assert!(res.is_ok(), "{res:?}: {printed}");
    assert!(printed.contains(expected_summary), "{printed}");

    let img = image::open(&out_png).expect("valid PNG");
    assert_eq!((img.width(), img.height()), (32, 16));
}

#[test]
fn map_export_refuses_missing_client_stage_and_floor() {
    // Missing client
    let (res, _) = run_args(&["map", "export", "7"], None);
    assert!(matches!(res, Err(Failure::Refused(_))));

    let root = install_map_client();
    let rom = root.path().join("nativePC/rom");

    // Unknown stage number
    let (res, _) = run_args(
        &[
            "map",
            "export",
            "9999",
            "--client",
            rom.to_str().expect("UTF-8"),
        ],
        None,
    );
    assert!(matches!(res, Err(Failure::Refused(_))));

    // Missing floor
    let (res, _) = run_args(
        &[
            "map",
            "export",
            "m00",
            "--floor",
            "9",
            "--client",
            rom.to_str().expect("UTF-8"),
        ],
        None,
    );
    assert!(matches!(res, Err(Failure::Refused(_))));
}
