//! Bounding-volume hierarchy validation, refitting, and rebuilding for `rCollision`.

use super::mesh::PartMesh;
use super::records::{Bvh, Leaf, NodeQuad, Nodes};
use super::{GRID, GRID_REFUSED, Mesh};
use crate::Error;
use crate::core::starts;
use std::ops::Range;

/// Sentinel triangle index in `rCollision::Leaf` marking an unused second triangle slot.
const NO_TRIANGLE: u16 = u16::MAX;
/// Sentinel vertex index in `rCollision::Leaf` when a leaf holds a single triangle.
const NO_VERTEX: u8 = u8::MAX;

/// What a mesh's stored bounds and BVH trees need before writing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BvhState {
    /// Non-quad or structurally incomplete trees left to the writer's normal checks.
    KeepAsIs,
    /// Quad BVH topology and leaf coverage are valid, and every box encloses its contents.
    Valid,
    /// Quad BVH topology is valid, but stored bounding boxes are absent or stale.
    StaleBounds,
    /// Leaves or quad tree topology are absent or no longer cover the mesh's triangles or parts.
    StaleTopology,
}

/// Axis-aligned bounding box of finite coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Aabb {
    min: [f32; 3],
    max: [f32; 3],
}

impl Aabb {
    const ZERO: Self = Self {
        min: [0.0; 3],
        max: [0.0; 3],
    };

    fn from_mt(raw: [f32; 8]) -> Option<Self> {
        if raw.iter().all(|v| v.is_finite())
            && raw[0] <= raw[4]
            && raw[1] <= raw[5]
            && raw[2] <= raw[6]
        {
            Some(Self {
                min: [raw[0], raw[1], raw[2]],
                max: [raw[4], raw[5], raw[6]],
            })
        } else {
            None
        }
    }

    const fn to_mt(self) -> [f32; 8] {
        [
            self.min[0],
            self.min[1],
            self.min[2],
            0.0,
            self.max[0],
            self.max[1],
            self.max[2],
            0.0,
        ]
    }

    fn from_points(points: impl IntoIterator<Item = [f32; 3]>) -> Option<Self> {
        let mut found: Option<Self> = None;
        for point in points {
            if !point.iter().all(|v| v.is_finite()) {
                continue;
            }
            let acc = found.get_or_insert(Self {
                min: point,
                max: point,
            });
            for axis in 0..3 {
                acc.min[axis] = acc.min[axis].min(point[axis]);
                acc.max[axis] = acc.max[axis].max(point[axis]);
            }
        }
        found
    }

    const fn union(self, other: Self) -> Self {
        Self {
            min: [
                self.min[0].min(other.min[0]),
                self.min[1].min(other.min[1]),
                self.min[2].min(other.min[2]),
            ],
            max: [
                self.max[0].max(other.max[0]),
                self.max[1].max(other.max[1]),
                self.max[2].max(other.max[2]),
            ],
        }
    }

    fn union_all(boxes: impl IntoIterator<Item = Self>) -> Option<Self> {
        boxes.into_iter().reduce(Self::union)
    }

    fn contains_point(self, point: [f32; 3]) -> bool {
        (0..3).all(|axis| {
            point[axis].is_finite()
                && point[axis] >= self.min[axis]
                && point[axis] <= self.max[axis]
        })
    }

    fn contains_box(self, other: Self) -> bool {
        (0..3).all(|axis| other.min[axis] >= self.min[axis] && other.max[axis] <= self.max[axis])
    }

    #[expect(clippy::manual_midpoint, reason = "centroids use the f32 sum halved")]
    fn centroid(self) -> [f32; 3] {
        [0, 1, 2].map(|axis| (self.min[axis] + self.max[axis]) * 0.5)
    }
}

