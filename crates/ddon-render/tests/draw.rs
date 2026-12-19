//! A scene drawn on the graphics device and read back. Without a device each test prints
//! `unavailable` with the reason and checks nothing.

#[path = "draw/spkg.rs"]
mod spkg;
#[path = "draw/spkg_lpp.rs"]
mod spkg_lpp;
#[path = "draw/spkg_skin_hdr.rs"]
mod spkg_skin_hdr;
mod support;
#[path = "draw/techniques.rs"]
mod techniques;

use ddon_render::{
    Alpha, Draw, Fill, Image, Look, Material, RenderError, Renderer, Sampler, Scene, Shading,
    ShadowProxies, Texture, UvTransform, Vertex, View, Wrap,
};
use rstest::rstest;
use std::sync::OnceLock;
use support::Quad;

/// One device for every test, opened once.
fn renderer() -> Option<&'static Renderer> {
    static RENDERER: OnceLock<Result<Renderer, String>> = OnceLock::new();
    match RENDERER.get_or_init(|| Renderer::new().map_err(|why| why.to_string())) {
        Ok(renderer) => Some(renderer),
        Err(why) => {
            eprintln!("draw: unavailable ({why})");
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

fn with_material(material: &str) -> Quad<'_> {
    Quad {
        material: Some(material),
        ..Quad::default()
    }
}

/// The quad's vertex colour (1, 0.5, 0.25), lit.
fn vertex_coloured([r, g, b, _]: [u8; 4]) -> bool {
    r > 180 && g > 100 && g < r && b < g
}

#[rstest]
#[case::vertex_colours(Quad::default(), vertex_coloured)]
#[case::a_binary_container(Quad { uri: None, ..Quad::default() }, vertex_coloured)]
// The red texture times the vertex colour: red alone.
#[case::a_base_colour_texture(
    with_material(r#"{"pbrMetallicRoughness":{"baseColorTexture":{"index":0}}}"#),
    |[r, g, b, _]: [u8; 4]| r > 180 && g < 20 && b < 20
)]
// Masked out everywhere: the background shows through.
#[case::a_mask_above_every_alpha(
    with_material(r#"{"alphaMode":"MASK","alphaCutoff":1.5}"#),
    |pixel: [u8; 4]| pixel == BLUE
)]
// Half transparent over the blue background: red and blue both show.
#[case::blended(
    with_material(r#"{"alphaMode":"BLEND","pbrMetallicRoughness":{"baseColorFactor":[1,0,0,0.5]}}"#),
    |[r, g, b, _]: [u8; 4]| r > 120 && b > 120 && g < 20
)]
fn a_quad_is_drawn_in_the_middle(#[case] quad: Quad<'_>, #[case] matches: fn([u8; 4]) -> bool) {
    let Some(renderer) = renderer() else { return };
    let scene = support::read(&quad.document()).expect("the document reads");
    let image = renderer.draw(&scene, &view()).expect("the scene draws");
    assert_eq!((image.width, image.height), (SIZE, SIZE));
    assert_eq!(
        image.pixels.len(),
        usize::try_from(SIZE * SIZE * 4).expect("small")
    );
    let pixel = center(&image).expect("the centre is inside");
    assert!(matches(pixel), "the centre is {pixel:?}");
    // A corner is outside the circle the quad is fitted in.
    assert_eq!(image.pixel(0, 0), Some(BLUE));
}

/// The quad faces +Z: its normal (0, 0, 1) as a colour is (0.5, 0.5, 1), sRGB (188, 188, 255).
fn normal_coloured([r, g, b, _]: [u8; 4]) -> bool {
    (180..=196).contains(&r) && (180..=196).contains(&g) && b > 250
}

