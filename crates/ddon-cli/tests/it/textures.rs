//! `texture` through the CLI's `run`: synthetic textures the schema writes, one per format
//! class, converted in a temporary folder of each test's own and read back.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client::Layout;
use ddon_client::core::{Resource, Rest};
use ddon_client::texture::{Header, Image, ShFactor, TYPE_CUBE, Texture};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use ddon_export::texture::Coverage;
use rstest::rstest;
use std::path::Path;
use tempfile::TempDir;

/// A BC1 block whose sixteen pixels are all `color` (RGB 5:6:5): both endpoints the colour,
/// every index 0.
fn bc1(color: u16) -> Vec<u8> {
    let [low, high] = color.to_le_bytes();
    vec![low, high, low, high, 0, 0, 0, 0]
}

/// A BC3 block of `alpha` and `color` in every pixel.
fn bc3(alpha: u8, color: u16) -> Vec<u8> {
    let mut block = vec![alpha, alpha, 0, 0, 0, 0, 0, 0];
    block.extend(bc1(color));
    block
}

/// A BC3 block whose sixteen pixels have alpha `127` and green `127` (`(2 * 130 + 121) / 3`).
fn bc3_neutral_nm2() -> Vec<u8> {
    let mut block = vec![127, 127, 0, 0, 0, 0, 0, 0];
    let [low0, high0] = 0x0400_u16.to_le_bytes();
    let [low1, high1] = 0x03c0_u16.to_le_bytes();
    block.extend([low0, high0, low1, high1, 0xaa, 0xaa, 0xaa, 0xaa]);
    block
}

const RED: u16 = 0xf800;
const GREEN: u16 = 0x07e0;
const BLUE: u16 = 0x001f;

/// A 4×4 texture of `format` in `layers` layers of `levels` levels, each subresource `pixels`.
fn texture(format: u8, layers: u8, levels: u8, pixels: &[u8]) -> Texture {
    Texture::V209d(image(format, layers, levels, pixels))
}

/// [`texture`]'s image.
fn image(format: u8, layers: u8, levels: u8, pixels: &[u8]) -> Image {
    let cube = layers == 6;
    let header = Header {
        attr: 0,
        prebias: 0,
        kind: if cube { TYPE_CUBE } else { 2 },
        level_count: levels,
        width: 4,
        height: 4,
        array_count: layers,
        format,
        depth: 1,
        auto_resize: false,
        render_target: false,
        use_vtf: false,
    };
    let count = usize::from(layers) * usize::from(levels);
    Image {
        header,
        sh_factor: cube.then_some(ShFactor {
            r: [0.0; 9],
            g: [0.0; 9],
            b: [0.0; 9],
        }),
        subresources: vec![pixels.to_vec(); count],
    }
}

fn write_tex(folder: &Path, name: &str, texture: &Texture) {
    let path = folder.join(name);
    std::fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
    let bytes = texture.write(Layout::Pc).expect("the texture writes");
    std::fs::write(path, bytes).expect("the file writes");
}

fn run_args(args: &[&str]) -> (Result<(), Failure>, String) {
    let context = Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: ClientFolder::Unavailable(Unavailable::NotNamed),
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    };
    let mut out = Vec::new();
    let argv = std::iter::once("ddon-client-explorer").chain(args.iter().copied());
    let result = run(argv, &context, &mut out);
    (result, String::from_utf8(out).expect("UTF-8"))
}

fn text(path: &Path) -> &str {
    path.to_str().expect("a UTF-8 temporary path")
}

/// Converts `texture` to PNG and returns the first pixel of each image written.
fn png_pixels(texture: &Texture, mip: &str) -> (Result<(), Failure>, String, Vec<[u8; 4]>) {
    let root = TempDir::new().expect("a temporary folder");
    write_tex(root.path(), "in/t.tex", texture);
    let out = root.path().join("out");
    let input = root.path().join("in/t.tex");
    let (result, output) = run_args(&[
        "texture",
        text(&input),
        "--to",
        "png",
        "--mip",
        mip,
        "--out",
        text(&out),
    ]);
    let layers = texture
        .image()
        .map_or(0, |image| usize::from(image.header.array_count));
    let names: Vec<String> = if layers == 1 {
        vec!["t.png".to_owned()]
    } else {
        (0..layers).map(|layer| format!("t.{layer}.png")).collect()
    };
    let pixels = names
        .iter()
        .filter_map(|name| image::open(out.join(name)).ok())
        .map(|image| image.to_rgba8().get_pixel(0, 0).0)
        .collect();
    (result, output, pixels)
}

