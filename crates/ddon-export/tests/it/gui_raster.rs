//! A screen's draw list drawn (`gui_raster::rasterise`): each blend mode the effect file reads
//! on a pixel inside the quad and one outside, and each stencil mask on a pixel inside and one
//! outside its shape.

use ddon_client::gui_scene::blend::BlendStates;
use ddon_client::gui_scene::{Assets, Request, scene};
use ddon_client::shader::{BlendDesc, WriteMask};
use ddon_client_test::fixture::gui_screen::{P, ScreenBuilder};
use ddon_export::gui_raster::rasterise;
use rstest::rstest;
use std::collections::BTreeMap;

/// The 21 modes' descs as `DDOShaderPackage.mfx` holds them (`export --to json`, 2026-12-05):
/// `blend_enable`, then src, dest, op and the alpha's asrc, adest, aop; `None` for mode 19.
const MFX: [Option<(u8, [u8; 6])>; 21] = [
    Some((0, [1, 0, 0, 1, 0, 0])),
    Some((1, [4, 5, 0, 1, 0, 0])),
    Some((1, [5, 4, 0, 1, 0, 0])),
    Some((1, [1, 1, 0, 1, 0, 0])),
    Some((1, [0, 2, 0, 1, 0, 0])),
    Some((1, [4, 1, 0, 1, 0, 0])),
    Some((1, [5, 1, 0, 1, 0, 0])),
    Some((1, [11, 0, 0, 1, 0, 0])),
    Some((1, [11, 12, 0, 1, 0, 0])),
    Some((1, [1, 1, 4, 1, 1, 4])),
    Some((1, [2, 1, 0, 1, 0, 0])),
    Some((1, [2, 5, 0, 1, 0, 0])),
    Some((1, [4, 1, 2, 1, 0, 0])),
    Some((1, [5, 1, 2, 1, 0, 0])),
    Some((1, [4, 5, 2, 1, 0, 0])),
    Some((1, [2, 1, 2, 1, 0, 0])),
    Some((1, [2, 5, 2, 1, 0, 0])),
    Some((1, [1, 1, 2, 1, 0, 0])),
    Some((1, [4, 5, 0, 4, 1, 0])),
    None,
    Some((1, [4, 1, 0, 1, 0, 0])),
];

fn blends() -> BlendStates {
    BlendStates::from_descs(
        MFX.iter()
            .map(|entry| {
                entry.map(|(enable, [src, dest, op, asrc, adest, aop])| BlendDesc {
                    atc_enable: false,
                    blend_enable: enable,
                    blend_src: src,
                    blend_dest: dest,
                    blend_op: op,
                    blend_asrc: asrc,
                    blend_adest: adest,
                    blend_aop: aop,
                    wmask: [WriteMask::ALL; 8],
                })
            })
            .collect(),
    )
}

/// A 16 by 16 screen whose animation's objects `objects` builds.
fn draw(objects: impl FnOnce(&mut ScreenBuilder, usize), background: [u8; 4]) -> image::RgbaImage {
    let mut builder = ScreenBuilder::new().view_size([16, 16]);
    builder.instance("Null", "cGUIInstNull", &[], None);
    let root = builder.animation(3, "anim", &[("DEFAULT", 0)]);
    builder.instance(
        "inst",
        "cGUIInstAnimation",
        &[("AnimationId", P::Int(3))],
        Some(0),
    );
    objects(&mut builder, root);
    let request = Request {
        sequence: "DEFAULT".to_owned(),
        frame: 0.0,
        size: None,
        hidden: Vec::new(),
        texts: BTreeMap::new(),
        messages: BTreeMap::new(),
    };
    let scene = scene(&builder.build(), &request, &blends(), &Assets::default());
    rasterise(&scene, &BTreeMap::new(), background).image
}

/// A polygon of `size` at (x, y), its colour 0-255 and its blend mode and mask.
fn polygon(
    x: f32,
    y: f32,
    size: f32,
    color: [f32; 4],
    blend: i32,
    mask: i32,
) -> Vec<(&'static str, P)> {
    vec![
        ("PosX", P::Float(x)),
        ("PosY", P::Float(y)),
        ("Size", P::Vector([size, size, 0.0, 0.0])),
        ("VertexColor", P::Vector(color)),
        ("BlendState", P::InitInt(blend)),
        ("Mask", P::InitInt(mask)),
    ]
}

/// Source (200, 100, 0, 51: alpha 0.2) over (100, 100, 100, 255).
#[rstest]
#[case::default_writes_the_source(0, [200, 100, 0, 51])]
#[case::blend_alpha(1, [120, 100, 80, 214])]
#[case::blend_inv_alpha(2, [180, 100, 20, 92])]
#[case::add(3, [255, 200, 100, 255])]
#[case::mul(4, [78, 39, 0, 51])]
#[case::add_alpha(5, [140, 120, 100, 255])]
#[case::add_inv_alpha(6, [255, 180, 100, 255])]
#[case::blend_factor_constant_as_one(7, [200, 100, 0, 51])]
#[case::blend_factor_alpha_constant_as_one(8, [200, 100, 0, 51])]
#[case::max(9, [200, 100, 100, 255])]
#[case::add_color(10, [255, 139, 100, 255])]
#[case::blend_color(11, [237, 119, 80, 214])]
#[case::rev_sub_alpha(12, [60, 80, 100, 245])]
#[case::rev_sub_inv_alpha(13, [0, 20, 100, 214])]
#[case::rev_sub_blend_alpha(14, [40, 60, 80, 194])]
#[case::rev_sub_color(15, [0, 61, 100, 245])]
#[case::rev_sub_blend_color(16, [0, 41, 80, 194])]
#[case::rev_sub(17, [0, 0, 100, 204])]
#[case::color_blend_alpha_add(18, [120, 100, 80, 255])]
#[case::nineteen_as_blend_alpha(19, [120, 100, 80, 214])]
#[case::add_inv_color(20, [140, 120, 100, 255])]
fn a_blend_mode_blends_by_its_state(#[case] mode: i32, #[case] inside: [u8; 4]) {
    let image = draw(
        |builder, root| {
            builder.object(
                root,
                "a",
                "cGUIObjPolygon",
                &polygon(2.0, 2.0, 4.0, [200.0, 100.0, 0.0, 51.0], mode, 0),
            );
        },
        [100, 100, 100, 255],
    );
    assert_eq!(image.get_pixel(3, 3).0, inside, "inside");
    assert_eq!(image.get_pixel(10, 10).0, [100, 100, 100, 255], "outside");
}