fn slot_aabb(node: &NodeQuad, slot: usize) -> Option<Aabb> {
    let min = [
        node.node_aabb[slot],
        node.node_aabb[4 + slot],
        node.node_aabb[8 + slot],
    ];
    let max = [
        node.node_aabb[12 + slot],
        node.node_aabb[16 + slot],
        node.node_aabb[20 + slot],
    ];
    if min.iter().chain(&max).all(|v| v.is_finite()) && (0..3).all(|axis| min[axis] <= max[axis]) {
        Some(Aabb { min, max })
    } else {
        None
    }
}

fn set_slot_aabb(node: &mut NodeQuad, slot: usize, aabb: Aabb) {
    node.node_aabb[slot] = aabb.min[0];
    node.node_aabb[4 + slot] = aabb.min[1];
    node.node_aabb[8 + slot] = aabb.min[2];
    node.node_aabb[12 + slot] = aabb.max[0];
    node.node_aabb[16 + slot] = aabb.max[1];
    node.node_aabb[20 + slot] = aabb.max[2];
}

#[derive(Clone, Copy)]
enum SlotKind {
    Empty,
    Internal(usize),
    Leaf(usize),
}

fn slot_kind(node: &NodeQuad, slot: usize) -> Option<SlotKind> {
    let is_internal = ((node.status >> slot) & 1) != 0;
    let is_leaf = ((node.status >> (4 + slot)) & 1) != 0;
    match (is_internal, is_leaf) {
        (true, true) => None,
        (true, false) => Some(SlotKind::Internal(usize::from(node.child_index[slot]))),
        (false, true) => Some(SlotKind::Leaf(usize::from(node.child_index[slot]))),
        (false, false) => Some(SlotKind::Empty),
    }
}

/// Inspects `mesh` to decide whether its stored bounds and quad BVH trees can be kept as-is,
/// refitted, or rebuilt.
pub(super) fn classify(mesh: &Mesh) -> BvhState {
    if mesh.space_division_type_parts != 0
        || mesh.space_division_type_triangle != 0
        || mesh.trees.len() != mesh.parts.len() + 1
        || !mesh.trees.iter().all(|t| matches!(t.nodes, Nodes::Quad(_)))
    {
        return BvhState::KeepAsIs;
    }
    if !part_geometry_starts_agree(mesh) {
        return BvhState::KeepAsIs;
    }
    let Ok(resolved_parts) = mesh.parts() else {
        return BvhState::KeepAsIs;
    };
    let Ok(leaf_starts) = starts(
        mesh.parts.iter().map(|part| part.leaf_num.into()),
        mesh.leaves.len(),
        "the parts' leaf",
    ) else {
        return BvhState::StaleTopology;
    };
    if !all_topologies_valid(mesh, &resolved_parts, &leaf_starts) {
        return BvhState::StaleTopology;
    }
    for (part, &start) in mesh.parts.iter().zip(&leaf_starts) {
        if let Some(given) = part.leaf_index
            && u64::from(given) != start
        {
            return BvhState::KeepAsIs;
        }
    }
    if all_bounds_valid(mesh, &resolved_parts, &leaf_starts) {
        BvhState::Valid
    } else {
        BvhState::StaleBounds
    }
}

fn part_geometry_starts_agree(mesh: &Mesh) -> bool {
    let Ok(tri_starts) = starts(
        mesh.parts.iter().map(|part| part.triangle_num.into()),
        mesh.triangles.len(),
        "the parts' triangle",
    ) else {
        return false;
    };
    let Ok(vert_starts) = starts(
        mesh.parts.iter().map(|part| part.vertex_num.into()),
        mesh.vertices.len(),
        "the parts' vertex",
    ) else {
        return false;
    };
    mesh.parts.iter().enumerate().all(|(i, part)| {
        part.triangle_index
            .is_none_or(|given| u64::from(given) == tri_starts[i])
            && part
                .vertex_index
                .is_none_or(|given| u64::from(given) == vert_starts[i])
    })
}

