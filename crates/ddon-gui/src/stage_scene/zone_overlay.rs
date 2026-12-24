//! `rZone` (`.zon`) wireframe overlay builder converting zone shapes (AABBs, OBBs, spheres,
//! capsules, cylinders, areas, lines, panels, points, and cones) into [`ddon_render::WireOverlay`].

use super::FRAME;
use crate::content::Records;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::deps::Edge;
use ddon_client::index::StageTree;
use ddon_client::zone::{LayoutElement, ShapeKind, Zone, ZoneData};
use ddon_render::glam::{Mat3, Quat, Vec3};
use ddon_render::{WireColor, WireDepth, WireLine, WireOverlay, WireShape};

/// Collects and parses all `rZone` (`.zon`) files referenced by `stage_tree`.
#[must_use]
pub fn load_stage_zones(
    records: &Records,
    own: &str,
    stage_tree: Option<&StageTree>,
) -> Vec<(String, ZoneData)> {
    let Some(tree) = stage_tree else {
        return Vec::new();
    };
    let resolver = records.resolver_for(Some(own));
    let mut zones = Vec::new();
    for placed in tree.tree.walk() {
        let Some(Edge::Zone { role, index }) = &placed.node.edge else {
            continue;
        };
        let Ok(bytes) = resolver.lookup(&placed.node.key).bytes else {
            continue;
        };
        let Ok(Zone::V2016020100(data) | Zone::V2012031200(data)) = Zone::read(&bytes, Layout::Pc)
        else {
            continue;
        };
        let label = match index {
            Some(i) => format!("{role}[{i}]"),
            None => role.clone(),
        };
        zones.push((label, data));
    }
    zones
}

/// Builds a [`WireOverlay`] enclosing all shapes across `zones`, scaled to stage metres (`FRAME`).
#[must_use]
pub fn build_zone_wire_overlay(zones: &[(String, ZoneData)], depth: WireDepth) -> WireOverlay {
    let mut overlay = WireOverlay::with_depth(depth);
    for (idx, (_, zone)) in zones.iter().enumerate() {
        let base_color = zone_palette_color(idx);
        for elem in &zone.layout_elements {
            let color = if elem.is_enable != 0 {
                base_color
            } else {
                WireColor::rgba(
                    base_color.r * 0.45,
                    base_color.g * 0.45,
                    base_color.b * 0.45,
                    0.5,
                )
            };
            push_element_lines(elem, color, &mut overlay.lines);
        }
    }
    overlay
}

fn zone_palette_color(idx: usize) -> WireColor {
    const PALETTE: [WireColor; 6] = [
        WireColor::CYAN,
        WireColor::GREEN,
        WireColor::YELLOW,
        WireColor::rgba(1.0, 0.5, 0.1, 1.0),
        WireColor::rgba(0.85, 0.35, 1.0, 1.0),
        WireColor::rgba(0.3, 0.7, 1.0, 1.0),
    ];
    PALETTE[idx % PALETTE.len()]
}

