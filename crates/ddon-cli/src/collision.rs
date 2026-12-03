//! `collision export <.sbc|.col> [--layout pc|ps4] --out <.gltf|.glb>`: a collision file as a
//! glTF 2.0 document, in the frame `model export` writes (the file's units, centimetres, y up,
//! the positions as stored).
//!
//! An rCollision mesh (`.sbc`) is one glTF mesh per part, one primitive per collision material
//! the part's triangles name, each with a flat-coloured material of its own. A triangle's
//! corners are its own vertices (none shared), so each corner carries its triangle's
//! `material_index` as `_MATERIAL` (a float) and its `attribute[1]` word as `_ATTRIBUTE` (two
//! floats: the low half, then the high half; a float holds every `u16` exactly). A primitive's
//! `extras` list its triangles' places in the part and their `adjustParam` codes; a material's
//! `extras` hold its `MaterialInfo`.
//!
//! A stage registers its `_h` meshes as the scroll collision (movement and camera) and its `_e`
//! meshes as the effect collision (projectiles, aiming, effects, surface material); a mesh whose
//! file stem ends in `_h` or `_e` and digits is named so in the document's `extras`.
//!
//! An rObjCollision file (`.col`) is one node with no mesh per geometry record of each node,
//! its shape's kind, radius, offsets, extent and joints in the node's `extras`.

use crate::gltf_builder::{self, Builder, Stored, Use};
pub use crate::model::Container;

use crate::{Failure, inputs};
use clap::{Args, Subcommand};
use ddon_client::Layout;
use ddon_client::collision::{Collision, CollisionVersion, MaterialInfo, PartMesh, PartTriangle};
use ddon_client::core::Resource;
use ddon_client::obj_collision::{ObjCollision, Shape};
use gltf::json::material::{PbrBaseColorFactor, PbrMetallicRoughness, StrengthFactor};
use gltf::json::mesh::{Mode, Primitive, Semantic};
use gltf::json::validation::Checked;
use gltf::json::{Index, Material, Mesh, Node, Scene};
use serde::Serialize;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

/// `collision`'s subcommands.
#[derive(Subcommand, Debug)]
pub(crate) enum CollisionCommand {
    /// Write a collision mesh (`.sbc`) or an object collision (`.col`) as a glTF document
    /// (`.gltf` with a `.bin` buffer, or one `.glb`); then print its parts, triangles and
    /// vertices, or its shapes.
    Export(ExportArgs),
}

/// The arguments of `collision export`.
#[derive(Args, Debug)]
pub(crate) struct ExportArgs {
    /// The `.sbc` or `.col` file.
    file: PathBuf,
    /// The layout the file is in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
    /// The file to write: `.gltf` or `.glb`.
    #[arg(long)]
    out: PathBuf,
}

/// The kind of collision file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// rCollision, `.sbc`.
    Mesh,
    /// rObjCollision, `.col`.
    Object,
}

impl Kind {
    /// The kind a file's extension names, `None` for another.
    pub fn of(path: &Path) -> Option<Self> {
        if inputs::has_extension(path, "sbc") {
            Some(Self::Mesh)
        } else if inputs::has_extension(path, "col") {
            Some(Self::Object)
        } else {
            None
        }
    }
}

/// The collision a stage registers a mesh as.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Layer {
    /// `_h` meshes: movement and camera.
    #[serde(rename = "scroll collision")]
    Scroll,
    /// `_e` meshes: projectiles, aiming, effects and surface material.
    #[serde(rename = "effect collision")]
    Effect,
}

impl Layer {
    /// The layer a mesh's file stem names: its last `_` segment `h` or `e` and digits.
    pub fn of(stem: &str) -> Option<Self> {
        let (_, last) = stem.rsplit_once('_')?;
        let mut chars = last.chars();
        let first = chars.next()?;
        let digits = chars.as_str();
        if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        match first {
            'h' => Some(Self::Scroll),
            'e' => Some(Self::Effect),
            _ => None,
        }
    }
}

