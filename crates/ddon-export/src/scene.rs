//! A scene of several glTF documents, each a `.gltf` file in a folder of its own: one document
//! whose buffers and images are the parts' own files, named by their path from the scene.
//!
//! One part is the skeleton. A joined part's joints are the skeleton's joints of the same
//! number (a joint node's `extras.no`): its skins take the skeleton's nodes, and a joint whose
//! local matrix differs from the skeleton's by more than [`JOINT_TOLERANCE`] is refused by name.
//! A joint the skeleton lacks is kept, under its parent's node. An attached part's root nodes
//! go under a node of their own, a child of one of the skeleton's joints, with a given matrix.
//!
//! A part may name the part numbers it draws: a mesh whose `extras.parts_no` it does not name
//! loses its node, so no viewer draws it; the mesh stays for the part's own import. The scene's
//! `extras` name each part, its folder and its sidecar.
//!
//! A placed part is drawn once per instance ([`Instance`]): its meshes are written once and each
//! instance is a node of its own, with the instance's matrix, over a copy of the part's nodes.
//! Each layer the placed parts name is a glTF scene of its own, whose one root node is the
//! scene's frame.

mod placed;

pub use placed::{Frame, Instance};

use ddon_client::character_edit::pose::SkeletonJoint;
use glam::Mat4;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// How far a joined part's joint matrix may lie from the skeleton's, per element.
pub const JOINT_TOLERANCE: f64 = 1e-3;

/// The extension whose variants a mesh's primitives map to materials.
const VARIANTS: &str = "KHR_materials_variants";

/// One document of a scene.
pub struct Part<'a> {
    /// The part's name: its nodes are named `<name>/<node>`.
    pub name: &'a str,
    /// The folder of the part's files, from the scene's document, with `/` between folders.
    pub folder: &'a str,
    /// The part's `.gltf` document.
    pub document: &'a [u8],
    pub placement: Placement<'a>,
    /// The part numbers the part draws; `None` draws every one.
    pub drawn: Option<&'a BTreeSet<u16>>,
}

/// Where a part goes in the scene.
#[derive(Clone, Copy, Debug)]
pub enum Placement<'a> {
    /// The part whose joints are the scene's skeleton.
    Skeleton,
    /// Each joint is the skeleton's joint of the same number.
    Joined,
    /// Among the scene's roots, with its own joints.
    Free,
    /// Under the skeleton's joint `joint` (its number), by `matrix` (column-major).
    Attached { joint: u8, matrix: [f32; 16] },
    /// In the layer `layer`, once per instance.
    Placed {
        layer: &'a str,
        instances: &'a [Instance],
    },
}

/// Why a scene could not be built.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct SceneError(pub String);

/// The arrays of the scene's document, each part's appended in turn.
#[derive(Default)]
struct Scene {
    arrays: BTreeMap<&'static str, Vec<Value>>,
    variants: Vec<Value>,
    used: BTreeSet<String>,
    required: BTreeSet<String>,
    roots: Vec<usize>,
    /// The skeleton's joint nodes by number, with their local matrices.
    skeleton: Option<BTreeMap<u8, (usize, Option<Value>)>>,
    parts: Vec<Value>,
    asset: Option<Value>,
    /// The frame of the layers' root nodes.
    frame: Option<Frame>,
    /// Each layer's name and its root node, in the order the parts name them.
    layers: Vec<(String, usize)>,
}

/// The arrays a part's indices point into, in the order they are appended.
const ARRAYS: [&str; 10] = [
    "buffers",
    "bufferViews",
    "accessors",
    "images",
    "samplers",
    "textures",
    "materials",
    "meshes",
    "skins",
    "nodes",
];

/// Where each of a part's arrays starts in the scene's.
#[derive(Clone, Copy, Default)]
struct Offsets {
    buffers: usize,
    views: usize,
    accessors: usize,
    images: usize,
    samplers: usize,
    textures: usize,
    materials: usize,
    meshes: usize,
    skins: usize,
    variants: usize,
}

/// The skeleton's joints' local matrices posed, in the order of the joints given (each parent
/// before its children).
pub type Pose<'a> = &'a dyn Fn(&[SkeletonJoint]) -> Vec<Mat4>;

