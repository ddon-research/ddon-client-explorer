//! A stage put on the device: an image larger than the stage's side halved until it fits, an
//! image two files hold added once, and the view framing the stage's ground, its scroll
//! collision, within the whole stage.

use ddon_client::deps::ResourceKey;
use ddon_export::stage::Layer;
use ddon_gui::model3d::{Framing, Orbit};
use ddon_gui::stage_scene::{self, Placed, Showing, StageFile, StagePlan};
use ddon_render::glam::{Mat4, Vec3};
use ddon_render::{
    Bounds, Draw, Image, Material, Sampler, Scene, Texture, UvTransform, Vertex, Wrap,
};
use rstest::rstest;
use std::collections::BTreeSet;
use std::sync::Arc;

/// An image of `width` by `height` pixels, each pixel's channels `value`.
fn image(width: u32, height: u32, value: u8) -> Image {
    let pixels = usize::try_from(width * height * 4).expect("small");
    Image {
        width,
        height,
        pixels: vec![value; pixels],
    }
}

#[rstest]
#[case::fits_already(image(4, 4, 9), 4, None)]
#[case::one_halving(image(4, 4, 9), 2, Some((2, 2)))]
#[case::two_halvings(image(8, 8, 9), 2, Some((2, 2)))]
#[case::a_long_side(image(8, 2, 9), 2, Some((2, 1)))]
#[case::odd_sides(image(3, 3, 9), 1, Some((1, 1)))]
#[case::pixels_short_of_the_size(Image { width: 4, height: 4, pixels: vec![0; 3] }, 2, None)]
fn an_image_is_halved_until_it_fits(
    #[case] image: Image,
    #[case] side: u32,
    #[case] fitted: Option<(u32, u32)>,
) {
    let found = stage_scene::fitted(&image, side);
    assert_eq!(
        found.as_ref().map(|found| (found.width, found.height)),
        fitted
    );
    if let Some(found) = found {
        assert_eq!(
            found.pixels.len(),
            usize::try_from(found.width * found.height * 4).expect("small")
        );
    }
}

#[test]
fn a_halved_pixel_is_the_mean_of_the_four_it_covers() {
    let mut pixels = Vec::new();
    for value in [0_u8, 100, 50, 250] {
        pixels.extend([value; 4]);
    }
    let two = Image {
        width: 2,
        height: 2,
        pixels,
    };
    let one = stage_scene::fitted(&two, 1).expect("halved");
    assert_eq!(one.pixels, [100; 4]);
}

#[test]
fn a_stage_s_images_are_halved_as_its_files_are_built() {
    let scene = Scene {
        images: vec![image(2048, 1024, 1), image(512, 512, 2)],
        ..Scene::default()
    };
    let fitted = stage_scene::fit_images(scene, stage_scene::STAGE_IMAGE_SIDE);
    let sides: Vec<(u32, u32)> = fitted
        .images
        .iter()
        .map(|image| (image.width, image.height))
        .collect();
    assert_eq!(sides, [(1024, 512), (512, 512)]);
}

/// A scene of one triangle from `low` to `high`, textured with each of `images`.
fn textured(low: f32, high: f32, images: Vec<Image>) -> Arc<Scene> {
    let vertex = |position: [f32; 3]| Vertex {
        position,
        normal: [0.0, 1.0, 0.0],
        uv: [0.0, 0.0],
        color: [1.0; 4],
    };
    let materials = (0..images.len())
        .map(|at| Material {
            texture: Some(Texture {
                image: at,
                sampler: Sampler {
                    wrap_u: Wrap::Repeat,
                    wrap_v: Wrap::Repeat,
                    linear: true,
                },
                transform: UvTransform::IDENTITY,
            }),
            ..Material::default()
        })
        .collect();
    let draws = (0..images.len())
        .map(|material| Draw {
            vertices: vec![
                vertex([low, low, low]),
                vertex([high, low, low]),
                vertex([high, high, high]),
            ],
            indices: vec![0, 1, 2],
            material,
            mesh: 0,
        })
        .collect();
    Arc::new(Scene {
        draws,
        materials,
        images,
        notes: Vec::new(),
    })
}

