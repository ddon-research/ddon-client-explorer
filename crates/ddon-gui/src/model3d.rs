//! What the 3D tab shows of a record: a model (rModel) exported to glTF in memory with its
//! materials and textures found through the client's routes, or a collision mesh (rCollision)
//! with each part in a colour of its own, built into the scene a renderer draws; and the orbit
//! camera it is seen through.

use crate::content::{Records, Selected};
pub use crate::orbit::{Framing, Orbit};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::index::SourceName;
use ddon_client::model::ModelFile;
use ddon_client::shader::{Effect, Shader};
use ddon_export::collision;
use ddon_export::model::resolved::{self, Dependencies, Lookups};
use ddon_export::model::{Applied, Container};
use ddon_render::{Alpha, Bounds, Image, Input, Material, Scene};
use std::fmt::Write as _;

/// The classes the 3D tab shows.
pub const CLASSES: [&str; 6] = [
    "rModel",
    "rCollision",
    "rObjCollision",
    "rNavigationMesh",
    "rMotionList",
    "rCameraList",
];

/// The effect file whose input layouts a model's vertices are in, under the native folder.
pub const EFFECT_FILE: &str = "usershader/DDOShaderPackage.mfx";

/// Whether the 3D tab shows records of `class`.
pub fn shows(class: &str) -> bool {
    CLASSES.contains(&class)
}

/// What a mesh was built from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A model, drawn with its materials and textures.
    Model,
    /// A collision mesh, each part in a colour of its own.
    Collision,
    /// An object collision's capsules, spheres, and boxes.
    ObjCollision,
    /// A navigation mesh's walkable polygons.
    Navigation,
    /// A motion list's animated skeleton preview.
    Motion,
    /// A camera list's cuts and animated frustum preview.
    Camera,
    /// A stage's files, each drawn at its places ([`crate::stage_scene`]).
    Stage,
}

/// A record's scene, ready to draw: what it was built from, the scene, its bounds, a line
/// that sums it up, and what was left out.
#[derive(Debug, Clone)]
pub struct Mesh {
    /// What it was built from.
    pub kind: Kind,
    /// The triangles, materials and images drawn.
    pub scene: Scene,
    /// The box holding every vertex.
    pub bounds: Bounds,
    /// The box Frame all fits to the view: every vertex, or a stage's ground.
    pub framed: Bounds,
    /// Its primitives, triangles, materials and images, or its parts.
    pub summary: String,
}

impl Mesh {
    /// What Frame all fits: the framed box, within every vertex.
    pub const fn framing(&self) -> Framing {
        Framing {
            framed: self.framed,
            whole: self.bounds,
        }
    }
}

/// The selected record's mesh for the 3D tab; `None` for a class the tab does not show.
///
/// # Errors
///
/// The library's refusal, or a mesh with nothing to draw, each with its reason.
pub fn of(selected: &Selected, records: &Records) -> Option<Result<Mesh, String>> {
    let class = selected.entry.class;
    let kind = match class {
        "rModel" => Kind::Model,
        "rCollision" => Kind::Collision,
        "rObjCollision" => Kind::ObjCollision,
        "rNavigationMesh" => Kind::Navigation,
        "rMotionList" => Kind::Motion,
        "rCameraList" => Kind::Camera,
        _ => return None,
    };
    let bytes = match &selected.bytes {
        Ok(bytes) => bytes.as_slice(),
        Err(why) => return Some(Err(why.clone())),
    };
    let name = stem(selected);
    let built = match kind {
        Kind::Model => effect(records).and_then(|effect| {
            let file = Located {
                path: &selected.entry.path,
                archive: &selected.archive,
            };
            model_scene(bytes, file, records, &effect).map(|scene| Built { scene, parts: None })
        }),
        Kind::Collision | Kind::Stage => {
            collision_scene(bytes, &name, collision::Kind::Mesh).map(|(scene, parts)| Built {
                scene,
                parts: Some(parts),
            })
        }
        Kind::ObjCollision => {
            crate::handlers::geom3d::obj_collision_scene(bytes).map(|(scene, shapes)| Built {
                scene,
                parts: Some(shapes),
            })
        }
        Kind::Navigation => {
            crate::handlers::geom3d::navigation_scene(bytes).map(|(scene, nodes)| Built {
                scene,
                parts: Some(nodes),
            })
        }
        Kind::Motion => {
            crate::handlers::geom3d::motion_preview_scene(bytes).map(|(scene, clips)| Built {
                scene,
                parts: Some(clips),
            })
        }
        Kind::Camera => {
            crate::handlers::geom3d::camera_preview_scene(bytes).map(|(scene, cuts)| Built {
                scene,
                parts: Some(cuts),
            })
        }
    };
    Some(built.and_then(|built| mesh(kind, built)))
}

