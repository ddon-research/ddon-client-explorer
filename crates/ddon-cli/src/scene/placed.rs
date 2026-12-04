//! Placed parts: a part drawn once per instance, each instance a node of its own in a layer.
//!
//! The first instance takes the part's own nodes; each other instance takes a copy of them,
//! whose meshes, materials and accessors are the part's (a viewer draws one mesh at each
//! place) and whose skins are copies over the copied joints. A layer is a glTF scene of its
//! own with one root node, in the scene's frame where it has one.

use super::{Scene, index};
use serde_json::{Value, json};
use std::ops::Range;

/// One place a placed part is drawn at.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Instance {
    /// The instance's node's name.
    pub(crate) name: String,
    /// Its matrix in the layer (column-major).
    pub(crate) matrix: [f32; 16],
    /// Its node's `extras`.
    pub(crate) extras: Option<Value>,
}

/// The root node every layer is drawn under: its name and its matrix (column-major).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Frame {
    pub(crate) name: String,
    pub(crate) matrix: [f32; 16],
}

/// Where a part's nodes and skins start in the scene's arrays.
#[derive(Clone, Copy, Debug)]
pub(super) struct First {
    pub(super) node: usize,
    pub(super) skin: usize,
}

/// The part's nodes and skins, as ranges of the scene's arrays.
struct Copied {
    nodes: Range<usize>,
    skins: Range<usize>,
}

impl Scene {
    /// The part's nodes from `first` drawn at each of `instances` in `layer`: the first
    /// instance's node over `roots`, each other's over a copy of the part's nodes.
    pub(super) fn place_instances(
        &mut self,
        layer: &str,
        instances: &[Instance],
        roots: &[usize],
        first: First,
    ) {
        let part = Copied {
            nodes: first.node..self.len("nodes"),
            skins: first.skin..self.len("skins"),
        };
        let parent = self.layer(layer);
        for (at, instance) in instances.iter().enumerate() {
            let children = if at == 0 {
                roots.to_vec()
            } else {
                self.copy(&part, roots)
            };
            let mut node = json!({
                "name": instance.name,
                "matrix": instance.matrix,
                "children": children,
            });
            if let Some(extras) = &instance.extras {
                node["extras"] = extras.clone();
            }
            let node_at = self.len("nodes");
            self.array("nodes").push(node);
            self.adopt(parent, node_at);
        }
    }

    /// The root node of the layer `name`, made in the frame the first time a part names it.
    fn layer(&mut self, name: &str) -> usize {
        if let Some((_, node)) = self.layers.iter().find(|(layer, _)| layer == name) {
            return *node;
        }
        let at = self.len("nodes");
        let node = match &self.frame {
            Some(frame) => json!({
                "name": format!("{} {name}", frame.name),
                "matrix": frame.matrix,
            }),
            None => json!({ "name": name }),
        };
        self.array("nodes").push(node);
        self.layers.push((name.to_owned(), at));
        at
    }

    /// A copy of `part`'s nodes and skins appended, and `roots` in the copy.
    fn copy(&mut self, part: &Copied, roots: &[usize]) -> Vec<usize> {
        let node_base = self.len("nodes");
        let skin_base = self.len("skins");
        let node_of = |at: usize| {
            part.nodes
                .contains(&at)
                .then(|| at - part.nodes.start + node_base)
        };
        let skin_of = |at: usize| {
            part.skins
                .contains(&at)
                .then(|| at - part.skins.start + skin_base)
        };
        let remap = |value: &mut Value, key: &str, of: &dyn Fn(usize) -> Option<usize>| {
            if let Some(moved) = index(value, key).and_then(of) {
                value[key] = json!(moved);
            }
        };
        let remap_list = |value: &mut Value, key: &str| {
            if let Some(items) = value.get_mut(key).and_then(Value::as_array_mut) {
                for item in items {
                    let moved = item
                        .as_u64()
                        .and_then(|at| usize::try_from(at).ok())
                        .and_then(node_of);
                    if let Some(moved) = moved {
                        *item = json!(moved);
                    }
                }
            }
        };
        let nodes: Vec<Value> = self
            .arrays
            .get("nodes")
            .and_then(|nodes| nodes.get(part.nodes.clone()))
            .unwrap_or_default()
            .iter()
            .map(|node| {
                let mut node = node.clone();
                remap_list(&mut node, "children");
                remap(&mut node, "skin", &skin_of);
                node
            })
            .collect();
        let skins: Vec<Value> = self
            .arrays
            .get("skins")
            .and_then(|skins| skins.get(part.skins.clone()))
            .unwrap_or_default()
            .iter()
            .map(|skin| {
                let mut skin = skin.clone();
                remap_list(&mut skin, "joints");
                remap(&mut skin, "skeleton", &node_of);
                skin
            })
            .collect();
        self.array("nodes").extend(nodes);
        self.array("skins").extend(skins);
        roots.iter().filter_map(|root| node_of(*root)).collect()
    }

    /// The document's scenes: one per layer with the layer's root node, the first also holding
    /// the roots of the parts that are not placed; without layers, one scene of those roots.
    pub(super) fn scenes(&self) -> Vec<Value> {
        if self.layers.is_empty() {
            if self.roots.is_empty() {
                return Vec::new();
            }
            return vec![json!({ "nodes": self.roots })];
        }
        self.layers
            .iter()
            .enumerate()
            .map(|(at, (name, node))| {
                let mut nodes = vec![*node];
                if at == 0 {
                    nodes.extend(self.roots.iter().copied());
                }
                json!({ "name": name, "nodes": nodes })
            })
            .collect()
    }
}
