//! Punctual glTF lights (`KHR_lights_punctual`) for event light units:
//! `uPointLight`, `uSpotLight`, `uInfiniteLight`, `uBlinkPointLight`, `uHemiSphereLight`,
//! `uDayNightPointLight`, `uDayNightSpotLight`, and their `Ext` / `Blink` / `Sky` siblings.

use super::gltf_merge::{add_scene_roots, ensure_extension_used, push_nonempty_animation};
use crate::camera::look_at;
use crate::gltf_builder::{self, Builder};
use crate::motion::gltf_io::{Accessors, Keyed};
use ddon_client::dti::name_of;
use ddon_client::pose::FRAMES_PER_SECOND;
use ddon_client::scheduler::{Schedule, Track, Unit, Value};
use glam::{Quat, Vec3};
use gltf::json::Node;
use gltf::json::animation::{Animation, Property};
use gltf::json::extensions::scene::Node as NodeExt;
use gltf::json::extensions::scene::khr_lights_punctual::{
    KhrLightsPunctual, Light, Spot, Type as LightType,
};
use gltf::json::scene::UnitQuaternion;
use gltf::json::validation::Checked;
use gltf::json::{Index, Root};
use std::collections::BTreeSet;
use std::f32::consts::FRAC_PI_2;

/// Summary of one exported light node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ExportedLight {
    pub(crate) unit_name: String,
    pub(crate) class: String,
    pub(crate) node_index: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LightKind {
    Point,
    Spot,
    Directional,
}

/// Exports all recognized light units across `schedules` into `builder`.
pub(crate) fn export_lights(builder: &mut Builder, schedules: &[&Schedule]) -> Vec<ExportedLight> {
    let mut exported = Vec::new();
    let mut anim = Animation {
        extensions: None,
        extras: gltf_builder::extras(&serde_json::json!({
            "frames_per_second": FRAMES_PER_SECOND,
        })),
        channels: Vec::new(),
        name: Some("event_lights".to_owned()),
        samplers: Vec::new(),
    };
    for schedule in schedules {
        for unit in schedule.units() {
            let Some(class) = name_of(unit.dti_id) else {
                continue;
            };
            let Some(kind) = classify_light(class) else {
                continue;
            };
            exported.push(export_light_unit(builder, &mut anim, &unit, class, kind));
        }
    }
    push_nonempty_animation(&mut builder.root, anim);
    if !exported.is_empty() {
        ensure_extension_used(&mut builder.root, "KHR_lights_punctual");
    }
    exported
}

fn classify_light(class: &str) -> Option<LightKind> {
    match class {
        "uPointLight"
        | "uPointLightExt"
        | "uBlinkPointLight"
        | "uDayNightPointLight"
        | "uSynchroPointLight"
        | "uLanternLight" => Some(LightKind::Point),
        "uSpotLight" | "uSpotLightExt" | "uBlinkSpotLight" | "uDayNightSpotLight"
        | "uSynchroSpotLight" | "uSkySpotLight" => Some(LightKind::Spot),
        "uInfiniteLight"
        | "uInfiniteLightExt"
        | "uDayNightInfiniteLight"
        | "uSkyInfiniteLight"
        | "uHemiSphereLight"
        | "uHemiSphereLightExt"
        | "uDayNightHemiSphereLight"
        | "uSkyHemiSphereLight" => Some(LightKind::Directional),
        _ => None,
    }
}

