//! Event actor export (`uDDOActorModelPl`, `uDDOActorModel`, `uDDOActorModelEm`): resolves and
//! exports each actor's model, applies its `mpMotionList` animations, and places it at
//! `mOffsetPos` / `mPos` / `mAngle` / `mScale`.

use super::gltf_merge::{add_scene_roots, merge_document, parse_document, push_nonempty_animation};
use crate::gltf_builder::{self, BufferError, Builder};
use crate::model::resolved::{Dependencies, Lookups, export as export_resolved};
use crate::model::{Applied, Container};
use crate::motion::gltf_io::{Accessors, Keyed};
use crate::motion::{self, ExportOptions, ListSource, ModelDocument, RigSource, RootChoice};
use crate::{enemy, npc};
use ddon_client::Layout;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::deps::ResourceKey;
use ddon_client::dti::name_of;
use ddon_client::index::{ArchiveIndex, ByteSource};
use ddon_client::model::ModelFile;
use ddon_client::motion_list::MotionList;
use ddon_client::pose::FRAMES_PER_SECOND;
use ddon_client::resolve::{ClientArchives, Resolver};
use ddon_client::scheduler::{Schedule, Track, Unit, Value};
use ddon_client::shader::Effect;
use glam::Quat;
use gltf::json::Node;
use gltf::json::animation::{Animation, Property};
use gltf::json::scene::UnitQuaternion;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_PLAYER_BODY: &str = "obj\\pl\\pl000000\\model\\pl000000_00";

/// Client context used while resolving actor models, NPCs, enemies, and motion lists.
pub(crate) struct ActorContext<'a> {
    pub(crate) index: &'a ArchiveIndex,
    pub(crate) source: &'a dyn ByteSource,
    pub(crate) cipher: &'a Cipher,
    pub(crate) effect: Option<&'a Effect>,
    pub(crate) layout: Layout,
    pub(crate) resolver: &'a Resolver<'a>,
    pub(crate) own_archive: Option<&'a str>,
}

/// Summary of one exported actor unit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ExportedActor {
    pub(crate) unit_name: String,
    pub(crate) class: String,
    pub(crate) node_index: usize,
    pub(crate) has_model: bool,
    pub(crate) animations: usize,
}

struct BuiltActor {
    document: Vec<u8>,
    buffer: Vec<u8>,
    images: BTreeMap<String, Vec<u8>>,
    animations: usize,
}

/// Exports every `uDDOActorModelPl`, `uDDOActorModel`, and `uDDOActorModelEm` unit across
/// `schedules` into `builder`, collecting relative texture PNGs into `images_out`.
pub(crate) fn export_actors(
    builder: &mut Builder,
    schedules: &[&Schedule],
    ctx: &ActorContext<'_>,
    images_out: &mut BTreeMap<String, Vec<u8>>,
    notes: &mut Vec<String>,
) -> Vec<ExportedActor> {
    let mut exported = Vec::new();
    let mut used_prefixes = BTreeSet::new();
    let mut placement_anim = Animation {
        extensions: None,
        extras: gltf_builder::extras(&serde_json::json!({
            "frames_per_second": FRAMES_PER_SECOND,
        })),
        channels: Vec::new(),
        name: Some("event_actors".to_owned()),
        samplers: Vec::new(),
    };
    for schedule in schedules {
        for unit in schedule.units() {
            let Some(class) = name_of(unit.dti_id) else {
                continue;
            };
            if !is_actor_class(class) {
                continue;
            }
            exported.push(export_actor_unit(
                builder,
                &mut placement_anim,
                schedule,
                &unit,
                class,
                ctx,
                &mut used_prefixes,
                images_out,
                notes,
            ));
        }
    }
    push_nonempty_animation(&mut builder.root, placement_anim);
    exported
}