/// The scene of `parts` as a `.gltf` document, the skeleton's joints posed by `pose` after every
/// part is joined on them.
pub fn assemble(parts: &[Part<'_>], pose: Pose<'_>) -> Result<Vec<u8>, SceneError> {
    assemble_in(parts, pose, None)
}

/// Builds the assembled [`Scene`] for `parts`, posed with `pose` inside optional `frame`.
fn build_scene(
    parts: &[Part<'_>],
    pose: Pose<'_>,
    frame: Option<Frame>,
) -> Result<Scene, SceneError> {
    let mut scene = Scene {
        frame,
        ..Scene::default()
    };
    for part in parts {
        scene.add(part)?;
    }
    scene.pose(pose);
    Ok(scene)
}

/// As [`assemble`], each layer's root node in `frame`.
pub fn assemble_in(
    parts: &[Part<'_>],
    pose: Pose<'_>,
    frame: Option<Frame>,
) -> Result<Vec<u8>, SceneError> {
    build_scene(parts, pose, frame)?.document()
}

/// Assembles `parts` inside `frame` and merges every generated glTF scene into one scene named
/// `frame.name` in memory, avoiding a double JSON serialize/deserialize pass.
pub(crate) fn assemble_combined(
    parts: &[Part<'_>],
    pose: Pose<'_>,
    frame: Frame,
) -> Result<Vec<u8>, SceneError> {
    let scene_name = frame.name.clone();
    let mut root = build_scene(parts, pose, Some(frame))?.into_root();
    if let Some(Value::Array(scenes)) = root.get("scenes")
        && !scenes.is_empty()
    {
        let mut nodes = Vec::new();
        for scene in scenes {
            if let Some(scene_nodes) = scene.get("nodes").and_then(Value::as_array) {
                for node in scene_nodes {
                    if !nodes.contains(node) {
                        nodes.push(node.clone());
                    }
                }
            }
        }
        root.insert("scene".to_owned(), json!(0));
        root.insert(
            "scenes".to_owned(),
            json!([{ "name": scene_name, "nodes": nodes }]),
        );
    }
    serde_json::to_vec_pretty(&Value::Object(root))
        .map_err(|error| SceneError(format!("the stage scene does not write: {error}")))
}

/// `value`'s field `key` as an index.
fn index(value: &Value, key: &str) -> Option<usize> {
    value
        .get(key)
        .and_then(Value::as_u64)
        .and_then(|index| usize::try_from(index).ok())
}

/// `value`, an index, moved by `by`; any other value as it is.
fn moved(value: &mut Value, by: usize) {
    if let Some(index) = value.as_u64().and_then(|index| usize::try_from(index).ok()) {
        *value = json!(index + by);
    }
}

/// The field `key` of `value`, an index, moved by `by`.
fn shift(value: &mut Value, key: &str, by: usize) {
    if let Some(field) = value.get_mut(key) {
        moved(field, by);
    }
}

/// Every `index` field under `value` (a material's texture references) moved by `by`.
fn shift_texture_indices(value: &mut Value, by: usize) {
    match value {
        Value::Object(map) => {
            for (key, field) in map.iter_mut() {
                if key == "index" {
                    moved(field, by);
                } else {
                    shift_texture_indices(field, by);
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                shift_texture_indices(item, by);
            }
        }
        _ => {}
    }
}

/// `items`' entries, each with `field`'s path prefixed by `folder`.
fn with_folder(items: Vec<Value>, field: &str, folder: &str) -> Vec<Value> {
    items
        .into_iter()
        .map(|mut item| {
            if let Some(uri) = item.get(field).and_then(Value::as_str) {
                let joined = if folder.is_empty() {
                    uri.to_owned()
                } else {
                    format!("{folder}/{uri}")
                };
                item[field] = json!(joined);
            }
            item
        })
        .collect()
}

/// A mesh's primitives with their accessors, materials and variants moved.
fn shift_mesh(mesh: &mut Value, offsets: &Offsets) {
    let Some(primitives) = mesh.get_mut("primitives").and_then(Value::as_array_mut) else {
        return;
    };
    for primitive in primitives {
        if let Some(attributes) = primitive
            .get_mut("attributes")
            .and_then(Value::as_object_mut)
        {
            for accessor in attributes.values_mut() {
                moved(accessor, offsets.accessors);
            }
        }
        if let Some(targets) = primitive.get_mut("targets").and_then(Value::as_array_mut) {
            for target in targets.iter_mut().filter_map(Value::as_object_mut) {
                for accessor in target.values_mut() {
                    moved(accessor, offsets.accessors);
                }
            }
        }
        shift(primitive, "indices", offsets.accessors);
        shift(primitive, "material", offsets.materials);
        let mappings = primitive
            .pointer_mut(&format!("/extensions/{VARIANTS}/mappings"))
            .and_then(Value::as_array_mut);
        for mapping in mappings.into_iter().flatten() {
            shift(mapping, "material", offsets.materials);
            if let Some(variants) = mapping.get_mut("variants").and_then(Value::as_array_mut) {
                for variant in variants {
                    moved(variant, offsets.variants);
                }
            }
        }
    }
}

/// A node's joint number, `extras.no`.
/// A node's local matrix, the identity where it has none.
fn local_matrix(node: &Value) -> Mat4 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a joint's matrix element is an f32 written as a JSON number"
    )]
    let values: Vec<f32> = node
        .get("matrix")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_f64)
        .map(|value| value as f32)
        .collect();
    <[f32; 16]>::try_from(values).map_or(Mat4::IDENTITY, |values| Mat4::from_cols_array(&values))
}

fn joint_number(node: &Value) -> Option<u8> {
    node.pointer("/extras/no")
        .and_then(Value::as_u64)
        .and_then(|no| u8::try_from(no).ok())
}

/// Whether two local matrices lie within [`JOINT_TOLERANCE`] of each other.
fn same_matrix(a: Option<&Value>, b: Option<&Value>) -> bool {
    let floats = |value: Option<&Value>| -> Option<Vec<f64>> {
        value?.as_array()?.iter().map(Value::as_f64).collect()
    };
    match (floats(a), floats(b)) {
        (Some(a), Some(b)) => {
            a.len() == b.len()
                && a.iter()
                    .zip(&b)
                    .all(|(a, b)| (a - b).abs() <= JOINT_TOLERANCE)
        }
        (None, None) => true,
        _ => false,
    }
}

/// The scene's nodes of the roots of a part's scene, as `fates` keeps them.
fn scene_roots(root: &Map<String, Value>, scenes: &[Value], fates: &[Fate]) -> Vec<usize> {
    let scene_at = root
        .get("scene")
        .and_then(Value::as_u64)
        .and_then(|at| usize::try_from(at).ok())
        .unwrap_or(0);
    scenes
        .get(scene_at)
        .and_then(|scene| scene.get("nodes"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_u64)
        .filter_map(|at| usize::try_from(at).ok())
        .filter_map(|at| match fates.get(at) {
            Some(Fate::Kept(index)) => Some(*index),
            _ => None,
        })
        .collect()
}

/// What becomes of a part's node.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fate {
    /// Kept, at this index of the scene's nodes.
    Kept(usize),
    /// The skeleton's joint at this index of the scene's nodes stands for it.
    Joint(usize),
    /// Left out: a mesh of a part not drawn.
    Dropped,
}

impl Fate {
    const fn index(self) -> Option<usize> {
        match self {
            Self::Kept(index) | Self::Joint(index) => Some(index),
            Self::Dropped => None,
        }
    }
}

impl Scene {
    fn array(&mut self, name: &'static str) -> &mut Vec<Value> {
        self.arrays.entry(name).or_default()
    }

    fn len(&self, name: &str) -> usize {
        self.arrays.get(name).map_or(0, Vec::len)
    }

    fn add(&mut self, part: &Part<'_>) -> Result<(), SceneError> {
        let name = part.name;
        let refused = |why: String| SceneError(format!("part {name}: {why}"));
        let mut root: Map<String, Value> = serde_json::from_slice(part.document)
            .map_err(|error| refused(format!("the document does not read: {error}")))?;
        let mut take = |key: &str| match root.remove(key) {
            Some(Value::Array(items)) => items,
            _ => Vec::new(),
        };
        let offsets = Offsets {
            buffers: self.len("buffers"),
            views: self.len("bufferViews"),
            accessors: self.len("accessors"),
            images: self.len("images"),
            samplers: self.len("samplers"),
            textures: self.len("textures"),
            materials: self.len("materials"),
            meshes: self.len("meshes"),
            skins: self.len("skins"),
            variants: self.variants.len(),
        };
        let buffers = with_folder(take("buffers"), "uri", part.folder);
        let images = with_folder(take("images"), "uri", part.folder);
        let mut views = take("bufferViews");
        let mut accessors = take("accessors");
        let samplers = take("samplers");
        let mut textures = take("textures");
        let mut materials = take("materials");
        let mut meshes = take("meshes");
        let skins = take("skins");
        let nodes = take("nodes");
        let scenes = take("scenes");
        for view in &mut views {
            shift(view, "buffer", offsets.buffers);
        }
        for accessor in &mut accessors {
            shift(accessor, "bufferView", offsets.views);
        }
        for texture in &mut textures {
            shift(texture, "source", offsets.images);
            shift(texture, "sampler", offsets.samplers);
        }
        for material in &mut materials {
            shift_texture_indices(material, offsets.textures);
        }
        for mesh in &mut meshes {
            shift_mesh(mesh, &offsets);
        }
        let fates = self.fates(part, &nodes, &skins, &meshes)?;
        let first = placed::First {
            node: self.len("nodes"),
            skin: offsets.skins,
        };
        self.place_nodes(part, nodes, &fates, &offsets);
        self.place_skins(skins, &fates, &offsets);
        self.place_roots(part, scene_roots(&root, &scenes, &fates), first)?;
        self.array("buffers").extend(buffers);
        self.array("bufferViews").extend(views);
        self.array("accessors").extend(accessors);
        self.array("images").extend(images);
        self.array("samplers").extend(samplers);
        self.array("textures").extend(textures);
        self.array("materials").extend(materials);
        self.array("meshes").extend(meshes);
        self.merge_root(part, root);
        Ok(())
    }

    /// `skins` with their joints the scene's nodes `fates` gives and their matrices moved.
    fn place_skins(&mut self, skins: Vec<Value>, fates: &[Fate], offsets: &Offsets) {
        for mut skin in skins {
            if let Some(joints) = skin.get_mut("joints").and_then(Value::as_array_mut) {
                for joint in joints {
                    let fate = joint
                        .as_u64()
                        .and_then(|at| usize::try_from(at).ok())
                        .and_then(|at| fates.get(at))
                        .and_then(|fate| fate.index());
                    *joint = json!(fate);
                }
            }
            shift(&mut skin, "inverseBindMatrices", offsets.accessors);
            if let Some(skeleton) = index(&skin, "skeleton") {
                skin["skeleton"] = json!(fates.get(skeleton).and_then(|fate| fate.index()));
            }
            self.array("skins").push(skin);
        }
    }

    /// The part's document-level fields: its variants, its extensions, the asset of the first
    /// part, and its entry in the scene's `extras`.
    fn merge_root(&mut self, part: &Part<'_>, mut root: Map<String, Value>) {
        let extensions = root.remove("extensions");
        if let Some(variants) = extensions
            .as_ref()
            .and_then(|extensions| extensions.pointer(&format!("/{VARIANTS}/variants")))
            .and_then(Value::as_array)
        {
            self.variants.extend(variants.iter().map(|variant| {
                let mut variant = variant.clone();
                if let Some(name) = variant.get("name").and_then(Value::as_str) {
                    variant["name"] = json!(format!("{} {name}", part.name));
                }
                variant
            }));
        }
        for (key, set) in [
            ("extensionsUsed", &mut self.used),
            ("extensionsRequired", &mut self.required),
        ] {
            if let Some(Value::Array(names)) = root.remove(key) {
                set.extend(names.iter().filter_map(Value::as_str).map(str::to_owned));
            }
        }
        if self.asset.is_none() {
            self.asset = root.remove("asset");
        }
        let sidecar = root
            .get("extras")
            .and_then(|extras| extras.get("sidecar"))
            .and_then(Value::as_str)
            .map(|sidecar| format!("{}/{sidecar}", part.folder));
        self.parts.push(json!({
            "name": part.name,
            "folder": part.folder,
            "sidecar": sidecar,
        }));
    }

    /// What becomes of each of `part`'s nodes: a joined part's joints are the skeleton's, a
    /// mesh of a part not drawn is dropped, every other node is kept at the index it gets.
    fn fates(
        &mut self,
        part: &Part<'_>,
        nodes: &[Value],
        skins: &[Value],
        meshes: &[Value],
    ) -> Result<Vec<Fate>, SceneError> {
        let name = part.name;
        let joints: BTreeSet<usize> = skins
            .iter()
            .filter_map(|skin| skin.get("joints").and_then(Value::as_array))
            .flatten()
            .filter_map(Value::as_u64)
            .filter_map(|at| usize::try_from(at).ok())
            .collect();
        let mut next = self.len("nodes");
        let mut fates = Vec::with_capacity(nodes.len());
        let mut skeleton = BTreeMap::new();
        for (at, node) in nodes.iter().enumerate() {
            let drawn = index(node, "mesh")
                .and_then(|mesh| meshes.get(mesh))
                .and_then(|mesh| mesh.pointer("/extras/parts_no"))
                .and_then(Value::as_u64)
                .and_then(|no| u16::try_from(no).ok())
                .is_none_or(|no| part.drawn.is_none_or(|drawn| drawn.contains(&no)));
            let joined = match (part.placement, joints.contains(&at), joint_number(node)) {
                (Placement::Joined, true, Some(no)) => {
                    let Some(bones) = &self.skeleton else {
                        return Err(SceneError(format!("part {name}: no skeleton to join")));
                    };
                    bones.get(&no).map(|(index, matrix)| (no, *index, matrix))
                }
                _ => None,
            };
            let fate = match joined {
                Some((no, index, matrix)) => {
                    if !same_matrix(matrix.as_ref(), node.get("matrix")) {
                        return Err(SceneError(format!(
                            "part {name}: joint {no}'s matrix differs from the skeleton's by more \
                             than {JOINT_TOLERANCE}"
                        )));
                    }
                    Fate::Joint(index)
                }
                None if !drawn => Fate::Dropped,
                None => {
                    let fate = Fate::Kept(next);
                    if matches!(part.placement, Placement::Skeleton)
                        && joints.contains(&at)
                        && let Some(no) = joint_number(node)
                    {
                        skeleton.insert(no, (next, node.get("matrix").cloned()));
                    }
                    next += 1;
                    fate
                }
            };
            fates.push(fate);
        }
        if matches!(part.placement, Placement::Skeleton) {
            if self.skeleton.is_some() {
                return Err(SceneError(format!(
                    "part {name}: the scene has a skeleton already"
                )));
            }
            self.skeleton = Some(skeleton);
        }
        Ok(fates)
    }

    /// `nodes` kept by `fates`, each with its mesh, skin and children moved; a kept child of a
    /// joint the skeleton stands for becomes the skeleton joint's child.
    fn place_nodes(
        &mut self,
        part: &Part<'_>,
        nodes: Vec<Value>,
        fates: &[Fate],
        offsets: &Offsets,
    ) {
        let mut adopted: Vec<(usize, usize)> = Vec::new();
        let mut kept = Vec::new();
        for (node, fate) in nodes.into_iter().zip(fates) {
            let children: Vec<usize> = node
                .get("children")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_u64)
                .filter_map(|at| usize::try_from(at).ok())
                .filter_map(|at| match fates.get(at) {
                    Some(Fate::Kept(index)) => Some(*index),
                    _ => None,
                })
                .collect();
            match fate {
                Fate::Kept(_) => {
                    let mut node = node;
                    shift(&mut node, "mesh", offsets.meshes);
                    shift(&mut node, "skin", offsets.skins);
                    if let Some(name) = node.get("name").and_then(Value::as_str) {
                        node["name"] = json!(format!("{}/{name}", part.name));
                    }
                    if children.is_empty() {
                        if let Some(map) = node.as_object_mut() {
                            map.remove("children");
                        }
                    } else {
                        node["children"] = json!(children);
                    }
                    kept.push(node);
                }
                Fate::Joint(joint) => {
                    adopted.extend(children.into_iter().map(|child| (*joint, child)));
                }
                Fate::Dropped => {}
            }
        }
        self.array("nodes").extend(kept);
        for (joint, child) in adopted {
            self.adopt(joint, child);
        }
    }

    /// `child` added to the children of the scene's node `parent`.
    fn adopt(&mut self, parent: usize, child: usize) {
        if let Some(node) = self.array("nodes").get_mut(parent) {
            match node.get_mut("children").and_then(Value::as_array_mut) {
                Some(children) => children.push(json!(child)),
                None => node["children"] = json!([child]),
            }
        }
    }

    /// `part`'s root nodes in the scene: under an attachment node of the skeleton's joint for
    /// an attached part, under each of its instances for a placed part (its nodes from
    /// `first`), else among the scene's roots.
    fn place_roots(
        &mut self,
        part: &Part<'_>,
        roots: Vec<usize>,
        first: placed::First,
    ) -> Result<(), SceneError> {
        match part.placement {
            Placement::Placed { layer, instances } => {
                self.place_instances(layer, instances, &roots, first);
            }
            Placement::Skeleton | Placement::Joined | Placement::Free => {
                for root in roots {
                    if !self.roots.contains(&root) {
                        self.roots.push(root);
                    }
                }
            }
            Placement::Attached { joint, matrix } => {
                let parent = self
                    .skeleton
                    .as_ref()
                    .and_then(|bones| bones.get(&joint))
                    .map(|(index, _)| *index)
                    .ok_or_else(|| {
                        SceneError(format!(
                            "part {}: the skeleton has no joint {joint} to attach it to",
                            part.name
                        ))
                    })?;
                let at = self.len("nodes");
                self.array("nodes").push(json!({
                    "name": format!("{}/attachment", part.name),
                    "matrix": matrix,
                    "children": roots,
                }));
                self.adopt(parent, at);
            }
        }
        Ok(())
    }

    /// The skeleton's joint nodes' matrices posed by `pose`, each joint's parent the skeleton's
    /// joint whose node holds it.
    fn pose(&mut self, pose: Pose<'_>) {
        let (Some(skeleton), Some(nodes)) = (&self.skeleton, self.arrays.get_mut("nodes")) else {
            return;
        };
        let numbers: BTreeMap<usize, u8> = skeleton
            .iter()
            .map(|(no, (index, _))| (*index, *no))
            .collect();
        let mut parents: BTreeMap<u8, u8> = BTreeMap::new();
        for (index, node) in nodes.iter().enumerate() {
            let Some(parent) = numbers.get(&index) else {
                continue;
            };
            let children = node.get("children").and_then(Value::as_array);
            for child in children.into_iter().flatten().filter_map(Value::as_u64) {
                if let Some(no) = usize::try_from(child).ok().and_then(|at| numbers.get(&at)) {
                    parents.insert(*no, *parent);
                }
            }
        }
        let depth = |no: u8| {
            std::iter::successors(Some(no), |at| parents.get(at).copied())
                .take(usize::from(u8::MAX) + 1)
                .count()
        };
        let mut joints: Vec<(usize, SkeletonJoint)> = skeleton
            .iter()
            .map(|(no, (index, _))| {
                let local = nodes.get(*index).map_or(Mat4::IDENTITY, local_matrix);
                (
                    *index,
                    SkeletonJoint {
                        no: *no,
                        parent: parents.get(no).copied(),
                        local,
                    },
                )
            })
            .collect();
        joints.sort_by_key(|(_, joint)| (depth(joint.no), joint.no));
        let posed = pose(&joints.iter().map(|(_, joint)| *joint).collect::<Vec<_>>());
        for ((index, _), local) in joints.iter().zip(posed) {
            if let Some(object) = nodes.get_mut(*index).and_then(Value::as_object_mut) {
                object.insert("matrix".to_owned(), json!(local.to_cols_array()));
            }
        }
    }

    /// The scene's root JSON object map.
    fn into_root(mut self) -> Map<String, Value> {
        let mut root = Map::new();
        root.insert(
            "asset".to_owned(),
            self.asset
                .take()
                .unwrap_or_else(|| json!({ "version": "2.0" })),
        );
        if !self.variants.is_empty() {
            root.insert(
                "extensions".to_owned(),
                json!({ VARIANTS: { "variants": self.variants } }),
            );
        }
        if !self.used.is_empty() {
            root.insert("extensionsUsed".to_owned(), json!(self.used));
        }
        if !self.required.is_empty() {
            root.insert("extensionsRequired".to_owned(), json!(self.required));
        }
        for name in ARRAYS {
            if let Some(items) = self.arrays.remove(name).filter(|items| !items.is_empty()) {
                root.insert(name.to_owned(), Value::Array(items));
            }
        }
        let scenes = self.scenes();
        if !scenes.is_empty() {
            root.insert("scene".to_owned(), json!(0));
            root.insert("scenes".to_owned(), Value::Array(scenes));
        }
        root.insert("extras".to_owned(), json!({ "parts": self.parts }));
        root
    }

    /// The scene's document.
    fn document(self) -> Result<Vec<u8>, SceneError> {
        serde_json::to_vec_pretty(&Value::Object(self.into_root()))
            .map_err(|error| SceneError(format!("the scene does not write: {error}")))
    }
}
