//! Pure 3D geometry builders and projection/raycasting helpers for `.col` (`rObjCollision`),
//! `.nav` (`rNavigationMesh`), `.lmt` (`rMotionList`), `.lcm` (`rCameraList`), and `.sbc`
//! triangle picking.

use crate::model3d::part_colour;
use ddon_client::Layout;
use ddon_client::camera_list::CameraList;
use ddon_client::core::Resource;
use ddon_client::motion_list::MotionList;
use ddon_client::navigation::NavigationMesh;
use ddon_client::obj_collision::{ObjCollision, ObjCollisionShapeKind, Shape};
use ddon_render::glam::{Mat4, Vec2, Vec3, Vec4};
use ddon_render::{Alpha, Camera, Draw, Material, Scene, Vertex};
use std::f32::consts::PI;

/// Builds a 3D [`Scene`] of tessellated spheres, capsules, and boxes from an `rObjCollision`
/// (`.col`) file, returning `(scene, shape_count)`.
///
/// # Errors
///
/// Returns an explanation if the file fails to parse or contains no drawable shapes.
pub fn obj_collision_scene(bytes: &[u8]) -> Result<(Scene, usize), String> {
    let col = ObjCollision::read(bytes, Layout::Pc).map_err(|error| error.to_string())?;
    let shapes = col.shapes().map_err(|error| error.to_string())?;
    if shapes.is_empty() {
        return Err("rObjCollision holds no geometry shapes".to_owned());
    }
    let mut scene = Scene::default();
    let mut node_materials = std::collections::BTreeMap::<usize, usize>::new();
    for shape in &shapes {
        let mat_idx = *node_materials.entry(shape.node).or_insert_with(|| {
            let idx = scene.materials.len();
            scene.materials.push(Material {
                name: Some(format!("node {} (id {})", shape.node, shape.node_id)),
                base_color: part_colour(shape.node),
                texture: None,
                alpha: Alpha::Opaque,
                double_sided: true,
                ..Material::default()
            });
            idx
        });
        let (vertices, indices) = tessellate_shape(shape);
        if !indices.is_empty() {
            scene.draws.push(Draw {
                vertices,
                indices,
                material: mat_idx,
                mesh: shape.node,
                ..Draw::default()
            });
        }
    }
    Ok((scene, shapes.len()))
}

/// Tessellates one [`Shape`] into triangles: sphere ([`ObjCollisionShapeKind::Sphere`]), capsule
/// ([`ObjCollisionShapeKind::Capsule`] or distinct endpoints), or box
/// ([`ObjCollisionShapeKind::Box`] / non-zero `extent`).
fn tessellate_shape(shape: &Shape) -> (Vec<Vertex>, Vec<u32>) {
    let p0 = Vec3::from_array(shape.offsets[0]);
    let p1 = Vec3::from_array(shape.offsets[1]);
    let ext = Vec3::from_array(shape.extent);
    let r = if shape.radius.is_finite() && shape.radius > 0.01 {
        shape.radius
    } else {
        10.0
    };
    let has_extent = ext.length_squared() > 1.0e-4;
    let span = (p1 - p0).length();
    let kind = shape.kind_enum();
    if kind == ObjCollisionShapeKind::Box
        || (matches!(kind, ObjCollisionShapeKind::Other(_)) && has_extent)
    {
        let half = Vec3::new(
            ext.x.abs().max(2.0),
            ext.y.abs().max(2.0),
            ext.z.abs().max(2.0),
        );
        box_mesh(p0, half)
    } else if kind == ObjCollisionShapeKind::Capsule || span > 1.0e-2 {
        capsule_mesh(p0, p1, r)
    } else {
        sphere_mesh(p0, r, 12, 8)
    }
}

