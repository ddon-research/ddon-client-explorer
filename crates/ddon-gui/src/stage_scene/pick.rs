//! Raycasting against shown stage placements using a cached triangle BVH.

use super::{Showing, StagePlan, shown};
use crate::orbit::Orbit;
use ddon_render::glam::{Vec2, Vec3, Vec3A};
use ddon_render::{Bounds, Scene};
use obvhs::aabb::Aabb;
use obvhs::bvh2::Bvh2;
use obvhs::bvh2::builder::build_bvh2;
use obvhs::ray::{Ray, RayHit};
use obvhs::{Boundable, BvhBuildParams};
use std::fmt;
use std::time::Duration;

struct TriBounds(Aabb);

impl Boundable for TriBounds {
    fn aabb(&self) -> Aabb {
        self.0
    }
}

/// Cached local-space BVH2 over a stage file's triangles.
pub(super) struct SceneBvh {
    bvh: Bvh2,
    triangles: Vec<[Vec3; 3]>,
}

impl fmt::Debug for SceneBvh {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SceneBvh")
            .field("nodes", &self.bvh.nodes.len())
            .field("triangles", &self.triangles.len())
            .finish()
    }
}

impl SceneBvh {
    /// Builds a local-space BVH2 for all valid finite triangles in `scene`.
    pub(super) fn build(scene: &Scene) -> Option<Self> {
        let mut triangles = Vec::new();
        let mut bounds = Vec::new();
        for draw in &scene.draws {
            for &[i0, i1, i2] in draw.indices.as_chunks::<3>().0 {
                let (Ok(i0), Ok(i1), Ok(i2)) = (
                    usize::try_from(i0),
                    usize::try_from(i1),
                    usize::try_from(i2),
                ) else {
                    continue;
                };
                let (Some(v0), Some(v1), Some(v2)) = (
                    draw.vertices.get(i0),
                    draw.vertices.get(i1),
                    draw.vertices.get(i2),
                ) else {
                    continue;
                };
                let p0 = Vec3::from(v0.position);
                let p1 = Vec3::from(v1.position);
                let p2 = Vec3::from(v2.position);
                if !(p0.is_finite() && p1.is_finite() && p2.is_finite()) {
                    continue;
                }
                let min = p0.min(p1).min(p2);
                let max = p0.max(p1).max(p2);
                let pad = Vec3::splat((max - min).abs().max_element() * 1.0e-5 + 1.0e-4);
                triangles.push([p0, p1, p2]);
                bounds.push(TriBounds(Aabb::new(
                    Vec3A::from(min - pad),
                    Vec3A::from(max + pad),
                )));
            }
        }
        if triangles.is_empty() {
            return None;
        }
        let bvh = build_bvh2(
            &bounds,
            BvhBuildParams::medium_build(),
            &mut Duration::default(),
        );
        Some(Self { bvh, triangles })
    }

    fn intersect(&self, origin: Vec3, dir: Vec3, max_t: f32) -> Option<f32> {
        if !(origin.is_finite() && dir.is_finite()) || dir == Vec3::ZERO || max_t <= 0.0 {
            return None;
        }
        if dir.abs().min_element() <= f32::EPSILON {
            return self.intersect_linear(origin, dir, max_t);
        }
        let ray = Ray::new(Vec3A::from(origin), Vec3A::from(dir), 0.0, max_t);
        let mut hit = RayHit::none();
        let hit_any = self.bvh.ray_traverse(ray, &mut hit, |_ray, id| {
            let Some(&prim) = self.bvh.primitive_indices.get(id) else {
                return f32::INFINITY;
            };
            let Ok(tri_idx) = usize::try_from(prim) else {
                return f32::INFINITY;
            };
            let Some(&[v0, v1, v2]) = self.triangles.get(tri_idx) else {
                return f32::INFINITY;
            };
            ray_triangle(origin, dir, v0, v1, v2).unwrap_or(f32::INFINITY)
        });
        (hit_any && hit.t.is_finite() && hit.t > 0.0 && hit.t < max_t).then_some(hit.t)
    }

    fn intersect_linear(&self, origin: Vec3, dir: Vec3, max_t: f32) -> Option<f32> {
        let mut best: Option<f32> = None;
        let mut limit = max_t;
        for &[v0, v1, v2] in &self.triangles {
            if let Some(t) = ray_triangle(origin, dir, v0, v1, v2)
                && t < limit
            {
                limit = t;
                best = Some(t);
            }
        }
        best
    }
}