fn export_light_unit(
    builder: &mut Builder,
    anim: &mut Animation,
    unit: &Unit<'_>,
    class: &str,
    kind: LightKind,
) -> ExportedLight {
    let unit_name = unit.track.track.name_text().map_or_else(
        || class.to_owned(),
        |t| {
            let s = String::from_utf8_lossy(t.as_bytes()).into_owned();
            if s.is_empty() { class.to_owned() } else { s }
        },
    );
    let (color, intensity) = normalized_color_intensity(unit);
    let range = (kind != LightKind::Directional)
        .then(|| first_float(unit.property("mEnd")).filter(|&end| end > 0.0))
        .flatten();
    let spot = (kind == LightKind::Spot).then(|| spot_cone(unit));
    let gltf_type = match kind {
        LightKind::Point => LightType::Point,
        LightKind::Spot => LightType::Spot,
        LightKind::Directional => LightType::Directional,
    };
    let light_index = push_light(
        &mut builder.root,
        Light {
            color,
            extensions: None,
            extras: light_extras(unit, class),
            intensity,
            name: Some(unit_name.clone()),
            range,
            spot,
            type_: Checked::Valid(gltf_type),
        },
    );
    let (pos_keys, rot_keys) = compute_transform_keys(unit, kind);
    let translation = pos_keys.first().map(|&(_, pos)| pos);
    let rotation = rot_keys.first().map(|&(_, quat)| UnitQuaternion(quat));
    let node_index = builder
        .root
        .push(Node {
            name: Some(unit_name.clone()),
            translation,
            rotation,
            extensions: Some(NodeExt {
                khr_lights_punctual: Some(KhrLightsPunctual { light: light_index }),
            }),
            extras: light_extras(unit, class),
            ..Node::default()
        })
        .value();
    add_scene_roots(&mut builder.root, "event", &[node_index]);
    record_light_animation(builder, anim, node_index, &pos_keys, &rot_keys);
    ExportedLight {
        unit_name,
        class: class.to_owned(),
        node_index,
    }
}

fn push_light(root: &mut Root, light: Light) -> Index<Light> {
    let ext = root.extensions.get_or_insert_with(Default::default);
    let khr = ext.khr_lights_punctual.get_or_insert_with(Default::default);
    let index = khr.lights.len();
    khr.lights.push(light);
    Index::new(u32::try_from(index).unwrap_or(u32::MAX))
}

fn normalized_color_intensity(unit: &Unit<'_>) -> ([f32; 3], f32) {
    let primary = first_vec3(unit.property("LightColor"))
        .or_else(|| first_vec3(unit.property("mColor")))
        .unwrap_or([1.0, 1.0, 1.0]);
    let max_c = primary[0].max(primary[1]).max(primary[2]).max(0.0);
    if max_c > 1.0 {
        let color = primary.map(|c| (c / max_c).clamp(0.0, 1.0));
        (color, max_c)
    } else {
        let color = primary.map(|c| c.clamp(0.0, 1.0));
        (color, 1.0)
    }
}

fn spot_cone(unit: &Unit<'_>) -> Spot {
    let cone_deg = first_float(unit.property("mCone")).unwrap_or(30.0);
    let spread_deg = first_float(unit.property("mSpread")).unwrap_or(10.0);
    let inner = cone_deg.to_radians().clamp(0.0, FRAC_PI_2 - 0.001);
    let outer = (cone_deg + spread_deg.max(0.0))
        .to_radians()
        .clamp(inner + 0.001, FRAC_PI_2);
    Spot {
        inner_cone_angle: inner,
        outer_cone_angle: outer,
    }
}

type TransformKeys = (Vec<(u32, [f32; 3])>, Vec<(u32, [f32; 4])>);

fn compute_transform_keys(unit: &Unit<'_>, kind: LightKind) -> TransformKeys {
    let pos_keys = vec3_keys(unit.property("mPos"));
    match kind {
        LightKind::Point => (pos_keys, Vec::new()),
        LightKind::Directional => {
            let dirs = vec3_keys(unit.property("mDir"));
            let rots = dirs
                .into_iter()
                .map(|(frame, dir)| (frame, dir_to_quat(dir)))
                .collect();
            (pos_keys, rots)
        }
        LightKind::Spot => {
            let targets = vec3_keys(unit.property("mTargetPos"));
            let dirs = vec3_keys(unit.property("mDir"));
            if targets.is_empty() && dirs.is_empty() {
                return (pos_keys, Vec::new());
            }
            let mut frames = BTreeSet::new();
            frames.extend(pos_keys.iter().map(|&(f, _)| f));
            frames.extend(targets.iter().map(|&(f, _)| f));
            frames.extend(dirs.iter().map(|&(f, _)| f));
            let rots = frames
                .into_iter()
                .map(|frame| {
                    let pos = sample_vec3(&pos_keys, frame).unwrap_or([0.0; 3]);
                    let quat = if let Some(target) = sample_vec3(&targets, frame) {
                        look_at(pos, target, [0.0, 1.0, 0.0])
                    } else if let Some(dir) = sample_vec3(&dirs, frame) {
                        dir_to_quat(dir)
                    } else {
                        [0.0, 0.0, 0.0, 1.0]
                    };
                    (frame, quat)
                })
                .collect();
            (pos_keys, rots)
        }
    }
}