#[rstest]
#[case::bc1(20, bc1(RED), [255, 0, 0, 255], "BC1_UNORM_SRGB")]
#[case::bc3(24, bc3(77, GREEN), [0, 255, 0, 77], "BC3_UNORM_SRGB")]
#[case::grayscale_from_green(25, bc1(GREEN), [255, 255, 255, 255], "BCX_GRAYSCALE")]
#[case::nm2_x_in_alpha_y_in_green(31, bc3(255, RED | BLUE), [255, 0, 128, 255], "BCX_NM2")]
#[case::nm2_neutral_127(31, bc3_neutral_nm2(), [127, 127, 255, 255], "BCX_NM2")]
#[case::nh_kept_as_decoded(37, bc3(9, BLUE), [0, 0, 255, 9], "BCX_NH")]
#[case::ycca_y_in_alpha(43, bc3(200, RED | GREEN), [255, 148, 0, 255], "BCX_YCCA_SRGB")]
#[case::bgra8(40, [1, 2, 3, 4].repeat(16), [3, 2, 1, 4], "B8G8R8A8_UNORM_SRGB")]
#[case::r32_float(14, 1.0f32.to_le_bytes().repeat(16), [255, 255, 255, 255], "R32_FLOAT")]
fn each_format_class_converts_to_png(
    #[case] format: u8,
    #[case] pixels: Vec<u8>,
    #[case] expected: [u8; 4],
    #[case] name: &str,
) {
    let (result, output, found) = png_pixels(&texture(format, 1, 1, &pixels), "0");
    assert!(result.is_ok(), "{output}");
    assert_eq!(output, format!("format\t{name}\t1\nconverted\t1\n"));
    assert_eq!(found, vec![expected]);
}

#[test]
fn a_cube_map_writes_one_png_per_face() {
    let (result, output, found) = png_pixels(&texture(19, 6, 2, &bc1(BLUE)), "1");
    assert!(result.is_ok(), "{output}");
    assert_eq!(found, vec![[0, 0, 255, 255]; 6]);
}

#[rstest]
#[case::an_unknown_format(texture(1, 1, 1, &[0; 64]), "0", "format 1 is not one `texture` converts")]
#[case::a_short_subresource(
    texture(19, 1, 1, &[0; 7]),
    "0",
    "subresource 0 holds 7 bytes, not the 8 its format's size takes"
)]
#[case::padded_rows_of_the_wrong_size(
    texture(44, 1, 3, &[0; 16]),
    "0",
    "subresource 1 holds 16 bytes, not the 8 its format's size takes"
)]
#[case::no_level(texture(19, 1, 0, &[]), "0", "the texture has no pixels")]
#[case::a_mip_past_the_levels(texture(19, 1, 1, &bc1(RED)), "1", "mip 1 is past the texture's 1 levels")]
#[case::a_version_kept_as_bytes(
    Texture::Unknown { version: 0x209c, bytes: Rest(vec![0; 10]) },
    "0",
    "version 0x209c has no layout here: its file is kept as bytes"
)]
fn a_texture_that_does_not_convert_is_a_finding(
    #[case] texture: Texture,
    #[case] mip: &str,
    #[case] why: &str,
) {
    let (result, output, found) = png_pixels(&texture, mip);
    assert!(matches!(result, Err(Failure::Findings(1))), "{output}");
    assert!(output.starts_with("converted\t0\nfinding\t"), "{output}");
    assert!(output.contains(why), "{output}");
    assert_eq!(found, Vec::<[u8; 4]>::new());
}

