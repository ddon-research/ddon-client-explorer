//! Multi-light and double-sided interior rendering tests. Without a device each test prints
//! `unavailable` and checks nothing.

mod support;

use ddon_render::glam::Vec3;
use ddon_render::plan::{LightingTime, SceneLight};
use ddon_render::{
    Camera, Draw, Image, Look, Material, Projection, Renderer, Scene, Shading, Shot, Vertex, View,
};
use std::sync::OnceLock;
use support::Quad;

/// One device for every test in this binary, opened once.
fn renderer() -> Option<&'static Renderer> {
    static RENDERER: OnceLock<Result<Renderer, String>> = OnceLock::new();
    match RENDERER.get_or_init(|| Renderer::new().map_err(|why| why.to_string())) {
        Ok(renderer) => Some(renderer),
        Err(why) => {
            eprintln!("lights: unavailable ({why})");
            None
        }
    }
}

const SIZE: u32 = 64;
const BLUE: [u8; 4] = [0, 0, 255, 255];

fn view() -> View {
    View {
        background: [0.0, 0.0, 1.0, 1.0],
        ..View::square(SIZE)
    }
}

fn center(image: &Image) -> Option<[u8; 4]> {
    image.pixel(SIZE / 2, SIZE / 2)
}

#[test]
fn double_sided_override_renders_backfacing_interior_wall() {
    let Some(renderer) = renderer() else { return };
    let turned = Quad {
        node: r#","rotation":[0,1,0,0]"#,
        ..Quad::default()
    };
    let scene = support::read(&turned.document()).expect("the document reads");
    let double_view = View {
        look: Look {
            double_sided_override: true,
            ..Look::default()
        },
        ..view()
    };
    let image = renderer.draw(&scene, &double_view).expect("draws");
    let px = center(&image).expect("center");
    assert_ne!(
        px, BLUE,
        "backfacing wall must render with double_sided_override"
    );
}

#[test]
fn stage_point_lights_illuminate_closed_box_with_day_night_and_range() {
    let Some(renderer) = renderer() else { return };
    let wall_v = |x: f32, y: f32| Vertex {
        position: [x, y, -2.0],
        normal: [0.0, 0.0, 1.0],
        tangent: [1.0, 0.0, 0.0, 1.0],
        uv: [0.0, 0.0],
        uv1: [0.0, 0.0],
        color: [1.0; 4],
    };
    let base_scene = Scene {
        draws: vec![Draw {
            vertices: vec![
                wall_v(-2.0, -2.0),
                wall_v(2.0, -2.0),
                wall_v(2.0, 2.0),
                wall_v(-2.0, 2.0),
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
            material: 0,
            mesh: 0,
            ..Draw::default()
        }],
        materials: vec![Material::default()],
        lights: vec![SceneLight::Point {
            position: [0.0, 0.0, 0.0],
            day_color: [2.0, 0.1, 0.1],
            night_color: [0.1, 0.2, 2.0],
            start: 1.0,
            end: 4.0,
        }],
        ..Scene::default()
    };
    let shot_for = |lighting_time: LightingTime| Shot {
        camera: Camera {
            eye: Vec3::new(0.0, 0.0, 0.5),
            target: Vec3::new(0.0, 0.0, -2.0),
            up: Vec3::Y,
            fov_y: std::f32::consts::FRAC_PI_3,
            aspect: 1.0,
            near: 0.1,
            far: 20.0,
            projection: Projection::Perspective,
        },
        look: Look {
            shading: Shading::Shaded,
            lighting_time,
            ..Look::default()
        },
        background: [0.0, 0.0, 0.0, 1.0],
    };

    let day_img = renderer
        .draw_shot(&base_scene, &shot_for(LightingTime::Day), SIZE, SIZE)
        .expect("day draws");
    let day_px = center(&day_img).expect("center");
    assert!(
        day_px[0] > 150 && day_px[0] > day_px[2] + 80,
        "day point light should be warm red: {day_px:?}"
    );

    let night_img = renderer
        .draw_shot(&base_scene, &shot_for(LightingTime::Night), SIZE, SIZE)
        .expect("night draws");
    let night_px = center(&night_img).expect("center");
    assert!(
        night_px[2] > 150 && night_px[2] > night_px[0] + 80,
        "night point light should be cool blue: {night_px:?}"
    );

    let mut out_of_range = base_scene;
    out_of_range.lights = vec![SceneLight::Point {
        position: [0.0, 0.0, 0.0],
        day_color: [2.0, 2.0, 2.0],
        night_color: [2.0, 2.0, 2.0],
        start: 0.2,
        end: 1.0,
    }];
    let dark_img = renderer
        .draw_shot(&out_of_range, &shot_for(LightingTime::Day), SIZE, SIZE)
        .expect("out of range draws");
    let dark_px = center(&dark_img).expect("center");
    assert_eq!(
        dark_px,
        [0, 0, 0, 255],
        "out-of-range point light must be dark"
    );
}