/// What an export reads and how it writes.
pub struct ExportSource<'a> {
    pub bytes: &'a [u8],
    pub kind: Kind,
    pub layout: Layout,
    /// The input's file stem, which names the document's root node and its layer.
    pub stem: &'a str,
    pub container: Container,
    /// The output's file stem, which names its buffer.
    pub name: &'a str,
}

/// What an export holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub parts: usize,
    pub triangles: usize,
    pub vertices: usize,
    pub materials: usize,
    pub shapes: usize,
    pub layer: Option<Layer>,
}

/// An export: the document, the `.bin` buffer of a `.gltf` file, and what it holds.
#[derive(Debug)]
pub struct Exported {
    pub document: Vec<u8>,
    pub buffer: Option<Vec<u8>>,
    pub summary: Summary,
}

/// Why an export did not run.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct CollisionError(pub String);

/// The file `source` names, exported as a glTF document.
pub fn export(source: &ExportSource<'_>) -> Result<Exported, CollisionError> {
    let refused = |error: ddon_client::Error| CollisionError(error.to_string());
    let mut builder = Builder::new();
    let mut summary = Summary::default();
    let children = match source.kind {
        Kind::Mesh => {
            let collision = Collision::read(source.bytes, source.layout).map_err(refused)?;
            let parts = collision.parts().map_err(refused)?;
            let materials = match &collision.version {
                CollisionVersion::V2011120600(mesh) => mesh.materials.as_slice(),
                CollisionVersion::Unknown { .. } => &[],
            };
            summary.layer = Layer::of(source.stem);
            summary.parts = parts.len();
            summary.triangles = parts.iter().map(|part| part.triangles.len()).sum();
            summary.vertices = parts.iter().map(|part| part.positions.len()).sum();
            summary.materials = materials.len();
            mesh_nodes(&mut builder, &parts, materials)
        }
        Kind::Object => {
            let collision = ObjCollision::read(source.bytes, source.layout).map_err(refused)?;
            let shapes = collision.shapes().map_err(refused)?;
            summary.shapes = shapes.len();
            shape_nodes(&mut builder, &shapes)
        }
    };
    let root = builder.root.push(Node {
        name: Some(source.stem.to_owned()),
        children: Some(children),
        extras: gltf_builder::extras(&RootExtras {
            layer: summary.layer,
            parts: summary.parts,
            triangles: summary.triangles,
            vertices: summary.vertices,
            shapes: summary.shapes,
        }),
        ..Node::default()
    });
    let scene = builder.root.push(Scene {
        extensions: None,
        extras: None,
        name: None,
        nodes: vec![root],
    });
    builder.root.scene = Some(scene);
    let written = builder
        .write(source.container, source.name)
        .map_err(|why| CollisionError(format!("the glTF document does not write: {why}")))?;
    Ok(Exported {
        document: written.document,
        buffer: written.buffer,
        summary,
    })
}

/// The root node's `extras`.
#[derive(Serialize)]
struct RootExtras {
    #[serde(skip_serializing_if = "Option::is_none")]
    layer: Option<Layer>,
    parts: usize,
    triangles: usize,
    vertices: usize,
    shapes: usize,
}

/// A part's mesh's `extras`.
#[derive(Serialize)]
struct PartExtras {
    part: usize,
    id: u32,
    vertex_index: usize,
    vertex_num: usize,
}

/// A primitive's `extras`: its triangles' places in the part, and their `adjustParam` codes.
#[derive(Serialize)]
struct PrimitiveExtras {
    material_index: u16,
    triangles: Vec<usize>,
    adjust_param: Vec<[u8; 3]>,
}

/// A material's `extras`: its `MaterialInfo`, none for an index past the list.
#[derive(Serialize)]
struct MaterialExtras {
    material_index: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    attribute: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    attr: Option<[u32; 4]>,
}

/// A shape node's `extras`.
#[derive(Serialize)]
struct ShapeExtras {
    node: usize,
    node_id: u16,
    geometry: usize,
    shape: u8,
    radius: f32,
    offset0: [f32; 3],
    offset1: [f32; 3],
    extent: [f32; 3],
    joints: [i16; 2],
}