/// Where a model is: its path, and the archive that holds it, looked in first for its files.
#[derive(Debug, Clone, Copy)]
pub struct Located<'a> {
    /// The model's path, `\` between folders, without the extension.
    pub path: &'a str,
    /// The archive that holds it.
    pub archive: &'a str,
}

/// The record's file name without its extension, which names a collision's layer.
fn stem(selected: &Selected) -> String {
    let path = &selected.entry.path;
    path.rsplit('\\').next().unwrap_or(path).to_owned()
}

/// A scene and what its export counted beside it.
struct Built {
    scene: Scene,
    /// The collision's parts; `None` for a model.
    parts: Option<usize>,
}

fn mesh(kind: Kind, built: Built) -> Result<Mesh, String> {
    let scene = built.scene;
    let notes = || {
        if scene.notes.is_empty() {
            String::new()
        } else {
            format!(" ({})", scene.notes.join("; "))
        }
    };
    let (false, Some(bounds)) = (scene.draws.is_empty(), scene.bounds()) else {
        return Err(format!("nothing to draw{}", notes()));
    };
    let triangles: usize = scene.draws.iter().map(|draw| draw.indices.len() / 3).sum();
    let mut summary = match built.parts {
        Some(parts) => format!("{parts} parts, {triangles} triangles"),
        None => format!(
            "{} primitives, {triangles} triangles, {} materials, {} images",
            scene.draws.len(),
            scene.materials.len(),
            scene.images.len()
        ),
    };
    if !scene.notes.is_empty() {
        let _ = write!(summary, "; {} left out", scene.notes.len());
    }
    Ok(Mesh {
        kind,
        scene,
        bounds,
        framed: bounds,
        summary,
    })
}

/// The client's effect file, whose input layouts a model's vertices are in.
///
/// # Errors
///
/// The client holds no effect file, or it does not read.
pub fn effect(records: &Records) -> Result<Effect, String> {
    let effect_bytes = records
        .file(EFFECT_FILE)
        .or_else(|| {
            records
                .source
                .read(&SourceName::Loose(EFFECT_FILE.to_owned()))
                .ok()
        })
        .ok_or_else(|| format!("no effect file: the client holds no {EFFECT_FILE}"))?;
    let shader = Shader::read(&effect_bytes, Layout::Pc)
        .map_err(|error| format!("{EFFECT_FILE}: {error}"))?;
    shader
        .effect()
        .cloned()
        .ok_or_else(|| format!("{EFFECT_FILE}: an effect file version with no layout here"))
}