fn is_actor_class(class: &str) -> bool {
    matches!(
        class,
        "uDDOActorModelPl" | "uDDOActorModel" | "uDDOActorModelEm"
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "actor export threads builder, placement animation, context, and image output"
)]
fn export_actor_unit(
    builder: &mut Builder,
    placement_anim: &mut Animation,
    schedule: &Schedule,
    unit: &Unit<'_>,
    class: &str,
    ctx: &ActorContext<'_>,
    used_prefixes: &mut BTreeSet<String>,
    images_out: &mut BTreeMap<String, Vec<u8>>,
    notes: &mut Vec<String>,
) -> ExportedActor {
    let unit_name = unit_name(unit, class);
    let prefix = unique_prefix(&unit_name, used_prefixes);
    let mut built = build_actor_model(unit, class, &unit_name, ctx, notes);
    let motion_count = apply_motion_list(schedule, unit, &unit_name, &mut built, ctx, notes);

    let child_roots = if let Some(actor) = built {
        let buffer = actor.buffer;
        let read_buffer = |_uri: &str| Ok(buffer.clone());
        match merge_document(builder, &prefix, &actor.document, &read_buffer) {
            Ok(subtree) => {
                for (name, bytes) in actor.images {
                    images_out.insert(format!("{prefix}/{name}"), bytes);
                }
                subtree.root_nodes
            }
            Err(why) => {
                notes.push(format!("{unit_name}: merge failed: {why}"));
                Vec::new()
            }
        }
    } else {
        Vec::new()
    };

    let has_model = !child_roots.is_empty();
    let (pos_keys, rot_keys, scale) = actor_placement(unit);
    let node_index = push_actor_node(
        builder,
        schedule,
        unit,
        class,
        &unit_name,
        child_roots,
        pos_keys.first().map(|&(_, p)| p),
        rot_keys.first().map(|&(_, q)| q),
        scale,
    );
    add_scene_roots(&mut builder.root, "event", &[node_index]);
    animate_actor_placement(builder, placement_anim, node_index, &pos_keys, &rot_keys);

    ExportedActor {
        unit_name,
        class: class.to_owned(),
        node_index,
        has_model,
        animations: motion_count,
    }
}

fn build_actor_model(
    unit: &Unit<'_>,
    class: &str,
    unit_name: &str,
    ctx: &ActorContext<'_>,
    notes: &mut Vec<String>,
) -> Option<BuiltActor> {
    if let Some(model_key) = first_resource_key(unit, "mpModel") {
        return export_single_model(&model_key, unit_name, ctx, notes);
    }
    match class {
        "uDDOActorModelPl" => build_player_or_npc(unit, unit_name, ctx, notes),
        "uDDOActorModelEm" => build_enemy_actor(unit, unit_name, ctx, notes),
        _ => None,
    }
}

fn build_player_or_npc(
    unit: &Unit<'_>,
    unit_name: &str,
    ctx: &ActorContext<'_>,
    notes: &mut Vec<String>,
) -> Option<BuiltActor> {
    let Some(effect) = ctx.effect else {
        notes.push(format!("{unit_name}: skipped model (no effect file)"));
        return None;
    };
    if let Some(npc_key) = first_resource_key(unit, "NpcEquip")
        && let Some((id, look)) = parse_npc_id_look(&npc_key, unit)
    {
        let npc_src = npc::Source {
            index: ctx.index,
            source: ctx.source,
            cipher: ctx.cipher,
            effect,
            layout: ctx.layout,
        };
        match npc::export(&npc_src, id, look) {
            Ok(exported) => return merge_npc_export(unit_name, exported, notes),
            Err(err) => {
                notes.push(format!("{unit_name}: npc export ({id}, {look}): {err}"));
            }
        }
    }
    let body_key = ResourceKey::of_class(ModelFile::CLASS, DEFAULT_PLAYER_BODY)?;
    if ctx.resolver.lookup(&body_key).bytes.is_ok() {
        return export_single_model(&body_key, unit_name, ctx, notes);
    }
    notes.push(format!("{unit_name}: no actor model resolved"));
    None
}

fn build_enemy_actor(
    unit: &Unit<'_>,
    unit_name: &str,
    ctx: &ActorContext<'_>,
    notes: &mut Vec<String>,
) -> Option<BuiltActor> {
    let Some(effect) = ctx.effect else {
        notes.push(format!("{unit_name}: skipped enemy model (no effect file)"));
        return None;
    };
    let Some(raw_id) = first_int(unit.property("mEnemyId")) else {
        notes.push(format!("{unit_name}: uDDOActorModelEm has no mEnemyId"));
        return None;
    };
    let Some(enemy_id) = resolve_enemy_id(ctx.index, raw_id) else {
        notes.push(format!(
            "{unit_name}: enemy id {raw_id} not in archive index"
        ));
        return None;
    };
    let montage_id = first_int(unit.property("mMontageId"))
        .and_then(|v| u32::try_from(v).ok())
        .unwrap_or(0);
    let src = enemy::Source {
        index: ctx.index,
        source: ctx.source,
        cipher: ctx.cipher,
        effect,
        layout: ctx.layout,
    };
    match enemy::export_model_only(&src, enemy_id, montage_id) {
        Ok(exported) => merge_enemy_export(unit_name, exported, notes),
        Err(err) => {
            notes.push(format!(
                "{unit_name}: enemy export (0x{enemy_id:06x}): {err}"
            ));
            None
        }
    }
}

