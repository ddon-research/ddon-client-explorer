//! `compare-png <a> <b> [--region <x,y,w,h>]`: how far two pictures differ, for a picture
//! check by eye and by number: each one's size, then, when the sizes match, the pixels that
//! differ, the mean absolute difference per channel and the largest, and the SSIM and root mean
//! square of their colour (image-compare). With `--region` only that rectangle is compared: a
//! picture of the region's size is taken as that rectangle already (a crop).

use anyhow::{Context as _, Result};
use image::RgbaImage;
use std::path::Path;

/// How far two RGBA images of one size differ.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Difference {
    /// The pixels with any channel different.
    pub pixels: u64,
    /// The mean absolute difference per channel, in levels of 255.
    pub mean: f64,
    /// The largest difference of one channel.
    pub max: u8,
}

/// How far `a` and `b` differ, or `None` when their sizes do.
pub fn difference(a: &RgbaImage, b: &RgbaImage) -> Option<Difference> {
    if a.dimensions() != b.dimensions() {
        return None;
    }
    let (mut pixels, mut sum, mut max) = (0, 0_u64, 0);
    for (a, b) in a.pixels().zip(b.pixels()) {
        let differences = a.0.iter().zip(b.0).map(|(a, b)| a.abs_diff(b));
        let mut any = false;
        for difference in differences {
            sum += u64::from(difference);
            max = max.max(difference);
            any |= difference != 0;
        }
        pixels += u64::from(any);
    }
    let channels = u64::from(a.width()) * u64::from(a.height()) * 4;
    #[expect(
        clippy::cast_precision_loss,
        reason = "a mean for a report, far inside f64's exact integers"
    )]
    let mean = sum as f64 / channels.max(1) as f64;
    Some(Difference { pixels, mean, max })
}

/// A rectangle of a picture: its left, top, width and height.
pub type Region = [u32; 4];

/// `x,y,w,h`.
///
/// # Errors
///
/// Text that is not four whole numbers separated by commas.
pub fn parse_region(text: &str) -> Result<Region, String> {
    let parts: Vec<u32> = text
        .split(',')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .map_err(|_| format!("{text}: not x,y,w,h"))?;
    parts
        .try_into()
        .map_err(|_| format!("{text}: not four numbers x,y,w,h"))
}

/// The SSIM and the root mean square difference (levels of 255) of `a`'s and `b`'s colour,
/// each the worst channel's (image-compare); `None` when their sizes differ.
pub fn structure(a: &RgbaImage, b: &RgbaImage) -> Option<(f64, f64)> {
    let rgb = |image: &RgbaImage| image::DynamicImage::ImageRgba8(image.clone()).to_rgb8();
    let (a, b) = (rgb(a), rgb(b));
    let score = |algorithm| {
        image_compare::rgb_similarity_structure(&algorithm, &a, &b)
            .ok()
            .map(|similarity| similarity.score)
    };
    let ssim = score(image_compare::Algorithm::MSSIMSimple)?;
    let rms = score(image_compare::Algorithm::RootMeanSquared)?;
    Some((ssim, (1.0 - rms) * 255.0))
}

/// The comparison's report lines for the files `a` and `b`, in `region` of each where it is
/// given (a picture of the region's size taken as it).
pub fn run(a: &Path, b: &Path, region: Option<Region>) -> Result<Vec<String>> {
    let read = |path: &Path| {
        image::open(path)
            .map(|image| image.to_rgba8())
            .with_context(|| format!("{} does not read as a picture", path.display()))
    };
    let crop = |image: RgbaImage| match region {
        Some([left, top, width, height]) if image.dimensions() != (width, height) => {
            image::imageops::crop_imm(&image, left, top, width, height).to_image()
        }
        Some(_) | None => image,
    };
    let (first, second) = (crop(read(a)?), crop(read(b)?));
    let mut lines = vec![
        format!("a\t{}\t{}x{}", a.display(), first.width(), first.height()),
        format!("b\t{}\t{}x{}", b.display(), second.width(), second.height()),
    ];
    match difference(&first, &second) {
        Some(found) => lines.extend([
            format!("pixels differing\t{}", found.pixels),
            format!("mean difference\t{:.3}", found.mean),
            format!("largest difference\t{}", found.max),
        ]),
        None => lines.push("sizes differ: no pixel comparison".to_owned()),
    }
    if let Some((ssim, rms)) = structure(&first, &second) {
        lines.extend([format!("ssim\t{ssim:.4}"), format!("rms\t{rms:.3}")]);
    }
    Ok(lines)
}
