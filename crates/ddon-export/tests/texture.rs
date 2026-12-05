//! An rTexture's pixels as RGBA images, one per array layer (a cube map's faces) of a mip
//! level, and the PNG codec a renderer decodes them with.

use ddon_client::Layout;
use ddon_client::texture::{Header, Image, ShFactor, TYPE_CUBE};
use ddon_export::texture::{ConvertError, PixelHash, Pixels, decode_png, encode_png};
use rstest::rstest;

/// A BC1 block whose sixteen pixels are all `color` (RGB 5:6:5).
fn bc1(color: u16) -> Vec<u8> {
    let [low, high] = color.to_le_bytes();
    vec![low, high, low, high, 0, 0, 0, 0]
}

/// A BC1 (format 19) image of `width`×4 pixels in `layers` layers of `levels` levels, layer
/// `n`'s every subresource of `colors[n]`.
fn image(width: u16, layers: u8, levels: u8, colors: &[u16]) -> Image {
    let cube = layers == 6;
    let header = Header {
        attr: 0,
        prebias: 0,
        kind: if cube { TYPE_CUBE } else { 2 },
        level_count: levels,
        width,
        height: 4,
        array_count: layers,
        format: 19,
        depth: 1,
        auto_resize: false,
        render_target: false,
        use_vtf: false,
    };
    let blocks = |level: u8| usize::from((width >> level).max(1)).div_ceil(4);
    let subresources = colors
        .iter()
        .take(usize::from(layers))
        .flat_map(|&color| (0..levels).map(move |level| bc1(color).repeat(blocks(level))))
        .collect();
    Image {
        header,
        sh_factor: cube.then_some(ShFactor {
            r: [0.0; 9],
            g: [0.0; 9],
            b: [0.0; 9],
        }),
        subresources,
    }
}

const RED: u16 = 0xf800;
const GREEN: u16 = 0x07e0;
const BLUE: u16 = 0x001f;

/// Each layer's extent and its first pixel, of mip `mip`.
fn layers(image: &Image, mip: u32) -> Result<Vec<(u32, u32, [u8; 4])>, ConvertError> {
    let images = Pixels::of(image, Layout::Pc)?.images(mip)?;
    Ok(images
        .iter()
        .map(|layer| (layer.width(), layer.height(), layer.get_pixel(0, 0).0))
        .collect())
}

#[rstest]
#[case::one_layer_mip_0(image(8, 1, 2, &[RED]), 0, Ok(vec![(8, 4, [255, 0, 0, 255])]))]
#[case::one_layer_mip_1(image(8, 1, 2, &[RED]), 1, Ok(vec![(4, 2, [255, 0, 0, 255])]))]
#[case::two_layers(
    image(4, 2, 1, &[GREEN, BLUE]),
    0,
    Ok(vec![(4, 4, [0, 255, 0, 255]), (4, 4, [0, 0, 255, 255])])
)]
#[case::a_cube_map_s_six_faces(
    image(4, 6, 1, &[RED, GREEN, BLUE, RED, GREEN, BLUE]),
    0,
    Ok([[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]].repeat(2).into_iter().map(|rgba| (4, 4, rgba)).collect())
)]
#[case::a_mip_past_the_levels(image(4, 1, 1, &[RED]), 1, Err(ConvertError::Mip { mip: 1, levels: 1 }))]
fn each_layer_of_a_mip_decodes_to_rgba(
    #[case] image: Image,
    #[case] mip: u32,
    #[case] expected: Result<Vec<(u32, u32, [u8; 4])>, ConvertError>,
) {
    assert_eq!(layers(&image, mip), expected);
}

#[test]
fn a_png_decodes_to_the_pixels_it_was_encoded_from() {
    let images = Pixels::of(&image(8, 1, 1, &[GREEN]), Layout::Pc)
        .and_then(|pixels| pixels.images(0))
        .unwrap_or_default();
    let image = images.first().cloned().unwrap_or_default();
    let back = encode_png(&image)
        .map_err(ConvertError::Codec)
        .and_then(|png| decode_png(&png));
    assert_eq!(back.as_ref().map(PixelHash::of), Ok(PixelHash::of(&image)));
    assert_eq!(back.map(|back| back.dimensions()), Ok((8, 4)));
}
