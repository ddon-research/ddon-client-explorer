//! The texture classes: their files are counted by version status, a sample of the textures
//! converts to DDS and PNG, every texture comes back from its DDS byte for byte, and a sample
//! of each format comes back from its PNG within the format's tolerance.

use crate::support::{FamilyInfo, context, format_of, shown, walked};
use ddon_cli::run;
use ddon_cli::texture::{self, Fidelity, Picture};
use ddon_client::Layout;
use ddon_client::catalog::{Kind, ResourceId};
use ddon_client::core::{FieldTable, Resource};
use ddon_client::texture::Texture;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(crate) const FAMILY: FamilyInfo = FamilyInfo {
    versioned: &["rRenderTargetTexture", "rTexture"],
    ..FamilyInfo::NONE
};

/// One texture in this many is converted, each file name once: 1,366 of the 81,927.
const TEXTURE_SAMPLE: usize = 40;

#[test]
fn a_sample_of_the_textures_converts_to_dds_and_png() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    // One texture in TEXTURE_SAMPLE and the first of each format code, each file name once,
    // since the outputs share a folder.
    let textures: Vec<&PathBuf> = paths
        .iter()
        .filter(|path| {
            format_of(path).is_some_and(|info| info.kind == Kind::Resource(ResourceId::Texture))
        })
        .collect();
    let mut codes = std::collections::BTreeSet::new();
    let firsts = textures
        .iter()
        .filter(|path| codes.insert(format_code(path)))
        .copied();
    let mut names = std::collections::BTreeSet::new();
    let sample: Vec<&str> = textures
        .iter()
        .step_by(TEXTURE_SAMPLE)
        .copied()
        .chain(firsts)
        .filter(|path| names.insert(path.file_name()))
        .map(|path| path.to_str().expect("a UTF-8 client path"))
        .collect();
    eprintln!(
        "conformance: {} textures, format codes {codes:?}",
        textures.len()
    );
    let out = tempfile::tempdir().expect("a temporary folder");
    let out = out.path().to_str().expect("a UTF-8 temporary path");
    let context = context();
    for target in ["dds", "png"] {
        let mut argv = vec!["ddon-client-explorer", "texture"];
        argv.extend(&sample);
        argv.extend(["--to", target, "--out", out]);
        let mut output = Vec::new();
        let result = run(argv, &context, &mut output);
        let output = String::from_utf8(output).expect("UTF-8");
        assert!(result.is_ok(), "{target} under {}: {output}", rom.display());
        for line in output.lines() {
            eprintln!("conformance: texture --to {target}: {line}");
        }
        let converted = format!("converted\t{}", sample.len());
        assert!(output.lines().any(|line| line == converted), "{output}");
    }
}

/// A texture's format code, read from its header alone: the byte the `format` bit field starts
/// at, after the bit fields its word's row lists before it.
fn format_code(path: &Path) -> u8 {
    use std::io::Read;
    let rows = ddon_client::texture::Texture::field_table(Layout::Pc);
    let format = rows
        .iter()
        .position(|row| row.name == "format")
        .expect("the header has a format");
    let word = rows[format]
        .offset
        .expect("the format's word has an offset");
    let shift: usize = rows[..format]
        .iter()
        .filter(|row| row.offset == Some(word))
        .map(|row| {
            let (_, bits) = row.kind.split_once(" : ").expect("a bit field");
            bits.parse::<usize>().expect("its width")
        })
        .sum();
    let at = word + shift / 8;
    let mut head = vec![0; at + 1];
    let mut file = std::fs::File::open(path).expect("the file opens");
    file.read_exact(&mut head).expect("the header reads");
    head[at]
}

/// The client's textures, sorted by path.
fn textures(paths: &[PathBuf]) -> Vec<&PathBuf> {
    paths
        .iter()
        .filter(|path| {
            format_of(path).is_some_and(|info| info.kind == Kind::Resource(ResourceId::Texture))
        })
        .collect()
}

