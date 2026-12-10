//! An rTexture's pixels as RGBA images, one per array layer (a cube map's faces) of a mip
//! level, and the PNG codec a renderer decodes them with.

use ddon_client::Layout;
use ddon_client::texture::{Header, Image, ShFactor, TYPE_CUBE, Texture};
use ddon_export::texture::{
    self, ConvertError, Coverage, Fidelity, MtFormat, Picture, PixelHash, Pixels, Pngs, Transform,
    decode_png, encode_png,
};
use image::RgbaImage;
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

/// A BC3 block whose sixteen pixels share `alpha` and RGB565 `color`.
fn bc3(alpha: u8, color: u16) -> Vec<u8> {
    let mut block = vec![alpha, alpha, 0, 0, 0, 0, 0, 0];
    block.extend(bc1(color));
    block
}

/// A 4×4 `format` texture holding one BC3 `block`.
fn ycca_texture(format: u8, block: Vec<u8>) -> Texture {
    Texture::V209d(Image {
        header: Header {
            attr: 0,
            prebias: 0,
            kind: 2,
            level_count: 1,
            width: 4,
            height: 4,
            array_count: 1,
            format,
            depth: 1,
            auto_resize: false,
            render_target: false,
            use_vtf: false,
        },
        sh_factor: None,
        subresources: vec![block],
    })
}

/// A BC3 block whose sixteen pixels have alpha `127` and green `127` (`(2 * 130 + 121) / 3`).
fn bc3_neutral_nm2() -> Vec<u8> {
    let mut block = vec![127, 127, 0, 0, 0, 0, 0, 0];
    let [low0, high0] = 0x0400_u16.to_le_bytes();
    let [low1, high1] = 0x03c0_u16.to_le_bytes();
    block.extend([low0, high0, low1, high1, 0xaa, 0xaa, 0xaa, 0xaa]);
    block
}

#[rstest]
#[case::neutral_127(bc3_neutral_nm2(), [127, 127, 255, 255])]
#[case::extreme_x_and_y(bc3(255, RED | BLUE), [255, 0, 128, 255])]
fn nm2_decodes_with_127_bias_and_z_clamp(#[case] block: Vec<u8>, #[case] expected: [u8; 4]) {
    let texture = ycca_texture(31, block);
    let image = texture::image_of(&texture).expect("has layout");
    let images = Pixels::of(image, Layout::Pc)
        .and_then(|pixels| pixels.images_as(0, Coverage::Colour))
        .expect("decodes");
    assert_eq!(images[0].get_pixel(0, 0).0, expected);
}

#[rstest]
#[case::grayscale(25, bc1(GREEN), [255, 255, 255, 255])]
#[case::nm2(31, bc3_neutral_nm2(), [127, 127, 255, 255])]
fn bcx_png_import_reports_encoded_fidelity(
    #[case] format: u8,
    #[case] block: Vec<u8>,
    #[case] pixel: [u8; 4],
) {
    let like = ycca_texture(format, block);
    let png = encode_png(&RgbaImage::from_pixel(4, 4, image::Rgba(pixel))).expect("encodes png");
    let imported = texture::import(
        Picture::Png(Pngs {
            files: &[png],
            recorded: &[],
            coverage: Coverage::Colour,
        }),
        &like,
        Layout::Pc,
    )
    .expect("imports");
    assert_eq!(imported.fidelity, Fidelity::Encoded);
}

#[rstest]
#[case::linear(42)]
#[case::srgb(43)]
fn ycca_formats_use_ycbcr_transform(#[case] code: u8) {
    assert_eq!(
        MtFormat::of(code).map(|format| format.transform),
        Some(Transform::YCbCr)
    );
}

#[rstest]
#[case::neutral_chroma_white_alpha_zero(43, bc3(255, 0x780f), Coverage::Colour, [255, 255, 255, 0])]
#[case::neutral_chroma_mid_y_full_alpha(42, bc3(128, 0x7fef), Coverage::Colour, [128, 128, 128, 255])]
#[case::neutral_chroma_black_half_alpha(43, bc3(0, 0x7c0f), Coverage::Colour, [0, 0, 0, 130])]
#[case::saturated_cr_and_clamped_cb(43, bc3(200, RED | GREEN), Coverage::Colour, [255, 148, 0, 255])]
#[case::saturated_cb_and_clamped_cr(43, bc3(100, GREEN | BLUE), Coverage::Colour, [0, 142, 255, 255])]
#[case::coverage_alpha_uses_stored_green_and_ignores_chroma(43, bc3(200, 0x8410), Coverage::Alpha, [255, 255, 255, 130])]
fn ycca_decodes_with_ycbcr_and_coverage(
    #[case] format: u8,
    #[case] block: Vec<u8>,
    #[case] coverage: Coverage,
    #[case] expected: [u8; 4],
) {
    let texture = ycca_texture(format, block);
    let image = texture::image_of(&texture).expect("has layout");
    let images = Pixels::of(image, Layout::Pc)
        .and_then(|pixels| pixels.images_as(0, coverage))
        .expect("decodes");
    assert_eq!(images[0].get_pixel(0, 0).0, expected);
}

