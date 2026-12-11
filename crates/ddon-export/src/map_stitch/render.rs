//! Vector marker dots and readable ASCII labels drawn over stitched map images via
//! `tiny-skia` and the built-in 5x7 bitmap font.

use super::bitmap_font::{draw_text_with_backdrop, measure_text};
use super::{MapStitchError, Marker, MarkerKind, TILE_SIDE};
use image::RgbaImage;
use tiny_skia::{FillRule, IntSize, Paint, PathBuilder, Pixmap, Stroke, Transform};

/// Marker radius in native composite image pixels.
const MARKER_RADIUS: f32 = 6.0;
/// Outline width around each marker dot.
const MARKER_STROKE: f32 = 2.0;
/// Vertical label offset in native 512-pixel tile units for `MarkerKind::Spot` (`uGUIMap`).
const SPOT_LABEL_Y_OFFSET: f32 = 24.0;

/// Renders `markers` (vector dots for field points plus readable labels) directly onto `image`,
/// returning how many finite, in-bounds markers were drawn.
pub(super) fn draw_markers(
    image: &mut RgbaImage,
    markers: &[Marker],
    tile_side: u32,
) -> Result<usize, MapStitchError> {
    let (width, height) = (image.width(), image.height());
    if width == 0 || height == 0 || markers.is_empty() {
        return Ok(0);
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "tile_side fits comfortably in f32 mantissa"
    )]
    let tile_scale = tile_side.max(1) as f32 / TILE_SIDE as f32;

    let size = IntSize::from_wh(width, height).ok_or_else(|| {
        MapStitchError(format!(
            "invalid image size {width}x{height} for marker rendering"
        ))
    })?;
    let mut premul = to_premultiplied(image.as_raw());
    let mut pixmap = Pixmap::from_vec(premul, size).ok_or_else(|| {
        MapStitchError(format!(
            "cannot create tiny-skia pixmap for {width}x{height}"
        ))
    })?;

    #[expect(
        clippy::cast_precision_loss,
        reason = "map dimensions are far below f32 exact integer range"
    )]
    let (fw, fh) = (width as f32, height as f32);
    let mut drawn = Vec::new();
    for marker in markers {
        let [cx, cy] = marker.position;
        if !cx.is_finite() || !cy.is_finite() {
            continue;
        }
        if cx < -32.0 || cy < -32.0 || cx > fw + 32.0 || cy > fh + 32.0 {
            continue;
        }
        if marker.kind == MarkerKind::FieldPoint {
            draw_marker_circle(&mut pixmap, cx, cy, tile_scale);
        }
        drawn.push(marker);
    }

    premul = pixmap.take();
    write_unpremultiplied(&premul, image.as_mut());

    let font_scale = if width >= 512 && tile_side >= 384 {
        2
    } else {
        1
    };
    for marker in &drawn {
        if !marker.name.is_empty() {
            draw_marker_label(image, marker, font_scale, tile_scale);
        }
    }
    Ok(drawn.len())
}

fn draw_marker_circle(pixmap: &mut Pixmap, cx: f32, cy: f32, tile_scale: f32) {
    let radius = MARKER_RADIUS * tile_scale.clamp(0.5, 2.0);
    let Some(circle) = PathBuilder::from_circle(cx, cy, radius) else {
        return;
    };
    let [r, g, b, a] = [255, 195, 50, 255];
    let mut fill_paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    fill_paint.set_color_rgba8(r, g, b, a);
    pixmap.fill_path(
        &circle,
        &fill_paint,
        FillRule::Winding,
        Transform::identity(),
        None,
    );

    let mut stroke_paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    stroke_paint.set_color_rgba8(16, 16, 20, 255);
    let stroke = Stroke {
        width: MARKER_STROKE * tile_scale.clamp(0.5, 2.0),
        ..Stroke::default()
    };
    pixmap.stroke_path(&circle, &stroke_paint, &stroke, Transform::identity(), None);
}

