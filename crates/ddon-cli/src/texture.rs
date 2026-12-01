//! `texture <in…> --to dds|png [--mip 0] --out <dir>`: rTexture files as DDS, or as PNG with
//! the channel transform MT's own formats need. An input folder is walked for its `.tex`
//! files, which keep their relative paths under `<out>`; two inputs whose outputs would be the
//! same file are both refused.
//!
//! `texture <dds | png…> --from dds|png --like <tex> --out <tex>`: the texture `--like` names
//! with its pixels from a DDS file, or from one PNG per array layer.

pub(crate) mod format;
mod import;

use crate::Failure;
use crate::inputs::{self, Converted, Job, Naming, Summary, has_extension, with_suffix};
use clap::{Args, ValueEnum};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::texture::{Image, Texture};
use format::Pixels;
pub use format::{ConvertError, Extent};
use rayon::prelude::*;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// The file `texture` writes, or with `--from` reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Target {
    /// The pixels as stored, behind a DXGI DDS header.
    Dds,
    /// One mip level decoded to RGBA, one image per array layer.
    Png,
}

/// The arguments of `texture`.
#[derive(Args, Debug)]
pub(crate) struct TextureArgs {
    /// `.tex` files, or folders to walk for them; with `--from`, the DDS file, or the PNG of
    /// each array layer in layer order.
    #[arg(required = true)]
    inputs: Vec<PathBuf>,
    /// The output's format.
    #[arg(long, required_unless_present = "from", conflicts_with = "from")]
    to: Option<Target>,
    /// Write a texture from the inputs, which are in this format, instead.
    #[arg(long, requires = "like")]
    from: Option<Target>,
    /// The texture whose format, header fields, SH factors and version the written one keeps.
    #[arg(long, requires = "from")]
    like: Option<PathBuf>,
    /// The mip level a PNG shows (a DDS keeps every level).
    #[arg(long, default_value_t = 0)]
    mip: u32,
    /// Where the files go: `<name>.dds`, `<name>.png`, or `<name>.<layer>.png` for each layer
    /// of a cube map or array; a folder's files keep their path under it. With `--from`, the
    /// `.tex` file to write.
    #[arg(long)]
    out: PathBuf,
    /// The layout the files are in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
}

/// `texture`'s files: `.tex` under a folder, each output named without its extension.
const NAMING: Naming = Naming {
    wanted: |path| has_extension(path, Texture::EXTENSION),
    output: |relative| relative.with_extension(""),
};

/// What [`import`] reads a texture's pixels from.
#[derive(Debug, Clone, Copy)]
pub enum Picture<'a> {
    /// A DDS file, its levels the blocks as stored.
    Dds(&'a [u8]),
    /// One PNG file per array layer, in layer order, as `texture --to png` writes them.
    Png(&'a [Vec<u8>]),
}

/// How the pixels of an imported texture relate to its picture's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fidelity {
    /// The picture's blocks, byte for byte.
    Stored,
    /// Encoded from the picture's colours: close to them, not byte for byte.
    Encoded,
    /// Encoded from the picture's colours through the inverse of a channel transform that is
    /// inferred, not cited: close to them, not byte for byte.
    Inferred,
}

impl std::fmt::Display for Fidelity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Stored => "stored: the DDS's blocks byte for byte",
            Self::Encoded => "encoded: lossy, not byte for byte",
            Self::Inferred => {
                "encoded through an inferred channel transform's inverse: lossy, not byte for byte"
            }
        })
    }
}

/// A texture [`import`] built.
#[derive(Debug, Clone, PartialEq)]
pub struct Imported {
    pub texture: Texture,
    /// Its format's name, without `FORMAT_`.
    pub format: &'static str,
    pub fidelity: Fidelity,
}

/// `like` with its pixels from `picture`: a DDS's levels as they are, with its size and level
/// count; PNG images encoded to `like`'s format, size and levels. Every other header field,
/// the SH factors and the version are `like`'s.
pub fn import(
    picture: Picture<'_>,
    like: &Texture,
    layout: Layout,
) -> Result<Imported, ConvertError> {
    let like_image = image_of(like)?;
    let format = format::MtFormat::of_header(&like_image.header, layout)?;
    let (image, fidelity) = match picture {
        Picture::Dds(dds) => (import::from_dds(dds, like_image, layout)?, Fidelity::Stored),
        Picture::Png(pngs) => (
            import::from_png(pngs, like_image, layout)?,
            if format.transform == format::Transform::None {
                Fidelity::Encoded
            } else {
                Fidelity::Inferred
            },
        ),
    };
    let texture = if matches!(like, Texture::Va09d(_)) {
        Texture::Va09d(image)
    } else {
        Texture::V209d(image)
    };
    Ok(Imported {
        texture,
        format: format.name,
        fidelity,
    })
}