/// One node per part, each with its mesh.
fn mesh_nodes(
    builder: &mut Builder,
    parts: &[PartMesh],
    materials: &[MaterialInfo],
) -> Vec<Index<Node>> {
    let mut made = BTreeMap::<u16, Index<Material>>::new();
    parts
        .iter()
        .enumerate()
        .map(|(at, part)| {
            let mut by_material = BTreeMap::<u16, Vec<(usize, &PartTriangle)>>::new();
            for (index, triangle) in part.triangles.iter().enumerate() {
                by_material
                    .entry(triangle.material)
                    .or_default()
                    .push((index, triangle));
            }
            let primitives = by_material
                .into_iter()
                .map(|(material, triangles)| {
                    let index = *made
                        .entry(material)
                        .or_insert_with(|| self::material(builder, material, materials));
                    primitive(builder, &triangles, material, index)
                })
                .collect();
            let mesh = builder.root.push(Mesh {
                extensions: None,
                extras: gltf_builder::extras(&PartExtras {
                    part: at,
                    id: part.id,
                    vertex_index: part.vertices.start,
                    vertex_num: part.vertices.len(),
                }),
                name: Some(format!("part_{at}")),
                primitives,
                weights: None,
            });
            builder.root.push(Node {
                mesh: Some(mesh),
                name: Some(format!("part_{at}")),
                ..Node::default()
            })
        })
        .collect()
}

/// An attribute word's low and high halves as floats, which hold every `u16` exactly.
fn halves(word: u32) -> [f32; 2] {
    let [low_0, low_1, high_0, high_1] = word.to_le_bytes();
    [
        f32::from(u16::from_le_bytes([low_0, low_1])),
        f32::from(u16::from_le_bytes([high_0, high_1])),
    ]
}

/// A primitive of `triangles`, each corner a vertex of its own.
fn primitive(
    builder: &mut Builder,
    triangles: &[(usize, &PartTriangle)],
    material: u16,
    index: Index<Material>,
) -> Primitive {
    let positions: Vec<f32> = triangles
        .iter()
        .flat_map(|(_, triangle)| triangle.positions.into_iter().flatten())
        .collect();
    let materials = vec![f32::from(material); triangles.len() * 3];
    let attributes: Vec<f32> = triangles
        .iter()
        .flat_map(|(_, triangle)| [halves(triangle.attribute); 3])
        .flatten()
        .collect();
    let position = builder.accessor(
        &Stored {
            bounds: Some((&positions, 3)),
            ..Stored::floats(&positions, 3)
        },
        Use::Vertices,
    );
    let material_values = builder.accessor(&Stored::floats(&materials, 1), Use::Vertices);
    let attribute_values = builder.accessor(&Stored::floats(&attributes, 2), Use::Vertices);
    let mut accessors = BTreeMap::new();
    accessors.insert(Checked::Valid(Semantic::Positions), position);
    accessors.insert(
        Checked::Valid(Semantic::Extras("MATERIAL".to_owned())),
        material_values,
    );
    accessors.insert(
        Checked::Valid(Semantic::Extras("ATTRIBUTE".to_owned())),
        attribute_values,
    );
    Primitive {
        attributes: accessors,
        extensions: None,
        extras: gltf_builder::extras(&PrimitiveExtras {
            material_index: material,
            triangles: triangles.iter().map(|(at, _)| *at).collect(),
            adjust_param: triangles
                .iter()
                .map(|(_, triangle)| triangle.adjust_param)
                .collect(),
        }),
        indices: None,
        material: Some(index),
        mode: Checked::Valid(Mode::Triangles),
        targets: None,
    }
}

/// The flat-coloured material of collision material `index`, its `MaterialInfo` in `extras`.
fn material(builder: &mut Builder, index: u16, materials: &[MaterialInfo]) -> Index<Material> {
    let info = materials.get(usize::from(index));
    let [red, green, blue] = colour(index);
    builder.root.push(Material {
        name: Some(format!("collision_material_{index}")),
        pbr_metallic_roughness: PbrMetallicRoughness {
            base_color_factor: PbrBaseColorFactor([red, green, blue, 1.0]),
            metallic_factor: StrengthFactor(0.0),
            roughness_factor: StrengthFactor(1.0),
            ..PbrMetallicRoughness::default()
        },
        double_sided: true,
        extras: gltf_builder::extras(&MaterialExtras {
            material_index: index,
            attribute: info.map(|info| info.attribute),
            attr: info.map(|info| info.attr),
        }),
        ..Material::default()
    })
}

