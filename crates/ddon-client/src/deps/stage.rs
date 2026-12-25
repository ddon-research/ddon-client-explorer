//! The resources a stage's files name.
//!
//! - A stage info (`rStageInfo`) names its schedulers, collision meshes, navigation mesh,
//!   occluders, start positions, cameras, zones, weather files, effect provider, location list
//!   and sound files, each by a member that holds its class and path.
//! - A scheduler (`rScheduler`) names a resource in each key of a unit's resource-typed value
//!   track (`mpModel`, `mpGrass`, `mpEnvCubeTexture`…), by its class's DTI id and path.
//! - A layout (`rLayout`) places object units by their unit id (`cSetInfoCoord::mUnitID`),
//!   each of which is a record of the object parameter table (`rOmParam`) by its `mOmID`; that
//!   record names the unit's model, collision and other resources by `cResPath` id. A
//!   non-player character's or an enemy's record, and a record's quest flag, are placed and not
//!   followed.

use super::{Edge, Need, Reading, Reference, ReferenceError, ResourceKey};
use crate::Layout;
use crate::core::Resource;
use crate::dti::{ResPathId, type_id_of_class};
use crate::om_param::{OmParam, OmParamTable};
use crate::scheduler::{Scheduler, TrackType, Value};
use crate::stage_info::{Info, StageInfo};
use crate::stage_layout::{self, StageLayout};
use crate::tbl2::types::ResPtr;
use std::collections::{BTreeMap, BTreeSet};

/// `nDraw::MODE_DEFAULT` (`nDraw.h`): a unit or primitive drawn in the default pass.
pub const MODE_DEFAULT: u32 = 1;

/// Each unit in the scheduler `bytes` whose `mDrawMode` track is set, keyed by the unit's
/// track name; units without an `mDrawMode` property default to `7` (`uBaseModel::uBaseModel`).
///
/// # Errors
///
/// The scheduler does not read or has a version with no layout here.
pub fn scheduler_unit_draw_modes(
    bytes: &[u8],
    layout: Layout,
) -> Result<BTreeMap<String, u32>, ReferenceError> {
    let schedule = match Scheduler::read(bytes, layout)? {
        Scheduler::V22(schedule) => schedule,
        Scheduler::Unknown { version, .. } => {
            return Err(ReferenceError::Version {
                class: Scheduler::CLASS,
                version: version.into(),
            });
        }
    };
    let mut modes = BTreeMap::new();
    for unit in schedule.units() {
        let Some(name_text) = unit.track.track.name_text() else {
            continue;
        };
        let Some(track) = unit.property("mDrawMode") else {
            continue;
        };
        let mut combined: Option<u32> = None;
        for key in &track.keys {
            if let Value::Int(mode) = key.value {
                let bits = u32::from_ne_bytes(mode.to_ne_bytes());
                combined = Some(combined.map_or(bits, |acc| acc | bits));
            }
        }
        if let Some(mode) = combined {
            let name = String::from_utf8_lossy(name_text.as_bytes()).into_owned();
            modes
                .entry(name)
                .and_modify(|existing| *existing |= mode)
                .or_insert(mode);
        }
    }
    Ok(modes)
}

/// The object parameter table's path in the archives: the records a layout's object units
/// are looked up in.
pub const OM_PARAM: &str = "obj\\om\\pmparam";

/// What a stage info's member names: the edge, and the member.
struct Member<'a> {
    edge: Edge,
    pointer: &'a ResPtr,
}

const fn at(edge: Edge, pointer: &ResPtr) -> Member<'_> {
    Member { edge, pointer }
}

fn role(role: &str) -> String {
    role.to_owned()
}