#[rstest]
#[case::normals_as_colours(Look { shading: Shading::Normals, fill: Fill::Faces, proxies: ShadowProxies::Hide, ..Look::default() })]
fn a_quad_is_drawn_with_its_normals_as_colours(#[case] look: Look) {
    let Some(renderer) = renderer() else { return };
    let scene = support::read(&Quad::default().document()).expect("the document reads");
    let image = renderer
        .draw(&scene, &View { look, ..view() })
        .expect("the scene draws");
    let pixel = center(&image).expect("the centre is inside");
    assert!(normal_coloured(pixel), "the centre is {pixel:?}");
}

#[test]
fn a_quad_drawn_by_its_edges_shows_the_edges_over_the_background() {
    let Some(renderer) = renderer() else { return };
    let scene = support::read(&Quad::default().document()).expect("the document reads");
    let look = Look {
        shading: Shading::Lit,
        fill: Fill::Edges,
        proxies: ShadowProxies::Hide,
        ..Look::default()
    };
    let image = renderer
        .draw(&scene, &View { look, ..view() })
        .expect("the scene draws");
    // Inside the quad, away from its edges and its diagonal, the background shows.
    let inside = image.pixel(SIZE / 2 + SIZE / 8, SIZE / 2 + SIZE / 16);
    assert_eq!(inside, Some(BLUE));
    let edges = image
        .pixels
        .chunks(4)
        .filter(|pixel| pixel[0] > 200 && pixel[1] > 200)
        .count();
    assert!(edges > 0, "no pixel has the edges' colour");
}

#[test]
fn the_back_of_a_single_sided_quad_is_not_drawn() {
    let Some(renderer) = renderer() else { return };
    // Turned half round about Y, the quad faces away from the camera.
    let turned = Quad {
        node: r#","rotation":[0,1,0,0]"#,
        ..Quad::default()
    };
    let scene = support::read(&turned.document()).expect("the document reads");
    let image = renderer.draw(&scene, &view()).expect("the scene draws");
    assert_eq!(center(&image), Some(BLUE));
}

#[rstest]
#[case::no_width(View { width: 0, ..View::square(8) })]
#[case::no_height(View { height: 0, ..View::square(8) })]
#[case::past_the_largest_texture(View::square(u32::MAX))]
fn a_size_the_device_cannot_draw_is_refused(#[case] view: View) {
    let Some(renderer) = renderer() else { return };
    let refused = renderer
        .draw(&Scene::default(), &view)
        .expect_err("the size is refused");
    assert!(matches!(refused, RenderError::Size { .. }), "{refused}");
}

#[test]
fn an_empty_scene_is_the_background() {
    let Some(renderer) = renderer() else { return };
    let image = renderer
        .draw(&Scene::default(), &view())
        .expect("the scene draws");
    assert!(image.pixels.chunks(4).all(|pixel| pixel == BLUE));
}

#[rstest]
#[case::no_adapter(|| None, "no usable graphics adapter: none on Direct3D 12 or Vulkan")]
fn a_renderer_without_a_usable_adapter_is_refused(
    #[case] request: fn() -> Option<wgpu::Adapter>,
    #[case] reason: &str,
) {
    let refused = Renderer::with_adapter(request).err();
    assert_eq!(refused.map(|why| why.to_string()), Some(reason.to_owned()));
}

fn sub_quad(x0: f32, y0: f32, x1: f32, y1: f32, material: usize) -> Draw {
    let vertex = |x: f32, y: f32, u: f32, v: f32| Vertex {
        position: [x, y, 0.0],
        normal: [0.0, 0.0, 1.0],
        tangent: [1.0, 0.0, 0.0, 1.0],
        uv: [u, v],
        uv1: [0.0, 0.0],
        color: [1.0; 4],
    };
    Draw {
        vertices: vec![
            vertex(x0, y0, 0.0, 1.0),
            vertex(x1, y0, 1.0, 1.0),
            vertex(x1, y1, 1.0, 0.0),
            vertex(x0, y1, 0.0, 0.0),
        ],
        indices: vec![0, 1, 2, 0, 2, 3],
        material,
        mesh: material,
        ..Draw::default()
    }
}

