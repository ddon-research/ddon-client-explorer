//! Archive resolution and scene assembly for [`LiveEvent`].

use super::{LightKind, LiveActor, LiveCamera, LiveCut, LiveEvent, LiveLight};
use crate::event::gltf_merge::{merge_document, pack_images_into_glb};
use crate::event::stage_context::{StageSource, include_stage};
use crate::event::subtitles::extract_subtitles;
use crate::event::{EventError, Source, StageContext, infer_stage_no, output_name, read_schedules};
use crate::gltf_builder::{BufferError, Builder};
use crate::model::resolved::{Dependencies, Lookups, export as export_resolved};
use crate::model::{Applied, Container};
use crate::{enemy, npc};
use ddon_client::Layout;
use ddon_client::camera_list::{CameraList, Cameras};
use ddon_client::core::Resource;
use ddon_client::deps::ResourceKey;
use ddon_client::dti::{class_id, name_of};
use ddon_client::event::{EventRequest, resolve_event_request};
use ddon_client::model::{Joint, ModelFile};
use ddon_client::motion_list::MotionList;
use ddon_client::pose::Skeleton;
use ddon_client::resolve::{ClientArchives, Resolver};
use ddon_client::scheduler::{Schedule, Track, Unit, Value};
use glam::{Quat, Vec3};
use std::collections::BTreeMap;

const DEFAULT_ZNEAR: f32 = 1.0;

pub(super) fn load_event(
    src: &Source<'_>,
    request: &EventRequest,
    stage: StageContext,
) -> Result<LiveEvent, EventError> {
    let archives = ClientArchives {
        index: src.index,
        source: src.source,
        cipher: src.cipher,
        own: None,
    };
    let res = resolve_event_request(archives, Some(src.source), src.effect, request)?;
    let own = res.own_archive.clone();
    let resolver = make_resolver(src, own.as_deref(), request.loaded.clone());
    let schedules = read_schedules(&res, &resolver, src.layout)?;
    let refs: Vec<&Schedule> = schedules.iter().map(|(_, s)| s).collect();
    let stage_no = (stage == StageContext::Include)
        .then(|| infer_stage_no(request, &res))
        .flatten();
    Ok(assemble(
        src,
        &resolver,
        &refs,
        output_name(request, &res),
        stage_no,
    ))
}

pub(super) fn from_schedules(
    src: &Source<'_>,
    schedules: &[&Schedule],
    own_archive: Option<&str>,
    name: String,
    stage_no: Option<u16>,
) -> LiveEvent {
    let resolver = make_resolver(src, own_archive, Vec::new());
    assemble(src, &resolver, schedules, name, stage_no)
}

fn assemble(
    src: &Source<'_>,
    resolver: &Resolver<'_>,
    schedules: &[&Schedule],
    name: String,
    stage_no: Option<u16>,
) -> LiveEvent {
    let mut notes = Vec::new();
    let subtitles = extract_subtitles(schedules, resolver, src.layout, &mut notes);
    let cameras = collect_live_cameras(schedules, resolver, src.layout, &mut notes);
    let actors = collect_live_actors(src, resolver, schedules, &mut notes);
    let lights = collect_live_lights(schedules);
    let frame_max = schedules
        .iter()
        .map(|s| s.frame_max)
        .max()
        .unwrap_or(0)
        .max(1);
    let stage_glb = stage_no.zip(src.effect).and_then(|(st_no, effect)| {
        let (mut builder, mut images) = (Builder::new(), BTreeMap::new());
        let stage_src = StageSource {
            index: src.index,
            source: src.source,
            cipher: src.cipher,
            effect,
            layout: src.layout,
        };
        match include_stage(&mut builder, &stage_src, st_no, &mut images, &mut notes) {
            Ok(parts) if parts > 0 => {
                pack_images_into_glb(&mut builder, &images);
                builder
                    .write(Container::Glb, "stage")
                    .ok()
                    .map(|w| w.document)
            }
            Ok(_) => None,
            Err(why) => {
                notes.push(format!("stage st{st_no:04}: {why}"));
                None
            }
        }
    });
    LiveEvent {
        name,
        frame_max,
        actors,
        cameras,
        lights,
        subtitles,
        stage_glb,
        notes,
    }
}