fn file(layer: Layer, scene: Arc<Scene>) -> StageFile {
    StageFile {
        layer,
        key: ResourceKey::Path {
            type_id: 0,
            path: "file".to_owned(),
        },
        entry: None,
        built: Some(Ok(scene)),
    }
}

fn place(file: usize, layer: Layer) -> Placed {
    Placed {
        file,
        layer,
        matrix: Mat4::IDENTITY,
        name: String::new(),
        layout: None,
        record: None,
    }
}

/// A stage of `files`, each placed once.
fn plan(files: Vec<StageFile>) -> StagePlan {
    let placed = files
        .iter()
        .enumerate()
        .map(|(at, file)| place(at, file.layer))
        .collect();
    StagePlan {
        number: 7,
        own: String::new(),
        files,
        placed,
        layouts: Vec::new(),
        lines: Vec::new(),
        completeness: String::new(),
    }
}

#[test]
fn an_image_two_files_hold_is_added_once() {
    let shared = image(2, 2, 7);
    let stage = plan(vec![
        file(
            Layer::Scenery,
            textured(0.0, 1.0, vec![shared.clone(), image(2, 2, 8)]),
        ),
        file(
            Layer::Objects,
            textured(0.0, 1.0, vec![image(2, 2, 9), shared]),
        ),
    ]);
    let mesh = stage_scene::combine(&stage, &Showing::default()).expect("drawn");
    assert_eq!(mesh.scene.images.len(), 3);
    assert!(
        mesh.summary.contains("3 images (1 shared)"),
        "{}",
        mesh.summary
    );
    // Each material reads the image it read in its file.
    let read: Vec<u8> = mesh
        .scene
        .materials
        .iter()
        .map(|material| {
            let texture = material.texture.as_ref().expect("textured");
            mesh.scene.images[texture.image].pixels[0]
        })
        .collect();
    assert_eq!(read, [7, 8, 9, 7]);
}

#[rstest]
#[case::the_ground(true, Vec3::splat(-1.0), Vec3::splat(1.0))]
#[case::every_vertex_without_ground(false, Vec3::splat(-1.0), Vec3::splat(100.0))]
fn the_view_frames_the_stage_s_ground(
    #[case] with_ground: bool,
    #[case] min: Vec3,
    #[case] max: Vec3,
) {
    let mut files = vec![file(
        Layer::Scenery,
        textured(-1.0, 100.0, vec![image(1, 1, 0)]),
    )];
    if with_ground {
        files.push(file(
            Layer::ScrollCollision,
            textured(-1.0, 1.0, vec![image(1, 1, 0)]),
        ));
    }
    let stage = plan(files);
    let scenery = Showing {
        layers: BTreeSet::from([Layer::Scenery]),
        layout: None,
    };
    let mesh = stage_scene::combine(&stage, &scenery).expect("drawn");
    assert_eq!(
        mesh.bounds,
        Bounds {
            min: Vec3::splat(-1.0),
            max: Vec3::splat(100.0)
        }
    );
    assert_eq!(mesh.framed, Bounds { min, max });
}

#[test]
fn an_orbit_fits_the_framed_box_and_keeps_to_the_whole() {
    let framed = Bounds {
        min: Vec3::splat(-1.0),
        max: Vec3::splat(1.0),
    };
    let whole = Bounds {
        min: Vec3::splat(-100.0),
        max: Vec3::splat(100.0),
    };
    let orbit = Orbit::fitting(Framing { framed, whole });
    let alone = Orbit::framing(framed);
    assert_eq!(orbit.target, alone.target);
    assert_eq!(orbit.distance, alone.distance);
    assert!((orbit.extent - whole.radius()).abs() < 1.0e-3);
    assert!(orbit.limit.min.x < whole.min.x && orbit.limit.max.x > whole.max.x);
    let camera = orbit.camera(1.0);
    assert!(
        camera.far > orbit.distance + whole.radius(),
        "the far plane holds the whole stage"
    );
}