fn solid_image(width: u32, height: u32, rgba: [u8; 4]) -> Image {
    let count = usize::try_from(width * height).unwrap_or(0);
    Image {
        width,
        height,
        pixels: rgba.repeat(count),
    }
}

fn multi_material_scene() -> Scene {
    let repeat_linear = Sampler {
        wrap_u: Wrap::Repeat,
        wrap_v: Wrap::Repeat,
        linear: true,
    };
    let clamp_mirror_nearest = Sampler {
        wrap_u: Wrap::ClampToEdge,
        wrap_v: Wrap::MirroredRepeat,
        linear: false,
    };
    Scene {
        draws: vec![
            sub_quad(-0.95, 0.05, -0.05, 0.95, 0),
            sub_quad(0.05, 0.05, 0.95, 0.95, 1),
            sub_quad(-0.95, -0.95, -0.05, -0.05, 2),
            sub_quad(0.05, -0.95, 0.95, -0.05, 3),
        ],
        materials: vec![
            Material {
                name: Some("red-npot".to_owned()),
                texture: Some(Texture {
                    image: 0,
                    sampler: repeat_linear,
                    transform: UvTransform::IDENTITY,
                }),
                ..Material::default()
            },
            Material {
                name: Some("green-odd".to_owned()),
                texture: Some(Texture {
                    image: 1,
                    sampler: repeat_linear,
                    transform: UvTransform::IDENTITY,
                }),
                ..Material::default()
            },
            Material {
                name: Some("cyan-untextured".to_owned()),
                base_color: [0.0, 1.0, 1.0, 1.0],
                alpha: Alpha::Opaque,
                ..Material::default()
            },
            Material {
                name: Some("yellow-nearest".to_owned()),
                texture: Some(Texture {
                    image: 2,
                    sampler: clamp_mirror_nearest,
                    transform: UvTransform::IDENTITY,
                }),
                ..Material::default()
            },
        ],
        images: vec![
            ddon_render::SceneImage::Rgba(solid_image(5, 7, [255, 0, 0, 255])),
            ddon_render::SceneImage::Rgba(solid_image(3, 3, [0, 255, 0, 255])),
            ddon_render::SceneImage::Rgba(solid_image(4, 4, [255, 255, 0, 255])),
        ],
        notes: Vec::new(),
        ..Scene::default()
    }
}

#[test]
fn merged_batches_and_deduplicated_samplers_render_multi_material_scene() {
    let Some(base) = renderer() else { return };
    let fresh = base.reopen().expect("reopens on shared device");
    assert_eq!(fresh.sampler_count(), 0);
    let scene = multi_material_scene();

    let uploaded = fresh.upload(&scene).expect("uploads");
    assert_eq!(uploaded.batch_count(), 1);
    assert_eq!(fresh.sampler_count(), 2);
    let _uploaded_again = fresh.upload(&scene).expect("uploads again");
    assert_eq!(fresh.sampler_count(), 2);

    let first = fresh.draw(&scene, &view()).expect("draws first");
    let second = fresh.draw(&scene, &view()).expect("draws second");
    assert_eq!(first, second);

    let top_left = first.pixel(SIZE * 3 / 8, SIZE * 3 / 8).expect("top-left");
    let top_right = first.pixel(SIZE * 5 / 8, SIZE * 3 / 8).expect("top-right");
    let bottom_left = first
        .pixel(SIZE * 3 / 8, SIZE * 5 / 8)
        .expect("bottom-left");
    let bottom_right = first
        .pixel(SIZE * 5 / 8, SIZE * 5 / 8)
        .expect("bottom-right");
    assert!(
        top_left[0] > 180 && top_left[1] < 20 && top_left[2] < 20,
        "top-left red: {top_left:?}"
    );
    assert!(
        top_right[1] > 180 && top_right[0] < 20 && top_right[2] < 20,
        "top-right green: {top_right:?}"
    );
    assert!(
        bottom_left[1] > 180 && bottom_left[2] > 180 && bottom_left[0] < 20,
        "bottom-left cyan: {bottom_left:?}"
    );
    assert!(
        bottom_right[0] > 180 && bottom_right[1] > 180 && bottom_right[2] < 20,
        "bottom-right yellow: {bottom_right:?}"
    );
}