/// The DXGI format a DDS file names, in its DX10 header after the 128-byte legacy one.
fn dxgi_format(dds: &[u8]) -> u32 {
    u32::from_le_bytes(dds[128..132].try_into().expect("four bytes"))
}

#[rstest]
#[case::bc1_srgb(20, 1, 72)]
#[case::grayscale_as_bc1(25, 1, 71)]
#[case::a_cube_map(25, 6, 71)]
fn a_dds_holds_every_subresource_behind_a_dxgi_header(
    #[case] format: u8,
    #[case] layers: u8,
    #[case] dxgi: u32,
) {
    let root = TempDir::new().expect("a temporary folder");
    let source = texture(format, layers, 3, &bc1(RED));
    write_tex(root.path(), "in/deep/t.tex", &source);
    write_tex(root.path(), "in/deep/other.TEX", &source);
    std::fs::write(root.path().join("in/notes.txt"), b"no texture").expect("a file");
    let out = root.path().join("out");
    let input = root.path().join("in");
    let args = ["texture", text(&input), "--to", "dds", "--out", text(&out)];
    let (result, output) = run_args(&args);
    assert!(result.is_ok(), "{output}");
    assert!(output.ends_with("\t2\nconverted\t2\n"), "{output}");
    let dds = std::fs::read(out.join("deep/t.dds")).expect("the DDS is written");
    assert!(out.join("deep/other.dds").is_file());
    assert_eq!(&dds[..4], b"DDS ");
    assert_eq!(dxgi_format(&dds), dxgi);
    let data = source.image().expect("an image").subresources.concat();
    assert_eq!(dds.len(), 4 + 124 + 20 + data.len());
    assert!(dds.ends_with(&data));
}

#[test]
fn a_file_that_is_not_a_texture_is_a_finding() {
    let root = TempDir::new().expect("a temporary folder");
    let input = root.path().join("bad.tex");
    std::fs::write(&input, b"DDS ").expect("a file");
    let out = root.path().join("out");
    let (result, output) = run_args(&["texture", text(&input), "--to", "dds", "--out", text(&out)]);
    assert!(matches!(result, Err(Failure::Findings(1))), "{output}");
    assert!(
        output.contains("the magic is 542327876 at byte 0x0"),
        "{output}"
    );
}

#[test]
fn a_missing_input_folder_entry_is_a_finding() {
    let root = TempDir::new().expect("a temporary folder");
    let input = root.path().join("none.tex");
    let out = root.path().join("out");
    let (result, output) = run_args(&["texture", text(&input), "--to", "png", "--out", text(&out)]);
    assert!(matches!(result, Err(Failure::Findings(1))), "{output}");
    assert!(output.contains("not read: "), "{output}");
}

#[test]
fn padded_rows_go_to_the_dds_without_their_padding() {
    // R8: mip 0 is 4 bytes a row, mip 1 two bytes and mip 2 one, each row padded to four.
    let source = Texture::V209d(Image {
        subresources: vec![
            (0..16).collect(),
            vec![20, 21, 0xee, 0xee, 22, 23, 0xee, 0xee],
            vec![30, 0xee, 0xee, 0xee],
        ],
        ..image(44, 1, 3, &[])
    });
    let root = TempDir::new().expect("a temporary folder");
    write_tex(root.path(), "t.tex", &source);
    let out = root.path().join("out");
    let input = root.path().join("t.tex");
    let (result, output) = run_args(&["texture", text(&input), "--to", "dds", "--out", text(&out)]);
    assert!(result.is_ok(), "{output}");
    let dds = std::fs::read(out.join("t.dds")).expect("the DDS is written");
    let mut data: Vec<u8> = (0..16).collect();
    data.extend([20, 21, 22, 23, 30]);
    assert_eq!(dds.len(), 4 + 124 + 20 + data.len());
    assert!(dds.ends_with(&data));
}