#[test]
fn a_pixel_whose_alpha_is_zero_fails_the_alpha_test() {
    let image = draw(
        |builder, root| {
            builder.object(
                root,
                "a",
                "cGUIObjPolygon",
                &polygon(0.0, 0.0, 8.0, [255.0, 255.0, 255.0, 0.0], 0, 0),
            );
        },
        [10, 20, 30, 255],
    );
    assert_eq!(image.get_pixel(3, 3).0, [10, 20, 30, 255]);
}

const RED: [f32; 4] = [255.0, 0.0, 0.0, 255.0];
const WHITE: [f32; 4] = [255.0; 4];

/// A mask of `mask` over (0, 0)-(8, 8), under an outer mask of `outer` over (4, 4)-(12, 12)
/// where there is one, its child red over the whole screen; the pixels (2, 2), (6, 6), (10, 10)
/// and (14, 14), red or not.
#[rstest]
#[case::on(1, None, [true, true, false, false])]
#[case::reverse(2, None, [false, false, true, true])]
#[case::on_add_at_the_top(4, None, [true, true, false, false])]
#[case::reverse_add_at_the_top(5, None, [false, false, true, true])]
#[case::on_inside_on_intersects(1, Some(1), [false, true, false, false])]
#[case::reverse_inside_on(2, Some(1), [false, false, true, false])]
#[case::on_add_inside_on_unites(4, Some(1), [true, true, true, false])]
#[case::reverse_add_inside_on(5, Some(1), [false, false, false, true])]
fn a_mask_clips_its_children(
    #[case] mask: i32,
    #[case] outer: Option<i32>,
    #[case] red: [bool; 4],
) {
    let image = draw(
        |builder, root| {
            let mut parent = root;
            if let Some(outer) = outer {
                parent = builder.object(
                    root,
                    "outer",
                    "cGUIObjPolygon",
                    &polygon(4.0, 4.0, 8.0, WHITE, 1, outer),
                );
            }
            let mut shape = polygon(0.0, 0.0, 8.0, WHITE, 1, mask);
            shape.push(("ReferencePosition", P::InitInt(0)));
            let masking = builder.object(parent, "m", "cGUIObjPolygon", &shape);
            let mut child = polygon(0.0, 0.0, 16.0, RED, 1, 0);
            child.push(("ReferencePosition", P::InitInt(0)));
            builder.object(masking, "c", "cGUIObjPolygon", &child);
        },
        [0, 0, 0, 255],
    );
    let at = [2, 6, 10, 14].map(|place| image.get_pixel(place, place).0 == [255, 0, 0, 255]);
    assert_eq!(at, red);
}

/// An alpha mask of `mask` over (0, 0)-(8, 8), half opaque, under an outer one of `outer` over
/// (4, 4)-(12, 12) where there is one, its child opaque red over the whole screen blended by
/// `BSBlendAlpha` over clear black (whose alpha equation is its colour's: the alpha squared);
/// the pixels (2, 2), (6, 6), (10, 10) and (14, 14).
#[rstest]
#[case::alpha(3, None, [[128, 0, 0, 64], [128, 0, 0, 64], [0; 4], [0; 4]])]
#[case::alpha_add_at_the_top(6, None, [[128, 0, 0, 64], [128, 0, 0, 64], [0; 4], [0; 4]])]
#[case::alpha_inside_alpha_multiplies(3, Some(3), [[0; 4], [64, 0, 0, 16], [0; 4], [0; 4]])]
#[case::alpha_add_inside_alpha_adds(
    6,
    Some(3),
    [[128, 0, 0, 64], [255, 0, 0, 255], [128, 0, 0, 64], [0; 4]]
)]
fn an_alpha_mask_multiplies_its_childrens_alpha(
    #[case] mask: i32,
    #[case] outer: Option<i32>,
    #[case] pixels: [[u8; 4]; 4],
) {
    let half = [255.0, 255.0, 255.0, 128.0];
    let image = draw(
        |builder, root| {
            let mut parent = root;
            if let Some(outer) = outer {
                parent = builder.object(
                    root,
                    "outer",
                    "cGUIObjPolygon",
                    &polygon(4.0, 4.0, 8.0, half, 1, outer),
                );
            }
            let mut shape = polygon(0.0, 0.0, 8.0, half, 1, mask);
            shape.push(("ReferencePosition", P::InitInt(0)));
            let masking = builder.object(parent, "m", "cGUIObjPolygon", &shape);
            let mut child = polygon(0.0, 0.0, 16.0, RED, 1, 0);
            child.push(("ReferencePosition", P::InitInt(0)));
            builder.object(masking, "c", "cGUIObjPolygon", &child);
        },
        [0, 0, 0, 0],
    );
    let at = [2, 6, 10, 14].map(|place| image.get_pixel(place, place).0);
    assert_eq!(at, pixels);
}