fn make_resolver<'a>(
    src: &'a Source<'a>,
    own: Option<&'a str>,
    loaded: Vec<String>,
) -> Resolver<'a> {
    Resolver {
        native: Some(src.source),
        archives: Some(ClientArchives {
            index: src.index,
            source: src.source,
            cipher: src.cipher,
            own,
        }),
        loaded,
        ..Resolver::default()
    }
}

fn collect_live_cameras(
    schedules: &[&Schedule],
    resolver: &Resolver<'_>,
    layout: Layout,
    notes: &mut Vec<String>,
) -> Vec<LiveCamera> {
    let cam_dti = class_id("uOfsMotionCamera");
    let mut out = Vec::new();
    for sched in schedules {
        for unit in sched.units().into_iter().filter(|u| u.dti_id == cam_dti) {
            let name = unit_name(&unit, "camera");
            let Some(bytes) = first_resource_key(&unit, "mpCameraList")
                .and_then(|k| resolver.lookup(&k).bytes.ok())
            else {
                continue;
            };
            let cameras = match CameraList::read(&bytes, layout) {
                Ok(CameraList::V5(c)) => c,
                Ok(CameraList::Unknown { version, .. }) => {
                    notes.push(format!("{name}: unsupported rCameraList v{version}"));
                    continue;
                }
                Err(err) => {
                    notes.push(format!("{name}: {err}"));
                    continue;
                }
            };
            let cuts = build_cuts(&unit, &cameras, sched.frame_max);
            if cuts.is_empty() {
                continue;
            }
            let near =
                float_keys(unit.property("mNearPlane"))
                    .first()
                    .map_or(
                        DEFAULT_ZNEAR,
                        |&(_, v)| if v > 0.0 { v } else { DEFAULT_ZNEAR },
                    );
            let far = float_keys(unit.property("mFarPlane"))
                .first()
                .and_then(|&(_, v)| (v > near).then_some(v));
            out.push(LiveCamera {
                unit_name: name,
                cameras,
                cuts,
                frame_keys: float_keys(unit.property("mFrame")),
                speed_keys: float_keys(unit.property("mSpeed")),
                near,
                far,
            });
        }
    }
    out
}

fn build_cuts(unit: &Unit<'_>, cameras: &Cameras, frame_max: u32) -> Vec<LiveCut> {
    let cut_keys = int_keys(unit.property("mCut"));
    if cut_keys.is_empty() {
        let mut cur = 0u32;
        return cameras
            .cameras
            .iter()
            .map(|c| {
                let len = c.frame_num.max(1);
                let cut = LiveCut {
                    start_frame: cur,
                    end_frame: cur.saturating_add(len),
                    slot: c.slot,
                };
                cur = cur.saturating_add(len);
                cut
            })
            .collect();
    }
    let mut cuts = Vec::new();
    for (idx, &(start, raw)) in cut_keys.iter().enumerate() {
        let Ok(slot) = u16::try_from(raw) else {
            continue;
        };
        let Some(cam) = cameras.cameras.iter().find(|c| c.slot == slot) else {
            continue;
        };
        let len = cam.frame_num.max(1);
        let end = match cut_keys.get(idx + 1).map(|&(f, _)| f) {
            Some(next) if next > start => next,
            _ if frame_max > start => start.saturating_add(len).min(frame_max),
            _ => start.saturating_add(len),
        };
        if end > start {
            cuts.push(LiveCut {
                start_frame: start,
                end_frame: end,
                slot,
            });
        }
    }
    cuts
}