fn all_topologies_valid(mesh: &Mesh, resolved: &[PartMesh], leaf_starts: &[u64]) -> bool {
    for (p, (part, res)) in mesh.parts.iter().zip(resolved).enumerate() {
        let Nodes::Quad(nodes) = &mesh.trees[p].nodes else {
            return false;
        };
        let tri_count = res.triangles.len();
        let leaf_count = usize::from(part.leaf_num);
        if tri_count == 0 {
            if leaf_count != 0 || !nodes.is_empty() {
                return false;
            }
            continue;
        }
        let Ok(start) = usize::try_from(leaf_starts[p]) else {
            return false;
        };
        let Some(part_leaves) = mesh.leaves.get(start..start + leaf_count) else {
            return false;
        };
        if !leaves_cover_triangles(part_leaves, tri_count) {
            return false;
        }
        if quad_post_order(nodes, leaf_count, leaf_count).is_none() {
            return false;
        }
    }
    let Nodes::Quad(whole_nodes) = &mesh.trees[mesh.parts.len()].nodes else {
        return false;
    };
    let required_parts: Vec<bool> = resolved
        .iter()
        .map(|part| !part.triangles.is_empty())
        .collect();
    quad_post_order_masked(whole_nodes, &required_parts).is_some()
}

fn leaves_cover_triangles(leaves: &[Leaf], tri_count: usize) -> bool {
    if leaves.is_empty() {
        return false;
    }
    let mut covered = vec![false; tri_count];
    for leaf in leaves {
        let first = usize::from(leaf.triangle_index[0]);
        let Some(slot) = covered.get_mut(first) else {
            return false;
        };
        *slot = true;
        if leaf.triangle_index[1] != NO_TRIANGLE {
            let second = usize::from(leaf.triangle_index[1]);
            let Some(slot) = covered.get_mut(second) else {
                return false;
            };
            *slot = true;
        }
    }
    covered.into_iter().all(|hit| hit)
}

/// Iterative DFS validating `NodeQuad` tree topology and returning nodes in post-order.
fn quad_post_order(
    nodes: &[NodeQuad],
    leaf_count: usize,
    required_leaves: usize,
) -> Option<Vec<usize>> {
    let required = vec![true; required_leaves];
    if leaf_count < required_leaves {
        return None;
    }
    let mut visited_leaves = vec![false; leaf_count];
    let order = traverse_quad(nodes, &mut visited_leaves)?;
    if visited_leaves[..required.len()].iter().all(|&v| v) {
        Some(order)
    } else {
        None
    }
}

fn quad_post_order_masked(nodes: &[NodeQuad], required_leaves: &[bool]) -> Option<Vec<usize>> {
    if required_leaves.iter().all(|&req| !req) {
        return nodes.is_empty().then(Vec::new);
    }
    let mut visited_leaves = vec![false; required_leaves.len()];
    let order = traverse_quad(nodes, &mut visited_leaves)?;
    let all_hit = required_leaves
        .iter()
        .zip(&visited_leaves)
        .all(|(&req, &hit)| !req || hit);
    all_hit.then_some(order)
}

fn traverse_quad(nodes: &[NodeQuad], visited_leaves: &mut [bool]) -> Option<Vec<usize>> {
    if nodes.is_empty() {
        return None;
    }
    // 0 = unvisited, 1 = on active stack, 2 = completed
    let mut state = vec![0u8; nodes.len()];
    let mut stack = vec![(0usize, 0usize)];
    let mut post_order = Vec::with_capacity(nodes.len());
    state[0] = 1;

    while let Some((node_idx, slot)) = stack.last_mut() {
        let current = *node_idx;
        if *slot >= 4 {
            state[current] = 2;
            post_order.push(current);
            stack.pop();
            continue;
        }
        let s = *slot;
        *slot += 1;
        match slot_kind(&nodes[current], s)? {
            SlotKind::Empty => {}
            SlotKind::Leaf(leaf) => {
                *visited_leaves.get_mut(leaf)? = true;
            }
            SlotKind::Internal(child) => {
                let child_state = *state.get(child)?;
                if child_state == 1 {
                    return None;
                }
                if child_state == 0 {
                    state[child] = 1;
                    stack.push((child, 0));
                }
            }
        }
    }
    Some(post_order)
}