fn dir_to_quat(dir: [f32; 3]) -> [f32; 4] {
    let v = Vec3::from(dir).normalize_or_zero();
    if v == Vec3::ZERO {
        return [0.0, 0.0, 0.0, 1.0];
    }
    // `mDir` points from the lit surface toward the light source, so light shines along `-v`.
    let shine = -v;
    Quat::from_rotation_arc(Vec3::NEG_Z, shine)
        .normalize()
        .to_array()
}

fn record_light_animation(
    builder: &mut Builder,
    anim: &mut Animation,
    node: usize,
    pos_keys: &[(u32, [f32; 3])],
    rot_keys: &[(u32, [f32; 4])],
) {
    let mut accessors = Accessors::new(&mut builder.root, &mut builder.bin);
    if varies_vec3(pos_keys) {
        let frames: Vec<u32> = pos_keys.iter().map(|&(f, _)| f).collect();
        let values: Vec<f32> = pos_keys.iter().flat_map(|&(_, v)| v).collect();
        let times = accessors.times(&frames);
        accessors.channel(anim, Keyed { times, node }, Property::Translation, &values);
    }
    if varies_quat(rot_keys) {
        let frames: Vec<u32> = rot_keys.iter().map(|&(f, _)| f).collect();
        let values: Vec<f32> = rot_keys.iter().flat_map(|&(_, q)| q).collect();
        let times = accessors.times(&frames);
        accessors.channel(anim, Keyed { times, node }, Property::Rotation, &values);
    }
}

fn varies_vec3(keys: &[(u32, [f32; 3])]) -> bool {
    let Some((_, first)) = keys.first() else {
        return false;
    };
    keys.len() > 1
        && keys
            .iter()
            .any(|(_, v)| v.iter().zip(first).any(|(a, b)| a.to_bits() != b.to_bits()))
}

fn varies_quat(keys: &[(u32, [f32; 4])]) -> bool {
    let Some((_, first)) = keys.first() else {
        return false;
    };
    keys.len() > 1
        && keys
            .iter()
            .any(|(_, q)| q.iter().zip(first).any(|(a, b)| a.to_bits() != b.to_bits()))
}

fn light_extras(unit: &Unit<'_>, class: &str) -> Option<Box<serde_json::value::RawValue>> {
    let draw_keys: Vec<(u32, bool)> = unit
        .property("Draw")
        .map(|track| {
            track
                .keys
                .iter()
                .filter_map(|k| match k.value {
                    Value::Bool(b) => Some((k.frame.unwrap_or(0), b)),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    let color_keys = vec3_keys(unit.property("mColor"));
    let meta = serde_json::json!({
        "ddon_class": class,
        "group": first_int(unit.property("mGroup")),
        "attr": first_int(unit.property("mAttr")),
        "mode": first_int(unit.property("mMode")),
        "start": first_float(unit.property("mStart")),
        "end": first_float(unit.property("mEnd")),
        "blink_enable": first_bool(unit.property("mBlinkEnable")),
        "draw_keys": draw_keys,
        "color_keys": color_keys,
    });
    gltf_builder::extras(&meta)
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

fn sample_vec3(keys: &[(u32, [f32; 3])], frame: u32) -> Option<[f32; 3]> {
    keys.iter()
        .rev()
        .find(|&&(f, _)| f <= frame)
        .or_else(|| keys.first())
        .map(|&(_, v)| v)
}

fn first_vec3(track: Option<&Track>) -> Option<[f32; 3]> {
    vec3_keys(track).first().map(|&(_, v)| v)
}

fn first_float(track: Option<&Track>) -> Option<f32> {
    track?.keys.first().and_then(|k| match k.value {
        Value::Float(v) => Some(v),
        _ => None,
    })
}

fn first_int(track: Option<&Track>) -> Option<i32> {
    track?.keys.first().and_then(|k| match k.value {
        Value::Int(v) => Some(v),
        _ => None,
    })
}

fn first_bool(track: Option<&Track>) -> Option<bool> {
    track?.keys.first().and_then(|k| match k.value {
        Value::Bool(v) => Some(v),
        _ => None,
    })
}