#[rstest]
#[case::white_with_alpha(43, [255, 255, 255, 200], Coverage::Colour)]
#[case::black_with_alpha(42, [0, 0, 0, 50], Coverage::Colour)]
#[case::pure_red(43, [255, 0, 0, 255], Coverage::Colour)]
#[case::pure_green(43, [0, 255, 0, 255], Coverage::Colour)]
#[case::pure_blue(43, [0, 0, 255, 255], Coverage::Colour)]
#[case::warm_gold(43, [199, 177, 119, 250], Coverage::Colour)]
#[case::coverage_alpha_writes_neutral_123_chroma(43, [255, 255, 255, 130], Coverage::Alpha)]
fn ycca_round_trips_through_png_with_encoded_fidelity(
    #[case] format: u8,
    #[case] pixel: [u8; 4],
    #[case] coverage: Coverage,
) {
    let like = ycca_texture(format, bc3(0, 0x7c0f));
    let png = encode_png(&RgbaImage::from_pixel(4, 4, image::Rgba(pixel))).expect("encodes png");
    let imported = texture::import(
        Picture::Png(Pngs {
            files: &[png],
            recorded: &[],
            coverage,
        }),
        &like,
        Layout::Pc,
    )
    .expect("imports");
    assert_eq!(imported.fidelity, Fidelity::Encoded);

    let redecoded = Pixels::of(
        texture::image_of(&imported.texture).expect("has layout"),
        Layout::Pc,
    )
    .and_then(|pixels| pixels.images_as(0, Coverage::Colour))
    .expect("redecodes");
    let actual = redecoded[0].get_pixel(0, 0).0;
    let max_diff = pixel
        .into_iter()
        .zip(actual)
        .map(|(a, b)| a.abs_diff(b))
        .max()
        .unwrap_or(0);
    let limit = if coverage == Coverage::Alpha { 0 } else { 8 };
    assert!(
        max_diff <= limit,
        "pixel {pixel:?} -> {actual:?} (max diff {max_diff}, limit {limit})"
    );
}

#[test]
fn decode_mip_matches_pixels_images_as_for_layers_mips_and_padded_rows() {
    let cube = image(8, 6, 3, &[RED, GREEN, BLUE, RED, GREEN, BLUE]);
    for mip in 0..3 {
        let via_pixels = Pixels::of(&cube, Layout::Pc)
            .and_then(|pixels| pixels.images_as(mip, Coverage::Colour))
            .expect("decodes via Pixels::of");
        let (format, via_mip) =
            Pixels::decode_mip(&cube, Layout::Pc, mip, Coverage::Colour).expect("decodes mip");
        assert_eq!(format.name, "BC1_UNORM");
        assert_eq!(via_mip, via_pixels);
    }

    // R8_UNORM 3×3 (width 3 padded to pitch 4, 2 mips).
    let padded = Image {
        header: Header {
            attr: 0,
            prebias: 0,
            kind: 2,
            level_count: 2,
            width: 3,
            height: 3,
            array_count: 1,
            format: 44,
            depth: 1,
            auto_resize: false,
            render_target: false,
            use_vtf: false,
        },
        sh_factor: None,
        subresources: vec![
            vec![10, 20, 30, 0, 40, 50, 60, 0, 70, 80, 90, 0],
            vec![99, 0, 0, 0],
        ],
    };
    for mip in 0..2 {
        let via_pixels = Pixels::of(&padded, Layout::Pc)
            .and_then(|pixels| pixels.images_as(mip, Coverage::Colour))
            .expect("decodes padded via Pixels::of");
        let (_, via_mip) =
            Pixels::decode_mip(&padded, Layout::Pc, mip, Coverage::Colour).expect("decodes padded");
        assert_eq!(via_mip, via_pixels);
    }
    assert_eq!(
        Pixels::decode_mip(&padded, Layout::Pc, 2, Coverage::Colour).err(),
        Some(ConvertError::Mip { mip: 2, levels: 2 })
    );
}

