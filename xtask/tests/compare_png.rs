//! `compare-png`: two pictures' difference, by pixel and by channel, and the refusal of a file
//! that is not a picture.

use image::{Rgba, RgbaImage};
use rstest::rstest;
use xtask::compare_png::{Difference, difference, run};

fn filled(width: u32, height: u32, pixel: [u8; 4]) -> RgbaImage {
    RgbaImage::from_pixel(width, height, Rgba(pixel))
}

#[rstest]
#[case::the_same(filled(2, 2, [9; 4]), Some(Difference { pixels: 0, mean: 0.0, max: 0 }))]
#[case::one_channel_of_one_pixel(
    {
        let mut image = filled(2, 2, [9; 4]);
        image.put_pixel(1, 1, Rgba([9, 9, 9, 25]));
        image
    },
    Some(Difference { pixels: 1, mean: 1.0, max: 16 })
)]
#[case::another_size(filled(2, 1, [9; 4]), None)]
fn two_pictures_differ_by_pixel_and_by_channel(
    #[case] other: RgbaImage,
    #[case] expected: Option<Difference>,
) {
    assert_eq!(difference(&filled(2, 2, [9; 4]), &other), expected);
}

#[rstest]
#[case::two_pictures(true)]
#[case::a_file_that_is_not_a_picture(false)]
fn the_files_compare_or_are_refused(#[case] pictures: bool) {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let a = folder.path().join("a.png");
    let b = folder.path().join("b.png");
    let written = filled(1, 1, [1, 2, 3, 4]).save(&a).is_ok()
        && if pictures {
            filled(1, 1, [1, 2, 3, 4]).save(&b).is_ok()
        } else {
            std::fs::write(&b, b"text").is_ok()
        };
    assert!(written);
    let lines = run(&a, &b, None);
    assert_eq!(lines.is_ok(), pictures, "{lines:?}");
    if let Ok(lines) = lines {
        for expected in ["largest difference\t0", "rms\t0.000"] {
            assert!(lines.iter().any(|line| line == expected), "{lines:?}");
        }
    }
}