#[test]
fn unlit_and_shaded_modes_and_helper_proxy_toggle_render_distinctly() {
    let Some(renderer) = renderer() else { return };
    let mut scene = Scene {
        draws: vec![sub_quad(-0.9, -0.9, 0.9, 0.9, 0)],
        materials: vec![Material {
            name: Some("shaded".to_owned()),
            base_color: [0.8, 0.2, 0.2, 1.0],
            normal_texture: Some(Texture {
                image: 0,
                sampler: Sampler {
                    wrap_u: Wrap::Repeat,
                    wrap_v: Wrap::Repeat,
                    linear: true,
                },
                transform: UvTransform::IDENTITY,
            }),
            normal_scale: 1.0,
            specular_color: [1.0, 1.0, 1.0],
            roughness: 0.2,
            emissive_factor: [0.0, 0.25, 0.0],
            ..Material::default()
        }],
        // Tilted tangent-space normal pointing toward +X/+Z.
        images: vec![ddon_render::SceneImage::Rgba(solid_image(
            2,
            2,
            [220, 128, 200, 255],
        ))],
        notes: Vec::new(),
        ..Scene::default()
    };
    let unlit = renderer
        .draw(
            &scene,
            &View {
                look: Look {
                    shading: Shading::Unlit,
                    ..Look::default()
                },
                ..view()
            },
        )
        .expect("unlit draws");
    let shaded = renderer
        .draw(
            &scene,
            &View {
                look: Look {
                    shading: Shading::Shaded,
                    ..Look::default()
                },
                ..view()
            },
        )
        .expect("shaded draws");
    let u_px = center(&unlit).expect("center");
    let s_px = center(&shaded).expect("center");
    assert_ne!(u_px, BLUE);
    assert_ne!(s_px, BLUE);
    assert_ne!(u_px, s_px);

    // Marking the only material as a helper hides it under Hide and draws it under Show.
    scene.materials[0].is_helper = true;
    let hidden = renderer.draw(&scene, &view()).expect("hidden draws");
    assert_eq!(center(&hidden), Some(BLUE));
    let shown = renderer
        .draw(
            &scene,
            &View {
                look: Look {
                    proxies: ShadowProxies::Show,
                    ..Look::default()
                },
                ..view()
            },
        )
        .expect("shown draws");
    assert_ne!(center(&shown), Some(BLUE));
}