/// Builds a 3D [`Scene`] from an `rNavigationMesh` (`.nav`) file, returning `(scene, node_count)`.
///
/// # Errors
///
/// Returns an explanation if the file fails to parse or holds no polygon triangles.
pub fn navigation_scene(bytes: &[u8]) -> Result<(Scene, usize), String> {
    let nav = NavigationMesh::read(bytes, Layout::Pc).map_err(|error| error.to_string())?;
    let Some(mesh) = nav.mesh() else {
        return Err("rNavigationMesh version has no layout here".to_owned());
    };
    let positions = &mesh.vertices.positions;
    let mut scene = Scene::default();
    scene.materials.push(Material {
        name: Some("nav walkable".to_owned()),
        base_color: [0.22, 0.72, 0.52, 1.0],
        texture: None,
        alpha: Alpha::Opaque,
        double_sided: true,
        ..Material::default()
    });
    scene.materials.push(Material {
        name: Some("nav disconnected".to_owned()),
        base_color: [0.78, 0.42, 0.24, 1.0],
        texture: None,
        alpha: Alpha::Opaque,
        double_sided: true,
        ..Material::default()
    });
    let mut walkable_verts = Vec::new();
    let mut walkable_idx = Vec::new();
    let mut disc_verts = Vec::new();
    let mut disc_idx = Vec::new();
    for node in &mesh.nodes {
        let poly = &node.polygon.0;
        if poly.len() < 3 {
            continue;
        }
        let (verts, idxs) = if node.connect.0 {
            (&mut walkable_verts, &mut walkable_idx)
        } else {
            (&mut disc_verts, &mut disc_idx)
        };
        let Some(v0) = poly
            .first()
            .and_then(|&i| usize::try_from(i).ok())
            .and_then(|i| positions.get(i))
            .copied()
        else {
            continue;
        };
        let p0 = Vec3::from_array(v0);
        for pair in poly[1..].windows(2) {
            let (Some(v1), Some(v2)) = (
                usize::try_from(pair[0])
                    .ok()
                    .and_then(|i| positions.get(i))
                    .copied(),
                usize::try_from(pair[1])
                    .ok()
                    .and_then(|i| positions.get(i))
                    .copied(),
            ) else {
                continue;
            };
            push_triangle(verts, idxs, p0, Vec3::from_array(v1), Vec3::from_array(v2));
        }
    }
    if !walkable_idx.is_empty() {
        scene.draws.push(Draw {
            vertices: walkable_verts,
            indices: walkable_idx,
            material: 0,
            mesh: 0,
            ..Draw::default()
        });
    }
    if !disc_idx.is_empty() {
        scene.draws.push(Draw {
            vertices: disc_verts,
            indices: disc_idx,
            material: 1,
            mesh: 1,
            ..Draw::default()
        });
    }
    if scene.draws.is_empty() {
        return Err("rNavigationMesh has no polygon triangles".to_owned());
    }
    Ok((scene, mesh.nodes.len()))
}

/// Builds a lightweight 3D preview [`Scene`] for an `rMotionList` (`.lmt`) file so the 3D
/// viewport frames cleanly around the origin before a `.mod` skeleton is bound.
///
/// # Errors
///
/// Returns an explanation if the file fails to parse or holds no motions.
pub fn motion_preview_scene(bytes: &[u8]) -> Result<(Scene, usize), String> {
    let list = MotionList::read(bytes, Layout::Pc).map_err(|error| error.to_string())?;
    let MotionList::V67(motions) = list else {
        return Err("rMotionList version has no layout here".to_owned());
    };
    let count = motions.motions.iter().filter(|m| m.is_some()).count();
    let mut scene = Scene::default();
    scene.materials.push(Material {
        name: Some("motion floor".to_owned()),
        base_color: [0.35, 0.42, 0.5, 1.0],
        texture: None,
        alpha: Alpha::Opaque,
        double_sided: true,
        ..Material::default()
    });
    let (vertices, indices) = box_mesh(Vec3::new(0.0, -2.0, 0.0), Vec3::new(100.0, 2.0, 100.0));
    scene.draws.push(Draw {
        vertices,
        indices,
        material: 0,
        mesh: 0,
        ..Draw::default()
    });
    let (v2, i2) = sphere_mesh(Vec3::new(0.0, 90.0, 0.0), 12.0, 10, 6);
    scene.draws.push(Draw {
        vertices: v2,
        indices: i2,
        material: 0,
        mesh: 1,
        ..Draw::default()
    });
    Ok((scene, count))
}