/// The shown place under `at` (the cursor's place in a view of `aspect`, x and y from -1 to 1,
/// y up) as `orbit` sees the stage: the nearest triangle hit along the click ray, with a local
/// bounding-box broadphase and cached BVH traversal so partially behind-camera and enclosing
/// geometry pick cleanly.
pub fn pick(
    plan: &StagePlan,
    showing: &Showing,
    orbit: &Orbit,
    aspect: f32,
    at: Vec2,
) -> Option<usize> {
    if !at.is_finite() {
        return None;
    }
    let (ray_origin, ray_dir) = orbit.ray(at, aspect);
    if ray_dir == Vec3::ZERO {
        return None;
    }
    let mut best: Option<(f32, usize)> = None;
    for index in shown(plan, showing) {
        let placed = &plan.placed[index];
        let Some(file) = plan.files.get(placed.file) else {
            continue;
        };
        let Some(Some(Ok(scene))) = file.built.as_ref().map(Some) else {
            continue;
        };
        let Some(local) = scene.bounds() else {
            continue;
        };
        if placed.matrix.determinant().abs() <= 1.0e-12 {
            continue;
        }
        let inv = placed.matrix.inverse();
        let local_origin = inv.transform_point3(ray_origin);
        let local_dir = inv.transform_vector3(ray_dir);
        let max_t = best.map_or(f32::INFINITY, |(t, _)| t);
        if !ray_hits_bounds(local_origin, local_dir, local, max_t) {
            continue;
        }
        let Some(scene_bvh) = file.scene_bvh(scene) else {
            continue;
        };
        if let Some(t) = scene_bvh.intersect(local_origin, local_dir, max_t) {
            best = Some((t, index));
        }
    }
    best.map(|(_, index)| index)
}

/// Slab intersection test for a ray `(origin, dir)` against `bounds` on `0 <= t <= max_t`.
fn ray_hits_bounds(origin: Vec3, dir: Vec3, bounds: Bounds, max_t: f32) -> bool {
    let pad = Vec3::splat((bounds.max - bounds.min).abs().max_element() * 1.0e-5 + 1.0e-4);
    let min = bounds.min - pad;
    let max = bounds.max + pad;
    let mut t_min = 0.0_f32;
    let mut t_max = max_t;
    for axis in 0..3 {
        let o = origin[axis];
        let d = dir[axis];
        let bmin = min[axis];
        let bmax = max[axis];
        if d.abs() <= 1.0e-12 {
            if o < bmin || o > bmax {
                return false;
            }
        } else {
            let inv = 1.0 / d;
            let mut t1 = (bmin - o) * inv;
            let mut t2 = (bmax - o) * inv;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
            }
            t_min = t_min.max(t1);
            t_max = t_max.min(t2);
            if t_min > t_max {
                return false;
            }
        }
    }
    t_max >= 0.0
}

/// Double-sided Möller-Trumbore ray-vs-triangle intersection returning positive ray `t`.
fn ray_triangle(origin: Vec3, dir: Vec3, v0: Vec3, v1: Vec3, v2: Vec3) -> Option<f32> {
    const BARY_EPS: f32 = 1.0e-6;
    let e1 = v1 - v0;
    let e2 = v2 - v0;
    let pvec = dir.cross(e2);
    let det = e1.dot(pvec);
    let norm_sq = e1.length_squared() * e2.length_squared() * dir.length_squared();
    if !norm_sq.is_finite() || norm_sq == 0.0 || det * det <= 1.0e-14 * norm_sq {
        return None;
    }
    let inv_det = 1.0 / det;
    let tvec = origin - v0;
    let u = tvec.dot(pvec) * inv_det;
    if !(-BARY_EPS..=1.0 + BARY_EPS).contains(&u) {
        return None;
    }
    let qvec = tvec.cross(e1);
    let v = dir.dot(qvec) * inv_det;
    if v < -BARY_EPS || u + v > 1.0 + BARY_EPS {
        return None;
    }
    let t = e2.dot(qvec) * inv_det;
    (t.is_finite() && t > 0.0).then_some(t)
}