fn resolve_enemy_id(index: &ArchiveIndex, raw_id: i32) -> Option<u32> {
    let raw = u32::try_from(raw_id).ok()?;
    let candidates = [
        Some(raw),
        u32::from_str_radix(&format!("{raw:06}"), 16).ok(),
    ];
    for candidate in candidates.into_iter().flatten() {
        let arc_name = format!("EM/{}.arc", ddon_client::enemy::archive_name(candidate));
        if index
            .archives()
            .into_iter()
            .any(|held| held.replace('\\', "/").eq_ignore_ascii_case(&arc_name))
        {
            return Some(candidate);
        }
    }
    None
}

fn export_single_model(
    key: &ResourceKey,
    unit_name: &str,
    ctx: &ActorContext<'_>,
    notes: &mut Vec<String>,
) -> Option<BuiltActor> {
    let Some(effect) = ctx.effect else {
        notes.push(format!("{unit_name}: skipped model {key} (no effect file)"));
        return None;
    };
    let bytes = match ctx.resolver.lookup(key).bytes {
        Ok(bytes) => bytes,
        Err(why) => {
            notes.push(format!("{unit_name}: model {key}: {why}"));
            return None;
        }
    };
    let model = match ModelFile::read(&bytes, ctx.layout) {
        Ok(ModelFile::V210(model)) => model,
        Ok(ModelFile::Unknown { version, .. }) => {
            notes.push(format!(
                "{unit_name}: {key}: unsupported model version {version}"
            ));
            return None;
        }
        Err(err) => {
            notes.push(format!("{unit_name}: {key}: {err}"));
            return None;
        }
    };
    let path = match key {
        ResourceKey::Path { path, .. } => path.as_str(),
        _ => unit_name,
    };
    let model_resolver = Resolver {
        native: Some(ctx.source),
        archives: Some(ClientArchives {
            index: ctx.index,
            source: ctx.source,
            cipher: ctx.cipher,
            own: ctx.own_archive,
        }),
        ..Resolver::default()
    };
    let lookups = Lookups {
        resolver: &model_resolver,
        path,
        layout: ctx.layout,
        effect,
    };
    let stem = sanitize_stem(unit_name);
    match export_resolved(
        &lookups,
        &model,
        &Applied::default(),
        Container::Gltf,
        &stem,
        Dependencies::Direct,
    ) {
        Ok(exported) => Some(BuiltActor {
            document: exported.document,
            buffer: exported.buffer.unwrap_or_default(),
            images: exported.images.into_iter().collect(),
            animations: 0,
        }),
        Err(err) => {
            notes.push(format!("{unit_name}: model export {key}: {err}"));
            None
        }
    }
}

fn merge_npc_export(
    unit_name: &str,
    exported: npc::Exported,
    notes: &mut Vec<String>,
) -> Option<BuiltActor> {
    let mut part_buffers = BTreeMap::new();
    let mut images = BTreeMap::new();
    for part in exported.parts {
        let buf_uri = format!("{}/{}.bin", part.label, part.label);
        if let Some(buf) = part.model.buffer {
            part_buffers.insert(buf_uri, buf);
        }
        for (img_name, bytes) in part.model.images {
            images.insert(format!("{}/{img_name}", part.label), bytes);
        }
    }
    let mut builder = Builder::new();
    let read_buffer = |uri: &str| {
        part_buffers
            .get(uri)
            .cloned()
            .ok_or_else(|| BufferError::Missing(format!("missing NPC part buffer {uri}")))
    };
    if let Err(why) = merge_document(&mut builder, "", &exported.scene, &read_buffer) {
        notes.push(format!("{unit_name}: NPC scene merge: {why}"));
        return None;
    }
    let written = match builder.write(Container::Gltf, &sanitize_stem(unit_name)) {
        Ok(written) => written,
        Err(why) => {
            notes.push(format!("{unit_name}: NPC scene write: {why}"));
            return None;
        }
    };
    Some(BuiltActor {
        document: written.document,
        buffer: written.buffer.unwrap_or_default(),
        images,
        animations: 0,
    })
}