/// Builds a 3D [`Scene`] of camera markers along the cuts of an `rCameraList` (`.lcm`) file.
///
/// # Errors
///
/// Returns an explanation if the file fails to parse or holds no cuts.
pub fn camera_preview_scene(bytes: &[u8]) -> Result<(Scene, usize), String> {
    let list = CameraList::read(bytes, Layout::Pc).map_err(|error| error.to_string())?;
    let CameraList::V5(cams) = list else {
        return Err("rCameraList version has no layout here".to_owned());
    };
    if cams.cameras.is_empty() {
        return Err("rCameraList holds no camera cuts".to_owned());
    }
    let mut scene = Scene::default();
    scene.materials.push(Material {
        name: Some("camera eye".to_owned()),
        base_color: [0.25, 0.85, 0.95, 1.0],
        texture: None,
        alpha: Alpha::Opaque,
        double_sided: true,
        ..Material::default()
    });
    scene.materials.push(Material {
        name: Some("camera target".to_owned()),
        base_color: [0.98, 0.72, 0.25, 1.0],
        texture: None,
        alpha: Alpha::Opaque,
        double_sided: true,
        ..Material::default()
    });
    for (idx, cam) in cams.cameras.iter().enumerate() {
        let frames = cam.frame_num.max(1);
        let samples = frames.min(16);
        for s in 0..samples {
            #[expect(
                clippy::cast_precision_loss,
                reason = "sample index and frame count fit within f32 precision"
            )]
            let f = if samples <= 1 {
                0.0
            } else {
                (s as f32) * ((frames - 1) as f32) / ((samples - 1) as f32)
            };
            if let Ok(view) = cam.view(f) {
                let eye = Vec3::from_array(view.eye);
                let target = Vec3::from_array(view.target);
                if eye.is_finite() {
                    let (v, i) = sphere_mesh(eye, 6.0, 8, 5);
                    scene.draws.push(Draw {
                        vertices: v,
                        indices: i,
                        material: 0,
                        mesh: idx,
                        ..Draw::default()
                    });
                }
                if target.is_finite() {
                    let (v, i) = box_mesh(target, Vec3::splat(4.0));
                    scene.draws.push(Draw {
                        vertices: v,
                        indices: i,
                        material: 1,
                        mesh: idx,
                        ..Draw::default()
                    });
                }
            }
        }
    }
    if scene.draws.is_empty() {
        let (v, i) = box_mesh(Vec3::ZERO, Vec3::splat(10.0));
        scene.draws.push(Draw {
            vertices: v,
            indices: i,
            material: 0,
            mesh: 0,
            ..Draw::default()
        });
    }
    Ok((scene, cams.cameras.len()))
}

/// Result of raycasting a click against a 3D scene's triangles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TriangleHit {
    /// Index of the hit draw in `Scene::draws`.
    pub draw: usize,
    /// Mesh/part index (`Draw::mesh`).
    pub mesh: usize,
    /// Material index (`Draw::material`).
    pub material: usize,
    /// Triangle index within the hit draw.
    pub triangle: usize,
    /// Hit distance along the camera ray.
    pub distance: f32,
    /// World-space vertices of the hit triangle.
    pub corners: [Vec3; 3],
    /// Unit face normal of the hit triangle.
    pub normal: Vec3,
}

/// Raycasts a normalized-device-coordinate click `ndc` through `camera` against all visible
/// draws in `scene`, returning the closest triangle hit.
#[must_use]
pub fn pick_triangle(scene: &Scene, camera: &Camera, ndc: Vec2) -> Option<TriangleHit> {
    let inv = camera.view_projection().inverse();
    let near = unproject(inv, Vec3::new(ndc.x, ndc.y, 0.0))?;
    let far = unproject(inv, Vec3::new(ndc.x, ndc.y, 1.0))?;
    let dir = (far - near).normalize_or_zero();
    if dir == Vec3::ZERO {
        return None;
    }
    let mut best: Option<TriangleHit> = None;
    for (draw_idx, draw) in scene.draws.iter().enumerate() {
        for (tri_idx, tri) in draw.indices.as_chunks::<3>().0.iter().enumerate() {
            let (Some(a), Some(b), Some(c)) = (
                draw.vertices.get(tri[0] as usize),
                draw.vertices.get(tri[1] as usize),
                draw.vertices.get(tri[2] as usize),
            ) else {
                continue;
            };
            let v0 = Vec3::from_array(a.position);
            let v1 = Vec3::from_array(b.position);
            let v2 = Vec3::from_array(c.position);
            if let Some(dist) = ray_triangle(near, dir, v0, v1, v2)
                && best.as_ref().is_none_or(|prev| dist < prev.distance)
            {
                let normal = (v1 - v0).cross(v2 - v0).normalize_or_zero();
                best = Some(TriangleHit {
                    draw: draw_idx,
                    mesh: draw.mesh,
                    material: draw.material,
                    triangle: tri_idx,
                    distance: dist,
                    corners: [v0, v1, v2],
                    normal,
                });
            }
        }
    }
    best
}