fn collect_live_actors(
    src: &Source<'_>,
    resolver: &Resolver<'_>,
    schedules: &[&Schedule],
    notes: &mut Vec<String>,
) -> Vec<LiveActor> {
    let mut out = Vec::new();
    for sched in schedules {
        for unit in sched.units() {
            let Some(class) = name_of(unit.dti_id) else {
                continue;
            };
            if !matches!(
                class,
                "uDDOActorModelPl" | "uDDOActorModel" | "uDDOActorModelEm"
            ) {
                continue;
            }
            let name = unit_name(&unit, class);
            let (model_glb, joints) = load_actor_glb(src, resolver, &unit, class, &name, notes);
            let skeleton = (!joints.is_empty())
                .then(|| Skeleton::new(&joints).ok())
                .flatten();
            let motions = first_resource_key(&unit, "mpMotionList")
                .and_then(|k| resolver.lookup(&k).bytes.ok())
                .and_then(|b| match MotionList::read(&b, src.layout) {
                    Ok(MotionList::V67(m)) => Some(m),
                    Ok(MotionList::Unknown { version, .. }) => {
                        notes.push(format!("{name}: unsupported rMotionList v{version}"));
                        None
                    }
                    Err(e) => {
                        notes.push(format!("{name}: {e}"));
                        None
                    }
                });
            let pos_keys = vec3_keys(
                unit.property("mOffsetPos")
                    .or_else(|| unit.property("mPos")),
            );
            let rot_keys = vec3_keys(
                unit.property("mOffsetAngle")
                    .or_else(|| unit.property("mAngle")),
            )
            .into_iter()
            .map(|(f, [x, y, z])| {
                let q =
                    Quat::from_rotation_y(y) * Quat::from_rotation_x(x) * Quat::from_rotation_z(z);
                (f, q.normalize().to_array())
            })
            .collect();
            let scale = vec3_keys(unit.property("mScale"))
                .first()
                .map_or([1.0; 3], |v| v.1);
            let motion_track = unit
                .property("mMotionNo")
                .or_else(|| nested_property(sched, &unit, "mMotion", "mMotionNo"));
            out.push(LiveActor {
                unit_name: name,
                class: class.to_owned(),
                model_glb,
                joints,
                motion_keys: int_keys(motion_track),
                pos_keys,
                rot_keys,
                scale,
                skeleton,
                motions,
            });
        }
    }
    out
}

fn load_actor_glb(
    src: &Source<'_>,
    resolver: &Resolver<'_>,
    unit: &Unit<'_>,
    class: &str,
    name: &str,
    notes: &mut Vec<String>,
) -> (Option<Vec<u8>>, Vec<Joint>) {
    let Some(effect) = src.effect else {
        return (None, Vec::new());
    };
    if let Some(key) = first_resource_key(unit, "mpModel") {
        return build_single_glb(src, resolver, &key, name, effect, notes);
    }
    if class == "uDDOActorModelPl"
        && let Some(npc_key) = first_resource_key(unit, "NpcEquip")
        && let Some((id, look)) = parse_npc_id_look(&npc_key, unit)
        && let Ok(exp) = npc::export(
            &npc::Source {
                index: src.index,
                source: src.source,
                cipher: src.cipher,
                effect,
                layout: src.layout,
            },
            id,
            look,
        )
    {
        let (mut bufs, mut imgs) = (BTreeMap::new(), BTreeMap::new());
        for p in exp.parts {
            if let Some(b) = p.model.buffer {
                bufs.insert(format!("{}/{}.bin", p.label, p.label), b);
            }
            for (k, v) in p.model.images {
                imgs.insert(format!("{}/{k}", p.label), v);
            }
        }
        return (
            merge_glb(
                name,
                &exp.scene,
                &|u| {
                    bufs.get(u)
                        .cloned()
                        .ok_or_else(|| BufferError::Missing(format!("missing {u}")))
                },
                &imgs,
                notes,
            ),
            Vec::new(),
        );
    }
    if class == "uDDOActorModelEm"
        && let Some(raw_id) = int_keys(unit.property("mEnemyId")).first().map(|&(_, v)| v)
        && let Some(eid) = resolve_enemy_id(src.index, raw_id)
    {
        let mid = int_keys(unit.property("mMontageId"))
            .first()
            .and_then(|&(_, v)| u32::try_from(v).ok())
            .unwrap_or(0);
        if let Some(glb) = load_enemy_glb(src, effect, eid, mid, name, notes) {
            return (Some(glb), Vec::new());
        }
    }
    if let Some(key) =
        ResourceKey::of_class(ModelFile::CLASS, "obj\\pl\\pl000000\\model\\pl000000_00")
        && resolver.lookup(&key).bytes.is_ok()
    {
        return build_single_glb(src, resolver, &key, name, effect, notes);
    }
    (None, Vec::new())
}