/// The members of version 81 that name a resource, each with its edge.
fn members(info: &Info) -> Vec<Member<'_>> {
    let mut members = vec![
        at(
            Edge::Scheduler {
                role: role("model"),
            },
            &info.model,
        ),
        at(
            Edge::Scheduler {
                role: role("filter"),
            },
            &info.filter,
        ),
        at(Edge::NaviMesh, &info.navi_mesh),
        at(Edge::WayPoint, &info.way_point),
        at(Edge::Occluder, &info.occ),
        at(Edge::StartPos, &info.start_pos),
        at(Edge::Camera { role: role("fld") }, &info.cmr_prm_lst_fld),
        at(Edge::Camera { role: role("evt") }, &info.cmr_prm_lst_evt),
        at(
            Edge::Weather {
                role: role("stage info"),
            },
            &info.weather_stage_info,
        ),
        at(
            Edge::Weather {
                role: role("param info"),
            },
            &info.weather_param_info_tbl,
        ),
        at(
            Edge::Weather {
                role: role("param effect"),
            },
            &info.weather_param_efc_info,
        ),
        at(Edge::Weather { role: role("wep") }, &info.wep),
        at(
            Edge::Scheduler {
                role: role("light"),
            },
            &info.stage_light_schdl,
        ),
        at(Edge::EffectProvider, &info.epv),
        at(
            Edge::Zone {
                role: role("indoor scr"),
                index: None,
            },
            &info.zone_indoor_scr,
        ),
        at(
            Edge::Zone {
                role: role("indoor efc"),
                index: None,
            },
            &info.zone_indoor_efc,
        ),
        at(
            Edge::Zone {
                role: role("status"),
                index: None,
            },
            &info.zone_status,
        ),
        at(Edge::SoundArea, &info.sound_info),
        at(
            Edge::Scheduler {
                role: role("effect"),
            },
            &info.effect_schdl,
        ),
        at(
            Edge::Scheduler {
                role: role("lantern"),
            },
            &info.lantern_schdl,
        ),
        at(Edge::Location, &info.location),
    ];
    members.extend(indexed_members(info));
    members
}

/// The members of version 81 that are arrays of resources, each element with its edge.
fn indexed_members(info: &Info) -> Vec<Member<'_>> {
    let mut members = Vec::new();
    for (index, sbc) in (0u8..).zip(&info.sbc.0) {
        members.push(at(
            Edge::Collision {
                role: role("scr"),
                index,
            },
            &sbc.scr,
        ));
        members.push(at(
            Edge::Collision {
                role: role("eff"),
                index,
            },
            &sbc.eff,
        ));
    }
    let indexed = [
        ("list", info.zone_list.0.as_slice()),
        ("unit ctrl", info.zone_unit_ctrl.0.as_slice()),
        ("sound", info.sound_zone.0.as_slice()),
    ];
    for (name, pointers) in indexed {
        for (index, pointer) in (0u8..).zip(pointers) {
            members.push(at(
                Edge::Zone {
                    role: role(name),
                    index: Some(index),
                },
                pointer,
            ));
        }
    }
    members
}

/// A stage info's resources, each by the member that names it.
pub(super) fn stage_info(bytes: &[u8], layout: Layout) -> Result<Vec<Reference>, ReferenceError> {
    match StageInfo::read(bytes, layout)? {
        StageInfo::V81(info) => resolve_members(members(&info)),
        StageInfo::V74(info) => {
            let v81 = crate::stage_info::Info {
                stage_no: info.stage_no,
                model: info.model,
                filter: info.filter,
                sbc: info.sbc,
                navi_mesh: info.navi_mesh,
                way_point: info.way_point,
                occ: info.occ,
                start_pos: info.start_pos,
                cmr_prm_lst_fld: info.cmr_prm_lst_fld,
                cmr_prm_lst_evt: info.cmr_prm_lst_evt,
                pos: info.pos,
                ang: info.ang,
                sce_load_flag: info.sce_load_flag,
                flag: info.flag,
                weather_stage_info: info.weather_stage_info,
                weather_param_info_tbl: info.weather_param_info_tbl,
                weather_param_efc_info: info.weather_param_efc_info,
                wep: info.wep,
                stage_light_schdl: info.stage_light_schdl,
                epv: info.epv,
                epv_index_always: info.epv_index_always,
                epv_index_day: info.epv_index_day,
                epv_index_night: info.epv_index_night,
                zone_list: info.zone_list,
                zone_indoor_scr: info.zone_indoor_scr,
                zone_indoor_efc: info.zone_indoor_efc,
                day_night_light_chg_frame: info.day_night_light_chg_frame,
                day_night_fog_chg_frame: info.day_night_fog_chg_frame,
                sky_infinite_light_group_type: info.sky_infinite_light_group_type,
                zone_unit_ctrl: info.zone_unit_ctrl,
                zone_status: info.zone_status,
                sound_zone: info.sound_zone,
                eq_length: info.eq_length,
                sound_info: info.sound_info,
                effect_schdl: info.effect_schdl,
                lantern_schdl: info.lantern_schdl,
                is_craft_stage: info.is_craft_stage,
                location: info.location,
                grass_visible_percent_mul_value: info.grass_visible_percent_mul_value,
                grass_fade_begin_distance: info.grass_fade_begin_distance,
                grass_fade_end_distance: info.grass_fade_end_distance,
                performance_flag: info.performance_flag,
                another_map_name: crate::Text::from(""),
            };
            resolve_members(members(&v81))
        }
        StageInfo::Unknown { version, .. } => Err(ReferenceError::Version {
            class: StageInfo::CLASS,
            version,
        }),
    }
}