/// A colour for material `index`: hues 0.618 of a turn apart, so neighbouring indices differ.
fn colour(index: u16) -> [f32; 3] {
    let hue = (f32::from(index) * 0.618_034).fract() * 6.0;
    let rising = hue.fract();
    let falling = 1.0 - rising;
    // Saturation 0.6 and value 0.9: each channel lies between 0.36 and 0.9.
    let scale = |value: f32| 0.36 + 0.54 * value;
    let [red, green, blue] = match hue {
        h if h < 1.0 => [1.0, rising, 0.0],
        h if h < 2.0 => [falling, 1.0, 0.0],
        h if h < 3.0 => [0.0, 1.0, rising],
        h if h < 4.0 => [0.0, falling, 1.0],
        h if h < 5.0 => [rising, 0.0, 1.0],
        _ => [1.0, 0.0, falling],
    };
    [scale(red), scale(green), scale(blue)]
}

/// One node with no mesh per shape.
fn shape_nodes(builder: &mut Builder, shapes: &[Shape]) -> Vec<Index<Node>> {
    shapes
        .iter()
        .map(|shape| {
            builder.root.push(Node {
                name: Some(format!("node_{}_geometry_{}", shape.node, shape.geometry)),
                extras: gltf_builder::extras(&ShapeExtras {
                    node: shape.node,
                    node_id: shape.node_id,
                    geometry: shape.geometry,
                    shape: shape.kind,
                    radius: shape.radius,
                    offset0: shape.offsets[0],
                    offset1: shape.offsets[1],
                    extent: shape.extent,
                    joints: shape.joints,
                }),
                ..Node::default()
            })
        })
        .collect()
}

pub(crate) fn run(command: &CollisionCommand, out: &mut impl Write) -> Result<(), Failure> {
    match command {
        CollisionCommand::Export(args) => run_export(args, out),
    }
}

fn run_export(args: &ExportArgs, out: &mut impl Write) -> Result<(), Failure> {
    let kind = Kind::of(&args.file).ok_or_else(|| {
        Failure::Refused(format!(
            "{}: not an .sbc or a .col file",
            args.file.display()
        ))
    })?;
    let bytes = crate::motion::read(&args.file)?;
    let container = if inputs::has_extension(&args.out, "glb") {
        Container::Glb
    } else {
        Container::Gltf
    };
    let stem = crate::motion::stem(&args.file);
    let name = crate::motion::stem(&args.out);
    let exported = export(&ExportSource {
        bytes: &bytes,
        kind,
        layout: args.layout,
        stem: &stem,
        container,
        name: &name,
    })
    .map_err(|error| Failure::Refused(format!("{}: {}", args.file.display(), error.0)))?;
    let folder = args.out.parent().unwrap_or_else(|| Path::new(""));
    let mut written = vec![(args.out.clone(), exported.document.as_slice())];
    if let Some(buffer) = &exported.buffer {
        written.push((folder.join(format!("{name}.bin")), buffer.as_slice()));
    }
    for (path, bytes) in written {
        inputs::write(&path, bytes).map_err(Failure::Output)?;
        writeln!(out, "wrote\t{}", path.display())?;
    }
    let summary = &exported.summary;
    match kind {
        Kind::Mesh => writeln!(
            out,
            "collision\t{stem}\tparts {}\ttriangles {}\tvertices {}\tmaterials {}{}",
            summary.parts,
            summary.triangles,
            summary.vertices,
            summary.materials,
            match summary.layer {
                Some(Layer::Scroll) => "\tscroll collision",
                Some(Layer::Effect) => "\teffect collision",
                None => "",
            }
        )?,
        Kind::Object => writeln!(out, "collision\t{stem}\tshapes {}", summary.shapes)?,
    }
    Ok(())
}
