//! `texture <in…> --to dds|png [--mip 0] --out <dir>`: rTexture files as DDS, or as PNG with
//! the channel transform MT's own formats need. An input folder is walked for its `.tex`
//! files, which keep their relative paths under `<out>`.

mod format;

use crate::Failure;
use clap::{Args, ValueEnum};
use ddon_explorer::Finding;
use ddon_schema::Layout;
use ddon_schema::catalog::TEXTURE_EXTENSION;
use ddon_schema::texture::Texture;
use format::Pixels;
use rayon::prelude::*;
use std::collections::BTreeMap;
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

/// One texture to convert: where it is, and its output's path without the extension.
struct Job {
    input: PathBuf,
    output: PathBuf,
}

/// One texture's conversion: its format's name, or why it failed.
type Converted = Result<&'static str, String>;

pub(crate) fn run(args: &TextureArgs, out: &mut impl Write) -> Result<(), Failure> {
    let jobs = jobs(args).map_err(Failure::Input)?;
    let results: Vec<(PathBuf, Converted)> = jobs
        .par_iter()
        .map(|job| (job.input.clone(), convert(job, args)))
        .collect();
    let mut formats = BTreeMap::<&str, usize>::new();
    let mut findings = Vec::new();
    for (input, result) in results {
        match result {
            Ok(name) => *formats.entry(name).or_default() += 1,
            Err(what) => findings.push(Finding {
                archive: input,
                what,
            }),
        }
    }
    for (name, count) in &formats {
        writeln!(out, "format\t{name}\t{count}")?;
    }
    writeln!(out, "converted\t{}", formats.values().sum::<usize>())?;
    for finding in &findings {
        writeln!(
            out,
            "finding\t{}\t{}",
            finding.archive.display(),
            finding.what
        )?;
    }
    match findings.len() {
        0 => Ok(()),
        count => Err(Failure::Findings(count)),
    }
}

/// Each input file, and each `.tex` file under an input folder, sorted by input path.
fn jobs(args: &TextureArgs) -> io::Result<Vec<Job>> {
    let mut jobs = Vec::new();
    for input in &args.inputs {
        if input.is_dir() {
            for path in crate::verify::walk(input)? {
                let extension = path.extension().and_then(|extension| extension.to_str());
                if !extension.is_some_and(|text| text.eq_ignore_ascii_case(TEXTURE_EXTENSION)) {
                    continue;
                }
                let relative = path.strip_prefix(input).unwrap_or(&path);
                let output = args.out.join(relative).with_extension("");
                jobs.push(Job {
                    input: path,
                    output,
                });
            }
        } else {
            let name = input.file_stem().unwrap_or(input.as_os_str());
            jobs.push(Job {
                input: input.clone(),
                output: args.out.join(name),
            });
        }
    }
    jobs.sort_by(|a, b| a.input.cmp(&b.input));
    Ok(jobs)
}

fn convert(job: &Job, args: &TextureArgs) -> Converted {
    let bytes = std::fs::read(&job.input).map_err(|error| format!("not read: {error}"))?;
    let texture = Texture::read(&bytes, args.layout).map_err(|error| error.to_string())?;
    let pixels = Pixels::of(&texture).map_err(|error| error.to_string())?;
    let files = match args.to {
        Target::Dds => vec![(
            with_suffix(&job.output, "dds"),
            pixels.dds().map_err(|error| error.to_string()),
        )],
        Target::Png => png_files(&job.output, &pixels, args.mip),
    };
    for (path, bytes) in files {
        let bytes = bytes?;
        write(&path, &bytes).map_err(|error| format!("{}: {error}", path.display()))?;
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

fn encode_png(image: &image::RgbaImage) -> Result<Vec<u8>, String> {
    let mut bytes = io::Cursor::new(Vec::new());
    image
        .write_to(&mut bytes, image::ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    Ok(bytes.into_inner())
}

/// `path` with `.suffix` appended to its name.
fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".");
    name.push(suffix);
    PathBuf::from(name)
}

fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(path, bytes)
}
