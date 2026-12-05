//! The bounds an import computes again from the document's positions, where they pass the
//! stored ones: the model's box and sphere, each part's sphere, each primitive's boundaries and
//! each joint's radius.
//!
//! A value is kept as stored while the positions it bounds reach no farther than the exported
//! ones (the sidecar's extents), so an unedited model keeps its own. Where an edit moved a
//! position past them and past the stored value, the value is computed from the positions by
//! the rule the stored values follow:
//!
//! | Value | Computed |
//! |---|---|
//! | the model's box | the positions' least and greatest coordinates |
//! | the model's sphere | its centre kept, its radius the farthest position's distance |
//! | a part's sphere | the middle of its primitives' positions' box, the farthest's distance |
//! | a boundary of joint 255 | its box the primitive's positions', its sphere the box's middle and the farthest's distance, its oriented box that box unrotated |
//! | a boundary of another joint | the same over the positions any weight puts on the joint, in its space |
//! | a joint's radius | grown to the distance from the joint of each moved position it weights |
//!
//! Every client file's boundary of joint 255 holds the box and sphere this computes from its
//! primitive's positions in 147,127 of 150,506, and 60,209 of 70,718 parts a sphere centred on
//! the box's middle. A boundary of another joint lies in that joint's space, a position times
//! the joint's inverse bind matrix, and no rule gives its stored values exactly: the client
//! reads only its sphere's centre there, for the depth of a sorted primitive, so the box of the
//! weighted positions in that space stands for it once an edit passes it. A skinned model is
//! culled by its joints' positions and radii, so a joint's radius grows to cover every moved
//! position the joint weights, at its distance in the joint's space, and never shrinks.

use super::{Read, influences};
use crate::model::export::{centre, unquantised};
use crate::model::sidecar::{Extent, Sidecar};
use ddon_client::model::{Boundary, Model, Primitive};
use std::collections::BTreeSet;

/// `BOUNDARY_INFO::joint` of a primitive's boundary that no joint moves.
const NO_JOINT: u32 = 255;

/// The least and greatest coordinates of some positions.
#[derive(Clone, Copy)]
struct Box3 {
    min: [f32; 3],
    max: [f32; 3],
}

impl Box3 {
    /// The box of the finite `positions`; `None` for none.
    fn of<'p>(positions: impl Iterator<Item = &'p [f32; 3]>) -> Option<Self> {
        let mut found: Option<Self> = None;
        for position in positions.filter(|position| position.iter().all(|v| v.is_finite())) {
            let found = found.get_or_insert(Self {
                min: *position,
                max: *position,
            });
            for axis in 0..3 {
                found.min[axis] = found.min[axis].min(position[axis]);
                found.max[axis] = found.max[axis].max(position[axis]);
            }
        }
        found
    }

    #[expect(
        clippy::manual_midpoint,
        reason = "the stored middles are the f32 sum halved, which f32::midpoint is not"
    )]
    fn middle(&self) -> [f32; 3] {
        [0, 1, 2].map(|axis| (self.min[axis] + self.max[axis]) * 0.5)
    }

    fn half(&self) -> [f32; 3] {
        [0, 1, 2].map(|axis| (self.max[axis] - self.min[axis]) * 0.5)
    }

    /// Whether it passes the box of `min` and `max` on any side.
    fn passes(&self, min: [f32; 3], max: [f32; 3]) -> bool {
        (0..3).any(|axis| self.min[axis] < min[axis] || self.max[axis] > max[axis])
    }
}

/// The farthest of `positions` from `centre`, 0 for none.
fn farthest<'p>(positions: impl Iterator<Item = &'p [f32; 3]>, centre: [f32; 3]) -> f32 {
    positions
        .filter(|position| position.iter().all(|v| v.is_finite()))
        .map(|position| {
            position
                .iter()
                .zip(centre)
                .map(|(value, centre)| (value - centre) * (value - centre))
                .sum::<f32>()
                .sqrt()
        })
        .fold(0.0, f32::max)
}

/// A primitive's positions as the document gives them.
fn positions(read: &Read) -> &[[f32; 3]] {
    read.tables
        .get("POSITION")
        .map_or(&[][..], |table| table.values.as_chunks::<3>().0)
}

/// Whether primitive `index`'s positions, whose box is `found`, pass where its exported ones
/// reached; a primitive of no exported extent passes.
fn moved(sidecar: &Sidecar, index: usize, found: Box3) -> bool {
    sidecar
        .primitives
        .get(index)
        .and_then(|map| map.extent)
        .is_none_or(|extent| found.passes(extent.min, extent.max))
}