#[rstest]
#[case::grayscale(
    25,
    bc1(RED),
    "BCX_GRAYSCALE on the PS4: `nDraw::Texture::getGPUFormatType` stores it as Gnm's BC4"
)]
#[case::nm2(
    31,
    bc3(9, RED),
    "BCX_NM2 on the PS4: `nDraw::Texture::getGPUFormatType` stores it as Gnm's BC5"
)]
fn a_ps4_block_format_the_pc_reads_otherwise_is_refused(
    #[case] format: u8,
    #[case] pixels: Vec<u8>,
    #[case] why: &str,
) {
    let root = TempDir::new().expect("a temporary folder");
    let bytes = texture(format, 1, 1, &pixels)
        .write(Layout::Ps4)
        .expect("the texture writes");
    let input = root.path().join("t.tex");
    std::fs::write(&input, bytes).expect("the file writes");
    let out = root.path().join("out");
    let args = [
        "texture",
        text(&input),
        "--to",
        "dds",
        "--layout",
        "ps4",
        "--out",
        text(&out),
    ];
    let (result, output) = run_args(&args);
    assert!(matches!(result, Err(Failure::Findings(1))), "{output}");
    assert!(output.contains(why), "{output}");
    assert!(!out.exists());
}

#[test]
fn inputs_whose_outputs_would_be_one_file_are_refused() {
    let root = TempDir::new().expect("a temporary folder");
    let source = texture(19, 1, 1, &bc1(RED));
    write_tex(root.path(), "a/t.tex", &source);
    write_tex(root.path(), "b/T.tex", &source);
    write_tex(root.path(), "b/other.tex", &source);
    let (a, b, other) = (
        root.path().join("a/t.tex"),
        root.path().join("b/T.tex"),
        root.path().join("b/other.tex"),
    );
    let out = root.path().join("out");
    let args = [
        "texture",
        text(&a),
        text(&b),
        text(&other),
        "--to",
        "dds",
        "--out",
        text(&out),
    ];
    let (result, output) = run_args(&args);
    assert!(matches!(result, Err(Failure::Findings(2))), "{output}");
    assert!(
        output.starts_with("format\tBC1_UNORM\t1\nconverted\t1\nfinding\t"),
        "{output}"
    );
    assert!(output.contains("would also be"), "{output}");
    let written: Vec<_> = std::fs::read_dir(&out).expect("the output").collect();
    assert_eq!(written.len(), 1);
    assert!(out.join("other.dds").is_file());
}

/// Runs `texture <pictures> --from <from> --like like.tex --out back.tex` in a folder of its
/// own; returns the result, the output and `back.tex`'s bytes if it was written.
fn import_args(
    like: &Texture,
    from: &str,
    pictures: &[Vec<u8>],
) -> (Result<(), Failure>, String, Option<Vec<u8>>) {
    let root = TempDir::new().expect("a temporary folder");
    write_tex(root.path(), "like.tex", like);
    let names: Vec<_> = (0..pictures.len())
        .map(|index| root.path().join(format!("picture.{index}.{from}")))
        .collect();
    for (name, bytes) in names.iter().zip(pictures) {
        std::fs::write(name, bytes).expect("the picture writes");
    }
    let (like, out) = (root.path().join("like.tex"), root.path().join("back.tex"));
    let mut args = vec!["texture"];
    args.extend(names.iter().map(|name| text(name)));
    args.extend(["--from", from, "--like", text(&like), "--out", text(&out)]);
    let (result, output) = run_args(&args);
    (result, output, std::fs::read(out).ok())
}

/// The DDS `texture --to dds` writes for `texture`.
fn dds(texture: &Texture) -> Vec<u8> {
    ddon_export::texture::to_dds(texture, Layout::Pc).expect("the texture converts to DDS")
}

/// The mip-0 PNGs `texture --to png` writes for `texture`.
fn pngs(texture: &Texture) -> Vec<Vec<u8>> {
    ddon_export::texture::to_png(texture, Layout::Pc, 0, Coverage::Colour)
        .expect("the texture converts to PNG")
}

/// A PNG of `width` × `height` grey pixels.
fn png(width: u32, height: u32) -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(width, height, image::Rgba([128, 128, 128, 255]));
    let mut bytes = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut bytes, image::ImageFormat::Png)
        .expect("the PNG encodes");
    bytes.into_inner()
}

