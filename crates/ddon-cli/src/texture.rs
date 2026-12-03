//! `texture <in…> --to dds|png [--mip 0] --out <dir>`: rTexture files as DDS, or as PNG with
//! the channel transform MT's own formats need. An input folder is walked for its `.tex`
//! files, which keep their relative paths under `<out>`; two inputs whose outputs would be the
//! same file are both refused.
//!
//! `texture <dds | png…> --from dds|png --like <tex> --out <tex>`: the texture `--like` names
//! with its pixels from a DDS file, or from one PNG per array layer.
//!
//! `--to png` records each PNG's pixel hash beside it (`<png>.json`, [`PixelHash`]);
//! `--from png` keeps the `--like` texture's bytes when every PNG decodes to its recorded hash
//! and to the pixels the texture shows. `--coverage alpha` moves a `BCX_YCCA` font page's
//! coverage from luma to alpha over white, and back.

mod distance;
pub(crate) mod format;
mod import;
mod recorded;

use crate::Failure;
use crate::inputs::{self, Converted, Job, Naming, Summary, has_extension, with_suffix};
use clap::{Args, ValueEnum};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::texture::{Image, Texture};
pub(crate) use distance::{Distance, distance};
use format::Pixels;
pub use format::{ConvertError, Coverage, Extent};
use image::RgbaImage;
use rayon::prelude::*;
pub use recorded::PixelHash;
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
    /// Where a PNG holds a font page's coverage: in its colours, or in alpha over white (a
    /// `BCX_YCCA` format only).
    #[arg(long, value_enum, default_value_t = Coverage::Colour)]
    coverage: Coverage,
    /// Where the files go: `<name>.dds`, `<name>.png`, or `<name>.<layer>.png` for each layer
    /// of a cube map or array, each PNG with its pixel hash in `<png>.json`; a folder's files
    /// keep their path under it. With `--from`, the `.tex` file to write.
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
    /// One PNG file per array layer, as `texture --to png` writes them.
    Png(Pngs<'a>),
}

/// The PNG files of a texture's array layers.
#[derive(Debug, Clone, Copy)]
pub struct Pngs<'a> {
    /// One PNG file per array layer, in layer order.
    pub files: &'a [Vec<u8>],
    /// The pixel hash recorded beside each file, in the same order; a file with none, or a
    /// list shorter than the files, is encoded.
    pub recorded: &'a [Option<PixelHash>],
    /// Where the files hold a font page's coverage.
    pub coverage: Coverage,
}

