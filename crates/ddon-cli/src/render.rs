//! `render <.mod|.gltf|.glb> --out <.png> [--size N] [--effect <.mfx>] [--client [<dir>]]
//! [--arc <archive>]`: a model drawn into a PNG image, through a camera fitted to its bounds
//! under a fixed key light. A `.mod` file is exported to glTF in memory the way `model export`
//! exports it, with the same lookups; a `.gltf` or `.glb` document is drawn as it is, its
//! buffers and images read beside it.

use crate::model::{self, Container, ExportArgs, Exported};
use crate::{Failure, inputs};
use clap::Args;
use ddon_client::Layout;
use ddon_render::{Image, Input, Scene, View};
use std::io::Write;
use std::path::{Path, PathBuf};

/// The arguments of `render`.
#[derive(Args, Debug)]
pub(crate) struct RenderArgs {
    /// The `.mod` file, or a `.gltf` or `.glb` document.
    input: PathBuf,
    /// The PNG file to write.
    #[arg(short = 'o', long)]
    out: PathBuf,
    /// The image's width and height, in pixels.
    #[arg(long, default_value_t = 512)]
    size: u32,
    /// The layout a `.mod` file is in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
    /// The effect file a `.mod` file's vertices are read through; without it, the client
    /// folder's.
    #[arg(long)]
    effect: Option<PathBuf>,
    #[command(flatten)]
    client: crate::ClientFlag,
    /// A `.mod` file's own archive, relative to the client's `rom` folder.
    #[arg(long, requires = "client")]
    arc: Option<PathBuf>,
}

pub(crate) fn run(
    args: &RenderArgs,
    context: &crate::Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let scene = if inputs::has_extension(&args.input, "mod") {
        let export = ExportArgs::of_model(
            args.input.clone(),
            args.layout,
            args.effect.clone(),
            args.client.clone(),
            args.arc.clone(),
        );
        let name = args
            .input
            .file_stem()
            .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
        let exported = model::exported(
            &export,
            context,
            Container::Glb,
            &name,
            model::resolved::Dependencies::Direct,
        )?;
        exported_scene(&exported)?
    } else {
        document_scene(&args.input)?
    };
    if scene.draws.is_empty() {
        return Err(Failure::Refused(format!(
            "{}: nothing to draw{}",
            args.input.display(),
            notes_suffix(&scene)
        )));
    }
    let renderer = (context.renderer)().map_err(|why| Failure::Refused(why.to_string()))?;
    let image = renderer
        .draw(&scene, &View::square(args.size))
        .map_err(|error| Failure::Refused(error.to_string()))?;
    let png = crate::texture::encode_png(&rgba(image)?)
        .map_err(|error| Failure::Refused(error.to_string()))?;
    inputs::write(&args.out, &png).map_err(Failure::Output)?;
    writeln!(out, "wrote\t{}", args.out.display())?;
    writeln!(out, "adapter\t{}", renderer.adapter())?;
    let triangles: usize = scene.draws.iter().map(|draw| draw.indices.len() / 3).sum();
    writeln!(
        out,
        "drawn\t{} primitives, {triangles} triangles, {} materials, {} images",
        scene.draws.len(),
        scene.materials.len(),
        scene.images.len()
    )?;
    for note in &scene.notes {
        writeln!(out, "note\t{note}")?;
    }
    Ok(())
}

fn notes_suffix(scene: &Scene) -> String {
    if scene.notes.is_empty() {
        String::new()
    } else {
        format!(" ({})", scene.notes.join("; "))
    }
}

/// The scene of a model exported in memory: its images by the names its document gives them.
fn exported_scene(exported: &Exported) -> Result<Scene, Failure> {
    let file = |uri: &str| {
        exported
            .images
            .iter()
            .find(|(name, _)| name == uri)
            .map(|(_, bytes)| bytes.clone())
            .ok_or_else(|| ddon_render::SceneError::Resource {
                uri: uri.to_owned(),
                reason: "the export wrote no such image".to_owned(),
            })
    };
    scene(&exported.document, &file)
}

/// The scene of the document at `path`: its buffers and images the files beside it.
fn document_scene(path: &Path) -> Result<Scene, Failure> {
    let document = std::fs::read(path)
        .map_err(|error| Failure::Refused(format!("{}: {error}", path.display())))?;
    let folder = path.parent().unwrap_or_else(|| Path::new(""));
    let file = |uri: &str| {
        if uri.starts_with("data:") {
            return Err(ddon_render::SceneError::Resource {
                uri: uri.to_owned(),
                reason: "a data URI, which is not read here".to_owned(),
            });
        }
        crate::motion::buffer_under(folder, uri).map_err(|error| {
            ddon_render::SceneError::Resource {
                uri: uri.to_owned(),
                reason: error.to_string(),
            }
        })
    };
    scene(&document, &file).map_err(|failure| match failure {
        Failure::Refused(why) => Failure::Refused(format!("{}: {why}", path.display())),
        other => other,
    })
}

fn scene(
    document: &[u8],
    file: &dyn Fn(&str) -> Result<Vec<u8>, ddon_render::SceneError>,
) -> Result<Scene, Failure> {
    Scene::read(&Input {
        document,
        file,
        decode: &decode,
    })
    .map_err(|error| Failure::Refused(error.to_string()))
}

/// An encoded image as RGBA.
fn decode(bytes: &[u8]) -> Result<Image, ddon_render::SceneError> {
    let decoded = image::load_from_memory(bytes)
        .map_err(|error| ddon_render::SceneError::ImageDecode(error.to_string()))?
        .to_rgba8();
    Ok(Image {
        width: decoded.width(),
        height: decoded.height(),
        pixels: decoded.into_raw(),
    })
}

fn rgba(image: Image) -> Result<image::RgbaImage, Failure> {
    image::RgbaImage::from_raw(image.width, image.height, image.pixels)
        .ok_or_else(|| Failure::Refused("the drawn image's pixels do not fill it".to_owned()))
}