fn all_bounds_valid(mesh: &Mesh, resolved: &[PartMesh], leaf_starts: &[u64]) -> bool {
    let Some(total_box) = Aabb::from_mt(mesh.total_aabb) else {
        return false;
    };
    let whole_tree = &mesh.trees[mesh.parts.len()];
    if whole_tree.aabb.map(f32::to_bits) != mesh.total_aabb.map(f32::to_bits) {
        return false;
    }
    let Some(whole_box) = Aabb::from_mt(whole_tree.aabb) else {
        return false;
    };
    let mut part_bvs = Vec::with_capacity(mesh.parts.len());
    for (p, (part, res)) in mesh.parts.iter().zip(resolved).enumerate() {
        let Some(bv) = Aabb::from_mt(part.bv) else {
            return false;
        };
        let Some(tree_box) = Aabb::from_mt(mesh.trees[p].aabb) else {
            return false;
        };
        if !tree_box.contains_box(bv) || !total_box.contains_box(bv) {
            return false;
        }
        part_bvs.push(bv);
        if res.triangles.is_empty() {
            continue;
        }
        if !res
            .triangles
            .iter()
            .flat_map(|tri| tri.positions)
            .all(|pos| bv.contains_point(pos))
        {
            return false;
        }
        let Ok(start) = usize::try_from(leaf_starts[p]) else {
            return false;
        };
        let part_leaves = &mesh.leaves[start..start + usize::from(part.leaf_num)];
        let Nodes::Quad(nodes) = &mesh.trees[p].nodes else {
            return false;
        };
        let leaf_boxes: Vec<Option<Aabb>> = part_leaves
            .iter()
            .map(|leaf| leaf_aabb(leaf, res))
            .collect();
        if leaf_boxes.iter().any(Option::is_none) {
            return false;
        }
        let exact: Vec<Aabb> = leaf_boxes.into_iter().flatten().collect();
        if !check_quad_boxes(nodes, &exact, tree_box) {
            return false;
        }
    }
    let Nodes::Quad(whole_nodes) = &whole_tree.nodes else {
        return false;
    };
    check_quad_boxes(whole_nodes, &part_bvs, whole_box)
}

fn leaf_aabb(leaf: &Leaf, part: &PartMesh) -> Option<Aabb> {
    let first = part.triangles.get(usize::from(leaf.triangle_index[0]))?;
    let second = if leaf.triangle_index[1] == NO_TRIANGLE {
        None
    } else {
        Some(part.triangles.get(usize::from(leaf.triangle_index[1]))?)
    };
    let points = first
        .positions
        .into_iter()
        .chain(second.into_iter().flat_map(|tri| tri.positions));
    Aabb::from_points(points)
}

fn check_quad_boxes(nodes: &[NodeQuad], leaf_boxes: &[Aabb], tree_box: Aabb) -> bool {
    if nodes.is_empty() {
        return true;
    }
    let mut visited = vec![false; leaf_boxes.len()];
    let Some(order) = traverse_quad(nodes, &mut visited) else {
        return false;
    };
    let mut node_bounds: Vec<Option<Aabb>> = vec![None; nodes.len()];
    for node_idx in order {
        let node = &nodes[node_idx];
        let mut combined: Option<Aabb> = None;
        for slot in 0..4 {
            let Some(kind) = slot_kind(node, slot) else {
                return false;
            };
            let Some(child_expected) = (match kind {
                SlotKind::Empty => continue,
                SlotKind::Leaf(idx) => leaf_boxes.get(idx).copied(),
                SlotKind::Internal(idx) => node_bounds.get(idx).copied().flatten(),
            }) else {
                return false;
            };
            let Some(stored) = slot_aabb(node, slot) else {
                return false;
            };
            if !stored.contains_box(child_expected) {
                return false;
            }
            combined = Some(combined.map_or(stored, |acc| acc.union(stored)));
        }
        node_bounds[node_idx] = combined;
    }
    node_bounds[0].is_none_or(|root| tree_box.contains_box(root))
}

