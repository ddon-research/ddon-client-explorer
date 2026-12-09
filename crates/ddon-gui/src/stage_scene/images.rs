//! A stage's images on the device: each image larger than [`STAGE_IMAGE_SIDE`] halved until it
//! fits, as its file is built, and an image two files hold added to the stage's scene once.

use ddon_render::{CompressedImage, Image, Scene};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

/// The longest side of an image a stage draws, in pixels: a larger one is halved until it
/// fits.
pub const STAGE_IMAGE_SIDE: u32 = 1024;

/// `scene` with each uncompressed image larger than `side` pixels halved until it fits.
pub fn fit_images(mut scene: Scene, side: u32) -> Scene {
    for (idx, image) in scene.images.iter_mut().enumerate() {
        let is_compressed = scene
            .compressed_images
            .get(idx)
            .is_some_and(Option::is_some);
        if !is_compressed && let Some(fitted) = fitted(image, side) {
            *image = fitted;
        }
    }
    scene
}

/// `image` halved, each pixel the mean of the two by two it covers, until neither side is
/// longer than `side`; `None` where it fits already, or its pixels do not fill it.
pub fn fitted(image: &Image, side: u32) -> Option<Image> {
    let mut current = None::<Image>;
    loop {
        let shown = current.as_ref().unwrap_or(image);
        if shown.width <= side.max(1) && shown.height <= side.max(1) {
            return current;
        }
        current = Some(halved(shown)?);
    }
}

/// `image` at half its width and height, at least one pixel each.
fn halved(image: &Image) -> Option<Image> {
    let (width, height) = (
        usize::try_from(image.width).ok()?,
        usize::try_from(image.height).ok()?,
    );
    if image.pixels.len() != width.checked_mul(height)?.checked_mul(4)? {
        return None;
    }
    let (half_width, half_height) = ((width / 2).max(1), (height / 2).max(1));
    let mut pixels = Vec::with_capacity(half_width * half_height * 4);
    for y in 0..half_height {
        let rows = [(2 * y).min(height - 1), (2 * y + 1).min(height - 1)];
        for x in 0..half_width {
            let columns = [(2 * x).min(width - 1), (2 * x + 1).min(width - 1)];
            for channel in 0..4 {
                let mut sum = 2_u32;
                for row in rows {
                    for column in columns {
                        sum += u32::from(*image.pixels.get((row * width + column) * 4 + channel)?);
                    }
                }
                pixels.push(u8::try_from(sum / 4).ok()?);
            }
        }
    }
    Some(Image {
        width: u32::try_from(half_width).ok()?,
        height: u32::try_from(half_height).ok()?,
        pixels,
    })
}

/// Content hash for `scene`'s image `idx`, hashing compressed mip payloads when present.
pub(super) fn hash_scene_image(scene: &Scene, idx: usize) -> u64 {
    let mut hasher = DefaultHasher::new();
    if let Some(Some(comp)) = scene.compressed_images.get(idx) {
        (comp.width, comp.height, comp.format, &comp.mips).hash(&mut hasher);
    } else if let Some(image) = scene.images.get(idx) {
        (image.width, image.height, &image.pixels).hash(&mut hasher);
    }
    hasher.finish()
}

/// Precomputed content hashes for every image in `scene`.
pub(super) fn image_hashes(scene: &Scene) -> Vec<u64> {
    (0..scene.images.len())
        .map(|idx| hash_scene_image(scene, idx))
        .collect()
}

struct SeenImage<'a>(&'a Image, Option<&'a CompressedImage>, usize);

/// The images added to a stage's scene, by their pixels' hash, so an image two files hold is
/// added once.
#[derive(Default)]
pub(super) struct Images<'a> {
    seen: HashMap<u64, Vec<SeenImage<'a>>>,
    /// How many images were found added already.
    pub(super) shared: usize,
}

impl<'a> Images<'a> {
    /// The place in `scene`'s images of `(image, compressed)`, using a precomputed `hash`.
    pub(super) fn add_with_hash(
        &mut self,
        scene: &mut Scene,
        image: &'a Image,
        compressed: Option<&'a CompressedImage>,
        hash: u64,
    ) -> usize {
        let found = self.seen.entry(hash).or_default();
        if let Some(SeenImage(_, _, at)) = found
            .iter()
            .find(|SeenImage(seen, seen_comp, _)| *seen == image && *seen_comp == compressed)
        {
            self.shared += 1;
            return *at;
        }
        let at = scene.images.len();
        scene.images.push(image.clone());
        scene.compressed_images.push(compressed.cloned());
        found.push(SeenImage(image, compressed, at));
        at
    }
}
