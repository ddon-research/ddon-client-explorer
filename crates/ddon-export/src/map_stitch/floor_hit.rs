//! Floor resolution for map spots (`rMapSpotData`) against `rGUIMapSetting::data`
//! (`AreaHitShape` volumes and `mFloorBaseId`).

use ddon_client::layout_group::AreaHitShape;
use ddon_client::map::MapSetting;
use ddon_client::map::spot::Spot;
use ddon_client::zone::ShapeKind;

/// Resolves which floor `spot` belongs to under `setting`, returning `None` when the spot
/// applies to every floor (`!spot.floor_check.0`, or no floor could be determined).
#[must_use]
pub fn resolve_spot_floor(setting: &MapSetting, spot: &Spot) -> Option<u32> {
    if !spot.floor_check.0 {
        return None;
    }
    if let Ok(floor) = u32::try_from(spot.floor_no) {
        return Some(floor);
    }
    floor_id_from_pos(setting, spot.pos.0.map(|value| value.0))
}

/// Evaluates `rGUIMapSetting` floor volumes in order for 3D world position `pos`, falling back
/// to `mFloorBaseId` when no shape contains `pos` and `mFloorBaseId >= 0`.
#[must_use]
pub fn floor_id_from_pos(setting: &MapSetting, pos: [f32; 3]) -> Option<u32> {
    if pos.iter().all(|value| value.is_finite()) {
        for entry in &setting.data.0 {
            if entry
                .shape
                .as_ref()
                .is_some_and(|shape| shape_contains_point(shape, pos))
            {
                return Some(entry.floor_id);
            }
        }
    }
    u32::try_from(setting.floor_base_id).ok()
}

/// Returns `true` when 3D world point `pos` lies inside `shape`'s `nZone` volume.
#[must_use]
pub fn shape_contains_point(shape: &AreaHitShape, pos: [f32; 3]) -> bool {
    if !pos.iter().all(|value| value.is_finite()) {
        return false;
    }
    let Some(zone) = shape.zone.as_ref() else {
        return false;
    };
    match &zone.kind {
        ShapeKind::Obb(obb) => point_in_obb(&obb.obb, pos),
        ShapeKind::Aabb(aabb) => point_in_aabb(&aabb.aabb, pos),
        ShapeKind::Sphere(sphere) => point_in_sphere(&sphere.sphere, pos),
        ShapeKind::Cylinder(cylinder) => point_in_cylinder(&cylinder.cylinder, pos),
        ShapeKind::Capsule(capsule) => point_in_capsule(&capsule.capsule, pos),
        ShapeKind::Area(area) => point_in_area(area.bottom, area.height, &area.vertex, pos),
        ShapeKind::Cone(cone) => point_in_cone(
            cone.pos,
            cone.height,
            cone.top_radius,
            cone.bottom_radius,
            pos,
        ),
        ShapeKind::Global => true,
        ShapeKind::None | ShapeKind::Point(_) | ShapeKind::Line(_) | ShapeKind::Panel(_) => false,
    }
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn point_in_obb(obb: &[f32; 20], pos: [f32; 3]) -> bool {
    let center = [obb[12], obb[13], obb[14]];
    let delta = sub(pos, center);
    let axes = [
        ([obb[0], obb[1], obb[2]], obb[16]),
        ([obb[4], obb[5], obb[6]], obb[17]),
        ([obb[8], obb[9], obb[10]], obb[18]),
    ];
    for (axis, extent) in axes {
        if extent < 0.0 {
            return false;
        }
        let len_sq = dot(axis, axis);
        if len_sq <= 0.0 {
            return false;
        }
        if dot(delta, axis).abs() > extent * len_sq {
            return false;
        }
    }
    true
}

fn point_in_aabb(aabb: &[f32; 8], pos: [f32; 3]) -> bool {
    pos[0] >= aabb[0]
        && pos[0] <= aabb[4]
        && pos[1] >= aabb[1]
        && pos[1] <= aabb[5]
        && pos[2] >= aabb[2]
        && pos[2] <= aabb[6]
}

fn point_in_sphere(sphere: &[f32; 4], pos: [f32; 3]) -> bool {
    let r = sphere[3];
    if r < 0.0 {
        return false;
    }
    let delta = sub(pos, [sphere[0], sphere[1], sphere[2]]);
    dot(delta, delta) <= r * r
}

fn point_in_cylinder(cyl: &[f32; 12], pos: [f32; 3]) -> bool {
    let p0 = [cyl[0], cyl[1], cyl[2]];
    let p1 = [cyl[4], cyl[5], cyl[6]];
    let r = cyl[8];
    if r < 0.0 {
        return false;
    }
    let axis = sub(p1, p0);
    let len_sq = dot(axis, axis);
    if len_sq <= 0.0 {
        return false;
    }
    let t = dot(sub(pos, p0), axis) / len_sq;
    if !(0.0..=1.0).contains(&t) {
        return false;
    }
    let closest = [
        p0[0] + axis[0] * t,
        p0[1] + axis[1] * t,
        p0[2] + axis[2] * t,
    ];
    let perp = sub(pos, closest);
    dot(perp, perp) <= r * r
}

fn point_in_capsule(cap: &[f32; 12], pos: [f32; 3]) -> bool {
    let p0 = [cap[0], cap[1], cap[2]];
    let p1 = [cap[4], cap[5], cap[6]];
    let r = cap[8];
    if r < 0.0 {
        return false;
    }
    let axis = sub(p1, p0);
    let len_sq = dot(axis, axis);
    let t = if len_sq <= 0.0 {
        0.0
    } else {
        (dot(sub(pos, p0), axis) / len_sq).clamp(0.0, 1.0)
    };
    let closest = [
        p0[0] + axis[0] * t,
        p0[1] + axis[1] * t,
        p0[2] + axis[2] * t,
    ];
    let delta = sub(pos, closest);
    dot(delta, delta) <= r * r
}

fn point_in_cone(
    base: [f32; 4],
    height: f32,
    top_radius: f32,
    bottom_radius: f32,
    pos: [f32; 3],
) -> bool {
    if height == 0.0 {
        return false;
    }
    let min_y = base[1].min(base[1] + height);
    let max_y = base[1].max(base[1] + height);
    if pos[1] < min_y || pos[1] > max_y {
        return false;
    }
    let t = ((pos[1] - base[1]) / height).clamp(0.0, 1.0);
    let r = bottom_radius + (top_radius - bottom_radius) * t;
    if r < 0.0 {
        return false;
    }
    let dx = pos[0] - base[0];
    let dz = pos[2] - base[2];
    dx * dx + dz * dz <= r * r
}

fn point_in_area(bottom: f32, height: f32, vertex: &[f32; 16], pos: [f32; 3]) -> bool {
    let min_y = bottom.min(bottom + height);
    let max_y = bottom.max(bottom + height);
    if pos[1] < min_y || pos[1] > max_y {
        return false;
    }
    let poly = [
        (vertex[0], vertex[2]),
        (vertex[4], vertex[6]),
        (vertex[8], vertex[10]),
        (vertex[12], vertex[14]),
    ];
    let (px, pz) = (pos[0], pos[2]);
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (xi, zi) = poly[i];
        let (xj, zj) = poly[j];
        let crosses = (zi > pz) != (zj > pz);
        if crosses && px < (xj - xi) * (pz - zi) / (zj - zi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}