fn merge_enemy_export(
    unit_name: &str,
    exported: enemy::Exported,
    notes: &mut Vec<String>,
) -> Option<BuiltActor> {
    let mut images = BTreeMap::new();
    for (img_name, bytes) in exported.model.images {
        images.insert(format!("{}/{img_name}", exported.label), bytes);
    }
    let buf_uri = format!("{}/{}.bin", exported.label, exported.label);
    let model_buf = exported.model.buffer.unwrap_or_default();
    let mut builder = Builder::new();
    let read_buffer = |uri: &str| {
        if uri == buf_uri {
            Ok(model_buf.clone())
        } else {
            Err(BufferError::Missing(format!(
                "unexpected enemy buffer {uri}"
            )))
        }
    };
    if let Err(why) = merge_document(&mut builder, "", &exported.scene, &read_buffer) {
        notes.push(format!("{unit_name}: enemy scene merge: {why}"));
        return None;
    }
    let written = match builder.write(Container::Gltf, &sanitize_stem(unit_name)) {
        Ok(written) => written,
        Err(why) => {
            notes.push(format!("{unit_name}: enemy scene write: {why}"));
            return None;
        }
    };
    Some(BuiltActor {
        document: written.document,
        buffer: written.buffer.unwrap_or_default(),
        images,
        animations: 0,
    })
}

fn apply_motion_list(
    schedule: &Schedule,
    unit: &Unit<'_>,
    unit_name: &str,
    built: &mut Option<BuiltActor>,
    ctx: &ActorContext<'_>,
    notes: &mut Vec<String>,
) -> usize {
    let Some(motion_key) = first_resource_key(unit, "mpMotionList") else {
        return 0;
    };
    let lmt_bytes = match ctx.resolver.lookup(&motion_key).bytes {
        Ok(bytes) => bytes,
        Err(why) => {
            notes.push(format!("{unit_name}: motion list {motion_key}: {why}"));
            return 0;
        }
    };
    if let Err(err) = MotionList::read(&lmt_bytes, ctx.layout) {
        notes.push(format!("{unit_name}: motion list {motion_key}: {err}"));
        return 0;
    }
    let stem = motion_stem(&motion_key, unit_name);
    let list_source = ListSource {
        path: motion_key.to_string(),
        name: stem.clone(),
        bytes: &lmt_bytes,
    };
    let wanted = referenced_motion_indices(schedule, unit);
    let options = ExportOptions {
        motions: wanted,
        root: RootChoice::Travel,
        layout: ctx.layout,
        container: Container::Gltf,
        name: sanitize_stem(unit_name),
        uri_prefix: String::new(),
    };
    let has_skin = built
        .as_ref()
        .and_then(|actor| parse_document(&actor.document).ok())
        .is_some_and(|(root, _)| !root.skins.is_empty());
    if let Some(actor) = built.as_mut()
        && has_skin
    {
        let buf = actor.buffer.clone();
        let buffer_fn = |_uri: &str| Ok(buf.clone());
        let rig = RigSource::Model(ModelDocument {
            document: &actor.document,
            buffer: &buffer_fn,
        });
        match motion::export(&[list_source], &rig, &options) {
            Ok(exported) => {
                actor.document = exported.document;
                actor.buffer = exported.buffer.unwrap_or_default();
                let count = exported
                    .lists
                    .iter()
                    .map(|l| l.motions.saturating_sub(l.refused.len()))
                    .sum();
                actor.animations = count;
                return count;
            }
            Err(err) => {
                notes.push(format!("{unit_name}: motion bake {motion_key}: {err}"));
                return 0;
            }
        }
    }
    if built.is_none() {
        match motion::export(&[list_source], &RigSource::None, &options) {
            Ok(exported) => {
                let count = exported
                    .lists
                    .iter()
                    .map(|l| l.motions.saturating_sub(l.refused.len()))
                    .sum();
                *built = Some(BuiltActor {
                    document: exported.document,
                    buffer: exported.buffer.unwrap_or_default(),
                    images: BTreeMap::new(),
                    animations: count,
                });
                return count;
            }
            Err(err) => {
                notes.push(format!("{unit_name}: stored motion {motion_key}: {err}"));
            }
        }
    }
    0
}

