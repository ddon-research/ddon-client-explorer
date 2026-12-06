//! A scene drawn on the graphics device and read back. Without a device each test prints
//! `unavailable` with the reason and checks nothing.

mod support;

use ddon_render::{Fill, Image, Look, RenderError, Renderer, Scene, Shading, View};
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
#[case::normals_as_colours(Look { shading: Shading::Normals, fill: Fill::Faces })]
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