fn push_element_lines(elem: &LayoutElement, color: WireColor, out: &mut Vec<WireLine>) {
    match &elem.shape.kind {
        ShapeKind::None | ShapeKind::Global => {}
        ShapeKind::Aabb(aabb) => {
            let min = Vec3::new(aabb.aabb[0], aabb.aabb[1], aabb.aabb[2]) * FRAME;
            let max = Vec3::new(aabb.aabb[4], aabb.aabb[5], aabb.aabb[6]) * FRAME;
            WireShape::Aabb { min, max }.push_lines(color, out);
        }
        ShapeKind::Obb(obb) => {
            let m = &obb.obb;
            let x = Vec3::new(m[0], m[1], m[2]);
            let y = Vec3::new(m[4], m[5], m[6]);
            let z = Vec3::new(m[8], m[9], m[10]);
            let center = Vec3::new(m[12], m[13], m[14]) * FRAME;
            let half_extents = Vec3::new(m[16].abs(), m[17].abs(), m[18].abs()) * FRAME;
            let basis = Mat3::from_cols(
                x.normalize_or(Vec3::X),
                y.normalize_or(Vec3::Y),
                z.normalize_or(Vec3::Z),
            );
            let rotation = Quat::from_mat3(&basis);
            WireShape::Obb {
                center,
                half_extents,
                rotation,
            }
            .push_lines(color, out);
        }
        ShapeKind::Sphere(s) => {
            let center = Vec3::new(s.sphere[0], s.sphere[1], s.sphere[2]) * FRAME;
            let radius = s.sphere[3].abs() * FRAME;
            WireShape::Sphere { center, radius }.push_lines(color, out);
        }
        ShapeKind::Capsule(c) => {
            let p0 = Vec3::new(c.capsule[0], c.capsule[1], c.capsule[2]) * FRAME;
            let p1 = Vec3::new(c.capsule[4], c.capsule[5], c.capsule[6]) * FRAME;
            let radius = c.capsule[8].abs() * FRAME;
            let center = (p0 + p1) * 0.5;
            let half_height = (p1 - p0).length() * 0.5;
            WireShape::Capsule {
                center,
                radius,
                half_height,
            }
            .push_lines(color, out);
        }
        ShapeKind::Cylinder(c) => {
            let p0 = Vec3::new(c.cylinder[0], c.cylinder[1], c.cylinder[2]) * FRAME;
            let p1 = Vec3::new(c.cylinder[4], c.cylinder[5], c.cylinder[6]) * FRAME;
            let radius = c.cylinder[8].abs() * FRAME;
            let center = (p0 + p1) * 0.5;
            let half_height = (p1 - p0).length() * 0.5;
            WireShape::Cylinder {
                center,
                radius,
                half_height,
            }
            .push_lines(color, out);
        }
        other => push_planar_or_point_lines(other, color, out),
    }
}

fn push_planar_or_point_lines(kind: &ShapeKind, color: WireColor, out: &mut Vec<WireLine>) {
    match kind {
        ShapeKind::Area(area) => push_area(area, color, out),
        ShapeKind::Panel(panel) => {
            let pts = quad_verts(&panel.vertex);
            for i in 0..4 {
                out.push(WireLine::new(pts[i], pts[(i + 1) % 4], color));
            }
        }
        ShapeKind::Line(line) => {
            let p0 = Vec3::new(
                line.line_segment[0],
                line.line_segment[1],
                line.line_segment[2],
            ) * FRAME;
            let p1 = Vec3::new(
                line.line_segment[4],
                line.line_segment[5],
                line.line_segment[6],
            ) * FRAME;
            out.push(WireLine::new(p0, p1, color));
        }
        ShapeKind::Point(pt) => {
            let p = Vec3::new(pt.pos[0], pt.pos[1], pt.pos[2]) * FRAME;
            let arm = 0.5;
            out.push(WireLine::new(p - Vec3::X * arm, p + Vec3::X * arm, color));
            out.push(WireLine::new(p - Vec3::Y * arm, p + Vec3::Y * arm, color));
            out.push(WireLine::new(p - Vec3::Z * arm, p + Vec3::Z * arm, color));
        }
        ShapeKind::Cone(cone) => {
            let base = Vec3::new(cone.pos[0], cone.pos[1], cone.pos[2]) * FRAME;
            let r = cone.bottom_radius.abs().max(cone.top_radius.abs()) * FRAME;
            let h = cone.height.abs() * FRAME;
            WireShape::Cylinder {
                center: base + Vec3::Y * (h * 0.5),
                radius: r,
                half_height: h * 0.5,
            }
            .push_lines(color, out);
        }
        _ => {}
    }
}

fn quad_verts(v: &[f32; 16]) -> [Vec3; 4] {
    [
        Vec3::new(v[0], v[1], v[2]) * FRAME,
        Vec3::new(v[4], v[5], v[6]) * FRAME,
        Vec3::new(v[8], v[9], v[10]) * FRAME,
        Vec3::new(v[12], v[13], v[14]) * FRAME,
    ]
}

fn push_area(area: &ddon_client::zone::Area, color: WireColor, out: &mut Vec<WireLine>) {
    let mut base = quad_verts(&area.vertex);
    for p in &mut base {
        p.y = area.bottom * FRAME;
    }
    let height = Vec3::Y * (area.height * FRAME);
    for i in 0..4 {
        let next = (i + 1) % 4;
        out.push(WireLine::new(base[i], base[next], color));
        out.push(WireLine::new(base[i] + height, base[next] + height, color));
        out.push(WireLine::new(base[i], base[i] + height, color));
    }
}