fn refit_quad_boxes(nodes: &mut [NodeQuad], leaf_boxes: &[Aabb]) -> Option<Aabb> {
    if nodes.is_empty() {
        return None;
    }
    let mut visited = vec![false; leaf_boxes.len()];
    let order = traverse_quad(nodes, &mut visited)?;
    let mut node_bounds: Vec<Option<Aabb>> = vec![None; nodes.len()];
    for node_idx in order {
        let mut slot_boxes: [Option<Aabb>; 4] = [None; 4];
        let mut combined: Option<Aabb> = None;
        for (slot, dst) in slot_boxes.iter_mut().enumerate() {
            let kind = slot_kind(&nodes[node_idx], slot)?;
            let child_box = match kind {
                SlotKind::Empty => None,
                SlotKind::Leaf(idx) => leaf_boxes.get(idx).copied(),
                SlotKind::Internal(idx) => node_bounds.get(idx).copied().flatten(),
            };
            *dst = child_box;
            if let Some(b) = child_box {
                combined = Some(combined.map_or(b, |acc| acc.union(b)));
            }
        }
        let fallback = slot_boxes
            .iter()
            .flatten()
            .copied()
            .next()
            .unwrap_or(Aabb::ZERO);
        for (slot, found) in slot_boxes.into_iter().enumerate() {
            set_slot_aabb(&mut nodes[node_idx], slot, found.unwrap_or(fallback));
        }
        node_bounds[node_idx] = combined;
    }
    node_bounds[0]
}

/// Recomputes `TotalAABB`, each part's `bv`, and every BVH tree's node and header bounds from the
/// current vertex positions. Rebuilds leaves and quad trees where topology is absent or stale.
pub(super) fn recompute_bounds(mesh: &mut Mesh) -> Result<(), Error> {
    if mesh.space_division_type_parts == GRID || mesh.space_division_type_triangle == GRID {
        return Err(GRID_REFUSED);
    }
    if matches!(classify(mesh), BvhState::KeepAsIs | BvhState::StaleTopology) {
        return rebuild_bvh(mesh);
    }
    let resolved = mesh.parts()?;
    let leaf_starts = starts(
        mesh.parts.iter().map(|part| part.leaf_num.into()),
        mesh.leaves.len(),
        "the parts' leaf",
    )?;
    let mut part_aabbs: Vec<Option<Aabb>> = Vec::with_capacity(mesh.parts.len());
    for (p, (part, res)) in mesh.parts.iter_mut().zip(&resolved).enumerate() {
        if res.triangles.is_empty() {
            part.bv = [0.0; 8];
            mesh.trees[p].aabb = [0.0; 8];
            part_aabbs.push(None);
            continue;
        }
        let start =
            usize::try_from(leaf_starts[p]).map_err(|_| Error::Overflow { what: "LeafIndex" })?;
        let leaf_boxes: Vec<Aabb> = mesh.leaves[start..start + usize::from(part.leaf_num)]
            .iter()
            .map(|leaf| leaf_aabb(leaf, res).unwrap_or(Aabb::ZERO))
            .collect();
        let part_box = match &mut mesh.trees[p].nodes {
            Nodes::Quad(nodes) => refit_quad_boxes(nodes, &leaf_boxes),
            _ => None,
        };
        let mt = part_box.map_or([0.0; 8], Aabb::to_mt);
        part.bv = mt;
        mesh.trees[p].aabb = mt;
        part_aabbs.push(part_box);
    }
    let whole_leaves: Vec<Aabb> = part_aabbs
        .iter()
        .map(|aabb| aabb.unwrap_or(Aabb::ZERO))
        .collect();
    let parts_len = mesh.parts.len();
    if let Nodes::Quad(nodes) = &mut mesh.trees[parts_len].nodes {
        refit_quad_boxes(nodes, &whole_leaves);
    }
    let total = Aabb::union_all(part_aabbs.into_iter().flatten());
    let total_mt = total.map_or([0.0; 8], Aabb::to_mt);
    mesh.trees[parts_len].aabb = total_mt;
    mesh.total_aabb = total_mt;
    Ok(())
}