#[test]
fn instanced_draw_renders_placed_instances_and_skips_culled() {
    use ddon_render::glam::{Mat4, Vec3};
    use ddon_render::{Camera, InstanceInput, Projection, Shot};

    let Some(renderer) = renderer() else { return };
    let v = |x: f32, y: f32| Vertex {
        position: [x, y, 0.0],
        normal: [0.0, 0.0, 1.0],
        tangent: [1.0, 0.0, 0.0, 1.0],
        uv: [0.0, 0.0],
        uv1: [0.0, 0.0],
        color: [1.0, 0.0, 0.0, 1.0],
    };
    let proto = Scene {
        draws: vec![Draw {
            vertices: vec![
                v(-0.55, -0.55),
                v(0.55, -0.55),
                v(0.55, 0.55),
                v(-0.55, 0.55),
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
            material: 0,
            mesh: 0,
            ..Draw::default()
        }],
        materials: vec![Material::default()],
        ..Scene::default()
    };
    let local = proto.bounds().expect("bounds");
    let left_m = Mat4::from_translation(Vec3::new(-0.9, 0.0, 0.0));
    let right_m = Mat4::from_translation(Vec3::new(0.9, 0.0, 0.0));
    let behind_m = Mat4::from_translation(Vec3::new(0.0, 0.0, 20.0));
    let instances = [
        InstanceInput {
            prototype: 0,
            model: left_m,
            world_bounds: Some(local.transformed(left_m)),
        },
        InstanceInput {
            prototype: 0,
            model: right_m,
            world_bounds: Some(local.transformed(right_m)),
        },
        InstanceInput {
            prototype: 0,
            model: behind_m,
            world_bounds: Some(local.transformed(behind_m)),
        },
    ];
    let shot = Shot {
        camera: Camera {
            eye: Vec3::new(0.0, 0.0, 4.0),
            target: Vec3::ZERO,
            up: Vec3::Y,
            fov_y: std::f32::consts::FRAC_PI_3,
            aspect: 1.0,
            near: 0.5,
            far: 20.0,
            projection: Projection::Perspective,
        },
        look: Look {
            shading: Shading::Unlit,
            ..Look::default()
        },
        background: [0.0, 0.0, 1.0, 1.0],
    };
    let rendered = renderer
        .draw_instanced_shot(&[&proto], &instances, &shot, SIZE, SIZE)
        .expect("instanced renders");
    let left_px = rendered.pixel(SIZE * 3 / 10, SIZE / 2).expect("left");
    let mid_px = center(&rendered).expect("mid");
    let right_px = rendered.pixel(SIZE * 7 / 10, SIZE / 2).expect("right");
    assert!(
        left_px[0] > 220 && left_px[1] < 20 && left_px[2] < 20,
        "left hit: {left_px:?}"
    );
    assert_eq!(mid_px, BLUE, "center gap shows background");
    assert!(
        right_px[0] > 220 && right_px[1] < 20 && right_px[2] < 20,
        "right hit: {right_px:?}"
    );
}

fn bc1_red_quad_scene(fallback_called: std::sync::Arc<std::sync::atomic::AtomicBool>) -> Scene {
    use ddon_render::{CompressedFormat, CompressedImage};
    use std::sync::Arc;
    use std::sync::atomic::Ordering;

    // Solid bright red in BC1: color0 = 0xF800 (red), color1 = 0xF800, indices = 0.
    let mut bc1_red_block = [0u8; 8];
    bc1_red_block[0..2].copy_from_slice(&0xF800_u16.to_le_bytes());
    bc1_red_block[2..4].copy_from_slice(&0xF800_u16.to_le_bytes());
    let v = |position: [f32; 3], uv: [f32; 2]| Vertex {
        position,
        normal: [0.0, 0.0, 1.0],
        tangent: [1.0, 0.0, 0.0, 1.0],
        uv,
        uv1: [0.0, 0.0],
        color: [1.0; 4],
    };
    Scene {
        draws: vec![Draw {
            vertices: vec![
                v([-1.0, -1.0, 0.0], [0.0, 0.0]),
                v([1.0, -1.0, 0.0], [1.0, 0.0]),
                v([1.0, 1.0, 0.0], [1.0, 1.0]),
                v([-1.0, 1.0, 0.0], [0.0, 1.0]),
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
            material: 0,
            mesh: 0,
            ..Draw::default()
        }],
        materials: vec![Material {
            texture: Some(Texture {
                image: 0,
                sampler: Sampler {
                    wrap_u: Wrap::Repeat,
                    wrap_v: Wrap::Repeat,
                    linear: true,
                },
                transform: UvTransform::IDENTITY,
            }),
            ..Material::default()
        }],
        images: vec![ddon_render::SceneImage::Compressed(CompressedImage {
            width: 8,
            height: 8,
            format: CompressedFormat::Bc1UnormSrgb,
            mips: vec![
                bc1_red_block.repeat(4),
                bc1_red_block.to_vec(),
                bc1_red_block.to_vec(),
                bc1_red_block.to_vec(),
            ],
            fallback: Some(Arc::new(move || {
                fallback_called.store(true, Ordering::SeqCst);
                Ok(Image {
                    width: 8,
                    height: 8,
                    pixels: [0, 255, 0, 255].repeat(64),
                })
            })),
        })],
        notes: Vec::new(),
        ..Scene::default()
    }
}

#[test]
fn bcn_compressed_texture_uploads_directly_with_mips_and_srgb() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    let Some(renderer) = renderer() else { return };
    if !renderer.supports_bc() {
        eprintln!("draw: BCn passthrough skipped (adapter lacks TEXTURE_COMPRESSION_BC)");
        return;
    }
    let fallback_called = Arc::new(AtomicBool::new(false));
    let scene = bc1_red_quad_scene(Arc::clone(&fallback_called));
    let rendered = renderer
        .draw(
            &scene,
            &View {
                look: Look {
                    shading: Shading::Unlit,
                    ..Look::default()
                },
                ..view()
            },
        )
        .expect("bcn draws");
    assert!(
        !fallback_called.load(Ordering::SeqCst),
        "native BCn path must not invoke software fallback"
    );
    let px = center(&rendered).expect("center");
    assert!(px[0] > 220 && px[1] < 20 && px[2] < 20, "red BC1: {px:?}");
}

#[rstest]
#[case::identity(UvTransform::IDENTITY, [255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 0])]
#[case::plus_quarter_turn_rotates_image_cw(
    UvTransform::new([0.0, 1.0], std::f32::consts::FRAC_PI_2, [1.0, 1.0]),
    [0, 0, 255],
    [255, 0, 0],
    [255, 255, 0],
    [0, 255, 0]
)]
#[case::minus_quarter_turn_rotates_image_ccw(
    UvTransform::new([1.0, 0.0], -std::f32::consts::FRAC_PI_2, [1.0, 1.0]),
    [0, 255, 0],
    [255, 255, 0],
    [255, 0, 0],
    [0, 0, 255]
)]
fn gpu_texture_transform_rotation_matches_gltf_spec(
    #[case] transform: UvTransform,
    #[case] tl_rgb: [u8; 3],
    #[case] tr_rgb: [u8; 3],
    #[case] bl_rgb: [u8; 3],
    #[case] br_rgb: [u8; 3],
) {
    let Some(renderer) = renderer() else { return };
    // 2x2 asymmetric texture: TL=red, TR=green, BL=blue, BR=yellow.
    let img = Image {
        width: 2,
        height: 2,
        pixels: vec![
            255, 0, 0, 255, // (0, 0) red
            0, 255, 0, 255, // (1, 0) green
            0, 0, 255, 255, // (0, 1) blue
            255, 255, 0, 255, // (1, 1) yellow
        ],
    };
    let mut draw = sub_quad(-1.0, -1.0, 1.0, 1.0, 0);
    // Use UVs matching texel centers near each corner so nearest sampling hits exact texels.
    draw.vertices[0].uv = [0.0, 1.0];
    draw.vertices[1].uv = [1.0, 1.0];
    draw.vertices[2].uv = [1.0, 0.0];
    draw.vertices[3].uv = [0.0, 0.0];
    let scene = Scene {
        draws: vec![draw],
        materials: vec![Material {
            texture: Some(Texture {
                image: 0,
                sampler: Sampler {
                    wrap_u: Wrap::Repeat,
                    wrap_v: Wrap::Repeat,
                    linear: false,
                },
                transform,
            }),
            ..Material::default()
        }],
        images: vec![ddon_render::SceneImage::Rgba(img)],
        ..Scene::default()
    };
    let shot = ddon_render::Shot {
        camera: ddon_render::Camera {
            eye: ddon_render::glam::Vec3::new(0.0, 0.0, 3.0),
            target: ddon_render::glam::Vec3::ZERO,
            up: ddon_render::glam::Vec3::Y,
            fov_y: std::f32::consts::FRAC_PI_3,
            aspect: 1.0,
            near: 0.1,
            far: 10.0,
            projection: ddon_render::Projection::Perspective,
        },
        look: Look {
            shading: Shading::Unlit,
            ..Look::default()
        },
        background: [0.0, 0.0, 0.0, 1.0],
    };
    let rendered = renderer
        .draw_shot(&scene, &shot, SIZE, SIZE)
        .expect("draws");
    let check = |x: u32, y: u32, expected: [u8; 3], label: &str| {
        let px = rendered.pixel(x, y).expect(label);
        let close = |a: u8, b: u8| a.abs_diff(b) <= 8;
        assert!(
            close(px[0], expected[0]) && close(px[1], expected[1]) && close(px[2], expected[2]),
            "{label}: got {px:?}, expected {expected:?}"
        );
    };
    check(SIZE * 3 / 8, SIZE * 3 / 8, tl_rgb, "top-left");
    check(SIZE * 5 / 8, SIZE * 3 / 8, tr_rgb, "top-right");
    check(SIZE * 3 / 8, SIZE * 5 / 8, bl_rgb, "bottom-left");
    check(SIZE * 5 / 8, SIZE * 5 / 8, br_rgb, "bottom-right");
}

