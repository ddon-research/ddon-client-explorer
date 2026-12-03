//! `compare-png <a> <b>`: how far two pictures differ, for a picture check by eye and by
//! number: each one's size, then, when the sizes match, the pixels that differ, the mean
//! absolute difference per channel and the largest.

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

/// The comparison's report lines for the files `a` and `b`.
pub fn run(a: &Path, b: &Path) -> Result<Vec<String>> {
    let read = |path: &Path| {
        image::open(path)
            .map(|image| image.to_rgba8())
            .with_context(|| format!("{} does not read as a picture", path.display()))
    };
    let (first, second) = (read(a)?, read(b)?);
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
    Ok(lines)
}