/// Every bound computed again where an edit moved the document's positions past it.
pub(super) fn compute(
    model: &mut Model,
    read: &[Option<Read>],
    sidecar: &Sidecar,
    given: &[Option<[f32; 16]>],
    notes: &mut Vec<String>,
) {
    let spaces = joint_spaces(&sidecar.model, given);
    model_bounds(model, read, sidecar.positions.as_ref(), notes);
    let boxes: Vec<Option<Box3>> = read
        .iter()
        .map(|read| {
            read.as_ref()
                .and_then(|read| Box3::of(positions(read).iter()))
        })
        .collect();
    let mut moved_primitives = vec![false; boxes.len()];
    for (index, found) in boxes.iter().enumerate() {
        if let Some(found) = found {
            moved_primitives[index] = moved(sidecar, index, *found);
        }
    }
    let mut moved = 0;
    for (index, (primitive, read)) in model.primitives.iter_mut().zip(read).enumerate() {
        let (Some(read), Some(Some(found)), true) =
            (read, boxes.get(index), moved_primitives[index])
        else {
            continue;
        };
        let found = *found;
        for boundary in primitive
            .boundaries
            .iter_mut()
            .filter(|boundary| boundary.joint == NO_JOINT)
        {
            moved += usize::from(boundary_again(boundary, found, positions(read)));
        }
    }
    if moved > 0 {
        notes.push(format!(
            "{moved} primitive boundaries are computed again from their positions"
        ));
    }
    joint_bounds(model, read, sidecar, &moved_primitives, &spaces, notes);
    let mut parts = 0;
    for part in &mut model.parts {
        let theirs = || {
            model
                .primitives
                .iter()
                .zip(read)
                .enumerate()
                .filter(|(_, (primitive, _))| u32::from(primitive.parts_no) == part.no)
        };
        if !theirs().any(|(index, _)| moved_primitives[index]) {
            continue;
        }
        let mine: Vec<[f32; 3]> = theirs()
            .filter_map(|(_, (_, read))| read.as_ref())
            .flat_map(|read| positions(read).iter().copied())
            .collect();
        let [x, y, z, radius] = part.boundary;
        if farthest(mine.iter(), [x, y, z]) <= radius {
            continue;
        }
        if let Some(found) = Box3::of(mine.iter()) {
            let middle = found.middle();
            let [x, y, z] = middle;
            part.boundary = [x, y, z, farthest(mine.iter(), middle)];
            parts += 1;
        }
    }
    if parts > 0 {
        notes.push(format!(
            "{parts} part spheres are computed again from their positions"
        ));
    }
}

/// The boundaries of joints other than 255 computed again, and the joints' radii grown, over
/// the primitives `moved_primitives` marks.
fn joint_bounds(
    model: &mut Model,
    read: &[Option<Read>],
    sidecar: &Sidecar,
    moved_primitives: &[bool],
    spaces: &[[f32; 16]],
    notes: &mut Vec<String>,
) {
    let mut reach = vec![0.0_f32; spaces.len()];
    let mut boundaries = 0;
    for (index, (primitive, read)) in model.primitives.iter_mut().zip(read).enumerate() {
        if let (Some(read), Some(true)) = (read, moved_primitives.get(index)) {
            let extent = sidecar.primitives.get(index).and_then(|map| map.extent);
            boundaries += skinned(primitive, read, extent, spaces, &mut reach);
        }
    }
    if boundaries > 0 {
        notes.push(format!(
            "{boundaries} joint boundaries are computed again from their positions"
        ));
    }
    let grown: Vec<String> = model
        .joints
        .iter_mut()
        .zip(&reach)
        .enumerate()
        .filter(|(_, (joint, reach))| **reach > joint.radius)
        .map(|(index, (joint, reach))| {
            let note = format!("joint {index} from {} to {reach}", joint.radius);
            joint.radius = *reach;
            note
        })
        .collect();
    if !grown.is_empty() {
        notes.push(format!(
            "joint radii grow to cover the moved positions: {}",
            grown.join(", ")
        ));
    }
}

/// Each joint's inverse bind matrix as it takes a position of the document: the skin's where
/// it gives one, else the stored one with `written`'s position scale divided out.
fn joint_spaces(written: &Model, given: &[Option<[f32; 16]>]) -> Vec<[f32; 16]> {
    let quantisation = written.quantisation();
    written
        .joints
        .iter()
        .enumerate()
        .map(|(index, joint)| {
            given
                .get(index)
                .copied()
                .flatten()
                .unwrap_or_else(|| unquantised(&joint.inverse, quantisation))
        })
        .collect()
}

/// `position` times the column-major `matrix`.
fn transformed(matrix: &[f32; 16], position: &[f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|row| {
        matrix[row] * position[0]
            + matrix[4 + row] * position[1]
            + matrix[8 + row] * position[2]
            + matrix[12 + row]
    })
}

