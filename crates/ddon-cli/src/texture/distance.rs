//! How far a texture lies from the PNG image it was built from: the texture's first level
//! decoded again, beside the image, texel by texel.

use super::format::{Coverage, Pixels};
use super::{decode_png, image_of};
use ddon_client::Layout;
use ddon_client::texture::Texture;

/// A texture beside the image it was built from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Distance {
    /// The image's texels.
    pub(crate) texels: usize,
    /// The texels with a channel that is not the image's.
    pub(crate) differing: usize,
    /// The largest difference of one channel, in its 255 levels.
    pub(crate) largest: u8,
}

/// The first layer of `texture` beside the PNG file `png`.
pub(crate) fn distance(png: &[u8], texture: &Texture, layout: Layout) -> Result<Distance, String> {
    let wanted = decode_png(png).map_err(|error| error.to_string())?;
    let image = image_of(texture).map_err(|error| error.to_string())?;
    let shown = Pixels::of(image, layout)
        .and_then(|pixels| pixels.images_as(0, Coverage::Colour))
        .map_err(|error| error.to_string())?;
    let found = shown.first().ok_or("the texture has no layer")?;
    if found.dimensions() != wanted.dimensions() {
        return Err(format!(
            "the image is {} by {}, the texture {} by {}",
            wanted.width(),
            wanted.height(),
            found.width(),
            found.height()
        ));
    }
    let mut distance = Distance {
        texels: 0,
        differing: 0,
        largest: 0,
    };
    for (wanted, found) in wanted.pixels().zip(found.pixels()) {
        let apart = wanted
            .0
            .iter()
            .zip(found.0)
            .map(|(a, b)| a.abs_diff(b))
            .max()
            .unwrap_or(0);
        distance.texels += 1;
        distance.differing += usize::from(apart != 0);
        distance.largest = distance.largest.max(apart);
    }
    Ok(distance)
}
