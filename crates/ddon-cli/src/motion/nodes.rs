//! The nodes an export's animations drive, found again in a document by their names.
//!
//! The sidecar holds each driven node's index and name: a model's joints, or one node per joint
//! number, and the `root_motion` node. A document that comes back from an editor holds the same
//! nodes in another order, so each is looked up by its name, and the document's channels are
//! keyed by the export's node indices. A name the document lacks or holds more than once is
//! refused, and so is a channel of an exported animation on a node the export drives none of.

use super::MotionError;
use super::gltf_io::{Channels, ROOT_MOTION, Read};
use super::sidecar::{RigMap, Sidecar};
use gltf::json::Root;
use std::collections::{BTreeMap, BTreeSet};

/// Each node the export drives: its index in the exported document and its name.
fn driven(rig: &RigMap) -> Vec<(usize, &str)> {
    let mut nodes: Vec<(usize, &str)> = match rig {
        RigMap::Model { joints, .. } => joints
            .iter()
            .map(|joint| (joint.node, joint.name.as_str()))
            .collect(),
        RigMap::Stored { nodes, .. } => nodes
            .iter()
            .map(|node| (node.node, node.name.as_str()))
            .collect(),
    };
    nodes.push((rig.root_motion(), ROOT_MOTION));
    nodes
}

/// Refuses an exported document that holds a driven node's name more than once: an import
/// would not find the node again.
pub(super) fn held_once(root: &Root, rig: &RigMap) -> Result<(), MotionError> {
    let mut counts = BTreeMap::<&str, usize>::new();
    for name in root.nodes.iter().filter_map(|node| node.name.as_deref()) {
        *counts.entry(name).or_default() += 1;
    }
    for (_, name) in driven(rig) {
        let count = counts.get(name).copied().unwrap_or(0);
        if count > 1 {
            return Err(MotionError(format!(
                "the model document has {count} nodes named `{name}`, which an import finds \
                 one by"
            )));
        }
    }
    Ok(())
}

/// The channels of `read`'s animations that `sidecar` exported, keyed by the export's node
/// indices: each driven node found in the document by its name.
pub(super) fn by_export_node(sidecar: &Sidecar, read: Read) -> Result<Channels, MotionError> {
    let refused = |why: String| MotionError(format!("the document: {why}"));
    let mut by_name = BTreeMap::<&str, Vec<usize>>::new();
    for (index, name) in read.names.iter().enumerate() {
        if let Some(name) = name {
            by_name.entry(name.as_str()).or_default().push(index);
        }
    }
    let mut export_node = BTreeMap::new();
    for (node, name) in driven(&sidecar.rig) {
        match by_name.get(name).map_or(&[][..], Vec::as_slice) {
            [found] => {
                export_node.insert(*found, node);
            }
            [] => {
                return Err(refused(format!(
                    "it has no node named `{name}`: a node renamed or removed is refused"
                )));
            }
            many => {
                return Err(refused(format!(
                    "it has {} nodes named `{name}`: which one the export drove is not known",
                    many.len()
                )));
            }
        }
    }
    let exported: BTreeSet<String> = sidecar
        .lists
        .iter()
        .flat_map(|list| {
            list.motions
                .iter()
                .filter(|motion| motion.animation.is_some())
                .map(|motion| format!("{}_{:03}", list.name, motion.index))
        })
        .collect();
    let mut channels = Channels::new();
    for (animation, by_target) in read.animations {
        if !exported.contains(&animation) {
            continue;
        }
        let mut keyed = BTreeMap::new();
        for ((node, path), keys) in by_target {
            let Some(export) = export_node.get(&node) else {
                let name = read
                    .names
                    .get(node)
                    .and_then(|name| name.as_deref())
                    .map_or_else(|| format!("node {node}"), |name| format!("`{name}`"));
                return Err(refused(format!(
                    "animation {animation} moves {name}, which the export has no joint for"
                )));
            };
            keyed.insert((*export, path), keys);
        }
        channels.insert(animation, keyed);
    }
    Ok(channels)
}
