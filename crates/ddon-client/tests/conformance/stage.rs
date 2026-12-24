//! The stage classes: their files are counted by version status, the layouts, adjoin lists,
//! stage infos, stage lists, navigation meshes, layout groups, object parameter tables,
//! location lists, edit stage lists, stage-custom files and parts, map settings, field maps, map
//! spots, stage connections and joints, field area lists, skies and star catalogs (whose PS4 layout is the PC's) cross to the PS4 and back, and every collision mesh writes back byte for byte with its
//! derived ranges left out. The White Dragon Temple (stage 200) is followed from its stage info
//! to its references, its locations, its sky and stars, its navigation mesh, its layout groups, its objects'
//! models, its name's message and its schedulers' units; an event's timeline gives its camera, subtitles and actors; and every
//! scheduler's and navigation mesh's data is checked.

use crate::support::{Stripped, dti_id, every_file_writes_back_stripped, rom, shown, walked};
use ddon_client::Layout;
use ddon_client::collision::{Collision, CollisionVersion};
use ddon_client::container::{Archive, Cipher};
use ddon_client::core::Resource;
use ddon_client::grass::Grass;
use ddon_client::dti::{ResPathId, ResourcePath, type_id_of_class};
use ddon_client::layout_group::{GroupParam, LayoutGroupParamList};
use ddon_client::location::LocationData;
use ddon_client::navigation::{NavigationMesh, Warning};
use ddon_client::om_param::OmParamTable;
use ddon_client::scheduler::{Problem, Schedule, Scheduler, Unit, Value};
use ddon_client::sky::{Sky, StarCatalog};
use ddon_client::stage_info::StageInfo;
use ddon_client::stage_list::StageList;
use crate::support::rayon::prelude::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Each class whose ranges derive from the rest of the model, with its file's model written
/// with those left out.
const STRIPPED: [(&str, Stripped); 1] = [(Collision::CLASS, |bytes| {
    let Ok(mut collision) = Collision::read(bytes, Layout::Pc) else {
        return None;
    };
    let CollisionVersion::V2011120600(mesh) = &mut collision.version else {
        return None;
    };
    for part in &mut mesh.parts {
        part.leaf_index = None;
        part.triangle_index = None;
        part.vertex_index = None;
    }
    Some(collision.write(Layout::Pc))
})];

#[test]
#[ignore = "milestone: every stage file with derived fields"]
fn every_ranged_file_writes_back_without_its_derived_fields() {
    every_file_writes_back_stripped(&STRIPPED);
}