#[rstest]
#[case::bc1_one_level(texture(20, 1, 1, &bc1(RED)), "BC1_UNORM_SRGB")]
#[case::a_cube_map_of_three_levels(texture(20, 6, 3, &bc1(BLUE)), "BC1_UNORM_SRGB")]
#[case::an_array_of_two_layers(texture(24, 2, 2, &bc3(7, GREEN)), "BC3_UNORM_SRGB")]
#[case::padded_rows(
    Texture::V209d(Image {
        subresources: vec![(0..16).collect(), vec![20, 21, 0, 0, 22, 23, 0, 0], vec![30, 0, 0, 0]],
        ..image(44, 1, 3, &[])
    }),
    "R8_UNORM"
)]
#[case::linear_version(Texture::Va09d(image(40, 1, 1, &[1, 2, 3, 4].repeat(16))), "B8G8R8A8_UNORM_SRGB")]
fn a_texture_comes_back_from_its_dds_byte_for_byte(#[case] source: Texture, #[case] name: &str) {
    let (result, output, back) = import_args(&source, "dds", &[dds(&source)]);
    assert!(result.is_ok(), "{output}");
    assert_eq!(
        output,
        format!("pixels\tstored: the DDS's blocks byte for byte\nformat\t{name}\t1\nimported\t1\n")
    );
    let written = source.write(Layout::Pc).expect("the texture writes");
    assert_eq!(back, Some(written));
}

#[rstest]
#[case::bc1_colour(texture(20, 1, 2, &bc1(RED)), "encoded: lossy")]
#[case::bc2_colour(texture(22, 1, 1, &[0xff; 8].into_iter().chain(bc1(GREEN)).collect::<Vec<_>>()), "encoded: lossy")]
#[case::grayscale_grey_in_every_channel(texture(25, 1, 1, &bc1(GREEN)), "encoded: lossy")]
#[case::nm2_x_and_y_back_to_alpha_and_green(texture(31, 1, 3, &bc3(200, RED | BLUE)), "encoded: lossy")]
#[case::nh_as_decoded(texture(37, 1, 1, &bc3(9, BLUE)), "encoded: lossy")]
#[case::ycca_luma_and_chroma_in_gamut(texture(43, 1, 1, &bc3(200, 0x8410)), "encoded: lossy")]
#[case::a_cube_map(texture(19, 6, 3, &bc1(BLUE)), "encoded: lossy")]
#[case::bgra8(texture(40, 1, 1, &[1, 2, 3, 4].repeat(16)), "encoded: lossy")]
#[case::bgra4(texture(10, 1, 1, &[0x21, 0x43].repeat(16)), "encoded: lossy")]
#[case::r32_float(texture(14, 1, 1, &0.5f32.to_le_bytes().repeat(16)), "encoded: lossy")]
fn a_texture_comes_back_from_its_png_through_its_transform(
    #[case] source: Texture,
    #[case] fidelity: &str,
) {
    let before = pngs(&source);
    let (result, output, back) = import_args(&source, "png", &before);
    assert!(result.is_ok(), "{output}");
    assert!(output.starts_with("pixels\t"), "{output}");
    assert!(
        output
            .lines()
            .next()
            .is_some_and(|line| line.contains(fidelity)),
        "{output}"
    );
    let back = Texture::read(&back.expect("the texture is written"), Layout::Pc)
        .expect("the written texture reads");
    let source_image = source.image().expect("the source has an image");
    let back_image = back.image().expect("the written texture has an image");
    assert_eq!(back_image.header, source_image.header);
    assert_eq!(back_image.sh_factor, source_image.sh_factor);
    for (before, after) in before.iter().zip(&pngs(&back)) {
        let decode = |png: &[u8]| image::load_from_memory(png).expect("a PNG").to_rgba8();
        let (before, after) = (decode(before), decode(after));
        let moved = before
            .as_raw()
            .iter()
            .zip(after.as_raw())
            .map(|(a, b)| a.abs_diff(*b))
            .max();
        assert!(moved.is_some_and(|moved| moved <= 2), "moved {moved:?}");
    }
}