fn load_enemy_glb(
    src: &Source<'_>,
    effect: &ddon_client::shader::Effect,
    eid: u32,
    mid: u32,
    name: &str,
    notes: &mut Vec<String>,
) -> Option<Vec<u8>> {
    let exp = enemy::export_model_only(
        &enemy::Source {
            index: src.index,
            source: src.source,
            cipher: src.cipher,
            effect,
            layout: src.layout,
        },
        eid,
        mid,
    )
    .ok()?;
    let imgs: BTreeMap<_, _> = exp
        .model
        .images
        .into_iter()
        .map(|(k, v)| (format!("{}/{k}", exp.label), v))
        .collect();
    let uri = format!("{}/{}.bin", exp.label, exp.label);
    let buf = exp.model.buffer.unwrap_or_default();
    let rd = |u: &str| {
        if u == uri {
            Ok(buf.clone())
        } else {
            Err(BufferError::Missing(format!("unexpected {u}")))
        }
    };
    merge_glb(name, &exp.scene, &rd, &imgs, notes)
}

fn merge_glb(
    name: &str,
    scene: &[u8],
    read_buf: &dyn Fn(&str) -> Result<Vec<u8>, BufferError>,
    imgs: &BTreeMap<String, Vec<u8>>,
    notes: &mut Vec<String>,
) -> Option<Vec<u8>> {
    let mut builder = Builder::new();
    if let Err(why) = merge_document(&mut builder, "", scene, read_buf) {
        notes.push(format!("{name}: {why}"));
        return None;
    }
    pack_images_into_glb(&mut builder, imgs);
    builder.write(Container::Glb, name).ok().map(|w| w.document)
}

fn build_single_glb(
    src: &Source<'_>,
    resolver: &Resolver<'_>,
    key: &ResourceKey,
    name: &str,
    effect: &ddon_client::shader::Effect,
    notes: &mut Vec<String>,
) -> (Option<Vec<u8>>, Vec<Joint>) {
    let Ok(bytes) = resolver.lookup(key).bytes else {
        return (None, Vec::new());
    };
    let Ok(ModelFile::V210(model)) = ModelFile::read(&bytes, src.layout) else {
        return (None, Vec::new());
    };
    let joints = model.joints.clone();
    let path = match key {
        ResourceKey::Path { path, .. } => path.as_str(),
        _ => name,
    };
    let lookups = Lookups {
        resolver,
        path,
        layout: src.layout,
        effect,
    };
    match export_resolved(
        &lookups,
        &model,
        &Applied::default(),
        Container::Glb,
        name,
        Dependencies::Direct,
    ) {
        Ok(exp) => (Some(exp.document), joints),
        Err(err) => {
            notes.push(format!("{name}: {err}"));
            (None, joints)
        }
    }
}

fn collect_live_lights(schedules: &[&Schedule]) -> Vec<LiveLight> {
    let mut out = Vec::new();
    for sched in schedules {
        for unit in sched.units() {
            let Some(class) = name_of(unit.dti_id) else {
                continue;
            };
            let kind = if class.contains("PointLight") || class == "uLanternLight" {
                LightKind::Point
            } else if class.contains("SpotLight") {
                LightKind::Spot
            } else if class.contains("InfiniteLight") || class.contains("HemiSphereLight") {
                LightKind::Directional
            } else {
                continue;
            };
            let lc = vec3_keys(unit.property("LightColor"));
            let mc = vec3_keys(unit.property("mColor"));
            let primary = lc.first().or_else(|| mc.first()).map_or([1.0; 3], |v| v.1);
            let max_c = primary[0].max(primary[1]).max(primary[2]).max(0.0);
            let (color, intensity) = if max_c > 1.0 {
                (primary.map(|c| (c / max_c).clamp(0.0, 1.0)), max_c)
            } else {
                (primary.map(|c| c.clamp(0.0, 1.0)), 1.0)
            };
            let range = (kind != LightKind::Directional)
                .then(|| {
                    float_keys(unit.property("mEnd"))
                        .first()
                        .map(|v| v.1)
                        .filter(|&e| e > 0.0)
                })
                .flatten();
            let rot_keys = vec3_keys(unit.property("mDir"))
                .into_iter()
                .map(|(f, d)| {
                    let v = Vec3::from(d).normalize_or_zero();
                    let q = if v == Vec3::ZERO {
                        Quat::IDENTITY
                    } else {
                        Quat::from_rotation_arc(Vec3::NEG_Z, -v).normalize()
                    };
                    (f, q.to_array())
                })
                .collect();
            let draw_keys = sorted_keys(unit.property("Draw"), |v| match v {
                Value::Bool(b) => Some(*b),
                _ => None,
            });
            out.push(LiveLight {
                unit_name: unit_name(&unit, class),
                class: class.to_owned(),
                kind,
                color,
                intensity,
                range,
                pos_keys: vec3_keys(unit.property("mPos").or_else(|| unit.property("Pos"))),
                rot_keys,
                draw_keys,
            });
        }
    }
    out
}