#[test]
fn decode_mip_decodes_volume_texture_mips_without_truncation() {
    // 4x4x4 R8G8B8A8_UNORM volume texture (format 7) with 3 mips (4x4x4, 2x2x2, 1x1x1).
    let volume = Image {
        header: Header {
            attr: 0,
            prebias: 0,
            kind: 3,
            level_count: 3,
            width: 4,
            height: 4,
            array_count: 1,
            format: 7,
            depth: 4,
            auto_resize: false,
            render_target: false,
            use_vtf: false,
        },
        sh_factor: None,
        subresources: vec![
            vec![0xaa; 4 * 4 * 4 * 4],
            vec![0xbb; 2 * 2 * 2 * 4],
            vec![0xcc; 4],
        ],
    };
    let pixels = Pixels::of(&volume, Layout::Pc).expect("volume pixels decode");
    for mip in 0..3 {
        let via_pixels = pixels.images(mip).expect("Pixels::images");
        let (format, via_mip) =
            Pixels::decode_mip(&volume, Layout::Pc, mip, Coverage::Colour).expect("decode_mip");
        assert_eq!(format.name, "R8G8B8A8_UNORM");
        assert_eq!(via_mip, via_pixels);
    }
}

#[test]
fn streaming_pixel_hash_matches_known_digest_and_tracks_dimensions() {
    let single = RgbaImage::from_raw(1, 1, vec![1, 2, 3, 4]).unwrap_or_default();
    // SHA-256 of 1u32.to_le_bytes() || 1u32.to_le_bytes() || [1, 2, 3, 4].
    assert_eq!(
        PixelHash::of(&single).0,
        "47be0ce84d230de92e1ac78e275c9dd974b56567686eb2f2653b9ebd43b91125"
    );

    let wide = RgbaImage::from_raw(2, 1, vec![10, 20, 30, 40, 50, 60, 70, 80]).unwrap_or_default();
    let tall = RgbaImage::from_raw(1, 2, vec![10, 20, 30, 40, 50, 60, 70, 80]).unwrap_or_default();
    assert_ne!(PixelHash::of(&wide), PixelHash::of(&tall));
}

#[test]
fn gpu_texture_passes_native_bcn_through_and_decodes_channel_transforms() {
    use ddon_client::texture::Texture;
    use ddon_export::texture::{BcFormat, GpuTexture, decode_bc_to_rgba8, gpu_texture};

    // 8x8 BC1_UNORM_SRGB (format 20) with 4 mips (8x8, 4x4, 2x2, 1x1).
    let mut red_block = [0u8; 8];
    red_block[0..2].copy_from_slice(&0xF800_u16.to_le_bytes());
    red_block[2..4].copy_from_slice(&0xF800_u16.to_le_bytes());
    let bc1_tex = Texture::V209d(Image {
        header: Header {
            attr: 0,
            prebias: 0,
            kind: 2,
            level_count: 4,
            width: 8,
            height: 8,
            array_count: 1,
            format: 20,
            depth: 1,
            auto_resize: false,
            render_target: false,
            use_vtf: false,
        },
        sh_factor: None,
        subresources: vec![
            red_block.repeat(4),
            red_block.to_vec(),
            red_block.to_vec(),
            red_block.to_vec(),
        ],
    });
    let full = gpu_texture(&bc1_tex, Layout::Pc, None).expect("full bc1");
    assert!(matches!(
        full,
        GpuTexture::Compressed {
            width: 8,
            height: 8,
            format: BcFormat::Bc1,
            srgb: true,
            ref mips,
        } if mips.len() == 4
    ));
    let capped = gpu_texture(&bc1_tex, Layout::Pc, Some(4)).expect("capped bc1");
    assert!(matches!(capped, GpuTexture::Compressed { .. }));
    if let GpuTexture::Compressed {
        width,
        height,
        format,
        srgb,
        mips,
    } = capped
    {
        assert_eq!((width, height, format, srgb), (4, 4, BcFormat::Bc1, true));
        assert_eq!(mips.len(), 3);
        let rgba = decode_bc_to_rgba8(width, height, format, &mips[0]).expect("decodes");
        assert_eq!(&rgba[0..4], &[255, 0, 0, 255]);
    }

    // BCX_GRAYSCALE (format 25) requires channel transform -> decodes to Rgba8.
    let grayscale_tex = Texture::V209d(Image {
        header: Header {
            attr: 0,
            prebias: 0,
            kind: 2,
            level_count: 1,
            width: 4,
            height: 4,
            array_count: 1,
            format: 25,
            depth: 1,
            auto_resize: false,
            render_target: false,
            use_vtf: false,
        },
        sh_factor: None,
        subresources: vec![red_block.to_vec()],
    });
    let transformed = gpu_texture(&grayscale_tex, Layout::Pc, None).expect("grayscale decodes");
    assert!(matches!(
        transformed,
        GpuTexture::Rgba8 {
            width: 4,
            height: 4,
            srgb: false,
            ..
        }
    ));
}