#[rstest]
#[case::a_png_of_another_size(texture(20, 1, 1, &bc1(RED)), "png", vec![png(8, 4)], "layer 0's PNG is 8×4, not the texture's 4×4")]
#[case::fewer_pngs_than_layers(texture(20, 6, 1, &bc1(RED)), "png", vec![png(4, 4)], "1 PNG images for the texture's 6 layers")]
#[case::a_dds_of_fewer_layers(texture(20, 2, 1, &bc1(RED)), "dds", vec![dds(&texture(20, 1, 1, &bc1(RED)))], "1 DDS layers for the texture's 2 layers")]
#[case::a_dds_cube_for_a_plain_texture(texture(20, 1, 1, &bc1(RED)), "dds", vec![dds(&texture(20, 6, 1, &bc1(RED)))], "the DDS is a cube map and the texture is not")]
#[case::a_plain_dds_for_a_cube(texture(20, 6, 1, &bc1(RED)), "dds", vec![dds(&texture(20, 1, 1, &bc1(RED)))], "the texture is a cube map and the DDS is not")]
#[case::a_dds_of_another_format(
    texture(20, 1, 1, &bc1(RED)),
    "dds",
    vec![dds(&texture(24, 1, 1, &bc3(1, RED)))],
    "the DDS's format is BC3RgbaUnormSrgb, not the BC1RgbaUnormSrgb BC1_UNORM_SRGB is stored as"
)]
#[case::a_format_with_no_encoder(texture(48, 1, 1, &[0; 16]), "png", vec![png(4, 4)], "BC7_UNORM has no encoder here")]
#[case::two_dds_files(texture(20, 1, 1, &bc1(RED)), "dds", vec![dds(&texture(20, 1, 1, &bc1(RED))); 2], "--from dds takes one DDS file, not 2")]
fn a_picture_that_does_not_fit_its_texture_is_refused(
    #[case] like: Texture,
    #[case] from: &str,
    #[case] pictures: Vec<Vec<u8>>,
    #[case] why: &str,
) {
    let (result, output, back) = import_args(&like, from, &pictures);
    assert!(matches!(result, Err(Failure::Findings(1))), "{output}");
    assert!(output.starts_with("imported\t0\nfinding\t"), "{output}");
    assert!(output.contains(why), "{output}");
    assert_eq!(back, None);
}

/// `texture like.tex --to png --coverage <coverage>`, then `spoil` on the written PNG's path,
/// then `texture like.png --from png --like like.tex --coverage <coverage>`: the import's
/// output and the texture it wrote.
fn through_png_and_its_hash(
    like: &Texture,
    coverage: &str,
    spoil: fn(&Path),
) -> (String, Option<Vec<u8>>) {
    let root = TempDir::new().expect("a temporary folder");
    write_tex(root.path(), "like.tex", like);
    let (like, out) = (root.path().join("like.tex"), root.path().join("out"));
    let (result, output) = run_args(&[
        "texture",
        text(&like),
        "--to",
        "png",
        "--coverage",
        coverage,
        "--out",
        text(&out),
    ]);
    assert!(result.is_ok(), "{output}");
    let png = out.join("like.png");
    spoil(&png);
    let back = root.path().join("back.tex");
    let (result, output) = run_args(&[
        "texture",
        text(&png),
        "--from",
        "png",
        "--like",
        text(&like),
        "--coverage",
        coverage,
        "--out",
        text(&back),
    ]);
    assert!(result.is_ok(), "{output}");
    (output, std::fs::read(back).ok())
}

/// The PNG at `path` with its first pixel's first channel moved by one.
fn one_pixel_changed(path: &Path) {
    let mut image = image::open(path).expect("the PNG opens").to_rgba8();
    let pixel = image.get_pixel_mut(0, 0);
    pixel.0[0] = pixel.0[0].wrapping_add(1);
    image.save(path).expect("the PNG saves");
}

/// The sidecar `texture --to png` wrote beside `png`.
fn sidecar(png: &Path) -> std::path::PathBuf {
    png.with_extension("png.json")
}

/// A BC1 block of two colours, red and blue, mixed by its indices.
const MIXED_BC1: [u8; 8] = [0x00, 0xf8, 0x1f, 0x00, 0x1b, 0xe4, 0x1b, 0xe4];

