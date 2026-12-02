//! `texture <in…> --to dds|png [--mip 0] --out <dir>`: rTexture files as DDS, or as PNG with
//! the channel transform MT's own formats need. An input folder is walked for its `.tex`
//! files, which keep their relative paths under `<out>`; two inputs whose outputs would be the
//! same file are both refused.

pub(crate) mod format;

use crate::Failure;
use crate::inputs::{self, Converted, Job, Naming, Summary, has_extension, with_suffix};
use clap::{Args, ValueEnum};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::texture::Texture;
use format::Pixels;
use rayon::prelude::*;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// The file `texture` writes.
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
    /// `.tex` files, or folders to walk for them.
    #[arg(required = true)]
    inputs: Vec<PathBuf>,
    /// The output's format.
    #[arg(long)]
    to: Target,
    /// The mip level a PNG shows (a DDS keeps every level).
    #[arg(long, default_value_t = 0)]
    mip: u32,
    /// Where the files go: `<name>.dds`, `<name>.png`, or `<name>.<layer>.png` for each layer
    /// of a cube map or array; a folder's files keep their path under it.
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

pub(crate) fn run(args: &TextureArgs, out: &mut impl Write) -> Result<(), Failure> {
    let plan = inputs::plan(&args.inputs, &args.out, &NAMING).map_err(Failure::Input)?;
    let results: Vec<(PathBuf, Converted)> = plan
        .jobs
        .par_iter()
        .map(|job| (job.input.clone(), convert(job, args)))
        .collect();
    Summary::of(plan.refused, results).print("format", "converted", out)
}

fn convert(job: &Job, args: &TextureArgs) -> Converted {
    let bytes = std::fs::read(&job.input).map_err(|error| format!("not read: {error}"))?;
    let texture = Texture::read(&bytes, args.layout).map_err(|error| error.to_string())?;
    let image = match &texture {
        Texture::V209d(image) | Texture::Va09d(image) => image,
        Texture::Unknown { version, .. } => {
            return Err(format!(
                "version 0x{version:x} has no layout here: its file is kept as bytes"
            ));
        }
    };
    let pixels = Pixels::of(image, args.layout).map_err(|error| error.to_string())?;
    let files = match args.to {
        Target::Dds => vec![(
            with_suffix(&job.output, "dds"),
            pixels.dds().map_err(|error| error.to_string()),
        )],
        Target::Png => png_files(&job.output, &pixels, args.mip),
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