/// The skinned bounds of a moved primitive whose sidecar extent is `extent`: each position past
/// it reaches, in `reach`, its distance from each joint that weights it, and each boundary of a
/// joint such a position weights is computed again in that joint's space where the weighted
/// positions pass it. How many boundaries were.
fn skinned(
    primitive: &mut Primitive,
    read: &Read,
    extent: Option<Extent>,
    spaces: &[[f32; 16]],
    reach: &mut [f32],
) -> usize {
    let positions = positions(read);
    let weights: Vec<Vec<u32>> = (0..positions.len())
        .map(|vertex| influences(&read.tables, vertex).into_keys().collect())
        .collect();
    let past = |position: &[f32; 3]| {
        position.iter().all(|v| v.is_finite())
            && extent.is_none_or(|extent| {
                (0..3).any(|axis| {
                    position[axis] < extent.min[axis] || position[axis] > extent.max[axis]
                })
            })
    };
    let mut moved_joints = BTreeSet::new();
    for (position, joints) in positions.iter().zip(&weights).filter(|(p, _)| past(p)) {
        for joint in joints {
            let at = usize::try_from(*joint).unwrap_or(usize::MAX);
            if let (Some(space), Some(reach)) = (spaces.get(at), reach.get_mut(at)) {
                *reach = reach.max(farthest([transformed(space, position)].iter(), [0.0; 3]));
                moved_joints.insert(*joint);
            }
        }
    }
    let mut again = 0;
    for boundary in primitive
        .boundaries
        .iter_mut()
        .filter(|boundary| boundary.joint != NO_JOINT && moved_joints.contains(&boundary.joint))
    {
        let Some(space) = usize::try_from(boundary.joint)
            .ok()
            .and_then(|at| spaces.get(at))
        else {
            continue;
        };
        let local: Vec<[f32; 3]> = positions
            .iter()
            .zip(&weights)
            .filter(|(_, joints)| joints.contains(&boundary.joint))
            .map(|(position, _)| transformed(space, position))
            .collect();
        if let Some(found) = Box3::of(local.iter()) {
            again += usize::from(boundary_again(boundary, found, &local));
        }
    }
    again
}

/// The model's box computed again where the positions pass where the exported ones reached,
/// and its sphere's radius where they reach farther.
fn model_bounds(
    model: &mut Model,
    read: &[Option<Read>],
    before: Option<&Extent>,
    notes: &mut Vec<String>,
) {
    let all = || {
        read.iter()
            .flatten()
            .flat_map(|read| positions(read).iter())
    };
    let (Some(now), Some(found)) = (Extent::of(all(), centre(model)), Box3::of(all())) else {
        return;
    };
    let [min_x, min_y, min_z, w_min, max_x, max_y, max_z, w_max] = model.bounding_box;
    let passes = before.map_or_else(
        || found.passes([min_x, min_y, min_z], [max_x, max_y, max_z]),
        |before| found.passes(before.min, before.max),
    );
    if passes {
        let [min_x, min_y, min_z] = found.min;
        let [max_x, max_y, max_z] = found.max;
        model.bounding_box = [min_x, min_y, min_z, w_min, max_x, max_y, max_z, w_max];
        notes.push("the bounding box is computed again from the positions".to_owned());
    }
    let reached = before.map_or(model.bounding_sphere[3], |before| before.farthest);
    if now.farthest > reached {
        model.bounding_sphere[3] = now.farthest;
        notes.push("the bounding sphere's radius is computed again from the positions".to_owned());
    }
}

/// `boundary` computed again from its primitive's positions where their box `found` passes its
/// own; whether it was.
fn boundary_again(boundary: &mut Boundary, found: Box3, positions: &[[f32; 3]]) -> bool {
    let [min_x, min_y, min_z, w_min, max_x, max_y, max_z, w_max] = boundary.aabb;
    if !found.passes([min_x, min_y, min_z], [max_x, max_y, max_z]) {
        return false;
    }
    let [min_x, min_y, min_z] = found.min;
    let [max_x, max_y, max_z] = found.max;
    boundary.aabb = [min_x, min_y, min_z, w_min, max_x, max_y, max_z, w_max];
    let middle = found.middle();
    let [x, y, z] = middle;
    boundary.sphere = [x, y, z, farthest(positions.iter(), middle)];
    let [hx, hy, hz] = found.half();
    let extent_w = boundary.obb[19];
    #[rustfmt::skip]
    let obb = [
        1.0, 0.0, 0.0, 0.0,
        0.0, 1.0, 0.0, 0.0,
        0.0, 0.0, 1.0, 0.0,
        x, y, z, 1.0,
        hx, hy, hz, extent_w,
    ];
    boundary.obb = obb;
    true
}