/// How the pixels of an imported texture relate to its picture's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fidelity {
    /// The picture's blocks, byte for byte.
    Stored,
    /// The `--like` texture's own bytes: every PNG decodes to its recorded hash and to the
    /// pixels the texture shows.
    Unchanged,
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
            Self::Unchanged => {
                "unchanged: every PNG has its recorded pixels, so the texture's bytes are kept"
            }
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
/// count; PNG images encoded to `like`'s format, size and levels, or `like` itself when they
/// are unchanged. Every other header field, the SH factors and the version are `like`'s.
pub fn import(
    picture: Picture<'_>,
    like: &Texture,
    layout: Layout,
) -> Result<Imported, ConvertError> {
    let like_image = image_of(like)?;
    let format = format::MtFormat::of_header(&like_image.header, layout)?;
    let (image, fidelity) = match picture {
        Picture::Dds(dds) => (import::from_dds(dds, like_image, layout)?, Fidelity::Stored),
        Picture::Png(pngs) => {
            pngs.coverage.check(format)?;
            let images = pngs
                .files
                .iter()
                .map(|png| decode_png(png))
                .collect::<Result<Vec<_>, _>>()?;
            if unchanged(&images, pngs, like_image, layout) {
                return Ok(Imported {
                    texture: like.clone(),
                    format: format.name,
                    fidelity: Fidelity::Unchanged,
                });
            }
            let image = import::from_png(&images, like_image, layout, pngs.coverage)?;
            let fidelity = if format.transform == format::Transform::None {
                Fidelity::Encoded
            } else {
                Fidelity::Inferred
            };
            (image, fidelity)
        }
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

/// Whether every image has a recorded hash, decodes to it, and shows what `like`'s mip 0
/// shows with the same coverage.
fn unchanged(images: &[RgbaImage], pngs: Pngs<'_>, like: &Image, layout: Layout) -> bool {
    let Ok(shown) = Pixels::of(like, layout).and_then(|pixels| pixels.images_as(0, pngs.coverage))
    else {
        return false;
    };
    images.len() == shown.len()
        && pngs.recorded.len() == images.len()
        && images
            .iter()
            .zip(&shown)
            .zip(pngs.recorded)
            .all(|((image, shown), recorded)| {
                let hash = PixelHash::of(image);
                recorded.as_ref() == Some(&hash) && PixelHash::of(shown) == hash
            })
}

/// The texture's pixels as a DDS file, every level as stored.
pub fn to_dds(texture: &Texture, layout: Layout) -> Result<Vec<u8>, ConvertError> {
    Pixels::of(image_of(texture)?, layout)?.dds()
}

/// Mip `mip` of each array layer as a PNG file, through its format's channel transform, with
/// its coverage where `coverage` puts it.
pub fn to_png(
    texture: &Texture,
    layout: Layout,
    mip: u32,
    coverage: Coverage,
) -> Result<Vec<Vec<u8>>, ConvertError> {
    Pixels::of(image_of(texture)?, layout)?
        .images_as(mip, coverage)?
        .iter()
        .map(|image| encode_png(image).map_err(ConvertError::Codec))
        .collect()
}

/// A PNG file's pixels.
fn decode_png(png: &[u8]) -> Result<RgbaImage, ConvertError> {
    image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .map(|image| image.to_rgba8())
        .map_err(format::codec)
}

/// The image of a version with a layout.
pub(crate) fn image_of(texture: &Texture) -> Result<&Image, ConvertError> {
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

/// The picture files an import reads: the DDS file, or the PNG of each array layer in layer
/// order with the hash recorded beside each.
pub(crate) struct PictureFiles<'a> {
    pub(crate) inputs: &'a [PathBuf],
    pub(crate) from: Target,
    pub(crate) layout: Layout,
    pub(crate) coverage: Coverage,
}

fn read_file(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|error| format!("{}: not read: {error}", path.display()))
}

/// `like` with its pixels from `files`, and the texture file's bytes.
pub(crate) fn import_files(
    files: &PictureFiles<'_>,
    like: &Texture,
) -> Result<(Imported, Vec<u8>), String> {
    let pictures = files
        .inputs
        .iter()
        .map(|path| read_file(path))
        .collect::<Result<Vec<_>, _>>()?;
    let recorded = match files.from {
        Target::Png => files
            .inputs
            .iter()
            .map(|path| recorded::read(path))
            .collect::<Result<Vec<_>, _>>()?,
        Target::Dds => Vec::new(),
    };
    let picture = match (files.from, pictures.as_slice()) {
        (Target::Dds, [dds]) => Picture::Dds(dds),
        (Target::Dds, _) => {
            return Err(format!(
                "--from dds takes one DDS file, not {}",
                pictures.len()
            ));
        }
        (Target::Png, pngs) => Picture::Png(Pngs {
            files: pngs,
            recorded: &recorded,
            coverage: files.coverage,
        }),
    };
    let imported = import(picture, like, files.layout).map_err(|error| error.to_string())?;
    let bytes = imported
        .texture
        .write(files.layout)
        .map_err(|error| error.to_string())?;
    Ok((imported, bytes))
}

fn imported(args: &TextureArgs, from: Target, like: &Path) -> Result<Imported, String> {
    let like = Texture::read(&read_file(like)?, args.layout).map_err(|error| error.to_string())?;
    let files = PictureFiles {
        inputs: &args.inputs,
        from,
        layout: args.layout,
        coverage: args.coverage,
    };
    let (imported, bytes) = import_files(&files, &like)?;
    inputs::write(&args.out, &bytes).map_err(|error| format!("{}: {error}", args.out.display()))?;
    Ok(imported)
}

fn convert(job: &Job, args: &TextureArgs) -> Converted {
    let bytes = std::fs::read(&job.input).map_err(|error| format!("not read: {error}"))?;
    let texture = Texture::read(&bytes, args.layout).map_err(|error| error.to_string())?;
    let image = image_of(&texture).map_err(|error| error.to_string())?;
    let pixels = Pixels::of(image, args.layout).map_err(|error| error.to_string())?;
    let files = match args.to {
        Some(Target::Png) => png_files(&job.output, &pixels, args.mip, args.coverage),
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

/// A file to write, or why it could not be made.
type OutputFile = (PathBuf, Result<Vec<u8>, String>);

/// The PNG of mip `mip`, `<output>.png` for one layer or `<output>.<layer>.png` for each of
/// more, each with its pixel hash in `<png>.json`.
fn png_files(output: &Path, pixels: &Pixels, mip: u32, coverage: Coverage) -> Vec<OutputFile> {
    let images = match pixels.images_as(mip, coverage) {
        Ok(images) => images,
        Err(error) => return vec![(with_suffix(output, "png"), Err(error.to_string()))],
    };
    let several = images.len() > 1;
    images
        .into_iter()
        .enumerate()
        .flat_map(|(layer, image)| {
            let suffix = if several {
                format!("{layer}.png")
            } else {
                "png".to_owned()
            };
            let png = with_suffix(output, &suffix);
            let sidecar = recorded::sidecar_path(&png);
            [
                (png, encode_png(&image)),
                (sidecar, recorded::sidecar(&image)),
            ]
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
