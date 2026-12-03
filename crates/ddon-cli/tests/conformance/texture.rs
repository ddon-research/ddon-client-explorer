//! The texture classes: their files are counted by version status, a sample of the textures
//! converts to DDS and PNG, every texture comes back from its DDS byte for byte, and a sample
//! of each format comes back from its PNG within the format's tolerance.

use crate::support::{FamilyInfo, context, format_of, shown, walked};
use ddon_cli::run;
use ddon_cli::texture::{self, Coverage, Fidelity, Picture, PixelHash, Pngs};
use ddon_client::Layout;
use ddon_client::catalog::{Kind, ResourceId};
use ddon_client::core::{FieldTable, Resource};
use ddon_client::gui_font::GuiFont;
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
#[ignore = "milestone: a sample across every texture"]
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
#[ignore = "milestone: every texture"]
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

/// The PNG route's sample: [`PNG_SAMPLE`] textures of each format, spread over the sorted
/// paths.
fn png_sample(paths: &[PathBuf]) -> Vec<&PathBuf> {
    let mut by_code = BTreeMap::<u8, Vec<&PathBuf>>::new();
    for path in textures(paths) {
        by_code.entry(format_code(path)).or_default().push(path);
    }
    by_code
        .values()
        .flat_map(|files| {
            let step = (files.len() / PNG_SAMPLE).max(1);
            files.iter().step_by(step).take(PNG_SAMPLE).copied()
        })
        .collect()
}

#[test]
#[ignore = "milestone: a sample across every texture"]
fn a_sample_of_each_format_comes_back_from_its_png_within_its_tolerance() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let results: Vec<(&PathBuf, ThroughPng)> = png_sample(paths)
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
    let texture = read_texture(path)?;
    let (imported, _) = encoded(&texture, Coverage::Colour)?;
    let moved = moved(&texture, &imported.texture, Coverage::Colour)?;
    Ok((imported.format, moved))
}

fn read_texture(path: &Path) -> Result<Texture, String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    Texture::read(&bytes, Layout::Pc).map_err(|error| error.to_string())
}

/// `texture`'s mip-0 PNGs with their coverage where `coverage` puts it, imported back with no
/// recorded hash, so encoded; with the PNGs.
fn encoded(
    texture: &Texture,
    coverage: Coverage,
) -> Result<(texture::Imported, Vec<Vec<u8>>), String> {
    let pngs =
        texture::to_png(texture, Layout::Pc, 0, coverage).map_err(|error| error.to_string())?;
    let picture = Picture::Png(Pngs {
        files: &pngs,
        recorded: &[],
        coverage,
    });
    let imported =
        texture::import(picture, texture, Layout::Pc).map_err(|error| error.to_string())?;
    Ok((imported, pngs))
}

/// How far `after`'s mip-0 PNGs moved from `before`'s, both shown with `coverage`.
fn moved(before: &Texture, after: &Texture, coverage: Coverage) -> Result<Moved, String> {
    let pngs = |texture| {
        texture::to_png(texture, Layout::Pc, 0, coverage).map_err(|error| error.to_string())
    };
    let mut moved = Moved {
        files: 1,
        ..Moved::default()
    };
    for (before, after) in pngs(before)?.iter().zip(&pngs(after)?) {
        let (before, after) = (decode(before)?, decode(after)?);
        for (a, b) in before.as_raw().iter().zip(after.as_raw()) {
            let difference = a.abs_diff(*b);
            moved.sum += u64::from(difference);
            moved.max = moved.max.max(difference);
        }
        moved.channels += u64::try_from(before.as_raw().len()).unwrap_or(u64::MAX);
    }
    Ok(moved)
}

fn decode(png: &[u8]) -> Result<image::RgbaImage, String> {
    image::load_from_memory(png)
        .map(|image| image.to_rgba8())
        .map_err(|error| error.to_string())
}

/// The font pages: each rGUIFont's pages, named by the font beside it, each path once.
fn font_pages(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut pages = std::collections::BTreeSet::new();
    for path in paths
        .iter()
        .filter(|path| format_of(path).is_some_and(|info| info.class == GuiFont::CLASS))
    {
        let bytes = std::fs::read(path).expect("the font reads");
        let GuiFont::V10C06(font) = GuiFont::read(&bytes, Layout::Pc).expect("the font reads")
        else {
            continue;
        };
        let folder = path.parent().expect("a folder");
        for page in font.page_paths() {
            let name = page.as_bytes().rsplit(|byte| *byte == b'\\').next();
            let name = name.and_then(|name| std::str::from_utf8(name).ok());
            pages.insert(folder.join(name.expect("an ASCII page name")));
        }
    }
    pages.into_iter().collect()
}

/// The GUI atlases the unchanged-page rule is shown on, by file name: the HUD, the windows and
/// the title pages.
const GUI_ATLASES: &[&str] = &[
    "hud00_ID.tex",
    "window_ID.tex",
    "title0_HQ_ID.tex",
    "title1_HQ_ID.tex",
    "title2_HQ_ID.tex",
    "title3_HQ_ID.tex",
];

/// The largest mean absolute difference per channel, in levels of 255, a YCCA font page's PNG
/// with its coverage in alpha may move by through `--from png --coverage alpha` and `--to png
/// --coverage alpha` again: none, since the luma's levels encode back to themselves.
const FONT_PAGE_ALPHA_TOLERANCE: f64 = 0.0;

/// The largest mean absolute difference per channel the same pages' colours, as stored, may
/// move by: the import's alpha is opaque and its chroma zero, where the stored pages' alpha is
/// a little under opaque and their chroma a five-bit step off zero.
const FONT_PAGE_COLOUR_TOLERANCE: f64 = 7.0;