#[expect(
    clippy::too_many_arguments,
    reason = "actor placement node captures transform, children, and scheduler metadata"
)]
fn push_actor_node(
    builder: &mut Builder,
    schedule: &Schedule,
    unit: &Unit<'_>,
    class: &str,
    unit_name: &str,
    child_roots: Vec<usize>,
    translation: Option<[f32; 3]>,
    rotation: Option<[f32; 4]>,
    scale: Option<[f32; 3]>,
) -> usize {
    let children = (!child_roots.is_empty()).then(|| {
        child_roots
            .into_iter()
            .map(|c| gltf::json::Index::new(u32::try_from(c).unwrap_or(u32::MAX)))
            .collect()
    });
    let motion_track = unit
        .property("mMotionNo")
        .or_else(|| nested_property(schedule, unit, "mMotion", "mMotionNo"));
    let motion_keys: Vec<(u32, i32)> = motion_track
        .map(|track| {
            track
                .keys
                .iter()
                .filter_map(|k| match k.value {
                    Value::Int(no) => Some((k.frame.unwrap_or(0), no)),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    let extras = gltf_builder::extras(&serde_json::json!({
        "ddon_class": class,
        "unit_type": first_int(unit.property("mUnitType")),
        "unit_no": first_int(unit.property("mUnitNo")),
        "enemy_id": first_int(unit.property("mEnemyId")),
        "motion_keys": motion_keys,
    }));
    builder
        .root
        .push(Node {
            name: Some(unit_name.to_owned()),
            children,
            translation,
            rotation: rotation.map(UnitQuaternion),
            scale,
            extras,
            ..Node::default()
        })
        .value()
}

fn animate_actor_placement(
    builder: &mut Builder,
    anim: &mut Animation,
    node: usize,
    pos_keys: &[(u32, [f32; 3])],
    rot_keys: &[(u32, [f32; 4])],
) {
    let mut accessors = Accessors::new(&mut builder.root, &mut builder.bin);
    if let Some((_, first)) = pos_keys.first()
        && pos_keys.len() > 1
        && pos_keys
            .iter()
            .any(|(_, v)| v.iter().zip(first).any(|(a, b)| a.to_bits() != b.to_bits()))
    {
        let frames: Vec<u32> = pos_keys.iter().map(|&(f, _)| f).collect();
        let values: Vec<f32> = pos_keys.iter().flat_map(|&(_, v)| v).collect();
        let times = accessors.times(&frames);
        accessors.channel(anim, Keyed { times, node }, Property::Translation, &values);
    }
    if let Some((_, first)) = rot_keys.first()
        && rot_keys.len() > 1
        && rot_keys
            .iter()
            .any(|(_, q)| q.iter().zip(first).any(|(a, b)| a.to_bits() != b.to_bits()))
    {
        let frames: Vec<u32> = rot_keys.iter().map(|&(f, _)| f).collect();
        let values: Vec<f32> = rot_keys.iter().flat_map(|&(_, q)| q).collect();
        let times = accessors.times(&frames);
        accessors.channel(anim, Keyed { times, node }, Property::Rotation, &values);
    }
}

type ActorPlacement = (Vec<(u32, [f32; 3])>, Vec<(u32, [f32; 4])>, Option<[f32; 3]>);

fn actor_placement(unit: &Unit<'_>) -> ActorPlacement {
    let pos_keys = vec3_keys(
        unit.property("mOffsetPos")
            .or_else(|| unit.property("mPos")),
    );
    let ang_keys = vec3_keys(
        unit.property("mOffsetAngle")
            .or_else(|| unit.property("mAngle")),
    );
    let rot_keys = ang_keys
        .into_iter()
        .map(|(f, [x, y, z])| {
            let q = Quat::from_rotation_y(y) * Quat::from_rotation_x(x) * Quat::from_rotation_z(z);
            (f, q.normalize().to_array())
        })
        .collect();
    let scale = vec3_keys(unit.property("mScale")).first().map(|&(_, s)| s);
    (pos_keys, rot_keys, scale)
}

fn parse_npc_id_look(key: &ResourceKey, unit: &Unit<'_>) -> Option<(u32, u32)> {
    if let ResourceKey::Path { path, .. } = key {
        let stem = path.rsplit(['\\', '/']).next().unwrap_or(path);
        if let Some(rest) = stem.strip_prefix('n')
            && let Some((id_str, look_str)) = rest.split_once('_')
            && let (Ok(id), Ok(look)) = (id_str.parse::<u32>(), look_str.parse::<u32>())
        {
            return Some((id, look));
        }
    }
    let id = first_int(unit.property("mUnitNo")).and_then(|v| u32::try_from(v).ok())?;
    Some((id, 0))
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

fn unique_prefix(name: &str, used: &mut BTreeSet<String>) -> String {
    let base = format!("actors/{}", sanitize_stem(name));
    if used.insert(base.clone()) {
        return base;
    }
    let mut n = 2u32;
    loop {
        let next = format!("{base}_{n}");
        if used.insert(next.clone()) {
            return next;
        }
        n = n.saturating_add(1);
    }
}

fn sanitize_stem(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn motion_stem(key: &ResourceKey, fallback: &str) -> String {
    match key {
        ResourceKey::Path { path, .. } => path
            .rsplit(['\\', '/'])
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or(fallback)
            .to_owned(),
        _ => fallback.to_owned(),
    }
}

fn referenced_motion_indices(schedule: &Schedule, unit: &Unit<'_>) -> Option<Vec<usize>> {
    let mut indices = BTreeSet::new();
    let collect = |track: &Track, out: &mut BTreeSet<usize>| {
        for key in &track.keys {
            if let Value::Int(id) = key.value
                && let Ok(idx) = usize::try_from(id)
            {
                out.insert(idx);
            }
        }
    };
    if let Some(direct) = unit.property("mMotionNo") {
        collect(direct, &mut indices);
    }
    for (idx, track) in schedule.tracks.iter().enumerate() {
        if usize::try_from(track.parent_index).ok() != Some(unit.track.index)
            || track.name_text().map(ddon_client::Text::as_bytes) != Some(b"mMotion")
        {
            continue;
        }
        for child in &schedule.tracks {
            if usize::try_from(child.parent_index).ok() == Some(idx)
                && child.name_text().map(ddon_client::Text::as_bytes) == Some(b"mMotionNo")
            {
                collect(child, &mut indices);
            }
        }
    }
    if indices.is_empty() {
        None
    } else {
        Some(indices.into_iter().collect())
    }
}

fn nested_property<'a>(
    schedule: &'a Schedule,
    unit: &Unit<'_>,
    object_name: &str,
    prop_name: &str,
) -> Option<&'a Track> {
    let obj_idx = schedule.tracks.iter().position(|track| {
        usize::try_from(track.parent_index).ok() == Some(unit.track.index)
            && track.name_text().map(ddon_client::Text::as_bytes) == Some(object_name.as_bytes())
    })?;
    schedule.tracks.iter().find(|track| {
        usize::try_from(track.parent_index).ok() == Some(obj_idx)
            && track.name_text().map(ddon_client::Text::as_bytes) == Some(prop_name.as_bytes())
    })
}

fn first_resource_key(unit: &Unit<'_>, prop: &str) -> Option<ResourceKey> {
    let track = unit.property(prop)?;
    for key in &track.keys {
        if let Value::Resource(Some(res)) = &key.value {
            let path = String::from_utf8_lossy(res.path.as_bytes()).into_owned();
            if !path.is_empty() {
                return Some(ResourceKey::Path {
                    type_id: res.type_id,
                    path,
                });
            }
        }
    }
    None
}

fn first_int(track: Option<&Track>) -> Option<i32> {
    track?.keys.first().and_then(|k| match k.value {
        Value::Int(v) => Some(v),
        _ => None,
    })
}

fn vec3_keys(track: Option<&Track>) -> Vec<(u32, [f32; 3])> {
    let Some(track) = track else {
        return Vec::new();
    };
    let mut out: Vec<(u32, [f32; 3])> = track
        .keys
        .iter()
        .filter_map(|key| match key.value {
            Value::Vector([x, y, z, _]) => Some((key.frame.unwrap_or(0), [x, y, z])),
            _ => None,
        })
        .collect();
    out.sort_by_key(|(f, _)| *f);
    out
}