fn unproject(inv_vp: Mat4, ndc: Vec3) -> Option<Vec3> {
    let clip = inv_vp * Vec4::new(ndc.x, ndc.y, ndc.z, 1.0);
    if clip.w.abs() < 1.0e-6 {
        return None;
    }
    Some(clip.truncate() / clip.w)
}

/// Möller–Trumbore ray-triangle intersection (both sides).
fn ray_triangle(origin: Vec3, dir: Vec3, v0: Vec3, v1: Vec3, v2: Vec3) -> Option<f32> {
    let edge1 = v1 - v0;
    let edge2 = v2 - v0;
    let pvec = dir.cross(edge2);
    let det = edge1.dot(pvec);
    if det.abs() < 1.0e-6 {
        return None;
    }
    let inv_det = 1.0 / det;
    let tvec = origin - v0;
    let bary_u = tvec.dot(pvec) * inv_det;
    if !(0.0..=1.0).contains(&bary_u) {
        return None;
    }
    let qvec = tvec.cross(edge1);
    let bary_v = dir.dot(qvec) * inv_det;
    if bary_v < 0.0 || bary_u + bary_v > 1.0 {
        return None;
    }
    let dist = edge2.dot(qvec) * inv_det;
    (dist > 0.0).then_some(dist)
}

/// Projects a world-space point into viewport screen coordinates; returns `None` when behind
/// the camera near plane.
#[must_use]
pub fn project_point(
    vp: Mat4,
    rect: eframe::egui::Rect,
    world: Vec3,
) -> Option<eframe::egui::Pos2> {
    let clip = vp * Vec4::new(world.x, world.y, world.z, 1.0);
    if clip.w <= 1.0e-4 {
        return None;
    }
    let ndc = clip.truncate() / clip.w;
    if ndc.z < 0.0 || ndc.z > 1.0 {
        return None;
    }
    Some(eframe::egui::Pos2::new(
        rect.min.x + f32::midpoint(ndc.x, 1.0) * rect.width(),
        rect.min.y + (1.0 - ndc.y) * 0.5 * rect.height(),
    ))
}

fn push_triangle(verts: &mut Vec<Vertex>, idxs: &mut Vec<u32>, a: Vec3, b: Vec3, c: Vec3) {
    let normal = (b - a).cross(c - a).normalize_or_zero();
    let n = if normal == Vec3::ZERO {
        Vec3::Y
    } else {
        normal
    };
    let Ok(base) = u32::try_from(verts.len()) else {
        return;
    };
    for p in [a, b, c] {
        verts.push(Vertex {
            position: p.to_array(),
            normal: n.to_array(),
            tangent: [1.0, 0.0, 0.0, 1.0],
            uv: [0.0, 0.0],
            uv1: [0.0, 0.0],
            color: [1.0, 1.0, 1.0, 1.0],
        });
    }
    idxs.extend_from_slice(&[base, base + 1, base + 2]);
}

