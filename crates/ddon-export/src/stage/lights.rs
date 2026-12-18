//! Stage light and scheduler unit placement extraction from `rScheduler` (`.sdl`) files.

use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::dti::name_of;
use ddon_client::scheduler::{Scheduler, Track, Unit, Value};
use glam::{Mat4, Quat, Vec3};

/// Parameters of a stage light unit extracted from a stage light or effect scheduler.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StageLightKind {
    /// Omnidirectional point light with smooth distance falloff over `[start, end]`.
    Point {
        /// World-space position (stage centimetres before frame scaling).
        position: [f32; 3],
        /// Linear RGB daytime colour.
        day_color: [f32; 3],
        /// Linear RGB nighttime colour.
        night_color: [f32; 3],
        /// Inner distance where falloff begins.
        start: f32,
        /// Outer distance where intensity reaches zero.
        end: f32,
    },
    /// Infinite directional light (`direction` points from lit surface toward the light).
    Directional {
        /// Normalized direction pointing toward the light source.
        direction: [f32; 3],
        /// Linear RGB daytime colour.
        day_color: [f32; 3],
        /// Linear RGB nighttime colour.
        night_color: [f32; 3],
    },
    /// Sky/ground hemisphere fill light.
    Hemisphere {
        /// Upper-hemisphere daytime colour.
        sky_day: [f32; 3],
        /// Lower-hemisphere daytime colour.
        ground_day: [f32; 3],
        /// Upper-hemisphere nighttime colour.
        sky_night: [f32; 3],
        /// Lower-hemisphere nighttime colour.
        ground_night: [f32; 3],
    },
    /// Constant ambient light.
    Ambient {
        /// Linear RGB daytime ambient colour.
        day_color: [f32; 3],
        /// Linear RGB nighttime ambient colour.
        night_color: [f32; 3],
    },
}

/// One light unit extracted from a stage scheduler.
#[derive(Clone, Debug, PartialEq)]
pub struct StageLight {
    /// Unit track name (`DayNightPointLight1`, `InfiniteLight`, ...).
    pub name: String,
    /// Light parameters.
    pub kind: StageLightKind,
}

impl StageLight {
    /// Scales point-light positions and attenuation radii by `scale` (for example `0.01` to
    /// convert stage centimetres to metres).
    #[must_use]
    pub fn scaled(&self, scale: f32) -> Self {
        let kind = match self.kind {
            StageLightKind::Point {
                position,
                day_color,
                night_color,
                start,
                end,
            } => StageLightKind::Point {
                position: position.map(|v| v * scale),
                day_color,
                night_color,
                start: start * scale,
                end: end * scale,
            },
            other => other,
        };
        Self {
            name: self.name.clone(),
            kind,
        }
    }
}

/// One model-bearing unit from a stage model scheduler, with its `mDrawMode` and local-to-stage
/// transform (`T(mPos) · Ry · Rx · Rz · S(mScale)`).
#[derive(Clone, Debug, PartialEq)]
pub struct SchedulerModelUnit {
    /// Unit track name (`ScrBaseModel`, `SkyWaterModel`, ...).
    pub name: String,
    /// Model resource path (`scr\fd\model\ma\ma000_01_md00`).
    pub model_path: String,
    /// `mDrawMode` bitmask (defaults to `7`, matching `uBaseModel::uBaseModel`).
    pub draw_mode: u32,
    /// World-space placement matrix in stage units (centimetres).
    pub matrix: Mat4,
}

/// Extracts stage lights (`Point`, `Directional`, `Hemisphere`, `Ambient`) from an `rScheduler`
/// byte slice.
///
/// # Errors
///
/// The scheduler does not read or has a version with no layout here.
pub fn extract_scheduler_lights(
    bytes: &[u8],
    layout: Layout,
) -> Result<Vec<StageLight>, super::StageError> {
    let schedule = match Scheduler::read(bytes, layout) {
        Ok(Scheduler::V22(schedule)) => schedule,
        Ok(Scheduler::Unknown { version, .. }) => {
            return Err(super::StageError::UnsupportedVersion {
                kind: "rScheduler",
                version: u32::from(version),
            });
        }
        Err(error) => return Err(super::StageError::Schema(error)),
    };
    let mut lights = Vec::new();
    for unit in schedule.units() {
        if let Some(light) = parse_light_unit(&unit) {
            lights.push(light);
        }
    }
    Ok(lights)
}