fn resolve_members(members: Vec<Member<'_>>) -> Result<Vec<Reference>, ReferenceError> {
    let mut references = Vec::new();
    for member in members {
        let Some(resource) = &member.pointer.0 else {
            continue;
        };
        let class = String::from_utf8_lossy(resource.class.as_bytes()).into_owned();
        let type_id = type_id_of_class(&class).ok_or(ReferenceError::UnknownClass { class })?;
        references.push(Reference {
            edge: member.edge,
            key: ResourceKey::Path {
                type_id,
                path: String::from_utf8_lossy(resource.path.as_bytes()).into_owned(),
            },
            need: Need::Required,
        });
    }
    Ok(references)
}

/// `rMovieOnDisk`'s DTI id (`class_id("rMovieOnDisk")`): loose `.wmv` files under the native
/// folder.
const MOVIE_ON_DISK_DTI: u32 = 0x31f6_93d6;

/// Maps a scheduler resource track entry to its [`ResourceKey`], turning `rMovieOnDisk` into a
/// loose `.wmv` file key and skipping empty paths.
pub(crate) fn scheduler_resource_key(type_id: u32, path: String) -> Option<ResourceKey> {
    if path.is_empty() {
        return None;
    }
    if type_id == MOVIE_ON_DISK_DTI {
        let file = crate::index::loose_name(&path, "wmv")
            .unwrap_or_else(|| format!("{}.wmv", path.replace('\\', "/")));
        Some(ResourceKey::File(file))
    } else {
        Some(ResourceKey::Path { type_id, path })
    }
}

/// A scheduler's resources: each key's resource of a unit's resource-typed value track.
pub(super) fn scheduler(bytes: &[u8], layout: Layout) -> Result<Vec<Reference>, ReferenceError> {
    let schedule = match Scheduler::read(bytes, layout)? {
        Scheduler::V22(schedule) => schedule,
        Scheduler::Unknown { version, .. } => {
            return Err(ReferenceError::Version {
                class: Scheduler::CLASS,
                version: version.into(),
            });
        }
    };
    let text = |text: Option<&crate::Text>| {
        text.map_or_else(String::new, |text| {
            String::from_utf8_lossy(text.as_bytes()).into_owned()
        })
    };
    let mut references = Vec::new();
    for unit in schedule.units() {
        let name = text(unit.track.track.name_text());
        for property in &unit.properties {
            let track = property.track;
            if track.kind() != TrackType::Resource {
                continue;
            }
            for key in &track.keys {
                let Value::Resource(Some(resource)) = &key.value else {
                    continue;
                };
                let path = String::from_utf8_lossy(resource.path.as_bytes()).into_owned();
                let Some(resource_key) = scheduler_resource_key(resource.type_id, path) else {
                    continue;
                };
                references.push(Reference {
                    edge: Edge::SchedulerUnit {
                        name: name.clone(),
                        prop: text(track.name_text()),
                    },
                    key: resource_key,
                    need: Need::Required,
                });
            }
        }
    }
    Ok(references)
}

/// One layout record's classification for reference extraction.
enum LayoutRecord {
    Npc,
    Enemy,
    Om { unit_id: i32, quest_flag: u32 },
    Other,
}

fn layout_references(
    file: &super::Named<'_>,
    entries: impl Iterator<Item = (i32, LayoutRecord)>,
) -> Result<Vec<Reference>, ReferenceError> {
    let own = ResourceKey::Path {
        type_id: file.type_id,
        path: file.path.to_owned(),
    };
    let record_of = |id: i32| ResourceKey::Record {
        table: Box::new(own.clone()),
        id: id.into(),
    };
    let table = type_id_of_class(OmParamTable::CLASS).map(|type_id| ResourceKey::Path {
        type_id,
        path: OM_PARAM.to_owned(),
    });
    let mut units = BTreeSet::new();
    let mut references = Vec::new();
    for (id, kind) in entries {
        let placed = |edge: Edge, why: &'static str| Reference {
            edge,
            key: record_of(id),
            need: Need::NotApplied(why),
        };
        match kind {
            LayoutRecord::Npc => references.push(placed(Edge::Npc { id }, "npc")),
            LayoutRecord::Enemy => references.push(placed(Edge::Enemy { id }, "enemy")),
            LayoutRecord::Om {
                unit_id,
                quest_flag,
            } => {
                units.insert(unit_id);
                if quest_flag != 0 {
                    references.push(placed(Edge::Condition { id }, "quest flag"));
                }
            }
            LayoutRecord::Other => {}
        }
    }
    let table = table.ok_or(ReferenceError::UnknownClass {
        class: OmParamTable::CLASS.to_owned(),
    })?;
    references.extend(units.into_iter().map(|id| Reference {
        edge: Edge::LayoutUnit { id },
        key: ResourceKey::Record {
            table: Box::new(table.clone()),
            id: id.into(),
        },
        need: Need::Required,
    }));
    Ok(references)
}