/// Builds a unit-coloured axis-aligned box centred at `center` with half-extents `half`.
pub(crate) fn box_mesh(center: Vec3, half: Vec3) -> (Vec<Vertex>, Vec<u32>) {
    let c = [
        center + Vec3::new(-half.x, -half.y, -half.z),
        center + Vec3::new(half.x, -half.y, -half.z),
        center + Vec3::new(half.x, half.y, -half.z),
        center + Vec3::new(-half.x, half.y, -half.z),
        center + Vec3::new(-half.x, -half.y, half.z),
        center + Vec3::new(half.x, -half.y, half.z),
        center + Vec3::new(half.x, half.y, half.z),
        center + Vec3::new(-half.x, half.y, half.z),
    ];
    let faces = [
        [0, 1, 2, 3],
        [5, 4, 7, 6],
        [4, 0, 3, 7],
        [1, 5, 6, 2],
        [3, 2, 6, 7],
        [4, 5, 1, 0],
    ];
    let mut verts = Vec::with_capacity(36);
    let mut idxs = Vec::with_capacity(36);
    for [i0, i1, i2, i3] in faces {
        push_triangle(&mut verts, &mut idxs, c[i0], c[i1], c[i2]);
        push_triangle(&mut verts, &mut idxs, c[i0], c[i2], c[i3]);
    }
    (verts, idxs)
}

/// Builds a UV sphere centred at `center` with `radius`.
pub(crate) fn sphere_mesh(
    center: Vec3,
    radius: f32,
    slices: u32,
    stacks: u32,
) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::new();
    let mut idxs = Vec::new();
    #[expect(
        clippy::cast_precision_loss,
        reason = "small tessellation counts <= 32"
    )]
    let (fslices, fstacks) = (slices as f32, stacks as f32);
    for st in 0..stacks {
        #[expect(
            clippy::cast_precision_loss,
            reason = "small tessellation counts <= 32"
        )]
        let (t0, t1) = (PI * (st as f32) / fstacks, PI * ((st + 1) as f32) / fstacks);
        for sl in 0..slices {
            #[expect(
                clippy::cast_precision_loss,
                reason = "small tessellation counts <= 32"
            )]
            let (p0, p1) = (
                2.0 * PI * (sl as f32) / fslices,
                2.0 * PI * ((sl + 1) as f32) / fslices,
            );
            let pt = |t: f32, p: f32| {
                center + Vec3::new(t.sin() * p.cos(), t.cos(), t.sin() * p.sin()) * radius
            };
            let (a, b, c, d) = (pt(t0, p0), pt(t1, p0), pt(t1, p1), pt(t0, p1));
            if st > 0 {
                push_triangle(&mut verts, &mut idxs, a, b, d);
            }
            if st + 1 < stacks {
                push_triangle(&mut verts, &mut idxs, b, c, d);
            }
        }
    }
    (verts, idxs)
}

/// Builds a capsule between `a` and `b` with `radius` (two end-cap spheres plus connecting tube).
pub(crate) fn capsule_mesh(a: Vec3, b: Vec3, radius: f32) -> (Vec<Vertex>, Vec<u32>) {
    let axis = b - a;
    let len = axis.length();
    if len < 1.0e-4 {
        return sphere_mesh(a, radius, 12, 8);
    }
    let dir = axis / len;
    let ref_up = if dir.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let u = dir.cross(ref_up).normalize_or_zero();
    let v = dir.cross(u).normalize_or_zero();
    let (mut verts, mut idxs) = sphere_mesh(a, radius, 10, 6);
    let (v_end, i_end) = sphere_mesh(b, radius, 10, 6);
    let base = u32::try_from(verts.len()).unwrap_or(0);
    verts.extend(v_end);
    idxs.extend(i_end.into_iter().map(|i| i + base));
    let segs: u32 = 12;
    #[expect(clippy::cast_precision_loss, reason = "small segment count")]
    let fsegs = segs as f32;
    for s in 0..segs {
        #[expect(clippy::cast_precision_loss, reason = "small segment count")]
        let (a0, a1) = (
            2.0 * PI * (s as f32) / fsegs,
            2.0 * PI * ((s + 1) as f32) / fsegs,
        );
        let r0 = (u * a0.cos() + v * a0.sin()) * radius;
        let r1 = (u * a1.cos() + v * a1.sin()) * radius;
        push_triangle(&mut verts, &mut idxs, a + r0, b + r0, b + r1);
        push_triangle(&mut verts, &mut idxs, a + r0, b + r1, a + r1);
    }
    (verts, idxs)
}