/// Extracts per-unit `mDrawMode` and `mPos`/`mAngle`/`mScale` placement matrices for every
/// model-bearing unit in an `rScheduler` byte slice.
#[must_use]
pub fn scheduler_model_units(bytes: &[u8], layout: Layout) -> Vec<SchedulerModelUnit> {
    let Ok(Scheduler::V22(schedule)) = Scheduler::read(bytes, layout) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for unit in schedule.units() {
        let Some(model_track) = unit.property("mpModel") else {
            continue;
        };
        let Some(model_path) = first_resource_path(model_track) else {
            continue;
        };
        let name = unit_name(&unit, "model");
        let draw_mode = unit_draw_mode(&unit);
        let pos = first_vec3(unit.property("mPos")).unwrap_or([0.0; 3]);
        let angle = first_vec3(unit.property("mAngle")).unwrap_or([0.0; 3]);
        let scale = first_vec3(unit.property("mScale")).unwrap_or([1.0; 3]);
        let rot = Quat::from_rotation_y(angle[1])
            * Quat::from_rotation_x(angle[0])
            * Quat::from_rotation_z(angle[2]);
        let matrix = Mat4::from_scale_rotation_translation(
            Vec3::from_array(scale),
            rot,
            Vec3::from_array(pos),
        );
        out.push(SchedulerModelUnit {
            name,
            model_path,
            draw_mode,
            matrix,
        });
    }
    out
}

fn parse_light_unit(unit: &Unit<'_>) -> Option<StageLight> {
    let name = unit_name(unit, "");
    if name.contains("Shadow") {
        return None;
    }
    let class = name_of(unit.dti_id);
    if matches!(
        class,
        Some("uPointShadow" | "uPointShadowExt" | "uSpotShadow" | "uSpotShadowExt" | "uShadow")
    ) {
        return None;
    }
    parse_hemi_light(unit, class, &name)
        .or_else(|| parse_point_light(unit, class, &name))
        .or_else(|| parse_dir_light(unit, class, &name))
        .or_else(|| parse_ambient_light(unit, class, &name))
}

fn parse_hemi_light(unit: &Unit<'_>, class: Option<&str>, name: &str) -> Option<StageLight> {
    let is_hemi = matches!(
        class,
        Some(
            "uHemiSphereLight"
                | "uHemiSphereLightExt"
                | "uDayNightHemiSphereLight"
                | "uSkyHemiSphereLight"
        )
    ) || (unit.property("mRevColor").is_some() && unit.property("mColor").is_some());
    if !is_hemi {
        return None;
    }
    let sky_day = first_vec3(unit.property("mColor")).unwrap_or([0.0; 3]);
    let ground_day = first_vec3(unit.property("mRevColor")).unwrap_or([0.0; 3]);
    let night_enabled = first_bool(unit.property("mEnableNightColor")).unwrap_or(false);
    let sky_night = if night_enabled {
        first_vec3(unit.property("mNightColor")).unwrap_or(sky_day)
    } else {
        sky_day
    };
    let ground_night = if night_enabled {
        first_vec3(unit.property("mNightRevColor")).unwrap_or(ground_day)
    } else {
        ground_day
    };
    Some(StageLight {
        name: fallback_name(name, "HemiSphereLight"),
        kind: StageLightKind::Hemisphere {
            sky_day,
            ground_day,
            sky_night,
            ground_night,
        },
    })
}

fn parse_point_light(unit: &Unit<'_>, class: Option<&str>, name: &str) -> Option<StageLight> {
    let is_point = matches!(
        class,
        Some(
            "uPointLight"
                | "uPointLightExt"
                | "uBlinkPointLight"
                | "uDayNightPointLight"
                | "uSynchroPointLight"
                | "uLanternLight"
        )
    ) || (unit.property("mPos").is_some()
        && (unit.property("mEnd").is_some() || unit.property("mStart").is_some())
        && (unit.property("mColor").is_some()
            || unit.property("LightColor").is_some()
            || unit.property("mNightColor").is_some()));
    if !is_point {
        return None;
    }
    let position = first_vec3(unit.property("mPos")).unwrap_or([0.0; 3]);
    let day_color = first_vec3(unit.property("mColor"))
        .or_else(|| first_vec3(unit.property("LightColor")))
        .unwrap_or([1.0; 3]);
    let night_enabled = first_bool(unit.property("mEnableNightColor")).unwrap_or(false);
    let night_color = if night_enabled {
        first_vec3(unit.property("mNightColor")).unwrap_or(day_color)
    } else {
        day_color
    };
    let start = first_float(unit.property("mStart")).unwrap_or(0.0);
    let end = first_float(unit.property("mEnd")).unwrap_or(start);
    Some(StageLight {
        name: fallback_name(name, "PointLight"),
        kind: StageLightKind::Point {
            position,
            day_color,
            night_color,
            start,
            end,
        },
    })
}

