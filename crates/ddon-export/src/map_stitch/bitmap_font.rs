//! 8x8 ASCII bitmap font rendering for map marker labels using `font8x8`.

use font8x8::{BASIC_FONTS, UnicodeFonts};
use image::{Rgba, RgbaImage};

const GLYPH_WIDTH: u32 = 8;
const GLYPH_HEIGHT: u32 = 8;

fn glyph_rows(ch: char) -> [u8; 8] {
    if (' '..='~').contains(&ch)
        && let Some(rows) = BASIC_FONTS.get(ch)
    {
        rows
    } else {
        BASIC_FONTS.get('?').unwrap_or([0; 8])
    }
}

/// Width and height in pixels of `text` rendered at integer `scale`.
pub(super) fn measure_text(text: &str, scale: u32) -> (u32, u32) {
    let chars = u32::try_from(text.chars().count()).unwrap_or(u32::MAX);
    if chars == 0 || scale == 0 {
        return (0, 0);
    }
    let width = chars.saturating_mul(GLYPH_WIDTH).saturating_mul(scale);
    let height = GLYPH_HEIGHT.saturating_mul(scale);
    (width, height)
}

/// Draws `text` with a padded backdrop rectangle clipped to `image`.
pub(super) fn draw_text_with_backdrop(
    image: &mut RgbaImage,
    origin_x: i32,
    origin_y: i32,
    text: &str,
    scale: u32,
    fg: [u8; 4],
    bg: [u8; 4],
) {
    let (text_w, text_h) = measure_text(text, scale);
    if text_w == 0 || text_h == 0 {
        return;
    }
    let pad = i32::try_from(scale.saturating_mul(2)).unwrap_or(2);
    let box_w = i32::try_from(text_w)
        .unwrap_or(i32::MAX)
        .saturating_add(pad * 2);
    let box_h = i32::try_from(text_h)
        .unwrap_or(i32::MAX)
        .saturating_add(pad * 2);
    fill_rect(image, origin_x - pad, origin_y - pad, box_w, box_h, bg);

    let scale_i = i32::try_from(scale).unwrap_or(1);
    let mut cursor_x = origin_x;
    for ch in text.chars() {
        let rows = glyph_rows(ch);
        for (row_idx, &bits) in rows.iter().enumerate() {
            let py = origin_y.saturating_add(i32::try_from(row_idx).unwrap_or(0) * scale_i);
            for col in 0..8 {
                if (bits & (1 << col)) != 0 {
                    let px = cursor_x.saturating_add(col * scale_i);
                    fill_rect(image, px, py, scale_i, scale_i, fg);
                }
            }
        }
        cursor_x = cursor_x.saturating_add(8 * scale_i);
    }
}

fn fill_rect(image: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, color: [u8; 4]) {
    let img_w = i32::try_from(image.width()).unwrap_or(i32::MAX);
    let img_h = i32::try_from(image.height()).unwrap_or(i32::MAX);
    let x0 = x.max(0);
    let y0 = y.max(0);
    let x1 = x.saturating_add(w).min(img_w);
    let y1 = y.saturating_add(h).min(img_h);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    for py in y0..y1 {
        for px in x0..x1 {
            #[expect(clippy::cast_sign_loss, reason = "clamped to >= 0 above")]
            let (ux, uy) = (px as u32, py as u32);
            let dst = image.get_pixel_mut(ux, uy);
            *dst = blend_over(dst.0, color);
        }
    }
}

fn blend_over(dst: [u8; 4], src: [u8; 4]) -> Rgba<u8> {
    let a = u16::from(src[3]);
    if a == 255 {
        return Rgba(src);
    }
    if a == 0 {
        return Rgba(dst);
    }
    let inv = 255 - a;
    let out = std::array::from_fn(|c| {
        if c == 3 {
            let alpha = a + (u16::from(dst[3]) * inv + 127) / 255;
            u8::try_from(alpha.min(255)).unwrap_or(255)
        } else {
            let ch = (u16::from(src[c]) * a + u16::from(dst[c]) * inv + 127) / 255;
            u8::try_from(ch.min(255)).unwrap_or(255)
        }
    });
    Rgba(out)
}