/// Rebuilds every part's leaves, leaf counts, quad BVH trees, part bounds, whole-mesh quad BVH,
/// and `TotalAABB` from the current parts, triangles, and vertices.
pub(super) fn rebuild_bvh(mesh: &mut Mesh) -> Result<(), Error> {
    if mesh.space_division_type_parts == GRID || mesh.space_division_type_triangle == GRID {
        return Err(GRID_REFUSED);
    }
    let resolved = mesh.parts()?;
    let mut new_leaves = Vec::new();
    let mut new_trees = Vec::with_capacity(mesh.parts.len() + 1);
    let mut part_aabbs: Vec<Option<Aabb>> = Vec::with_capacity(mesh.parts.len());
    let mut leaf_start = 0u32;

    for (p, (part, res)) in mesh.parts.iter_mut().zip(&resolved).enumerate() {
        let leaf_num =
            u16::try_from(res.triangles.len()).map_err(|_| Error::Overflow { what: "LeafNum" })?;
        let mut items = Vec::with_capacity(res.triangles.len());
        for (tri_idx, tri) in res.triangles.iter().enumerate() {
            let local = u16::try_from(tri_idx).map_err(|_| Error::Overflow {
                what: "TriangleIndex",
            })?;
            new_leaves.push(Leaf {
                triangle_index: [local, NO_TRIANGLE],
                common_use_vertex_index: [NO_VERTEX, NO_VERTEX],
                no_common_vertex_index: [NO_VERTEX, NO_VERTEX],
                material_index: tri.material,
            });
            let tri_box = Aabb::from_points(tri.positions).unwrap_or(Aabb::ZERO);
            items.push((local, tri_box));
        }
        part.leaf_num = leaf_num;
        if part.leaf_index.is_some() {
            part.leaf_index = Some(leaf_start);
        }
        leaf_start = leaf_start
            .checked_add(u32::from(leaf_num))
            .ok_or(Error::Overflow {
                what: "TotalLeafNum",
            })?;
        let (nodes, part_box) = build_quad_bvh(items)?;
        let mt = part_box.map_or([0.0; 8], Aabb::to_mt);
        part.bv = mt;
        part_aabbs.push(part_box);
        new_trees.push(preserve_bvh_header(mesh.trees.get(p), mt, nodes));
    }

    let whole_items: Vec<(u16, Aabb)> = part_aabbs
        .iter()
        .enumerate()
        .filter_map(|(idx, aabb)| {
            let aabb = (*aabb)?;
            u16::try_from(idx).ok().map(|id| (id, aabb))
        })
        .collect();
    let total = Aabb::union_all(part_aabbs.into_iter().flatten());
    let total_mt = total.map_or([0.0; 8], Aabb::to_mt);
    let (whole_nodes, _) = build_quad_bvh(whole_items)?;
    new_trees.push(preserve_bvh_header(
        mesh.trees.get(mesh.parts.len()),
        total_mt,
        whole_nodes,
    ));

    mesh.total_aabb = total_mt;
    mesh.leaves = new_leaves;
    mesh.trees = new_trees;
    Ok(())
}

fn preserve_bvh_header(existing: Option<&Bvh>, aabb: [f32; 8], nodes: Vec<NodeQuad>) -> Bvh {
    Bvh {
        padding: existing.map_or(0, |tree| tree.padding),
        aabb,
        leaf_num: 0,
        flg_basic_alloced_multiple: existing.map_or(0, |tree| tree.flg_basic_alloced_multiple),
        flg_node_outside_allocate_memory: existing
            .map_or(0, |tree| tree.flg_node_outside_allocate_memory),
        nodes: Nodes::Quad(nodes),
    }
}