/// The file whose path under `rom` is `relative`.
fn rom_file(rom: &Path, relative: &str) -> Vec<u8> {
    crate::support::read(rom.join(relative)).expect("the file reads")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// st0200.sti's references: the member, the class and the path.
const STAGE_200: [(&str, &str, &str); 27] = [
    ("mprModel", "rScheduler", r"scr\lb\lb000\sdl\lb000_m00"),
    ("mprFilter", "rScheduler", r"scr\lb\lb000\sdl\lb000_f00"),
    ("mprScrSbc[0]", "rCollision", r"scr\lb\lb000\collision\lb000_00_h00"),
    ("mprEffSbc[0]", "rCollision", r"scr\lb\lb000\collision\lb000_00_e00"),
    ("mprScrSbc[1]", "rCollision", r"scr\lb\lb000\collision\lb000_00_h01"),
    ("mprEffSbc[1]", "rCollision", r"scr\lb\lb000\collision\lb000_00_e01"),
    ("mprNaviMesh", "rNavigationMesh", r"scr\lb\lb000\etc\lb000_nav"),
    ("mprOCC", "rOccluderEx", r"scr\lb\lb000\etc\lb000_occ00"),
    ("mprStartPos", "rStartPos", r"scr\st0200\etc\st0200"),
    ("mprCmrPrmLstEvt", "rCameraParamList", r"scr\st0200\etc\st0200_evt"),
    ("mpWeatherStageInfo", "rWeatherStageInfo", r"scr\sky\w_st_def"),
    ("mpWeatherParamInfoTbl", "rWeatherParamInfoTbl", r"scr\sky\w_param_def"),
    ("mpWeatherParamEfcInfo", "rWeatherParamEfcInfo", r"effect\wep\w_sky_0200"),
    ("mpStageLightSchdl", "rScheduler", r"scr\lb\lb000\sdl\lb000_l00"),
    ("mprEpv", "rEffectProvider", r"effect\epv\st\st\st0200\p_st0200_00"),
    ("mpZoneList[0]", "rZone", r"effect\zon\st\c_st0200_00"),
    ("mpZoneIndoorScr", "rZone", r"scr\lb\lb000\etc\lb000_indoor00"),
    ("mpZoneUnitCtrl[0]", "rZone", r"scr\lb\lb000\etc\lb000_om00"),
    ("mpZoneUnitCtrl[1]", "rZone", r"scr\lb\lb000\etc\lb000_light00"),
    ("mpZoneUnitCtrl[2]", "rZone", r"scr\lb\lb000\etc\lb000_scr00"),
    ("mprSoundZone[0]", "rZone", r"sound\se\st\st0200\occ_st0200"),
    ("mprSoundZone[1]", "rZone", r"sound\se\st\st0200\seg_st0200"),
    ("mprSoundZone[2]", "rZone", r"sound\se\st\st0200\tri_st0200"),
    ("mprSoundInfo", "rSoundAreaInfo", r"sound\etc\st0200\st0200"),
    ("mprEffectSchdl", "rScheduler", r"effect\sdl\li\s_li_cm"),
    ("mprLanternSchdl", "rScheduler", r"effect\sdl\la\s_la_cm"),
    ("mprLocation", "rLocationData", r"scr\st0200\etc\st0200"),
];

#[test]
fn stage_200_s_hub_names_its_resources() {
    let Some(rom) = rom() else {
        return;
    };
    let bytes = rom_file(&rom, "stage/st0200/st0200/scr/st0200/etc/st0200.sti");
    let info = match StageInfo::read(&bytes, Layout::Pc).expect("reads") {
        StageInfo::V81(info) => Some(info),
        StageInfo::V74(_) | StageInfo::Unknown { .. } => None,
    }
    .expect("st0200.sti is of version 81");
    assert_eq!(info.stage_no, 200);
    let found: Vec<(&str, String, String)> = info
        .references()
        .iter()
        .map(|reference| {
            let resource = reference.resource;
            let path = reference
                .resource_path()
                .expect("a class the table names");
            assert_eq!(
                type_id_of_class(&text(resource.class.as_bytes())),
                Some(path.type_id)
            );
            (
                reference.member,
                text(resource.class.as_bytes()),
                text(path.path.as_bytes()),
            )
        })
        .collect();
    let expected: Vec<(&str, String, String)> = STAGE_200
        .iter()
        .map(|&(member, class, path)| (member, class.to_owned(), path.to_owned()))
        .collect();
    assert_eq!(found, expected);
    eprintln!(
        "conformance: st0200.sti: {} references, each a class and a path",
        found.len()
    );
}

#[test]
fn stage_200_s_locations_read_and_write_back() {
    let Some(rom) = rom() else {
        return;
    };
    let bytes = rom_file(&rom, "stage/st0200/st0200/scr/st0200/etc/st0200.lcd");
    let model = LocationData::read(&bytes, Layout::Pc).expect("reads");
    let data = &model
        .locations()
        .expect("st0200.lcd is of version 16")
        .data
        .0;
    let safe = data.iter().filter(|location| location.safe_zone.0).count();
    let messages: Vec<u16> = data.iter().map(|location| location.message_no).collect();
    eprintln!(
        "conformance: st0200.lcd: {} locations, {safe} safe zones, messages {messages:?}",
        data.len(),
    );
    assert_eq!((messages.as_slice(), safe), ([534, 535, 536].as_slice(), 0));
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[test]
fn stage_200_s_sky_and_stars_read_and_write_back() {
    let Some(rom) = rom() else {
        return;
    };
    let folder = "stage/st0200/st0200/scr/sky";
    let bytes = rom_file(&rom, &format!("{folder}/st_all_sky_F.sky"));
    let sky = Sky::read(&bytes, Layout::Pc).expect("reads");
    let params = sky.params().expect("st_all_sky_F.sky is of version 6");
    let textures = [&params.sun_texture, &params.moon_texture].map(|path| text(path.as_bytes()));
    assert_eq!(textures, [r"scr\sky\sun", r"scr\sky\moon_BM"]);
    assert_eq!(sky.write(Layout::Pc), Ok(bytes));
    let bytes = rom_file(&rom, &format!("{folder}/ddstar.stc"));
    let catalog = StarCatalog::read(&bytes, Layout::Pc).expect("reads");
    let stars = &catalog.stars().expect("ddstar.stc is of version 0").stars.0;
    assert_eq!(stars.len(), 9110);
    assert_eq!(catalog.write(Layout::Pc), Ok(bytes));
    eprintln!(
        "conformance: st_all_sky_F.sky: latitude {}, obliquity {}, textures {textures:?}; \
         ddstar.stc: {} stars",
        params.latitude.0,
        params.obliquity.0,
        stars.len()
    );
}

#[test]
fn stage_200_s_objects_name_their_models_by_id() {
    let Some(rom) = rom() else {
        return;
    };
    let bytes = rom_file(&rom, "game_common/obj/om/pmparam.omp");
    let table = match OmParamTable::read(&bytes, Layout::Pc).expect("reads") {
        OmParamTable::V56(table) => Some(table),
        OmParamTable::V54(_) | OmParamTable::Unknown { .. } => None,
    }
    .expect("pmparam.omp is of version 56");
    let model = table.by_om_id(502_612).expect("unit 502612").model;
    let r_model = type_id_of_class("rModel").expect("rModel's id");
    assert_eq!(model.type_id(), r_model);
    let archive = crate::support::read(rom.join("om/om502612.arc")).expect("the unit's archive reads");
    let cipher = Cipher::pc().expect("the PC key");
    let archive = match Archive::read(&archive, &cipher).expect("it opens") {
        Archive::Resources(archive) => Some(archive),
        Archive::Ids(_) => None,
    }
    .expect("an archive of resources");
    let named: Vec<String> = archive
        .entries
        .iter()
        .filter(|entry| {
            let info = entry.info();
            ResPathId::of(info.type_id, info.path_text().as_bytes()) == model
        })
        .map(|entry| entry.info().path_text())
        .collect();
    assert_eq!(named, [r"obj\om\om502610\model\om522612"]);
    eprintln!(
        "conformance: pmparam.omp: {} records; unit 502612's model is {}",
        table.records.0.len(),
        named[0]
    );
}

#[test]
fn stage_200_is_the_list_s_message_1() {
    let Some(rom) = rom() else {
        return;
    };
    let bytes = rom_file(&rom, "base/scr/stage_list.slt");
    let list = match StageList::read(&bytes, Layout::Pc).expect("reads") {
        StageList::V34(list) => Some(list),
        StageList::V26(_) | StageList::Unknown { .. } => None,
    }
    .expect("stage_list.slt is of version 34");
    let info = list.by_stage_no(200).expect("stage 200");
    assert_eq!((info.message_id, info.stage_type), (1, 1));
    eprintln!(
        "conformance: stage_list.slt: {} stages; stage 200 is message 1",
        list.stages.0.len()
    );
}

fn schedule(bytes: &[u8]) -> Schedule {
    match Scheduler::read(bytes, Layout::Pc).expect("reads") {
        Scheduler::V22(schedule) => Some(schedule),
        Scheduler::Unknown { .. } => None,
    }
    .expect("a scheduler of version 22")
}

/// The non-null resource values of the units' property `name`.
fn resources(units: &[Unit], name: &str) -> Vec<ResourcePath> {
    units
        .iter()
        .filter_map(|unit| unit.property(name))
        .flat_map(|track| &track.keys)
        .filter_map(|key| match &key.value {
            Value::Resource(Some(resource)) => Some(ResourcePath {
                type_id: resource.type_id,
                path: resource.path.clone(),
            }),
            _ => None,
        })
        .collect()
}

/// How many units each class has.
fn by_class(units: &[Unit]) -> BTreeMap<u32, usize> {
    let mut classes = BTreeMap::new();
    for unit in units {
        *classes.entry(unit.dti_id).or_default() += 1;
    }
    classes
}

#[test]
fn stage_200_s_schedulers_place_its_models_and_lights() {
    let Some(rom) = rom() else {
        return;
    };
    let folder = "stage/st0200/st0200/scr/lb/lb000/sdl";
    let models = schedule(&rom_file(&rom, &format!("{folder}/lb000_m00.sdl"),
    ));
    let units = models.units();
    assert_eq!((models.tracks.len(), units.len()), (925, 90));
    let r_model = type_id_of_class("rModel").expect("rModel's id");
    let placed = resources(&units, "mpModel");
    assert!(placed.iter().all(|model| model.type_id == r_model));
    let count = |part: &str| {
        placed
            .iter()
            .filter(|model| text(model.path.as_bytes()).contains(part))
            .count()
    };
    assert_eq!(
        (
            placed.len(),
            count("lb000_00_md"),
            count("_w0"),
            count("_shadow")
        ),
        (86, 74, 3, 9)
    );
    let lights = schedule(&rom_file(&rom, &format!("{folder}/lb000_l00.sdl"),
    ));
    let units = lights.units();
    let classes = [
        ("uBlinkPointLight", 99),
        ("uDayNightPointLight", 19),
        ("uPointLightExt", 5),
        ("uSpotLightExt", 5),
        ("sShadow", 1),
    ];
    let expected: BTreeMap<u32, usize> = classes
        .iter()
        .map(|&(class, count)| (dti_id(class), count))
        .collect();
    assert_eq!(by_class(&units), expected);
    assert!(units.iter().all(|unit| unit.class().is_some()));
    let by_name: BTreeMap<&str, usize> = units.iter().fold(BTreeMap::new(), |mut map, unit| {
        if let Some(name) = unit.class() {
            *map.entry(name).or_default() += 1;
        }
        map
    });
    assert_eq!(by_name, BTreeMap::from(classes));
    eprintln!(
        "conformance: lb000_m00.sdl: 925 tracks, 90 units, 86 models; lb000_l00.sdl: 129 \
         light units"
    );
}

/// The first key's resource of the unit's property `name`, as its class's id and its path.
fn first_resource(unit: &Unit, name: &str) -> Option<(u32, String)> {
    let track = unit.property(name)?;
    match &track.keys.first()?.value {
        Value::Resource(Some(resource)) => {
            Some((resource.type_id, text(resource.path.as_bytes())))
        }
        _ => None,
    }
}

/// How many keys the unit's property `name` holds, 0 without it.
fn keys(unit: &Unit, name: &str) -> usize {
    unit.property(name).map_or(0, |track| track.keys.len())
}

#[test]
fn an_event_s_timeline_gives_its_camera_subtitles_and_actors() {
    let Some(rom) = rom() else {
        return;
    };
    let file = "event/st0120/st0120ev045/event/st0120/ev045/st0120ev045.sdl";
    let timeline = schedule(&rom_file(&rom, file));
    let units = timeline.units();
    let of = |class: &str| -> Vec<&Unit> {
        units
            .iter()
            .filter(|unit| unit.dti_id == dti_id(class))
            .collect()
    };
    let cameras = of("uOfsMotionCamera");
    assert_eq!(cameras.len(), 1);
    assert_eq!(
        first_resource(cameras[0], "mpCameraList"),
        Some((0x39c5_2040, r"event\st0120\ev045\list\camera\camera".to_owned()))
    );
    assert_eq!(
        (keys(cameras[0], "mCut"), keys(cameras[0], "mFrame")),
        (15, 15)
    );
    let telops = of("uGUITelop");
    assert_eq!(telops.len(), 1);
    assert_eq!(
        first_resource(telops[0], "MessageResource"),
        Some((0x242b_b29a, r"ui\00_message\event\st0120\ev045".to_owned()))
    );
    assert_eq!(keys(telops[0], "MessageIndex"), 18);
    let actors: Vec<_> = of("uDDOActorModelPl")
        .iter()
        .map(|actor| {
            (
                first_resource(actor, "mpMotionList"),
                keys(actor, "mOffsetPos") > 0,
            )
        })
        .collect();
    let motion = |name: &str| {
        Some((
            0x7682_0d81,
            format!(r"event\st0120\ev045\list\motion\{name}"),
        ))
    };
    assert_eq!(
        actors,
        [(motion("pl_000"), true), (motion("npc0002_000"), true)]
    );
    eprintln!("conformance: st0120ev045.sdl: the camera, the subtitles and 2 actors");
}

#[test]
fn every_scheduler_s_data_is_checked() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let files: Vec<&PathBuf> = paths
        .iter()
        .filter(|path| path.extension().is_some_and(|extension| extension == "sdl"))
        .collect();
    // The files are read in parallel; their outcomes keep the paths' order, so the first that
    // fails is the first in path order.
    let checked: Vec<_> = files
        .par_iter()
        .map(|path| {
            crate::support::read(path).map(|bytes| {
                Scheduler::read(&bytes, Layout::Pc).map(|scheduler| match scheduler {
                    Scheduler::V22(schedule) => {
                        let units: Vec<(u32, Option<&'static str>)> = schedule
                            .units()
                            .into_iter()
                            .map(|unit| (unit.dti_id, unit.class()))
                            .collect();
                        Some((scheduler_warnings(&schedule), units))
                    }
                    Scheduler::Unknown { .. } => None,
                })
            })
        })
        .collect();
    let mut counts = BTreeMap::<(&str, String), usize>::new();
    let mut unit_classes = BTreeMap::<u32, Option<&'static str>>::new();
    let mut events = 0;
    for (path, outcome) in files.iter().zip(checked) {
        let group = if shown(path, &rom).replace('\\', "/").starts_with("event/") {
            events += 1;
            "event"
        } else {
            "other"
        };
        let (warnings, units) = outcome
            .expect("the file reads")
            .expect("reads")
            .expect("a scheduler of version 22");
        for kind in warnings {
            *counts.entry((group, kind)).or_default() += 1;
        }
        for (id, class) in units {
            unit_classes.insert(id, class);
        }
    }
    let named_units = unit_classes.values().filter(|class| class.is_some()).count();
    eprintln!(
        "conformance: rScheduler data checks: {} files ({events} event timelines), {} warnings, \
         {named_units} of {} unit class ids named",
        files.len(),
        counts.values().sum::<usize>(),
        unit_classes.len(),
    );
    for ((group, kind), count) in &counts {
        eprintln!("conformance: rScheduler data check: {group}: {kind}: {count}");
    }
    assert_eq!((files.len(), events), (2476, 538));
    assert!(counts.is_empty(), "unexpected scheduler warnings: {counts:?}");
    assert_eq!((named_units, unit_classes.len()), (63, 64));
}

/// What each of a schedule's data warnings is.
fn scheduler_warnings(schedule: &Schedule) -> Vec<String> {
    let warnings = schedule.warnings().into_iter();
    warnings
        .map(|warning| match warning.problem {
            Problem::UnknownClass { type_id } => format!("an unknown class {type_id:08x}"),
        })
        .collect()
}

/// The box around stage 200's four collision meshes, in centimetres: each axis's least and
/// greatest vertex.
fn stage_200_collision_box(rom: &Path) -> [(f32, f32); 3] {
    let mut bounds = [(f32::INFINITY, f32::NEG_INFINITY); 3];
    for part in ["h00", "e00", "h01", "e01"] {
        let file = format!("stage/st0200/st0200/scr/lb/lb000/collision/lb000_00_{part}.sbc");
        let collision =
            Collision::read(&rom_file(rom, &file), Layout::Pc).expect("reads");
        let mesh = match collision.version {
            CollisionVersion::V2011120600(mesh) => Some(mesh),
            CollisionVersion::Unknown { .. } => None,
        }
        .expect("a collision mesh of version 2011120600");
        for vertex in &mesh.vertices {
            for (axis, value) in bounds.iter_mut().zip([vertex.x, vertex.y, vertex.z]) {
                *axis = (axis.0.min(value), axis.1.max(value));
            }
        }
    }
    bounds
}

#[test]
fn stage_200_s_navigation_mesh_matches_its_collision() {
    let Some(rom) = rom() else {
        return;
    };
    let bytes = rom_file(&rom, "stage/st0200/st0200/scr/lb/lb000/etc/lb000_nav.nav",
    );
    let navigation = NavigationMesh::read(&bytes, Layout::Pc).expect("reads");
    let mesh = navigation.mesh().expect("lb000_nav.nav is of version 33");
    let (vertices, polygons) = (mesh.vertices(), mesh.polygons());
    assert_eq!((vertices.len(), polygons.len()), (3817, 5370));
    let bounds = stage_200_collision_box(&rom);
    let metres = bounds.map(|(least, most)| ((least / 100.0).round(), (most / 100.0).round()));
    assert_eq!(metres, [(-155.0, 185.0), (25.0, 238.0), (-182.0, 271.0)]);
    // Every vertex but six lies inside the collision's box; those six, two rows of three
    // across an 8-metre strip at a height of 127 to 129 metres, lie 3.6 to 8.7 metres west of
    // it, past its least x and inside its other bounds.
    let (inside, west): (Vec<&[f32; 3]>, Vec<&[f32; 3]>) =
        vertices.iter().partition(|vertex| {
            vertex
                .iter()
                .zip(bounds)
                .all(|(value, (least, most))| (least..=most).contains(value))
        });
    let (least_x, _) = bounds[0];
    let past = |vertex: &[f32; 3]| (least_x - vertex[0]) / 100.0;
    assert_eq!(west.len(), 6);
    assert!(west.iter().all(|vertex| (3.6..8.8).contains(&past(vertex))
        && vertex[1..]
            .iter()
            .zip(bounds.into_iter().skip(1))
            .all(|(value, (least, most))| (least..=most).contains(value))));
    assert_eq!(mesh.warnings(), []);
    eprintln!(
        "conformance: lb000_nav.nav: {} vertices, {} polygons; {} vertices inside stage 200's \
         collision box, {} up to {:.1} m west of it",
        vertices.len(),
        polygons.len(),
        inside.len(),
        west.len(),
        west.iter().map(|vertex| past(vertex)).fold(0.0, f32::max)
    );
}

#[test]
fn every_navigation_mesh_s_data_is_checked() {
    let Some((_, paths)) = walked() else {
        return;
    };
    let files: Vec<&PathBuf> = paths
        .iter()
        .filter(|path| path.extension().is_some_and(|extension| extension == "nav"))
        .collect();
    // The files are read in parallel; their outcomes keep the paths' order, so the first that
    // fails is the first in path order.
    let checked: Vec<_> = files
        .par_iter()
        .map(|path| {
            crate::support::read(path).map(|bytes| {
                NavigationMesh::read(&bytes, Layout::Pc).map(|navigation| {
                    let mesh = navigation.mesh()?;
                    let kinds = mesh.warnings().into_iter().map(|warning| match warning {
                        Warning::Vertex { .. } => "a polygon's vertex past the vertices",
                        Warning::Link { .. } => "a link naming no node",
                        Warning::Object { .. } => "a quad tree object naming no node",
                    });
                    Some((mesh.vertices().len(), mesh.polygons().len(), kinds.collect()))
                })
            })
        })
        .collect();
    let mut counts = BTreeMap::<&str, usize>::new();
    let (mut vertices, mut polygons) = (0, 0);
    for mesh in checked {
        let mesh: Option<(usize, usize, Vec<&str>)> =
            mesh.expect("the file reads").expect("reads");
        let Some((mesh_vertices, mesh_polygons, kinds)) = mesh else {
            *counts.entry("a version with no layout").or_default() += 1;
            continue;
        };
        vertices += mesh_vertices;
        polygons += mesh_polygons;
        for kind in kinds {
            *counts.entry(kind).or_default() += 1;
        }
    }
    eprintln!(
        "conformance: rNavigationMesh data checks: {} files, {vertices} vertices, {polygons} \
         polygons, {} warnings",
        files.len(),
        counts.values().sum::<usize>()
    );
    for (kind, count) in &counts {
        eprintln!("conformance: rNavigationMesh data check: {kind}: {count}");
    }
    assert_eq!(files.len(), 438);
}

/// Stage 200's layout group files and a second stage's, with their groups, ids and area hit
/// shapes.
const LAYOUT_GROUPS: [(&str, [usize; 3]); 4] = [
    ("stage/st0200/st0200/scr/st0200/etc/st0200_s.gpl", [10, 10, 0]),
    ("stage/st0200/st0200/scr/st0200/etc/st0200_p.gpl", [15, 15, 0]),
    ("stage/st0200/st0200/scr/st0200/etc/st0200_n.gpl", [14, 14, 0]),
    ("stage/st0960/st0960/scr/st0960/etc/st0960_t.gpl", [11, 9, 0]),
];

#[test]
fn stage_200_s_layout_groups_read_and_export() {
    let Some(rom) = rom() else {
        return;
    };
    for (file, expected) in LAYOUT_GROUPS {
        let bytes = rom_file(&rom, file);
        let model = LayoutGroupParamList::read(&bytes, Layout::Pc).expect("reads");
        let groups = &model.list().expect("a file of version 64").groups;
        for group in groups {
            let json = serde_json::to_string(group).expect("the group exports");
            let back: GroupParam = serde_json::from_str(&json).expect("and imports");
            assert_eq!(&back, group);
        }
        let ids = groups.iter().map(|group| group.ids.0.len()).sum();
        let shapes = groups.iter().map(|group| group.shapes().count()).sum();
        eprintln!(
            "conformance: {file}: {} groups, {ids} ids, {shapes} area hit shapes, quests {:?}",
            groups.len(),
            groups
                .iter()
                .map(|group| group.quest_no)
                .collect::<std::collections::BTreeSet<_>>()
        );
        assert_eq!([groups.len(), ids, shapes], expected, "{file}");
        assert_eq!(model.write(Layout::Pc), Ok(bytes), "{file}");
    }
}

#[test]
fn stage_200_s_grass_reads_and_writes_back() {
    let Some(rom) = rom() else {
        return;
    };
    let mut fields = Vec::new();
    for part in ["00", "01", "02"] {
        let file = format!("stage/st0200/st0200/scr/lb/lb000/model/grass/lb000_{part}.grs");
        let bytes = rom_file(&rom, &file);
        let model = Grass::read(&bytes, Layout::Pc).expect("reads");
        if let Grass::V4048(field) = &model {
            let textures = field
                .settings
                .0
                .iter()
                .filter(|setting| setting.albedo_map.0.is_some())
                .count();
            fields.push((
                field.dummy,
                field.vertices.len(),
                field.vertices.stride(),
                field.clusters.0.len(),
                field.settings.0.len(),
                textures,
            ));
        }
        assert_eq!(model.write(Layout::Pc), Ok(bytes), "{file}");
    }
    // Each file: the header's dummy, the vertices and their stride, the clusters, the
    // settings and those of them with an albedo texture.
    let expected = [
        (0xcdcd, 1648, 8, 4, 8, 3),
        (0xcdcd, 11288, 8, 104, 8, 2),
        (0xcdcd, 4560, 8, 43, 8, 2),
    ];
    assert_eq!(fields, expected);
}

#[test]
fn an_occluder_gives_its_quads_and_writes_back() {
    use ddon_client::occluder::Occluder;
    let Some(rom) = rom() else {
        return;
    };
    let file = "stage/st0940/st0940/scr/rm/rm004/etc/st940_0.occ";
    let bytes = crate::support::read(rom.join(file)).expect("reads");
    let model = Occluder::read(&bytes, Layout::Pc).expect("reads");
    let active = match &model {
        Occluder::V3411(quads) => quads.quads.0.iter().map(|quad| quad.active.0).collect(),
        Occluder::Unknown { .. } => vec![],
    };
    assert_eq!(active, [true; 3]);
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[test]
fn a_plant_tree_file_gives_its_trees_and_writes_back() {
    use ddon_client::plant_tree::PlantTree;
    let Some(rom) = rom() else {
        return;
    };
    let file = "stage/st0952/st0952/scr/st0952/etc/st0952.plt";
    let bytes = crate::support::read(rom.join(file)).expect("reads");
    let model = PlantTree::read(&bytes, Layout::Pc).expect("reads");
    let trees: Vec<(u32, usize)> = match &model {
        PlantTree::V2(trees) => trees
            .trees
            .iter()
            .map(|tree| (tree.om_id, tree.points.0.len()))
            .collect(),
        PlantTree::Unknown { .. } => vec![],
    };
    // Six trees standing at 84 points; the first is object 500440, at nine.
    let points: usize = trees.iter().map(|tree| tree.1).sum();
    assert_eq!((trees.len(), points), (6, 84));
    assert_eq!(trees.first(), Some(&(500_440, 9)));
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[test]
fn stage_100_discovers_all_24_sector_archives_and_resolves_sector_models() {
    use crate::support::ddon_client_fs::FsSource;
    use ddon_client::index::{ArchiveIndex, SourceName, StageLayouts, stage_tree_with};
    use ddon_client::resolve::{ClientArchives, Status};
    use std::collections::BTreeSet;

    let Some(rom) = rom() else {
        return;
    };
    let native = rom.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let source = FsSource::archives(&rom);
    let native_source = FsSource::folder(&native);
    let cipher = Cipher::pc().expect("the PC key suits Blowfish");
    let mut archives = vec![
        SourceName::Archive("base.arc".to_owned()),
        SourceName::Archive("ui/gui_cmn.arc".to_owned()),
        SourceName::Archive("stage/st0100/st0100.arc".to_owned()),
    ];
    for idx in 0..24 {
        archives.push(SourceName::Archive(format!(
            "stage/st0100/st0100_{idx:02}.arc"
        )));
    }
    let index = ArchiveIndex::build(&source, &archives, &cipher, ddon_client_test::conformance::PC);
    let tree = stage_tree_with(
        ClientArchives {
            index: &index,
            source: &source,
            cipher: &cipher,
            own: None,
        },
        Some(&native_source),
        None,
        100,
        StageLayouts::Skip,
    )
    .expect("stage 100 resolves");

    let resolved_models: BTreeSet<String> = tree
        .tree
        .walk()
        .into_iter()
        .filter(|placed| {
            placed.node.status() == Status::Resolved
                && matches!(&placed.node.edge, Some(ddon_client::deps::Edge::SchedulerUnit { prop, .. }) if prop == "mpModel")
        })
        .map(|placed| placed.node.key.to_string())
        .collect();
    assert!(
        resolved_models.contains("scr\\fd\\model\\ma\\ma000_00_md00.mod"),
        "expected sector 00 HD model in {resolved_models:?}"
    );
    assert!(
        resolved_models.contains("scr\\fd\\model\\ma\\ma000_01_md00.mod"),
        "expected sector 00 second HD model in {resolved_models:?}"
    );
    assert!(
        resolved_models.contains("scr\\fd\\model\\ma\\ja012_00_md00.mod"),
        "expected sector 23 HD model in {resolved_models:?}"
    );
    assert!(
        resolved_models.len() >= 24,
        "expected >= 24 sector models, got {}",
        resolved_models.len()
    );
}