/// `nDraw::FORMAT_TYPE`'s `BCX_YCCA` and `BCX_YCCA_SRGB`: the formats whose font pages hold
/// their coverage in luma.
const YCCA_CODES: [u8; 2] = [42, 43];

/// The font pages of a YCCA format.
fn ycca_pages(paths: &[PathBuf]) -> Vec<PathBuf> {
    font_pages(paths)
        .into_iter()
        .filter(|path| YCCA_CODES.contains(&format_code(path)))
        .collect()
}

/// Every font page, every GUI atlas, and the PNG route's sample: with their recorded hashes,
/// their PNGs give the texture's bytes back, and the YCCA font pages' too with their coverage
/// in alpha.
#[test]
#[ignore = "milestone: every font page and GUI atlas"]
fn an_unchanged_png_gives_the_texture_back_byte_for_byte() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let pages = font_pages(paths);
    let sample: Vec<PathBuf> = png_sample(paths).into_iter().cloned().collect();
    let atlases: Vec<PathBuf> = textures(paths)
        .into_iter()
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| GUI_ATLASES.contains(&name))
        })
        .cloned()
        .collect();
    let sets = [
        ("font pages", pages, Coverage::Colour),
        ("YCCA font pages", ycca_pages(paths), Coverage::Alpha),
        ("GUI atlases", atlases, Coverage::Colour),
        ("the PNG sample", sample, Coverage::Colour),
    ];
    for (what, files, coverage) in sets {
        let outcomes: Vec<Result<&'static str, String>> = files
            .par_iter()
            .map(|path| {
                unchanged(path, coverage).map_err(|why| format!("{}: {why}", shown(path, &rom)))
            })
            .collect();
        let mut formats = BTreeMap::<&str, usize>::new();
        for format in outcomes.iter().flatten() {
            *formats.entry(format).or_default() += 1;
        }
        let failures: Vec<&String> = outcomes.iter().filter_map(|o| o.as_ref().err()).collect();
        eprintln!(
            "conformance: texture --from png, unchanged: {what} ({coverage:?}): {} of {} byte \
             for byte, formats {formats:?}",
            files.len() - failures.len(),
            files.len()
        );
        assert!(!files.is_empty() && failures.is_empty(), "{what}: {failures:#?}");
    }
}

/// `path` through `--to png` and `--from png` with the hashes `--to png` records: its format if
/// the bytes come back, else why not.
fn unchanged(path: &Path, coverage: Coverage) -> Result<&'static str, String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let texture = Texture::read(&bytes, Layout::Pc).map_err(|error| error.to_string())?;
    let pngs =
        texture::to_png(&texture, Layout::Pc, 0, coverage).map_err(|error| error.to_string())?;
    let recorded = pngs
        .iter()
        .map(|png| decode(png).map(|image| Some(PixelHash::of(&image))))
        .collect::<Result<Vec<_>, _>>()?;
    let picture = Picture::Png(Pngs {
        files: &pngs,
        recorded: &recorded,
        coverage,
    });
    let imported =
        texture::import(picture, &texture, Layout::Pc).map_err(|error| error.to_string())?;
    if imported.fidelity != Fidelity::Unchanged {
        return Err(format!("the PNG route is {}", imported.fidelity));
    }
    let written = imported
        .texture
        .write(Layout::Pc)
        .map_err(|error| error.to_string())?;
    if written == bytes {
        Ok(imported.format)
    } else {
        Err("differs".to_owned())
    }
}

/// Every YCCA font page's PNG with its coverage in alpha, encoded back (no recorded hash): how
/// far its alpha moves, within [`FONT_PAGE_ALPHA_TOLERANCE`], and how far the page's colours as
/// stored move, within [`FONT_PAGE_COLOUR_TOLERANCE`].
#[test]
#[ignore = "milestone: every font page"]
fn every_font_page_comes_back_from_its_coverage_in_alpha() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let pages = ycca_pages(paths);
    let results: Vec<Result<(Moved, Moved), String>> = pages
        .par_iter()
        .map(|path| {
            let texture = read_texture(path)?;
            let (imported, _) = encoded(&texture, Coverage::Alpha)?;
            let alpha = moved(&texture, &imported.texture, Coverage::Alpha)?;
            let colour = moved(&texture, &imported.texture, Coverage::Colour)?;
            Ok((alpha, colour))
        })
        .collect();
    let mut totals = (Moved::default(), Moved::default());
    let mut failures = Vec::new();
    for (path, result) in pages.iter().zip(results) {
        match result {
            Ok((alpha, colour)) => totals = (totals.0.add(alpha), totals.1.add(colour)),
            Err(why) => failures.push(format!("{}: {why}", shown(path, &rom))),
        }
    }
    let (alpha, colour) = totals;
    eprintln!(
        "conformance: texture --from png --coverage alpha: {} font pages, alpha view mean error \
         {:.3} (max {}), stored colours mean error {:.3} (max {}), tolerances {FONT_PAGE_ALPHA_TOLERANCE} and \
         {FONT_PAGE_COLOUR_TOLERANCE}",
        alpha.files,
        alpha.mean(),
        alpha.max,
        colour.mean(),
        colour.max
    );
    assert!(failures.is_empty(), "{failures:#?}");
    assert!(alpha.mean() <= FONT_PAGE_ALPHA_TOLERANCE, "{:.3}", alpha.mean());
    assert!(colour.mean() <= FONT_PAGE_COLOUR_TOLERANCE, "{:.3}", colour.mean());
}