/// The texture's pixels as a DDS file, every level as stored.
pub fn to_dds(texture: &Texture, layout: Layout) -> Result<Vec<u8>, ConvertError> {
    Pixels::of(image_of(texture)?, layout)?.dds()
}

/// Mip `mip` of each array layer as a PNG file, through its format's channel transform.
pub fn to_png(texture: &Texture, layout: Layout, mip: u32) -> Result<Vec<Vec<u8>>, ConvertError> {
    Pixels::of(image_of(texture)?, layout)?
        .images(mip)?
        .iter()
        .map(|image| encode_png(image).map_err(ConvertError::Codec))
        .collect()
}

/// The image of a version with a layout.
fn image_of(texture: &Texture) -> Result<&Image, ConvertError> {
    match texture {
        Texture::V209d(image) | Texture::Va09d(image) => Ok(image),
        Texture::Unknown { version, .. } => Err(ConvertError::Version(*version)),
    }
}

pub(crate) fn run(args: &TextureArgs, out: &mut impl Write) -> Result<(), Failure> {
    if let (Some(from), Some(like)) = (args.from, &args.like) {
        return run_import(args, from, like, out);
    }
    let plan = inputs::plan(&args.inputs, &args.out, &NAMING).map_err(Failure::Input)?;
    let results: Vec<(PathBuf, Converted)> = plan
        .jobs
        .par_iter()
        .map(|job| (job.input.clone(), convert(job, args)))
        .collect();
    Summary::of(plan.refused, results).print("format", "converted", out)
}

/// `--from`: one texture written from the inputs; then `pixels\t<fidelity>`, its format and
/// `imported\t1`, or the finding.
fn run_import(
    args: &TextureArgs,
    from: Target,
    like: &Path,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let input = args.inputs.first().cloned().unwrap_or_default();
    let result = imported(args, from, like);
    if let Ok(imported) = &result {
        writeln!(out, "pixels\t{}", imported.fidelity)?;
    }
    let result = result.map(|imported| imported.format);
    Summary::of(Vec::new(), vec![(input, result)]).print("format", "imported", out)
}

fn imported(args: &TextureArgs, from: Target, like: &Path) -> Result<Imported, String> {
    let read = |path: &Path| {
        std::fs::read(path).map_err(|error| format!("{}: not read: {error}", path.display()))
    };
    let like = Texture::read(&read(like)?, args.layout).map_err(|error| error.to_string())?;
    let pictures = args
        .inputs
        .iter()
        .map(|path| read(path))
        .collect::<Result<Vec<_>, _>>()?;
    let picture = match (from, pictures.as_slice()) {
        (Target::Dds, [dds]) => Picture::Dds(dds),
        (Target::Dds, _) => {
            return Err(format!(
                "--from dds takes one DDS file, not {}",
                pictures.len()
            ));
        }
        (Target::Png, pngs) => Picture::Png(pngs),
    };
    let imported = import(picture, &like, args.layout).map_err(|error| error.to_string())?;
    let bytes = imported
        .texture
        .write(args.layout)
        .map_err(|error| error.to_string())?;
    inputs::write(&args.out, &bytes).map_err(|error| format!("{}: {error}", args.out.display()))?;
    Ok(imported)
}

fn convert(job: &Job, args: &TextureArgs) -> Converted {
    let bytes = std::fs::read(&job.input).map_err(|error| format!("not read: {error}"))?;
    let texture = Texture::read(&bytes, args.layout).map_err(|error| error.to_string())?;
    let image = image_of(&texture).map_err(|error| error.to_string())?;
    let pixels = Pixels::of(image, args.layout).map_err(|error| error.to_string())?;
    let files = match args.to {
        Some(Target::Png) => png_files(&job.output, &pixels, args.mip),
        _ => vec![(
            with_suffix(&job.output, "dds"),
            pixels.dds().map_err(|error| error.to_string()),
        )],
    };
    for (path, bytes) in files {
        let bytes = bytes?;
        inputs::write(&path, &bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    }
    Ok(pixels.format.name)
}

/// The PNG of mip `mip`: `<output>.png` for one layer, `<output>.<layer>.png` for each of more.
fn png_files(output: &Path, pixels: &Pixels, mip: u32) -> Vec<(PathBuf, Result<Vec<u8>, String>)> {
    let images = match pixels.images(mip) {
        Ok(images) => images,
        Err(error) => return vec![(with_suffix(output, "png"), Err(error.to_string()))],
    };
    let several = images.len() > 1;
    images
        .into_iter()
        .enumerate()
        .map(|(layer, image)| {
            let suffix = if several {
                format!("{layer}.png")
            } else {
                "png".to_owned()
            };
            (with_suffix(output, &suffix), encode_png(&image))
        })
        .collect()
}

pub(crate) fn encode_png(image: &image::RgbaImage) -> Result<Vec<u8>, String> {
    let mut bytes = io::Cursor::new(Vec::new());
    image
        .write_to(&mut bytes, image::ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    Ok(bytes.into_inner())
}
