//! GPU billboard texture revision caching, camera resort predicates, and persistent
//! billboard uniform reuse tests. Without a graphics adapter each test prints `unavailable` and
//! returns.

use ddon_render::glam::Vec3;
use ddon_render::{
    Billboard, BillboardBatch, BillboardBlend, Camera, Image, Look, Projection, Renderer, Scene,
    Shading, Shot, UploadedOverlays,
};
use std::sync::{Arc, OnceLock};

const SIZE: u32 = 64;

fn renderer() -> Option<&'static Renderer> {
    static RENDERER: OnceLock<Option<Renderer>> = OnceLock::new();
    RENDERER
        .get_or_init(|| match Renderer::new() {
            Ok(r) => Some(r),
            Err(why) => {
                eprintln!("billboard_cache: unavailable ({why})");
                None
            }
        })
        .as_ref()
}

fn solid(r: u8, g: u8, b: u8) -> Image {
    Image {
        width: 2,
        height: 2,
        pixels: [r, g, b, 255].repeat(4),
    }
}

fn front_shot(eye_x: f32) -> Shot {
    Shot {
        camera: Camera {
            eye: Vec3::new(eye_x, 0.0, 4.0),
            target: Vec3::new(eye_x, 0.0, 0.0),
            up: Vec3::Y,
            fov_y: Camera::FOV_Y,
            aspect: 1.0,
            near: 0.1,
            far: 100.0,
            projection: Projection::Perspective,
        },
        look: Look {
            shading: Shading::Unlit,
            ..Look::default()
        },
        background: [0.0, 0.0, 0.0, 1.0],
    }
}

#[test]
fn billboard_texture_uploads_skip_unchanged_and_refresh_on_new_generation() {
    let Some(renderer) = renderer() else { return };
    let shot = front_shot(0.0);
    let empty = renderer.upload(&Scene::default()).expect("empty");
    let center_px = |bb: &ddon_render::UploadedBillboards| {
        renderer
            .render_uploaded(
                &empty,
                &shot,
                &UploadedOverlays {
                    billboards: Some(bb),
                    ..UploadedOverlays::default()
                },
                SIZE,
                SIZE,
            )
            .expect("render")
            .pixel(SIZE / 2, SIZE / 2)
            .expect("center")
    };

    let tex_a = Arc::new(vec![solid(255, 0, 0)]);
    let gen_a = BillboardBatch::next_texture_gen();
    let mut batch = BillboardBatch::with_textures(Arc::clone(&tex_a), gen_a);
    batch.push(Billboard {
        position: Vec3::ZERO,
        width: 2.0,
        height: 2.0,
        texture: Some(0),
        ..Billboard::default()
    });

    let mut uploaded = renderer
        .upload_billboards_for_camera(&batch, Some(&shot.camera))
        .expect("upload");
    assert_eq!(uploaded.texture_uploads(), 1);
    let red = center_px(&uploaded);
    assert!(red[0] > 230 && red[1] < 20 && red[2] < 20, "red: {red:?}");

    // New batch instance sharing the same Arc and texture_gen skips bind-group rebuild.
    let mut next_frame = BillboardBatch::with_textures(Arc::clone(&tex_a), gen_a);
    next_frame.push(Billboard {
        position: Vec3::ZERO,
        width: 2.0,
        height: 2.0,
        texture: Some(0),
        ..Billboard::default()
    });
    uploaded.update(renderer, &next_frame, Some(&shot.camera));
    assert_eq!(uploaded.texture_uploads(), 1);

    // Replacing texture pixels via replace_texture bumps texture_gen and refreshes bind groups.
    next_frame.replace_texture(0, solid(0, 255, 0));
    uploaded.update(renderer, &next_frame, Some(&shot.camera));
    assert_eq!(uploaded.texture_uploads(), 2);
    let green = center_px(&uploaded);
    assert!(
        green[1] > 230 && green[0] < 20 && green[2] < 20,
        "green: {green:?}"
    );

    // Replacing with a new Arc + new texture_gen also refreshes bind groups.
    let mut swapped = BillboardBatch::with_textures(
        Arc::new(vec![solid(0, 0, 255)]),
        BillboardBatch::next_texture_gen(),
    );
    swapped.push(Billboard {
        position: Vec3::ZERO,
        width: 2.0,
        height: 2.0,
        texture: Some(0),
        ..Billboard::default()
    });
    uploaded.update(renderer, &swapped, Some(&shot.camera));
    assert_eq!(uploaded.texture_uploads(), 3);
    let blue = center_px(&uploaded);
    assert!(
        blue[2] > 230 && blue[0] < 20 && blue[1] < 20,
        "blue: {blue:?}"
    );
}

#[test]
fn persistent_billboard_basis_tracks_camera_moves_and_resort_predicate() {
    let Some(renderer) = renderer() else { return };
    let empty = renderer.upload(&Scene::default()).expect("empty");
    let shot_left = front_shot(0.0);
    let shot_right = front_shot(10.0);

    let mut batch = BillboardBatch::new();
    batch.push(Billboard {
        position: Vec3::ZERO,
        width: 1.5,
        height: 1.5,
        tint: [1.0, 1.0, 0.0, 1.0],
        blend: BillboardBlend::Additive,
        ..Billboard::default()
    });
    let uploaded = renderer
        .upload_billboards_for_camera(&batch, Some(&shot_left.camera))
        .expect("upload");
    assert!(!uploaded.needs_camera_resort(&shot_right.camera));

    let img_centered = renderer
        .render_uploaded(
            &empty,
            &shot_left,
            &UploadedOverlays {
                billboards: Some(&uploaded),
                ..UploadedOverlays::default()
            },
            SIZE,
            SIZE,
        )
        .expect("render centered")
        .pixel(SIZE / 2, SIZE / 2)
        .expect("center");
    assert!(img_centered[0] > 230 && img_centered[1] > 230);

    // Moving camera away updates the persistent uniform buffer so center becomes background black.
    let img_away = renderer
        .render_uploaded(
            &empty,
            &shot_right,
            &UploadedOverlays {
                billboards: Some(&uploaded),
                ..UploadedOverlays::default()
            },
            SIZE,
            SIZE,
        )
        .expect("render away")
        .pixel(SIZE / 2, SIZE / 2)
        .expect("center");
    assert!(img_away[0] < 20 && img_away[1] < 20 && img_away[2] < 20);

    // Multiple alpha quads require camera resort only when camera.eye changes.
    batch.push(Billboard {
        position: Vec3::new(0.0, 0.0, 0.2),
        blend: BillboardBlend::Alpha,
        ..Billboard::default()
    });
    batch.push(Billboard {
        position: Vec3::new(0.0, 0.0, -0.2),
        blend: BillboardBlend::Alpha,
        ..Billboard::default()
    });
    let mut alpha_uploaded = renderer
        .upload_billboards_for_camera(&batch, Some(&shot_left.camera))
        .expect("upload alpha");
    assert!(!alpha_uploaded.needs_camera_resort(&shot_left.camera));
    assert!(alpha_uploaded.needs_camera_resort(&shot_right.camera));
    alpha_uploaded.update(renderer, &batch, Some(&shot_right.camera));
    assert!(!alpha_uploaded.needs_camera_resort(&shot_right.camera));
}
