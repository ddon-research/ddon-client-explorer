//! What the 3D tab shows of a record: a model (rModel) exported to glTF in memory with its
//! materials and textures found through the client's routes, or a collision mesh (rCollision)
//! with each part in a colour of its own, built into the scene a renderer draws; and the orbit
//! camera it is seen through.

use crate::content::{Records, Selected};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::index::SourceName;
use ddon_client::model::ModelFile;
use ddon_client::shader::Shader;
use ddon_export::collision;
use ddon_export::model::resolved::{self, Dependencies, Lookups};
use ddon_export::model::{Applied, Container};
use ddon_render::glam::{Vec3, Vec4};
use ddon_render::{Alpha, Bounds, Camera, Image, Input, Material, Scene};
use std::fmt::Write as _;
use std::sync::Arc;

/// The classes the 3D tab shows.
pub const CLASSES: [&str; 2] = ["rModel", "rCollision"];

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
    /// Its primitives, triangles, materials and images, or its parts.
    pub summary: String,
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
        _ => return None,
    };
    let bytes = match &selected.bytes {
        Ok(bytes) => bytes.as_slice(),
        Err(why) => return Some(Err(why.clone())),
    };
    let name = stem(selected);
    let built = match kind {
        Kind::Model => model(bytes, selected, records),
        Kind::Collision => collision(bytes, &name),
    };
    Some(built.and_then(|built| mesh(kind, built)))
}

/// Where the selected record's mesh stands.
#[derive(Debug, Clone, Default)]
pub enum Asked {
    /// The 3D tab has not asked for it.
    #[default]
    No,
    /// A worker builds it.
    Building,
    /// Built: `None` for a class the tab does not show, else the mesh or why it is refused.
    Built(Option<Result<Arc<Mesh>, String>>),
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
        summary,
    })
}

/// A model exported to glTF in memory: its material file and textures found through the
/// client's routes, its own archive first; its vertices read through the client's effect file.
fn model(bytes: &[u8], selected: &Selected, records: &Records) -> Result<Built, String> {
    let model = match ModelFile::read(bytes, Layout::Pc) {
        Ok(ModelFile::V210(model)) => model,
        Ok(ModelFile::Unknown { version, .. }) => {
            return Err(format!("model version {version} has no layout here"));
        }
        Err(error) => return Err(error.to_string()),
    };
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
    let effect = shader
        .effect()
        .ok_or_else(|| format!("{EFFECT_FILE}: an effect file version with no layout here"))?;
    let mut resolver = records.resolver();
    if let Some(archives) = &mut resolver.archives {
        archives.own = Some(&selected.archive);
    }
    let lookups = Lookups {
        resolver: &resolver,
        path: &selected.entry.path,
        layout: Layout::Pc,
        effect,
    };
    let applied = Applied {
        colors: None,
        edit: None,
        set: &[],
    };
    let name = stem(selected);
    let exported = resolved::export(
        &lookups,
        &model,
        &applied,
        Container::Glb,
        &name,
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
    let scene = read(&exported.document, &file)?;
    Ok(Built { scene, parts: None })
}

/// A collision mesh exported to glTF in memory, each part given a colour of its own.
fn collision(bytes: &[u8], name: &str) -> Result<Built, String> {
    let exported = collision::export(&collision::ExportSource {
        bytes,
        kind: collision::Kind::Mesh,
        layout: Layout::Pc,
        stem: name,
        container: collision::Container::Glb,
        name,
    })
    .map_err(|error| error.0)?;
    let none = |uri: &str| Err(format!("{uri}: a collision names no file"));
    let mut scene = read(&exported.document, &none)?;
    colour_parts(&mut scene);
    Ok(Built {
        scene,
        parts: Some(exported.summary.parts),
    })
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

/// The camera the 3D tab looks through: it orbits a target at a distance, turned by a yaw
/// about the vertical and a pitch above the horizontal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Orbit {
    /// The point looked at.
    pub target: Vec3,
    /// The turn about the vertical axis, in radians; 0 looks from +Z.
    pub yaw: f32,
    /// The angle above the horizontal, in radians, kept short of straight up or down.
    pub pitch: f32,
    /// The distance from the target.
    pub distance: f32,
    /// The radius of the sphere framed, which bounds the zoom and the depth range.
    pub radius: f32,
}

impl Orbit {
    /// The steepest pitch, short of straight up or down where the view turns over.
    pub const MAX_PITCH: f32 = 1.55;
    /// The radians a drag of one point turns the camera.
    pub const TURN: f32 = 0.01;
    /// The closest and farthest zoom, in framed radii.
    pub const ZOOM: (f32, f32) = (0.05, 50.0);

    /// The orbit that frames `bounds` from the direction a fitted camera looks from, in a
    /// square view.
    pub fn framing(bounds: Bounds) -> Self {
        let fitted = Camera::fit(bounds, 1.0);
        let offset = fitted.eye - fitted.target;
        let distance = offset.length();
        Self {
            target: fitted.target,
            yaw: offset.x.atan2(offset.z),
            pitch: (offset.y / distance).asin(),
            distance,
            radius: bounds.radius().max(1.0e-3),
        }
    }

    /// Turns the camera by a drag of `dx` and `dy` points: right turns it left about the
    /// target, down raises it.
    pub fn rotate(&mut self, dx: f32, dy: f32) {
        self.yaw -= dx * Self::TURN;
        self.pitch = (self.pitch + dy * Self::TURN).clamp(-Self::MAX_PITCH, Self::MAX_PITCH);
    }

    /// Moves the camera `factor` times as far from the target, within [`Self::ZOOM`].
    pub fn zoom(&mut self, factor: f32) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let (near, far) = Self::ZOOM;
        self.distance = (self.distance * factor).clamp(self.radius * near, self.radius * far);
    }

    /// Where the camera is.
    pub fn eye(&self) -> Vec3 {
        let (yaw_sin, yaw_cos) = self.yaw.sin_cos();
        let (pitch_sin, pitch_cos) = self.pitch.sin_cos();
        self.target + Vec3::new(yaw_sin * pitch_cos, pitch_sin, yaw_cos * pitch_cos) * self.distance
    }

    /// The camera in a view of `aspect` (width over height), its depth range holding the
    /// framed sphere.
    pub fn camera(&self, aspect: f32) -> Camera {
        let aspect = if aspect.is_finite() && aspect > 0.0 {
            aspect
        } else {
            1.0
        };
        let reach = self.radius * 1.05;
        Camera {
            eye: self.eye(),
            target: self.target,
            up: Vec3::Y,
            fov_y: Camera::FOV_Y,
            aspect,
            near: (self.distance - reach).max(self.distance * 1.0e-3),
            far: self.distance + reach,
        }
    }

    /// Where `point` lands in the view, in clip space divided out: x and y from -1 to 1
    /// across the view, depth from 0 to 1; `None` behind the camera.
    pub fn project(&self, aspect: f32, point: Vec3) -> Option<Vec3> {
        let clip: Vec4 = self.camera(aspect).view_projection() * point.extend(1.0);
        (clip.w > 0.0).then(|| clip.truncate() / clip.w)
    }
}
