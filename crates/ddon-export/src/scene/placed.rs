//! Placed parts: a part drawn once per instance, each instance a node of its own in a layer.
//!
//! The first instance takes the part's own nodes; each other instance takes a copy of them,
//! whose meshes, materials and accessors are the part's (a viewer draws one mesh at each
//! place) and whose skins are copies over the copied joints. A layer is a glTF scene of its
//! own with one root node, in the scene's frame where it has one.

use super::{Scene, index};
use serde_json::{Map, Value, json};
use std::ops::Range;

/// One place a placed part is drawn at.
#[derive(Clone, Debug, PartialEq)]
pub struct Instance {
    /// The instance's node's name.
    pub name: String,
    /// Its matrix in the layer (column-major).
    pub matrix: [f32; 16],
    /// Its node's `extras`.
    pub extras: Option<Value>,
}

/// The root node every layer is drawn under: its name and its matrix (column-major).
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub name: String,
    pub matrix: [f32; 16],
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

/// A remapped index slot in a copied node or skin array (`children` or `joints`).
enum IndexSlot {
    Relative(usize),
    Fixed(Value),
}

/// Precompiled template of a node in `part.nodes`, with remapped fields stripped so each
/// instance copy does not clone and overwrite `"children"` or `"skin"`.
struct NodeTemplate {
    base: Value,
    children: Option<Vec<IndexSlot>>,
    skin_offset: Option<usize>,
}

/// Precompiled template of a skin in `part.skins`, with `"joints"` and `"skeleton"` stripped.
struct SkinTemplate {
    base: Value,
    joints: Option<Vec<IndexSlot>>,
    skeleton_offset: Option<usize>,
}

fn compile_index_list(
    value: &mut Value,
    key: &str,
    range: &Range<usize>,
) -> Option<Vec<IndexSlot>> {
    let map = value.as_object_mut()?;
    let removed = map.remove(key)?;
    let Value::Array(items) = removed else {
        map.insert(key.to_owned(), removed);
        return None;
    };
    Some(
        items
            .into_iter()
            .map(|item| {
                let offset = item
                    .as_u64()
                    .and_then(|at| usize::try_from(at).ok())
                    .filter(|at| range.contains(at))
                    .map(|at| at - range.start);
                match offset {
                    Some(offset) => IndexSlot::Relative(offset),
                    None => IndexSlot::Fixed(item),
                }
            })
            .collect(),
    )
}

fn take_relative_index(value: &mut Value, key: &str, range: &Range<usize>) -> Option<usize> {
    let target = index(value, key).filter(|at| range.contains(at))?;
    if let Some(map) = value.as_object_mut() {
        map.remove(key);
    }
    Some(target - range.start)
}

fn instantiate_index_list(slots: &[IndexSlot], base: usize) -> Value {
    Value::Array(
        slots
            .iter()
            .map(|slot| match slot {
                IndexSlot::Relative(offset) => json!(base + *offset),
                IndexSlot::Fixed(value) => value.clone(),
            })
            .collect(),
    )
}

impl NodeTemplate {
    fn compile(node: &Value, part: &Copied) -> Self {
        let mut base = node.clone();
        let children = compile_index_list(&mut base, "children", &part.nodes);
        let skin_offset = take_relative_index(&mut base, "skin", &part.skins);
        Self {
            base,
            children,
            skin_offset,
        }
    }

    fn instantiate(&self, node_base: usize, skin_base: usize) -> Value {
        let mut node = self.base.clone();
        if let Some(map) = node.as_object_mut() {
            if let Some(children) = &self.children {
                map.insert(
                    "children".to_owned(),
                    instantiate_index_list(children, node_base),
                );
            }
            if let Some(offset) = self.skin_offset {
                map.insert("skin".to_owned(), json!(skin_base + offset));
            }
        }
        node
    }
}