fn parse_dir_light(unit: &Unit<'_>, class: Option<&str>, name: &str) -> Option<StageLight> {
    let is_dir = matches!(
        class,
        Some(
            "uInfiniteLight" | "uInfiniteLightExt" | "uDayNightInfiniteLight" | "uSkyInfiniteLight"
        )
    ) || (unit.property("mDir").is_some()
        && unit.property("mPos").is_none()
        && (unit.property("mColor").is_some() || unit.property("mLightColor").is_some()));
    if !is_dir {
        return None;
    }
    let raw_dir = first_vec3(unit.property("mDir")).unwrap_or([0.2, 0.8, 0.6]);
    let dir = Vec3::from_array(raw_dir).normalize_or_zero();
    let direction = if dir == Vec3::ZERO {
        [0.0, 1.0, 0.0]
    } else {
        dir.to_array()
    };
    let day_color = first_vec3(unit.property("mColor"))
        .or_else(|| first_vec3(unit.property("mLightColor")))
        .unwrap_or([1.0; 3]);
    let night_enabled = first_bool(unit.property("mEnableNightColor")).unwrap_or(false);
    let night_color = if night_enabled {
        first_vec3(unit.property("mNightColor")).unwrap_or(day_color)
    } else {
        day_color
    };
    Some(StageLight {
        name: fallback_name(name, "InfiniteLight"),
        kind: StageLightKind::Directional {
            direction,
            day_color,
            night_color,
        },
    })
}

fn parse_ambient_light(unit: &Unit<'_>, class: Option<&str>, name: &str) -> Option<StageLight> {
    let is_ambient =
        matches!(class, Some("uAmbientLight")) || name.eq_ignore_ascii_case("AmbientLight");
    if !is_ambient {
        return None;
    }
    let day_color = first_vec3(unit.property("mColor"))
        .or_else(|| first_vec3(unit.property("LightColor")))
        .unwrap_or([0.0; 3]);
    let night_enabled = first_bool(unit.property("mEnableNightColor")).unwrap_or(false);
    let night_color = if night_enabled {
        first_vec3(unit.property("mNightColor")).unwrap_or(day_color)
    } else {
        day_color
    };
    Some(StageLight {
        name: fallback_name(name, "AmbientLight"),
        kind: StageLightKind::Ambient {
            day_color,
            night_color,
        },
    })
}

fn fallback_name(name: &str, default: &str) -> String {
    if name.is_empty() {
        default.to_owned()
    } else {
        name.to_owned()
    }
}

fn unit_name(unit: &Unit<'_>, fallback: &str) -> String {
    unit.track.track.name_text().map_or_else(
        || fallback.to_owned(),
        |text| String::from_utf8_lossy(text.as_bytes()).into_owned(),
    )
}

fn unit_draw_mode(unit: &Unit<'_>) -> u32 {
    let Some(track) = unit.property("mDrawMode") else {
        return 7;
    };
    let mut combined: Option<u32> = None;
    for key in &track.keys {
        if let Value::Int(mode) = key.value {
            let bits = u32::from_ne_bytes(mode.to_ne_bytes());
            combined = Some(combined.map_or(bits, |acc| acc | bits));
        }
    }
    combined.unwrap_or(7)
}

fn first_resource_path(track: &Track) -> Option<String> {
    track.keys.iter().find_map(|key| match &key.value {
        Value::Resource(Some(res)) => {
            let path = String::from_utf8_lossy(res.path.as_bytes()).into_owned();
            (!path.is_empty()).then_some(path)
        }
        _ => None,
    })
}

fn first_vec3(track: Option<&Track>) -> Option<[f32; 3]> {
    track?.keys.iter().find_map(|key| match key.value {
        Value::Vector(v) => Some([v[0], v[1], v[2]]),
        _ => None,
    })
}

fn first_float(track: Option<&Track>) -> Option<f32> {
    track?.keys.iter().find_map(|key| match key.value {
        Value::Float(v) => Some(v),
        _ => None,
    })
}

fn first_bool(track: Option<&Track>) -> Option<bool> {
    track?.keys.iter().find_map(|key| match key.value {
        Value::Bool(v) => Some(v),
        _ => None,
    })
}