/// A layout's object units, each once, as records of the object parameter table; each
/// non-player character's and enemy's record, and each quest flag, placed and not followed.
pub(super) fn layout(
    file: &super::Named<'_>,
    layout: Layout,
) -> Result<Vec<Reference>, ReferenceError> {
    match StageLayout::read(file.bytes, layout)? {
        StageLayout::V117(set_infos) => layout_references(
            file,
            set_infos.records.iter().map(|record| {
                let kind = match &record.info {
                    stage_layout::Info::Npc(_) => LayoutRecord::Npc,
                    stage_layout::Info::Enemy(_) => LayoutRecord::Enemy,
                    info => info
                        .om()
                        .map_or(LayoutRecord::Other, |om| LayoutRecord::Om {
                            unit_id: om.coord.unit_id,
                            quest_flag: om.quest_flag,
                        }),
                };
                (record.id, kind)
            }),
        ),
        StageLayout::V82(set_infos) => layout_references(
            file,
            set_infos.records.iter().map(|record| {
                let kind = match &record.info {
                    stage_layout::InfoV82::Npc(_) => LayoutRecord::Npc,
                    stage_layout::InfoV82::Enemy(_) => LayoutRecord::Enemy,
                    info => info
                        .om()
                        .map_or(LayoutRecord::Other, |om| LayoutRecord::Om {
                            unit_id: om.coord.unit_id,
                            quest_flag: om.quest_flag,
                        }),
                };
                (record.id, kind)
            }),
        ),
        StageLayout::Unknown { version, .. } => Err(ReferenceError::Version {
            class: StageLayout::CLASS,
            version,
        }),
    }
}

/// The resources an object parameter record names, each a non-zero `cResPath`.
fn object(record: &OmParam) -> Vec<Reference> {
    let [c00, c01, c10, c11] = &record.collision.0;
    let named: [(Edge, ResPathId); 20] = [
        (Edge::OmModel, record.model),
        (Edge::OmCollision, record.obj_collision),
        (resource("mrMotionList"), record.motion_list),
        (resource("mrSoundMotionSe"), record.sound_motion_se),
        (resource("mrEffectProvider"), record.effect_provider),
        (resource("mrSoundRequest"), record.sound_request),
        (resource("mrSwingModel"), record.swing_model),
        (resource("mrSoftBody"), record.soft_body),
        (resource("mrRigidBody"), record.rigid_body),
        (resource("mrBrRigidBody"), record.br_rigid_body),
        (resource("mrBrModel"), record.br_model),
        (resource("mrBrSoftBody"), record.br_soft_body),
        (resource("mrCaught"), record.caught),
        (resource("mrZone"), record.zone),
        (resource("mrOmZone"), record.om_zone),
        (resource("mrJointInfo"), record.joint_info),
        (resource("mrCollision[0][0]"), *c00),
        (resource("mrCollision[0][1]"), *c01),
        (resource("mrCollision[1][0]"), *c10),
        (resource("mrCollision[1][1]"), *c11),
    ];
    named
        .into_iter()
        .filter(|(_, id)| !id.is_none())
        .map(|(edge, id)| Reference {
            edge,
            key: ResourceKey::Id(id),
            need: Need::Required,
        })
        .collect()
}

fn resource(member: &str) -> Edge {
    Edge::OmResource {
        member: member.to_owned(),
    }
}

/// The resources the record `id` of the table `table` names, `None` where the table holds no
/// such record: an object parameter record's through `reading`'s table; a record of another
/// table names none.
pub fn record_references(
    table: &ResourceKey,
    id: i64,
    reading: &Reading<'_>,
) -> Result<Option<Vec<Reference>>, ReferenceError> {
    if table.type_id() != type_id_of_class(OmParamTable::CLASS) {
        return Ok(Some(Vec::new()));
    }
    let objects = reading.objects.ok_or(ReferenceError::NoTable {
        table: OmParamTable::CLASS,
    })?;
    let Ok(id) = i32::try_from(id) else {
        return Ok(None);
    };
    Ok(objects.by_om_id(id).map(|record| {
        let mut references = object(record);
        references.sort();
        references.dedup();
        references
    }))
}