impl SkinTemplate {
    fn compile(skin: &Value, part: &Copied) -> Self {
        let mut base = skin.clone();
        let joints = compile_index_list(&mut base, "joints", &part.nodes);
        let skeleton_offset = take_relative_index(&mut base, "skeleton", &part.nodes);
        Self {
            base,
            joints,
            skeleton_offset,
        }
    }

    fn instantiate(&self, node_base: usize) -> Value {
        let mut skin = self.base.clone();
        if let Some(map) = skin.as_object_mut() {
            if let Some(joints) = &self.joints {
                map.insert(
                    "joints".to_owned(),
                    instantiate_index_list(joints, node_base),
                );
            }
            if let Some(offset) = self.skeleton_offset {
                map.insert("skeleton".to_owned(), json!(node_base + offset));
            }
        }
        skin
    }
}

fn instance_node(instance: &Instance, children: Value) -> Value {
    let mut map = Map::new();
    map.insert("name".to_owned(), Value::String(instance.name.clone()));
    map.insert("matrix".to_owned(), json!(instance.matrix));
    map.insert("children".to_owned(), children);
    if let Some(extras) = &instance.extras {
        map.insert("extras".to_owned(), extras.clone());
    }
    Value::Object(map)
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
        if instances.is_empty() {
            return;
        }
        if instances.len() == 1 {
            let children = Value::Array(roots.iter().map(|root| json!(root)).collect());
            let node = instance_node(&instances[0], children);
            let node_at = self.len("nodes");
            self.array("nodes").push(node);
            self.adopt(parent, node_at);
            return;
        }
        let node_templates: Vec<NodeTemplate> = self
            .arrays
            .get("nodes")
            .and_then(|nodes| nodes.get(part.nodes.clone()))
            .unwrap_or_default()
            .iter()
            .map(|node| NodeTemplate::compile(node, &part))
            .collect();
        let skin_templates: Vec<SkinTemplate> = self
            .arrays
            .get("skins")
            .and_then(|skins| skins.get(part.skins.clone()))
            .unwrap_or_default()
            .iter()
            .map(|skin| SkinTemplate::compile(skin, &part))
            .collect();
        let root_offsets: Vec<usize> = roots
            .iter()
            .copied()
            .filter(|root| part.nodes.contains(root))
            .map(|root| root - part.nodes.start)
            .collect();
        let extra = instances.len() - 1;
        self.array("nodes")
            .reserve(extra * node_templates.len() + instances.len());
        if !skin_templates.is_empty() {
            self.array("skins").reserve(extra * skin_templates.len());
        }
        let mut adopted = Vec::with_capacity(instances.len());
        for (at, instance) in instances.iter().enumerate() {
            let children = if at == 0 {
                Value::Array(roots.iter().map(|root| json!(root)).collect())
            } else {
                let node_base = self.len("nodes");
                let skin_base = self.len("skins");
                self.array("nodes").extend(
                    node_templates
                        .iter()
                        .map(|template| template.instantiate(node_base, skin_base)),
                );
                if !skin_templates.is_empty() {
                    self.array("skins").extend(
                        skin_templates
                            .iter()
                            .map(|template| template.instantiate(node_base)),
                    );
                }
                Value::Array(
                    root_offsets
                        .iter()
                        .map(|offset| json!(node_base + *offset))
                        .collect(),
                )
            };
            let node = instance_node(instance, children);
            let node_at = self.len("nodes");
            self.array("nodes").push(node);
            adopted.push(json!(node_at));
        }
        self.adopt_many(parent, adopted);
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

    /// Appends `children` to the children of the scene's node `parent`.
    fn adopt_many(&mut self, parent: usize, children: Vec<Value>) {
        if let Some(node) = self.array("nodes").get_mut(parent) {
            match node.get_mut("children").and_then(Value::as_array_mut) {
                Some(existing) => existing.extend(children),
                None => node["children"] = Value::Array(children),
            }
        }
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