fn draw_marker_label(image: &mut RgbaImage, marker: &Marker, font_scale: u32, tile_scale: f32) {
    let (text_w, text_h) = measure_text(&marker.name, font_scale);
    let pad = i32::try_from(font_scale.saturating_mul(2)).unwrap_or(2);
    let text_w_i = i32::try_from(text_w).unwrap_or(i32::MAX);
    let text_h_i = i32::try_from(text_h).unwrap_or(i32::MAX);
    let img_w = i32::try_from(image.width()).unwrap_or(i32::MAX);
    let img_h = i32::try_from(image.height()).unwrap_or(i32::MAX);

    #[expect(
        clippy::cast_precision_loss,
        reason = "text width and height are small pixel counts"
    )]
    let (half_tw, half_th) = (text_w as f32 * 0.5, text_h as f32 * 0.5);

    let (x, y, fg, bg) = match marker.kind {
        MarkerKind::Spot => {
            #[expect(clippy::cast_possible_truncation, reason = "bounded marker coordinate")]
            let raw_x = (marker.position[0] - half_tw).round() as i32;
            #[expect(clippy::cast_possible_truncation, reason = "bounded marker coordinate")]
            let raw_y =
                (marker.position[1] + SPOT_LABEL_Y_OFFSET * tile_scale - half_th).round() as i32;
            let min_x = pad.max(2);
            let min_y = pad.max(2);
            let max_x = img_w
                .saturating_sub(text_w_i)
                .saturating_sub(pad)
                .max(min_x);
            let max_y = img_h
                .saturating_sub(text_h_i)
                .saturating_sub(pad)
                .max(min_y);
            (
                raw_x.clamp(min_x, max_x),
                raw_y.clamp(min_y, max_y),
                [255, 250, 238, 255],
                [12, 14, 18, 195],
            )
        }
        MarkerKind::FieldPoint => {
            #[expect(clippy::cast_possible_truncation, reason = "bounded marker coordinate")]
            let cx = marker.position[0].round() as i32;
            #[expect(clippy::cast_possible_truncation, reason = "bounded marker coordinate")]
            let cy = marker.position[1].round() as i32;
            let total_w = text_w_i.saturating_add(pad * 2);
            let total_h = text_h_i.saturating_add(pad * 2);
            #[expect(clippy::cast_possible_truncation, reason = "small scaled offset")]
            let dot_gap = (10.0 * tile_scale.clamp(0.5, 2.0)).round() as i32;
            let mut ox = cx.saturating_add(dot_gap);
            if ox.saturating_add(total_w) > img_w {
                ox = cx.saturating_sub(total_w).saturating_sub(6).max(2);
            }
            let oy = cy
                .saturating_sub(text_h_i / 2)
                .clamp(2, img_h.saturating_sub(total_h).max(2));
            (ox, oy, [255, 255, 255, 255], [12, 14, 18, 210])
        }
    };

    draw_text_with_backdrop(image, x, y, &marker.name, font_scale, fg, bg);
}

fn to_premultiplied(straight: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(straight.len());
    for px in straight.as_chunks::<4>().0 {
        let a = u16::from(px[3]);
        if a == 255 {
            out.extend_from_slice(px);
        } else if a == 0 {
            out.extend_from_slice(&[0, 0, 0, 0]);
        } else {
            let r = u8::try_from((u16::from(px[0]) * a + 127) / 255).unwrap_or(255);
            let g = u8::try_from((u16::from(px[1]) * a + 127) / 255).unwrap_or(255);
            let b = u8::try_from((u16::from(px[2]) * a + 127) / 255).unwrap_or(255);
            out.extend_from_slice(&[r, g, b, px[3]]);
        }
    }
    out
}

fn write_unpremultiplied(premul: &[u8], out: &mut [u8]) {
    for (src, dst) in premul
        .as_chunks::<4>()
        .0
        .iter()
        .zip(out.as_chunks_mut::<4>().0.iter_mut())
    {
        let a = u16::from(src[3]);
        if a == 255 {
            dst.copy_from_slice(src);
        } else if a == 0 {
            dst.copy_from_slice(&[0, 0, 0, 0]);
        } else {
            let unpremul = |ch: u8| {
                let numer = u16::from(ch) * 255 + a / 2;
                u8::try_from(numer.checked_div(a).unwrap_or(0).min(255)).unwrap_or(255)
            };
            dst[0] = unpremul(src[0]);
            dst[1] = unpremul(src[1]);
            dst[2] = unpremul(src[2]);
            dst[3] = src[3];
        }
    }
}