#[test]
fn draw_variant_and_update_pose_render_distinct_outputs() {
    use ddon_render::glam::{Mat4, Vec3};
    use ddon_render::{DrawSkin, Skin, SkinVertex};
    use std::collections::BTreeMap;

    let Some(renderer) = renderer() else { return };
    let mut scene = Scene {
        draws: vec![sub_quad(-0.5, -0.5, 0.5, 0.5, 0)],
        materials: vec![
            Material {
                base_color: [1.0, 0.0, 0.0, 1.0],
                ..Material::default()
            },
            Material {
                base_color: [0.0, 1.0, 0.0, 1.0],
                ..Material::default()
            },
        ],
        ..Scene::default()
    };
    scene.set_variants(
        vec!["green".to_owned()],
        vec![BTreeMap::from([(0usize, 1usize)])],
    );
    scene.set_skins(
        vec![Skin {
            joints: vec![0],
            joint_names: vec![Some("root".to_owned())],
            inverse_bind_matrices: vec![Mat4::IDENTITY],
            bind_worlds: vec![Mat4::IDENTITY],
        }],
        vec![Some(DrawSkin {
            skin: 0,
            vertices: vec![
                SkinVertex {
                    joints: [0, 0, 0, 0],
                    weights: [1.0, 0.0, 0.0, 0.0],
                };
                4
            ],
        })],
    );
    let unlit = View {
        look: Look {
            shading: Shading::Unlit,
            ..Look::default()
        },
        ..view()
    };
    let default_img = renderer
        .draw_variant(&scene, None, &unlit)
        .expect("default");
    let variant_img = renderer
        .draw_variant(&scene, Some(0), &unlit)
        .expect("variant");
    let dp = center(&default_img).expect("center");
    let vp = center(&variant_img).expect("center");
    assert!(dp[0] > 220 && dp[1] < 20, "default red: {dp:?}");
    assert!(vp[1] > 220 && vp[0] < 20, "variant green: {vp:?}");

    // Pose joint 0 far to the right with the bind camera: center becomes background blue.
    let shot = ddon_render::plan::fitted_shot(&scene, &unlit);
    let posed = scene.posed(&[Mat4::from_translation(Vec3::new(10.0, 0.0, 0.0))]);
    let posed_img = renderer
        .draw_shot(&posed, &shot, SIZE, SIZE)
        .expect("posed draw");
    assert_eq!(center(&posed_img), Some(BLUE));

    // Also exercise in-place vertex buffer update on Uploaded without re-uploading textures.
    let uploaded = renderer.upload(&scene).expect("upload");
    renderer.update_pose(
        &uploaded,
        &scene,
        &[Mat4::from_translation(Vec3::new(10.0, 0.0, 0.0))],
    );
}