fn resolve_enemy_id(index: &ddon_client::index::ArchiveIndex, raw_id: i32) -> Option<u32> {
    let raw = u32::try_from(raw_id).ok()?;
    for c in [
        Some(raw),
        u32::from_str_radix(&format!("{raw:06}"), 16).ok(),
    ]
    .into_iter()
    .flatten()
    {
        let arc = format!("EM/{}.arc", ddon_client::enemy::archive_name(c));
        if index
            .archives()
            .into_iter()
            .any(|h| h.replace('\\', "/").eq_ignore_ascii_case(&arc))
        {
            return Some(c);
        }
    }
    None
}

fn parse_npc_id_look(key: &ResourceKey, unit: &Unit<'_>) -> Option<(u32, u32)> {
    if let ResourceKey::Path { path, .. } = key
        && let Some(rest) = path
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or(path)
            .strip_prefix('n')
        && let Some((id_s, look_s)) = rest.split_once('_')
        && let (Ok(id), Ok(look)) = (id_s.parse::<u32>(), look_s.parse::<u32>())
    {
        return Some((id, look));
    }
    Some((
        int_keys(unit.property("mUnitNo"))
            .first()
            .and_then(|&(_, v)| u32::try_from(v).ok())?,
        0,
    ))
}

fn unit_name(unit: &Unit<'_>, fallback: &str) -> String {
    unit.track.track.name_text().map_or_else(
        || fallback.to_owned(),
        |t| {
            let s = String::from_utf8_lossy(t.as_bytes()).into_owned();
            if s.is_empty() { fallback.to_owned() } else { s }
        },
    )
}

fn first_resource_key(unit: &Unit<'_>, prop: &str) -> Option<ResourceKey> {
    unit.property(prop)?
        .keys
        .iter()
        .find_map(|k| match &k.value {
            Value::Resource(Some(r)) => {
                let p = String::from_utf8_lossy(r.path.as_bytes()).into_owned();
                (!p.is_empty()).then_some(ResourceKey::Path {
                    type_id: r.type_id,
                    path: p,
                })
            }
            _ => None,
        })
}

fn nested_property<'a>(
    sched: &'a Schedule,
    unit: &Unit<'_>,
    obj: &str,
    prop: &str,
) -> Option<&'a Track> {
    let idx = sched.tracks.iter().position(|t| {
        usize::try_from(t.parent_index).ok() == Some(unit.track.index)
            && t.name_text().map(ddon_client::Text::as_bytes) == Some(obj.as_bytes())
    })?;
    sched.tracks.iter().find(|t| {
        usize::try_from(t.parent_index).ok() == Some(idx)
            && t.name_text().map(ddon_client::Text::as_bytes) == Some(prop.as_bytes())
    })
}

fn sorted_keys<T>(track: Option<&Track>, map: impl Fn(&Value) -> Option<T>) -> Vec<(u32, T)> {
    let Some(track) = track else {
        return Vec::new();
    };
    let mut out: Vec<(u32, T)> = track
        .keys
        .iter()
        .filter_map(|k| map(&k.value).map(|v| (k.frame.unwrap_or(0), v)))
        .collect();
    out.sort_by_key(|(f, _)| *f);
    out
}

fn int_keys(t: Option<&Track>) -> Vec<(u32, i32)> {
    sorted_keys(t, |v| match v {
        Value::Int(x) => Some(*x),
        _ => None,
    })
}

fn float_keys(t: Option<&Track>) -> Vec<(u32, f32)> {
    sorted_keys(t, |v| match v {
        Value::Float(x) => Some(*x),
        _ => None,
    })
}

fn vec3_keys(t: Option<&Track>) -> Vec<(u32, [f32; 3])> {
    sorted_keys(t, |v| match v {
        Value::Vector([x, y, z, _]) => Some([*x, *y, *z]),
        _ => None,
    })
}