fn build_quad_bvh(mut items: Vec<(u16, Aabb)>) -> Result<(Vec<NodeQuad>, Option<Aabb>), Error> {
    if items.is_empty() {
        return Ok((Vec::new(), None));
    }
    let root_box = Aabb::union_all(items.iter().map(|&(_, b)| b));
    let mut nodes = vec![empty_node()];
    let mut work = vec![(0usize, 0..items.len())];

    while let Some((node_idx, range)) = work.pop() {
        let groups = split_quad(&mut items, range);
        let first_box = group_aabb(&items[groups[0].clone()]);
        let mut status = 0u8;
        for (slot, grp) in groups.into_iter().enumerate() {
            let grp_box = group_aabb(&items[grp.clone()]);
            set_slot_aabb(&mut nodes[node_idx], slot, grp_box);
            if grp.len() == 1 {
                status |= 1u8 << (4 + slot);
                nodes[node_idx].child_index[slot] = items[grp.start].0;
            } else {
                let child_idx = nodes.len();
                let child_u16 =
                    u16::try_from(child_idx).map_err(|_| Error::Overflow { what: "NodeNum" })?;
                nodes.push(empty_node());
                status |= 1u8 << slot;
                nodes[node_idx].child_index[slot] = child_u16;
                work.push((child_idx, grp));
            }
        }
        let unused_start = count_active_slots(status);
        for slot in unused_start..4 {
            set_slot_aabb(&mut nodes[node_idx], slot, first_box);
        }
        nodes[node_idx].status = status;
        nodes[node_idx].status0 = status;
        nodes[node_idx].status1 = status;
        nodes[node_idx].status2 = status;
    }

    Ok((nodes, root_box))
}

const fn empty_node() -> NodeQuad {
    NodeQuad {
        status: 0,
        status0: 0,
        status1: 0,
        status2: 0,
        child_index: [0; 4],
        padding: 0,
        node_aabb: [0.0; 24],
    }
}

const fn count_active_slots(status: u8) -> usize {
    ((status & 0x0f) | ((status >> 4) & 0x0f)).count_ones() as usize
}

fn group_aabb(items: &[(u16, Aabb)]) -> Aabb {
    Aabb::union_all(items.iter().map(|&(_, b)| b)).unwrap_or(Aabb::ZERO)
}

fn split_quad(items: &mut [(u16, Aabb)], range: Range<usize>) -> Vec<Range<usize>> {
    let len = range.len();
    if len <= 4 {
        return (range.start..range.end).map(|i| i..i + 1).collect();
    }
    let mid = split_binary(items, range.clone());
    let mut groups = Vec::with_capacity(4);
    for half in [range.start..mid, mid..range.end] {
        if half.len() <= 1 {
            groups.push(half);
        } else {
            let quarter = split_binary(items, half.clone());
            groups.push(half.start..quarter);
            groups.push(quarter..half.end);
        }
    }
    groups
}

fn split_binary(items: &mut [(u16, Aabb)], range: Range<usize>) -> usize {
    let slice = &mut items[range.clone()];
    let mut min_c = [f32::INFINITY; 3];
    let mut max_c = [f32::NEG_INFINITY; 3];
    for &(_, aabb) in slice.iter() {
        let c = aabb.centroid();
        for axis in 0..3 {
            min_c[axis] = min_c[axis].min(c[axis]);
            max_c[axis] = max_c[axis].max(c[axis]);
        }
    }
    let extent = [0, 1, 2].map(|axis| max_c[axis] - min_c[axis]);
    let axis = if extent[0] >= extent[1] && extent[0] >= extent[2] {
        0
    } else if extent[1] >= extent[2] {
        1
    } else {
        2
    };
    let mid = slice.len() / 2;
    slice.select_nth_unstable_by(mid, |(_, a), (_, b)| {
        a.centroid()[axis].total_cmp(&b.centroid()[axis])
    });
    range.start + mid
}