/// A reason's class: its text with the numbers left out.
fn class(reason: &str) -> String {
    reason
        .split_whitespace()
        .map(|word| {
            if word.chars().any(|c| c.is_ascii_digit()) {
                "N"
            } else {
                word
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn every_texture_comes_back_from_its_dds_byte_for_byte() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let textures = textures(paths);
    let results: Vec<(&PathBuf, u8, Result<(), String>)> = textures
        .par_iter()
        .map(|path| (*path, format_code(path), through_dds(path)))
        .collect();
    let mut per_format = BTreeMap::<u8, (usize, usize)>::new();
    let mut failures = BTreeMap::<String, (usize, String)>::new();
    for (path, code, result) in &results {
        let counts = per_format.entry(*code).or_default();
        counts.0 += 1;
        match result {
            Ok(()) => counts.1 += 1,
            Err(why) => {
                let failure = failures
                    .entry(class(why))
                    .or_insert_with(|| (0, shown(path, &rom)));
                failure.0 += 1;
            }
        }
    }
    let same: usize = per_format.values().map(|(_, same)| same).sum();
    eprintln!(
        "conformance: texture --from dds: {same} of {} textures byte for byte",
        results.len()
    );
    for (code, (files, same)) in &per_format {
        eprintln!("conformance: texture --from dds: format {code}: {same} of {files}");
    }
    for (why, (count, first)) in &failures {
        eprintln!("conformance: texture --from dds: {count} {why} (first {first})");
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// The texture through `texture --to dds` and `--from dds --like` itself, byte for byte.
fn through_dds(path: &Path) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let texture = Texture::read(&bytes, Layout::Pc).map_err(|error| error.to_string())?;
    let dds = texture::to_dds(&texture, Layout::Pc).map_err(|error| error.to_string())?;
    let imported = texture::import(Picture::Dds(&dds), &texture, Layout::Pc)
        .map_err(|error| error.to_string())?;
    if imported.fidelity != Fidelity::Stored {
        return Err(format!("the DDS route is {}", imported.fidelity));
    }
    let written = imported
        .texture
        .write(Layout::Pc)
        .map_err(|error| error.to_string())?;
    if written == bytes {
        Ok(())
    } else {
        Err("differs".to_owned())
    }
}

/// The textures of each format sampled for the PNG route, spread over the sorted paths.
const PNG_SAMPLE: usize = 50;

/// The largest mean absolute difference per channel, in levels of 255, a format's mip-0 PNG
/// may move by through `--from png --like` itself and `--to png` again; zero for
/// the formats each pixel converts to exactly. YCCA's is the
/// largest, since its colours sum three channels' block errors and clamp outside the gamut.
const PNG_TOLERANCE: &[(&str, f64)] = &[
    ("B4G4R4A4_UNORM", 0.0),
    ("B8G8R8A8_UNORM", 0.0),
    ("B8G8R8A8_UNORM_SRGB", 0.0),
    ("R32_FLOAT", 0.0),
    ("BC1_UNORM", 0.06),
    ("BC1_UNORM_SRGB", 0.01),
    ("BC2_UNORM_SRGB", 0.3),
    ("BC3_UNORM_SRGB", 0.03),
    ("BCX_GRAYSCALE", 0.08),
    ("BCX_NH", 0.04),
    ("BCX_NM2", 0.03),
    ("BCX_YCCA_SRGB", 1.6),
];

/// How far a texture's PNGs moved through the PNG route.
#[derive(Clone, Copy, Default)]
struct Moved {
    files: usize,
    /// The sum of every channel's absolute difference.
    sum: u64,
    channels: u64,
    max: u8,
}

impl Moved {
    fn add(mut self, other: Self) -> Self {
        self.files += other.files;
        self.sum += other.sum;
        self.channels += other.channels;
        self.max = self.max.max(other.max);
        self
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "a mean for a report, far inside f64's exact integers"
    )]
    fn mean(&self) -> f64 {
        self.sum as f64 / self.channels.max(1) as f64
    }
}

#[test]
fn a_sample_of_each_format_comes_back_from_its_png_within_its_tolerance() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let mut by_code = BTreeMap::<u8, Vec<&PathBuf>>::new();
    for path in textures(paths) {
        by_code.entry(format_code(path)).or_default().push(path);
    }
    let sample: Vec<&PathBuf> = by_code
        .values()
        .flat_map(|files| {
            let step = (files.len() / PNG_SAMPLE).max(1);
            files.iter().step_by(step).take(PNG_SAMPLE).copied()
        })
        .collect();
    let results: Vec<(&PathBuf, ThroughPng)> = sample
        .par_iter()
        .map(|path| (*path, through_png(path)))
        .collect();
    let mut per_format = BTreeMap::<&'static str, Moved>::new();
    let mut failures = Vec::new();
    for (path, result) in results {
        match result {
            Ok((format, moved)) => {
                let total = per_format.remove(format).unwrap_or_default();
                per_format.insert(format, total.add(moved));
            }
            Err(why) => failures.push(format!("{}: {why}", shown(path, &rom))),
        }
    }
    for (format, moved) in &per_format {
        let tolerance = PNG_TOLERANCE
            .iter()
            .find(|(name, _)| name == format)
            .map(|(_, tolerance)| *tolerance);
        eprintln!(
            "conformance: texture --from png: {format}: {} files, mean error {:.3}, max {}, \
             tolerance {tolerance:?}",
            moved.files,
            moved.mean(),
            moved.max
        );
        match tolerance {
            Some(tolerance) if moved.mean() <= tolerance => {}
            _ => failures.push(format!("{format}: mean error {:.3}", moved.mean())),
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A texture's format and how far its PNGs moved, or why the PNG route failed.
type ThroughPng = Result<(&'static str, Moved), String>;

/// The texture's mip-0 PNGs through `--from png --like` itself and `--to png` again, and how
/// far their pixels moved.
fn through_png(path: &Path) -> ThroughPng {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let texture = Texture::read(&bytes, Layout::Pc).map_err(|error| error.to_string())?;
    let pngs = texture::to_png(&texture, Layout::Pc, 0).map_err(|error| error.to_string())?;
    let imported = texture::import(Picture::Png(&pngs), &texture, Layout::Pc)
        .map_err(|error| error.to_string())?;
    let again =
        texture::to_png(&imported.texture, Layout::Pc, 0).map_err(|error| error.to_string())?;
    let mut moved = Moved {
        files: 1,
        ..Moved::default()
    };
    for (before, after) in pngs.iter().zip(&again) {
        let decode = |png: &[u8]| {
            image::load_from_memory(png)
                .map(|image| image.to_rgba8().into_raw())
                .map_err(|error| error.to_string())
        };
        let (before, after) = (decode(before)?, decode(after)?);
        for (a, b) in before.iter().zip(&after) {
            let difference = a.abs_diff(*b);
            moved.sum += u64::from(difference);
            moved.max = moved.max.max(difference);
        }
        moved.channels += u64::try_from(before.len()).unwrap_or(u64::MAX);
    }
    Ok((imported.format, moved))
}
