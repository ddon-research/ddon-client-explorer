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
//! and to the pixels the texture shows. `--coverage alpha` shows a `BCX_YCCA` font page as
//! white with its stored alpha, and writes neutral chroma and full luma back.

mod distance;
mod recorded;

use crate::inputs::{self, Converted, Job, Naming, Summary, has_extension, with_suffix};
use crate::{Context, Failure};
use clap::{Args, ValueEnum};
use ddon_client::Layout;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::texture::Texture;
pub(crate) use ddon_export::texture::{
    Coverage, Imported, Picture, PixelHash, Pixels, Pngs, decode_png, encode_png, image_of, import,
};
pub(crate) use distance::{Distance, distance_layers};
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
    /// Where a PNG holds a font page's coverage: in its colours, or white with its stored alpha
    /// (`BCX_YCCA` formats only).
    #[arg(long, default_value = "colour", value_parser = coverage_parser())]
    coverage: Coverage,
    /// Where the files go: `<name>.dds`, `<name>.png`, or `<name>.<layer>.png` for each layer
    /// of a cube map or array, each PNG with its pixel hash in `<png>.json`; a folder's files
    /// keep their path under it. With `--from`, the `.tex` file to write.
    #[arg(short = 'o', long)]
    out: PathBuf,
    /// The layout the files are in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
    /// Looks an entry path that is not a local file up in the client's archives: the client
    /// folder (its native folder or `rom`), or without a value the one `DDON_CLIENT_DIR` names.
    #[arg(long, num_args = 0..=1)]
    #[expect(
        clippy::option_option,
        reason = "clap's form of a flag with an optional value: absent, bare, or a folder"
    )]
    client: Option<Option<PathBuf>>,
    /// An archive under `rom` to look an entry up in first.
    #[arg(long, alias = "arc")]
    archive: Option<String>,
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
            "In alpha over white, the bitmap-font convention: white with the stored alpha as \
             alpha, and neutral chroma (123) with full luma back (`BCX_YCCA` formats only)",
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

pub(crate) fn run(
    args: &TextureArgs,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    if let (Some(from), Some(like)) = (args.from, &args.like) {
        return run_import(args, from, like, context, out);
    }
    let (local_inputs, archive_inputs): (Vec<PathBuf>, Vec<PathBuf>) =
        args.inputs.iter().cloned().partition(|path| path.exists());
    let mut results: Vec<(PathBuf, Converted)> = Vec::new();
    let mut refused = Vec::new();
    if archive_inputs.is_empty() {
        let plan = inputs::plan(&local_inputs, &args.out, &NAMING).map_err(Failure::Input)?;
        refused = plan.refused;
        results.extend(run_local_jobs(&plan.jobs, args));
    } else if let Some(client) = crate::archive_input::open_client(args.client.as_ref(), context)? {
        if !local_inputs.is_empty() {
            let plan = inputs::plan(&local_inputs, &args.out, &NAMING).map_err(Failure::Input)?;
            refused = plan.refused;
            results.extend(run_local_jobs(&plan.jobs, args));
        }
        let cipher = Cipher::pc().map_err(Failure::Container)?;
        for input in &archive_inputs {
            let normalized = input.to_string_lossy().replace('\\', "/");
            let file_name = Path::new(&normalized)
                .file_name()
                .unwrap_or(input.as_os_str());
            let output = args.out.join(Path::new(file_name).with_extension(""));
            let outcome = match crate::archive_input::read_entry(
                &client,
                &cipher,
                input,
                &[Texture::CLASS],
                args.archive.as_deref(),
            ) {
                Ok(resolved) => convert_bytes(&resolved.bytes, &output, args),
                Err(failure) => Err(failure.to_string()),
            };
            results.push((input.clone(), outcome));
        }
    } else {
        let plan = inputs::plan(&args.inputs, &args.out, &NAMING).map_err(Failure::Input)?;
        refused = plan.refused;
        results.extend(run_local_jobs(&plan.jobs, args));
    }
    Summary::of(refused, results).print("format", "converted", out)
}

fn run_local_jobs(jobs: &[Job], args: &TextureArgs) -> Vec<(PathBuf, Converted)> {
    jobs.par_iter()
        .map(|job| (job.input.clone(), convert(job, args)))
        .collect()
}

/// `--from`: one texture written from the inputs; then `pixels\t<fidelity>`, its format and
/// `imported\t1`, or the finding.
fn run_import(
    args: &TextureArgs,
    from: Target,
    like: &Path,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let input = args.inputs.first().cloned().unwrap_or_default();
    let result = imported(args, from, like, context);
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

fn imported(
    args: &TextureArgs,
    from: Target,
    like: &Path,
    context: &Context,
) -> Result<Imported, String> {
    let like_bytes = if like.is_file() {
        read_file(like)?
    } else if let Some(client) = crate::archive_input::open_client(args.client.as_ref(), context)
        .map_err(|failure| failure.to_string())?
    {
        let cipher = Cipher::pc().map_err(|error| error.to_string())?;
        crate::archive_input::read_entry(
            &client,
            &cipher,
            like,
            &[Texture::CLASS],
            args.archive.as_deref(),
        )
        .map_err(|failure| failure.to_string())?
        .bytes
    } else {
        read_file(like)?
    };
    let like = Texture::read(&like_bytes, args.layout).map_err(|error| error.to_string())?;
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
    convert_bytes(&bytes, &job.output, args)
}

fn convert_bytes(bytes: &[u8], output: &Path, args: &TextureArgs) -> Converted {
    let texture = Texture::read(bytes, args.layout).map_err(|error| error.to_string())?;
    let image = image_of(&texture).map_err(|error| error.to_string())?;
    let (format, files) = if let Some(Target::Png) = args.to {
        let (format, images) = Pixels::decode_mip(image, args.layout, args.mip, args.coverage)
            .map_err(|error| error.to_string())?;
        (format, png_files(output, images))
    } else {
        let pixels = Pixels::of(image, args.layout).map_err(|error| error.to_string())?;
        (
            pixels.format,
            vec![(
                with_suffix(output, "dds"),
                pixels.dds().map_err(|error| error.to_string()),
            )],
        )
    };
    for (path, bytes) in files {
        let bytes = bytes?;
        inputs::write(&path, &bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    }
    Ok(format.name)
}

/// A file to write, or why it could not be made.
type OutputFile = (PathBuf, Result<Vec<u8>, String>);

/// The PNG of mip `mip`, `<output>.png` for one layer or `<output>.<layer>.png` for each of
/// more, each with its pixel hash in `<png>.json`.
fn png_files(output: &Path, images: Vec<image::RgbaImage>) -> Vec<OutputFile> {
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