/// A YCCA page: luma 240 in alpha, and every pixel at the colour block's second endpoint,
/// whose stored alpha (green) is 130.
fn ycca_page() -> Texture {
    let mut block = vec![240, 240, 0, 0, 0, 0, 0, 0];
    block.extend([0x10, 0x7c, 0x00, 0x7c, 0x55, 0x55, 0x55, 0x55]);
    texture(43, 1, 1, &block)
}

#[rstest]
#[case::unchanged_keeps_the_bytes(texture(20, 1, 1, &MIXED_BC1), "colour", |_: &Path| {}, "unchanged")]
#[case::one_changed_pixel_encodes(texture(20, 1, 1, &MIXED_BC1), "colour", one_pixel_changed, "encoded")]
#[case::a_missing_hash_encodes(
    texture(20, 1, 1, &MIXED_BC1),
    "colour",
    |png: &Path| std::fs::remove_file(sidecar(png)).expect("the sidecar is removed"),
    "encoded"
)]
#[case::another_texture_s_hash_encodes(
    texture(20, 1, 1, &MIXED_BC1),
    "colour",
    |png: &Path| {
        let other = format!("{{\"pixels_sha256\":\"{}\"}}", "0".repeat(64));
        std::fs::write(sidecar(png), other).expect("the sidecar writes");
    },
    "encoded"
)]
#[case::a_ycca_page_with_its_coverage_in_alpha(ycca_page(), "alpha", |_: &Path| {}, "unchanged")]
#[case::a_changed_ycca_page_in_alpha(ycca_page(), "alpha", one_pixel_changed, "encoded: lossy")]
fn a_png_with_its_recorded_hash_keeps_the_texture_s_bytes(
    #[case] like: Texture,
    #[case] coverage: &str,
    #[case] spoil: fn(&Path),
    #[case] fidelity: &str,
) {
    let (output, back) = through_png_and_its_hash(&like, coverage, spoil);
    let first = output.lines().next().unwrap_or_default();
    assert!(
        first.starts_with(&format!("pixels\t{fidelity}")),
        "{output}"
    );
    let back = back.expect("the texture is written");
    if fidelity == "unchanged" {
        assert_eq!(back, like.write(Layout::Pc).expect("the texture writes"));
    }
}

#[test]
fn coverage_in_alpha_shows_white_with_stored_alpha() {
    let root = TempDir::new().expect("a temporary folder");
    write_tex(root.path(), "page.tex", &ycca_page());
    let (page, out) = (root.path().join("page.tex"), root.path().join("out"));
    let (result, output) = run_args(&[
        "texture",
        text(&page),
        "--to",
        "png",
        "--coverage",
        "alpha",
        "--out",
        text(&out),
    ]);
    assert!(result.is_ok(), "{output}");
    let image = image::open(out.join("page.png"))
        .expect("the PNG opens")
        .to_rgba8();
    assert_eq!(image.get_pixel(0, 0).0, [255, 255, 255, 130]);
}

#[rstest]
#[case::to_png("--to")]
#[case::from_png("--from")]
fn coverage_in_alpha_on_a_format_without_luma_coverage_is_refused(#[case] direction: &str) {
    let root = TempDir::new().expect("a temporary folder");
    write_tex(root.path(), "like.tex", &texture(20, 1, 1, &bc1(RED)));
    let picture = root.path().join("picture.png");
    std::fs::write(&picture, png(4, 4)).expect("the PNG writes");
    let (like, out) = (root.path().join("like.tex"), root.path().join("out"));
    let mut args = vec!["texture"];
    if direction == "--to" {
        args.extend([text(&like), "--to", "png"]);
    } else {
        args.extend([text(&picture), "--from", "png", "--like", text(&like)]);
    }
    args.extend(["--coverage", "alpha", "--out", text(&out)]);
    let (result, output) = run_args(&args);
    assert!(matches!(result, Err(Failure::Findings(1))), "{output}");
    assert!(
        output.contains("BC1_UNORM_SRGB is not a BCX_YCCA format"),
        "{output}"
    );
}