/// The model (rModel) `bytes` at `file` exported to glTF in memory and read as a scene: its
/// material file and textures found through the client's routes, its own archive first; its
/// vertices read through `effect`.
///
/// # Errors
///
/// The model does not read, or its export or the scene refuses it.
pub fn model_scene(
    bytes: &[u8],
    file: Located<'_>,
    records: &Records,
    effect: &Effect,
) -> Result<Scene, String> {
    let model = match ModelFile::read(bytes, Layout::Pc) {
        Ok(ModelFile::V210(model)) => model,
        Ok(ModelFile::Unknown { version, .. }) => {
            return Err(format!("model version {version} has no layout here"));
        }
        Err(error) => return Err(error.to_string()),
    };
    let mut resolver = records.resolver();
    if let Some(archives) = &mut resolver.archives {
        archives.own = Some(file.archive);
    }
    let lookups = Lookups {
        resolver: &resolver,
        path: file.path,
        layout: Layout::Pc,
        effect,
    };
    let applied = Applied {
        colors: None,
        edit: None,
        set: &[],
    };
    let name = file.path.rsplit('\\').next().unwrap_or(file.path);
    let exported = resolved::export(
        &lookups,
        &model,
        &applied,
        Container::Glb,
        name,
        Dependencies::Direct,
    )
    .map_err(|error| error.0)?;
    let file = |uri: &str| {
        exported
            .images
            .iter()
            .find(|(name, _)| name == uri)
            .map(|(_, bytes)| bytes.clone())
            .ok_or_else(|| format!("{uri}: the export wrote no such image"))
    };
    read(&exported.document, &file)
}

/// The collision file `bytes`, of `kind`, exported to glTF in memory as the layer `name` and
/// read as a scene, each part given a colour of its own; and its parts.
///
/// # Errors
///
/// The export or the scene refuses it.
pub fn collision_scene(
    bytes: &[u8],
    name: &str,
    kind: collision::Kind,
) -> Result<(Scene, usize), String> {
    let exported = collision::export(&collision::ExportSource {
        bytes,
        kind,
        layout: Layout::Pc,
        stem: name,
        container: collision::Container::Glb,
        name,
    })
    .map_err(|error| error.0)?;
    let none = |uri: &str| Err(format!("{uri}: a collision names no file"));
    let mut scene = read(&exported.document, &none)?;
    colour_parts(&mut scene);
    Ok((scene, exported.summary.parts))
}

fn read(document: &[u8], file: &dyn Fn(&str) -> Result<Vec<u8>, String>) -> Result<Scene, String> {
    Scene::read(&Input {
        document,
        file,
        decode: &decode,
    })
    .map_err(|error| error.to_string())
}

/// A PNG image as RGBA.
fn decode(bytes: &[u8]) -> Result<Image, String> {
    let decoded = ddon_export::texture::decode_png(bytes).map_err(|error| error.to_string())?;
    Ok(Image {
        width: decoded.width(),
        height: decoded.height(),
        pixels: decoded.into_raw(),
    })
}

/// Each part (a mesh of the document) drawn in a flat colour of its own, both faces.
fn colour_parts(scene: &mut Scene) {
    let mut parts: Vec<usize> = scene.draws.iter().map(|draw| draw.mesh).collect();
    parts.sort_unstable();
    parts.dedup();
    scene.materials = parts
        .iter()
        .map(|&part| Material {
            name: Some(format!("part {part}")),
            base_color: part_colour(part),
            texture: None,
            alpha: Alpha::Opaque,
            double_sided: true,
            ..Material::default()
        })
        .collect();
    for draw in &mut scene.draws {
        draw.material = parts.binary_search(&draw.mesh).unwrap_or(0);
    }
}

/// The colour of part `part`: hues 0.618 of a turn apart, so neighbouring parts differ.
pub fn part_colour(part: usize) -> [f32; 4] {
    #[expect(
        clippy::cast_precision_loss,
        reason = "only the hue's fraction is kept, so a large index losing precision is harmless"
    )]
    let hue = (part as f32 * 0.618_034).fract() * 6.0;
    let rise = hue.fract();
    let (high, low) = (0.9, 0.25);
    let up = low + (high - low) * rise;
    let down = high - (high - low) * rise;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the hue is from 0 to 6, its sector a whole number from 0 to 5"
    )]
    let sector = hue as u8;
    let [r, g, b] = match sector {
        0 => [high, up, low],
        1 => [down, high, low],
        2 => [low, high, up],
        3 => [low, down, high],
        4 => [up, low, high],
        _ => [high, low, down],
    };
    [r, g, b, 1.0]
}
