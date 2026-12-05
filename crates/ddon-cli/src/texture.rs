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
mod recorded;

use crate::Failure;
use crate::inputs::{self, Converted, Job, Naming, Summary, has_extension, with_suffix};
use clap::{Args, ValueEnum};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::texture::Texture;
pub use ddon_export::texture::{
    ConvertError, Coverage, Extent, Fidelity, Imported, Picture, PixelHash, Pixels, Pngs,
    decode_png, encode_png, image_of, import, to_dds, to_png,
};
pub(crate) use distance::{Distance, distance};
use rayon::prelude::*;
use std::io::Write;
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
    #[arg(long, default_value = "colour", value_parser = coverage_parser())]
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

/// The parser of `--coverage`: `colour` or `alpha`, each with its help.
fn coverage_parser() -> impl clap::builder::TypedValueParser<Value = Coverage> {
    use clap::builder::{PossibleValue, PossibleValuesParser, TypedValueParser as _};
    PossibleValuesParser::new([
        PossibleValue::new("colour").help("In the colours the format's transform gives"),
        PossibleValue::new("alpha").help(
            "In alpha over white, the bitmap-font convention: luma becomes alpha and back. Only \
             the `BCX_YCCA` formats take it, whose font pages hold their coverage in luma",
        ),
    ])
    .map(|coverage: String| {
        if coverage == "alpha" {
            Coverage::Alpha
        } else {
            Coverage::Colour
        }
    })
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
