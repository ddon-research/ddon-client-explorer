//! A screen's draw list (`gui_scene::scene`) over synthetic screens: the sibling order, the
//! anchoring by `Alignment`, `ResolutionAdjust` and `ReferencePosition`, the masks, the keyed
//! parameters at a frame in each key mode, a mirrored texture rectangle, the blend modes not
//! read, texture sets and text.

use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::gui::Gui;
use ddon_client::gui_font::{Font, FontChar};
use ddon_client::gui_scene::blend::BlendStates;
use ddon_client::gui_scene::{Assets, FontFace, Request, Scene, Step, TextureSource, scene};
use ddon_client::shader::BlendDesc;
use ddon_client::tbl2::types::F32;
use ddon_client_test::fixture::gui_screen::{K, P, ScreenBuilder};
use rstest::rstest;
use std::collections::BTreeMap;

/// `BSBlendAlpha`'s desc as `DDOShaderPackage.mfx` holds it: SrcAlpha, InvSrcAlpha, Add.
const BLEND_ALPHA: BlendDesc = BlendDesc {
    atc_enable: false,
    blend_enable: 1,
    blend_src: 4,
    blend_dest: 5,
    blend_op: 0,
    blend_asrc: 1,
    blend_adest: 0,
    blend_aop: 0,
    wmask: [15; 8],
};

/// Every mode's state read but 3 (`BSAdd`).
fn blends() -> BlendStates {
    BlendStates::from_descs(
        (0..21)
            .map(|mode| (mode != 3).then_some(BLEND_ALPHA))
            .collect(),
    )
}

fn request(frame: f32, size: Option<[u32; 2]>) -> Request {
    Request {
        sequence: "DEFAULT".to_owned(),
        frame,
        size,
        hidden: Vec::new(),
        texts: BTreeMap::new(),
        messages: BTreeMap::new(),
    }
}

/// A polygon's properties: `Size` w by h at (x, y), its `Priority`.
fn polygon(x: f32, y: f32, size: f32, priority: i32) -> Vec<(&'static str, P)> {
    vec![
        ("PosX", P::Float(x)),
        ("PosY", P::Float(y)),
        ("Priority", P::Int(priority)),
        ("Size", P::Vector([size, size, 0.0, 0.0])),
        ("VertexColor", P::Vector([255.0; 4])),
        ("BlendState", P::InitInt(1)),
    ]
}

/// A screen of one animation instance under a `Null` instance with `props`, its root's
/// objects built by `objects`.
fn screen_with(
    null: &[(&str, P)],
    objects: impl FnOnce(&mut ScreenBuilder, usize),
) -> ScreenBuilder {
    let mut builder = ScreenBuilder::new();
    let top = builder.instance("Null", "cGUIInstNull", null, None);
    let root = builder.animation(3, "anim", &[("DEFAULT", 100)]);
    builder.instance(
        "inst",
        "cGUIInstAnimation",
        &[("AnimationId", P::Int(3)), ("ResourceId", P::Int(-1))],
        Some(top),
    );
    objects(&mut builder, root);
    builder
}

fn drawn(scene: &Scene) -> Vec<String> {
    scene
        .report
        .drawn
        .iter()
        .map(|drawn| drawn.node.rsplit('/').next().unwrap_or_default().to_owned())
        .collect()
}

fn bounds(scene: &Scene, at: usize) -> [f32; 4] {
    scene.report.drawn[at].bounds
}

#[rstest]
#[case::ascending(&[30, 10, 20], &["b", "c", "a"])]
#[case::equal_keep_the_file_order(&[10, 10, 5], &["c", "a", "b"])]
#[case::one(&[7], &["a"])]
fn siblings_draw_by_priority_ascending_and_stable(
    #[case] priorities: &[i32],
    #[case] order: &[&str],
) {
    let screen = screen_with(&[], |builder, root| {
        for (name, priority) in ["a", "b", "c"].iter().zip(priorities) {
            builder.object(
                root,
                name,
                "cGUIObjPolygon",
                &polygon(0.0, 0.0, 4.0, *priority),
            );
        }
    })
    .build();
    assert_eq!(
        drawn(&scene(
            &screen,
            &request(0.0, None),
            &blends(),
            &Assets::default()
        )),
        order
    );
}

#[test]
fn a_parent_draws_before_its_sorted_children_and_after_its_lower_siblings() {
    let screen = screen_with(&[], |builder, root| {
        let parent = builder.object(
            root,
            "parent",
            "cGUIObjPolygon",
            &polygon(0.0, 0.0, 4.0, 20),
        );
        builder.object(root, "low", "cGUIObjPolygon", &polygon(0.0, 0.0, 4.0, 10));
        builder.object(
            parent,
            "child2",
            "cGUIObjPolygon",
            &polygon(0.0, 0.0, 4.0, 9),
        );
        builder.object(
            parent,
            "child1",
            "cGUIObjPolygon",
            &polygon(0.0, 0.0, 4.0, 1),
        );
    })
    .build();
    assert_eq!(
        drawn(&scene(
            &screen,
            &request(0.0, None),
            &blends(),
            &Assets::default()
        )),
        ["low", "parent", "child1", "child2"]
    );
}

#[rstest]
#[case::none(0, [10.0, 20.0])]
#[case::left_top(1, [10.0, 20.0])]
#[case::centre_top(2, [650.0, 20.0])]
#[case::right_top(3, [1290.0, 20.0])]
#[case::left_centre(4, [10.0, 380.0])]
#[case::centre(5, [650.0, 380.0])]
#[case::right_centre(6, [1290.0, 380.0])]
#[case::left_bottom(7, [10.0, 740.0])]
#[case::centre_bottom(8, [650.0, 740.0])]
#[case::right_bottom(9, [1290.0, 740.0])]
fn an_alignment_takes_its_point_of_the_view(#[case] alignment: i32, #[case] origin: [f32; 2]) {
    let screen = screen_with(
        &[
            ("Alignment", P::InitInt(alignment)),
            ("PosX", P::Float(10.0)),
            ("PosY", P::Float(20.0)),
        ],
        |builder, root| {
            builder.object(root, "a", "cGUIObjPolygon", &polygon(0.0, 0.0, 4.0, 0));
        },
    )
    .build();
    let scene = scene(&screen, &request(0.0, None), &blends(), &Assets::default());
    assert_eq!(
        bounds(&scene, 0),
        [origin[0], origin[1], origin[0] + 4.0, origin[1] + 4.0]
    );
}

/// At 640x1440 against 1280x720: sx 0.5, sy 2.
#[rstest]
#[case::follow(0, [1.0, 1.0])]
#[case::none(1, [1.0, 1.0])]
#[case::variable(2, [0.5, 2.0])]
#[case::variable_stretch(3, [1.0, 2.0])]
#[case::variable_shrink(4, [0.5, 1.0])]
#[case::small_proportional(5, [0.5, 0.5])]
#[case::small_proportional_stretch(6, [1.0, 1.0])]
#[case::small_proportional_shrink(7, [0.5, 0.5])]
#[case::big_proportional(8, [2.0, 2.0])]
#[case::big_proportional_stretch(9, [2.0, 2.0])]
#[case::big_proportional_shrink(10, [1.0, 1.0])]
fn a_resolution_adjust_scales_the_translation_and_the_size(
    #[case] mode: i32,
    #[case] scale: [f32; 2],
) {
    let screen = screen_with(
        &[
            ("ResolutionAdjust", P::InitInt(mode)),
            ("PosX", P::Float(100.0)),
            ("PosY", P::Float(100.0)),
        ],
        |builder, root| {
            builder.object(root, "a", "cGUIObjPolygon", &polygon(0.0, 0.0, 10.0, 0));
        },
    )
    .build();
    let scene = scene(
        &screen,
        &request(0.0, Some([640, 1440])),
        &blends(),
        &Assets::default(),
    );
    let [x, y] = [100.0 * scale[0], 100.0 * scale[1]];
    assert_eq!(
        bounds(&scene, 0),
        [x, y, x + 10.0 * scale[0], y + 10.0 * scale[1]]
    );
}

#[rstest]
#[case::on(1, [60.0, 60.0])]
#[case::off(0, [10.0, 10.0])]
fn reference_position_takes_the_parent_s_origin(#[case] reference: i32, #[case] at: [f32; 2]) {
    let mut builder = ScreenBuilder::new();
    let top = builder.instance(
        "Null",
        "cGUIInstNull",
        &[("PosX", P::Float(50.0)), ("PosY", P::Float(50.0))],
        None,
    );
    builder.animation(3, "anim", &[("DEFAULT", 100)]);
    builder.instance(
        "inst",
        "cGUIInstAnimation",
        &[
            ("AnimationId", P::Int(3)),
            ("ReferencePosition", P::InitInt(reference)),
            ("PosX", P::Float(10.0)),
            ("PosY", P::Float(10.0)),
        ],
        Some(top),
    );
    builder.object(0, "a", "cGUIObjPolygon", &polygon(0.0, 0.0, 2.0, 0));
    let scene = scene(
        &builder.build(),
        &request(0.0, None),
        &blends(),
        &Assets::default(),
    );
    assert_eq!(bounds(&scene, 0), [at[0], at[1], at[0] + 2.0, at[1] + 2.0]);
}

fn masks(scene: &Scene) -> Vec<String> {
    scene
        .steps
        .iter()
        .map(|step| match step {
            Step::Draw(quad) => quad.node.rsplit('/').next().unwrap_or_default().to_owned(),
            Step::BeginMask { kind, .. } => format!("{kind:?}"),
            Step::EndMask => "end".to_owned(),
        })
        .collect()
}

#[rstest]
#[case::on(1, None, &["On", "c", "end"])]
#[case::reverse(2, None, &["Reverse", "c", "end"])]
#[case::on_add_at_the_top_is_on(4, None, &["On", "c", "end"])]
#[case::reverse_add_at_the_top_is_reverse(5, None, &["Reverse", "c", "end"])]
#[case::on_nested(1, Some(1), &["On", "On", "c", "end", "end"])]
#[case::reverse_nested(2, Some(1), &["On", "Reverse", "c", "end", "end"])]
#[case::on_add_nested(4, Some(1), &["On", "OnAdd", "c", "end", "end"])]
#[case::reverse_add_nested(5, Some(2), &["Reverse", "ReverseAdd", "c", "end", "end"])]
#[case::alpha(3, None, &["Alpha", "c", "end"])]
#[case::alpha_add_at_the_top_is_alpha(6, None, &["Alpha", "c", "end"])]
#[case::alpha_nested(3, Some(3), &["Alpha", "Alpha", "c", "end", "end"])]
#[case::alpha_add_nested(6, Some(3), &["Alpha", "AlphaAdd", "c", "end", "end"])]
#[case::alpha_add_under_a_stencil_is_alpha(6, Some(1), &["On", "Alpha", "c", "end", "end"])]
#[case::on_add_under_an_alpha_is_on(4, Some(3), &["Alpha", "On", "c", "end", "end"])]
fn a_mask_encloses_its_children(
    #[case] mask: i32,
    #[case] outer: Option<i32>,
    #[case] steps: &[&str],
) {
    let screen = screen_with(&[], |builder, root| {
        let mut parent = root;
        if let Some(outer) = outer {
            let mut props = polygon(0.0, 0.0, 8.0, 0);
            props.push(("Mask", P::InitInt(outer)));
            parent = builder.object(root, "outer", "cGUIObjPolygon", &props);
        }
        let mut props = polygon(0.0, 0.0, 8.0, 0);
        props.push(("Mask", P::InitInt(mask)));
        let masking = builder.object(parent, "m", "cGUIObjPolygon", &props);
        builder.object(masking, "c", "cGUIObjPolygon", &polygon(0.0, 0.0, 4.0, 0));
    })
    .build();
    let scene = scene(&screen, &request(0.0, None), &blends(), &Assets::default());
    assert_eq!(masks(&scene), steps);
}

/// `MtHermiteCurve::Linear`: x 0 then 1, y 0 then 1.
const LINEAR_CURVE: [f32; 16] = [
    0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0,
];
/// A curve through (0, 0), (0.5, 0.8) and (1, 1).
const BENT_CURVE: [f32; 16] = [
    0.0, 0.5, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.8, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0,
];

/// `PosX` keyed 0 at frame 0 and 100 at frame 100 (and 300 at frame 200), its first key in
/// `mode`, read as a float or an integer, at `frame`.
#[rstest]
#[case::linear_first(3, 0.0, 0.0)]
#[case::linear_mid(3, 40.0, 40.0)]
#[case::linear_between_frames(3, 40.5, 40.5)]
#[case::linear_last(3, 100.0, 100.0)]
#[case::linear_past_the_last(3, 250.0, 300.0)]
#[case::constant_mid(0, 40.0, 0.0)]
#[case::constant_last(0, 100.0, 100.0)]
#[case::trigger_mid(2, 40.0, 0.0)]
#[case::offset_adds_the_frames(1, 40.0, 40.0)]
#[case::offset_f_adds_the_frames(4, 40.5, 40.5)]
#[case::hermite_first(5, 0.0, 0.0)]
#[case::hermite_mid(5, 40.0, 28.0)]
#[case::hermite_last(5, 100.0, 100.0)]
#[case::ease_in_mid(6, 40.0, 19.098_3)]
#[case::ease_out_mid(7, 40.0, 58.778_5)]
#[case::hermite2_linear_curve(8, 40.0, 40.0)]
#[case::unknown_mode_held(9, 40.0, 0.0)]
fn a_float_keyed_parameter_at_a_frame(#[case] mode: u8, #[case] frame: f32, #[case] x: f32) {
    let screen = screen_with(&[], |builder, root| {
        let object = builder.object(root, "a", "cGUIObjPolygon", &polygon(0.0, 0.0, 4.0, 0));
        let curve = builder.curve(LINEAR_CURVE);
        builder.keyed_on_curve(
            object,
            0,
            "PosX",
            &[
                K(0, mode, P::Float(0.0)),
                K(100, 3, P::Float(100.0)),
                K(200, 3, P::Float(300.0)),
            ],
            curve,
        );
    })
    .build();
    let scene = scene(
        &screen,
        &request(frame, None),
        &blends(),
        &Assets::default(),
    );
    let at = bounds(&scene, 0)[0];
    assert!((at - x).abs() < 1e-3, "{at} is not {x}");
    let unread: Vec<&str> = scene.report.unread.keys().map(String::as_str).collect();
    assert_eq!(
        unread,
        if mode > 8 {
            vec!["key mode 9"]
        } else {
            Vec::new()
        }
    );
}

#[rstest]
#[case::bent_curve_first_half(BENT_CURVE, 25.0, 43.75)]
#[case::bent_curve_point(BENT_CURVE, 50.0, 80.0)]
#[case::bent_curve_end(BENT_CURVE, 99.0, 99.612)]
#[case::linear_curve(LINEAR_CURVE, 75.0, 75.0)]
fn a_hermite2_key_follows_its_curve(#[case] curve: [f32; 16], #[case] frame: f32, #[case] x: f32) {
    let screen = screen_with(&[], |builder, root| {
        let object = builder.object(root, "a", "cGUIObjPolygon", &polygon(0.0, 0.0, 4.0, 0));
        let curve = builder.curve(curve);
        builder.keyed_on_curve(
            object,
            0,
            "PosX",
            &[K(0, 8, P::Float(0.0)), K(100, 3, P::Float(100.0))],
            curve,
        );
    })
    .build();
    let scene = scene(
        &screen,
        &request(frame, None),
        &blends(),
        &Assets::default(),
    );
    let at = bounds(&scene, 0)[0];
    assert!((at - x).abs() < 1e-2, "{at} is not {x}");
}

/// `PosX` keyed as an integer 0 at frame 0 and 100 at frame 100, its first key in `mode`, at
/// frame 40.5: interpolated and truncated, or left at its init value 7 for `HERMITE2`.
#[rstest]
#[case::linear(3, 40.0)]
#[case::hermite_is_linear(5, 40.0)]
#[case::ease_out(7, 59.0)]
#[case::offset_whole_frames(1, 40.0)]
#[case::hermite2_left_unset(8, 7.0)]
#[case::constant(0, 0.0)]
fn an_integer_keyed_parameter_at_a_frame(#[case] mode: u8, #[case] x: f32) {
    let screen = screen_with(&[], |builder, root| {
        let mut props = polygon(0.0, 0.0, 4.0, 0);
        props[0] = ("PosX", P::Int(7));
        let object = builder.object(root, "a", "cGUIObjPolygon", &props);
        builder.keyed(
            object,
            0,
            "PosX",
            &[K(0, mode, P::Int(0)), K(100, 3, P::Int(100))],
        );
    })
    .build();
    let scene = scene(&screen, &request(40.5, None), &blends(), &Assets::default());
    assert_eq!(bounds(&scene, 0)[0], x);
}

#[rstest]
#[case::left_to_right([16.0, 0.0, 32.0, 8.0], [[0.25, 0.0], [0.5, 0.0], [0.25, 0.125], [0.5, 0.125]])]
#[case::mirrored([32.0, 0.0, 16.0, 8.0], [[0.5, 0.0], [0.25, 0.0], [0.5, 0.125], [0.25, 0.125]])]
fn a_texture_rectangle_maps_to_the_corners(#[case] rect: [f32; 4], #[case] uv: [[f32; 2]; 4]) {
    let screen = screen_with(&[], |builder, root| {
        builder.texture(7, 64.0, 64.0);
        let mut props = polygon(0.0, 0.0, 4.0, 0);
        props.push(("Texture", P::Int(7)));
        props.push(("mTextureRect", P::Vector(rect)));
        builder.object(root, "t", "cGUIObjTexture", &props);
    })
    .build();
    let scene = scene(&screen, &request(0.0, None), &blends(), &Assets::default());
    let drawn = match &scene.steps[0] {
        Step::Draw(quad) => quad.texture.as_ref().map(|texture| texture.uv),
        Step::BeginMask { .. } | Step::EndMask => None,
    };
    assert_eq!(drawn, Some(uv));
}

#[rstest]
#[case::read(1, "BSBlendAlpha", None)]
#[case::past_twenty_is_entry_zero(25, "BSDefault", None)]
#[case::not_read(
    3,
    "BSBlendAlpha",
    Some("blend mode 3 (BSAdd): not read, drawn as BSBlendAlpha")
)]
#[case::nineteen(
    19,
    "BSBlendAlpha",
    Some("blend mode 19: its state's name is unmatched, drawn as BSBlendAlpha")
)]
fn a_blend_mode_names_its_state(
    #[case] mode: i32,
    #[case] state: &str,
    #[case] unread: Option<&str>,
) {
    let screen = screen_with(&[], |builder, root| {
        let mut props = polygon(0.0, 0.0, 4.0, 0);
        props.push(("BlendState", P::InitInt(mode)));
        builder.object(root, "a", "cGUIObjPolygon", &props);
    })
    .build();
    let scene = scene(&screen, &request(0.0, None), &blends(), &Assets::default());
    assert_eq!(scene.report.drawn[0].state, state);
    assert_eq!(
        scene.report.unread.keys().next().map(String::as_str),
        unread
    );
}

#[rstest]
#[case::hidden_by_the_caller(vec!["inst".to_owned()], "hidden by the caller")]
#[case::shown(Vec::new(), "")]
fn an_instance_the_caller_hides_is_skipped(#[case] hidden: Vec<String>, #[case] why: &str) {
    let screen = screen_with(&[], |builder, root| {
        builder.object(root, "a", "cGUIObjPolygon", &polygon(0.0, 0.0, 4.0, 0));
    })
    .build();
    let mut request = request(0.0, None);
    request.hidden = hidden.clone();
    let scene = scene(&screen, &request, &blends(), &Assets::default());
    assert_eq!(scene.report.hidden, hidden);
    let reasons: Vec<&str> = scene
        .report
        .skipped
        .iter()
        .map(|skipped| skipped.why.as_str())
        .collect();
    assert_eq!(reasons.first().copied().unwrap_or_default(), why);
}

#[test]
fn a_child_animation_root_draws_its_animation_in_its_frame() {
    let mut builder = ScreenBuilder::new();
    builder.instance("Null", "cGUIInstNull", &[], None);
    let root = builder.animation(3, "anim", &[("DEFAULT", 100)]);
    builder.instance(
        "inst",
        "cGUIInstAnimation",
        &[("AnimationId", P::Int(3))],
        Some(0),
    );
    let child = builder.animation(4, "bak", &[("DEFAULT", 0)]);
    builder.object(child, "bar", "cGUIObjPolygon", &polygon(1.0, 2.0, 4.0, 0));
    builder.child_root(
        root,
        "bak",
        4,
        &[("PosX", P::Float(10.0)), ("PosY", P::Float(20.0))],
    );
    let scene = scene(
        &builder.build(),
        &request(0.0, None),
        &blends(),
        &Assets::default(),
    );
    assert_eq!(drawn(&scene), ["bar"]);
    assert_eq!(bounds(&scene, 0), [11.0, 22.0, 15.0, 26.0]);
}

#[test]
fn a_screen_written_and_read_back_draws_the_same() {
    let built = || {
        screen_with(&[], |builder, root| {
            let object = builder.object(root, "a", "cGUIObjPolygon", &polygon(1.0, 2.0, 4.0, 0));
            builder.keyed(
                object,
                0,
                "PosX",
                &[K(0, 3, P::Float(0.0)), K(100, 3, P::Float(100.0))],
            );
        })
    };
    let read = Gui::read(&built().bytes(), Layout::Pc).expect("the screen reads");
    let read = match read {
        Gui::V21f13(screen) => Some(screen),
        Gui::Unknown { .. } => None,
    }
    .expect("a version 0x21f13 screen");
    let request = request(50.0, None);
    let expected = scene(&built().build(), &request, &blends(), &Assets::default()).report;
    assert_eq!(
        drawn(&scene(
            &built().build(),
            &request,
            &blends(),
            &Assets::default()
        )),
        ["a"]
    );
    assert_eq!(
        scene(&read, &request, &blends(), &Assets::default()).report,
        expected
    );
}

fn quads(scene: &Scene) -> Vec<&ddon_client::gui_scene::Quad> {
    scene
        .steps
        .iter()
        .filter_map(|step| match step {
            Step::Draw(quad) => Some(quad),
            Step::BeginMask { .. } | Step::EndMask => None,
        })
        .collect()
}

#[rstest]
#[case::none(&[], 0)]
#[case::one(&[[[0.0, 0.0, 8.0, 16.0], [4.0, 0.0, 16.0, 16.0], [0.0, 2.0, 8.0, 32.0], [4.0, 2.0, 16.0, 32.0]]], 1)]
#[case::many(&[
    [[0.0, 0.0, 8.0, 16.0], [4.0, 0.0, 16.0, 16.0], [0.0, 2.0, 8.0, 32.0], [4.0, 2.0, 16.0, 32.0]],
    [[-6.0, -4.0, 0.0, 0.0], [-2.0, -4.0, 32.0, 0.0], [-6.0, 0.0, 0.0, 64.0], [-2.0, 0.0, 32.0, 64.0]],
], 2)]
fn a_texture_set_draws_its_quads_from_the_vertices(
    #[case] set: &[[[f32; 4]; 4]],
    #[case] count: usize,
) {
    let screen = screen_with(&[], |builder, root| {
        builder.texture(7, 64.0, 64.0);
        builder.object(root, "before", "cGUIObjPolygon", &polygon(0.0, 0.0, 1.0, 0));
        builder.texture_set(
            root,
            "set",
            &[
                ("PosX", P::Float(10.0)),
                ("PosY", P::Float(20.0)),
                ("Priority", P::Int(1)),
                ("Texture", P::Int(7)),
                ("VertexColor", P::Vector([255.0, 0.0, 0.0, 255.0])),
                ("BlendState", P::InitInt(1)),
            ],
            set,
        );
    })
    .build();
    let scene = scene(&screen, &request(0.0, None), &blends(), &Assets::default());
    let drawn = quads(&scene);
    assert_eq!(drawn.len(), count + 1);
    for (quad, expected) in drawn[1..].iter().zip(set) {
        assert_eq!(
            quad.corners,
            expected.map(|[x, y, _, _]| [x + 10.0, y + 20.0])
        );
        let texture = quad.texture.as_ref().expect("a texture");
        assert_eq!(texture.source, TextureSource::Screen { id: 7 });
        assert_eq!(
            texture.uv,
            expected.map(|[_, _, u, v]| [u / 64.0, v / 64.0])
        );
        assert_eq!(quad.colors, [[1.0, 0.0, 0.0, 1.0]; 4]);
    }
}

/// A font of size 10, ascent 8 and descent 2: `A` 6 wide on page 0 (64 by 32), `B` 4 wide on
/// page 1 (16 by 16), a space 3 wide and invisible.
fn face() -> FontFace {
    let glyph = |code: u32, texture_index: u8, u: u16, width: u16, invisible: bool| FontChar {
        code,
        texture_index,
        u,
        v: 0,
        offset: 0,
        tw: width,
        th: 10,
        w: width,
        descent_index: 0,
        invisible,
        ..FontChar::default()
    };
    FontFace {
        font: Font {
            attr: 0,
            suffix: 0,
            font_type: 1,
            font_size: 10,
            texture_num: 2,
            max_ascent: 8.0,
            max_descent: 2.0,
            descents: vec![F32(0.0)],
            texture_path: ddon_client::Text::from("font"),
            chars: vec![
                glyph(0x20, 0, 0, 3, true),
                glyph(0x41, 0, 0, 6, false),
                glyph(0x42, 1, 8, 4, false),
            ],
            dynamic: None,
        },
        page_sizes: vec![[64, 32], [16, 16]],
    }
}

/// A text object with `FontSize` 20 (twice the font's), `LetterSpace` 1, in a 100 by 40 box at
/// the instance's origin, laid out by `layout`, showing `text` given for `key`.
#[rstest]
#[case::centre_centre(0x11, "m", "AB", &[[39.5, 6.0, 51.5, 26.0], [52.5, 6.0, 60.5, 26.0]], 0)]
#[case::left_top(0x00, "m", "AB", &[[0.0, -4.0, 12.0, 16.0], [13.0, -4.0, 21.0, 16.0]], 0)]
#[case::right_bottom(0x22, "m", "AB", &[[79.0, 16.0, 91.0, 36.0], [92.0, 16.0, 100.0, 36.0]], 0)]
#[case::by_node_path(0x00, "Null/inst/m", "A", &[[0.0, -4.0, 12.0, 16.0]], 0)]
#[case::a_space_advances(0x00, "m", "A B", &[[0.0, -4.0, 12.0, 16.0], [20.0, -4.0, 28.0, 16.0]], 0)]
#[case::two_lines(0x00, "m", "A\nB", &[[0.0, -4.0, 12.0, 16.0], [0.0, 16.0, 8.0, 36.0]], 0)]
#[case::a_character_not_in_the_font(0x00, "m", "ZA", &[[0.0, -4.0, 12.0, 16.0]], 1)]
#[case::empty(0x00, "m", "", &[], 0)]
fn a_text_object_draws_its_given_string(
    #[case] layout: i32,
    #[case] key: &str,
    #[case] text: &str,
    #[case] glyphs: &[[f32; 4]],
    #[case] missing: usize,
) {
    let screen = screen_with(&[], |builder, root| {
        builder.object(
            root,
            "m",
            "cGUIObjMessage",
            &[
                ("Font", P::Int(4)),
                ("FontSize", P::Vector([20.0, 20.0, 0.0, 0.0])),
                ("Size", P::Vector([100.0, 40.0, 0.0, 0.0])),
                ("Layout", P::InitInt(layout)),
                ("LetterSpace", P::Int(1)),
                ("Color", P::Vector([255.0, 255.0, 0.0, 255.0])),
                ("FontFilter0", P::Int(-1)),
            ],
        );
    })
    .build();
    let mut request = request(0.0, None);
    request.texts.insert(key.to_owned(), text.to_owned());
    let assets = Assets {
        fonts: BTreeMap::from([(4, face())]),
        ..Assets::default()
    };
    let scene = scene(&screen, &request, &blends(), &assets);
    let bounds: Vec<[f32; 4]> = scene
        .report
        .drawn
        .iter()
        .map(|drawn| drawn.bounds)
        .collect();
    assert_eq!(bounds, glyphs);
    assert_eq!(
        scene.report.texts,
        BTreeMap::from([("Null/inst/m".to_owned(), text.to_owned())])
    );
    let lacking = scene
        .report
        .unread
        .iter()
        .find(|(feature, _)| feature.ends_with("characters not in its font"))
        .map_or(0, |(feature, _)| {
            feature
                .rsplit(": ")
                .next()
                .and_then(|rest| rest.split(' ').next())
                .and_then(|count| count.parse().ok())
                .unwrap_or(0)
        });
    assert_eq!(lacking, missing);
    if let Some(first) = quads(&scene).first() {
        assert_eq!(first.colors, [[1.0, 1.0, 0.0, 1.0]; 4]);
        let texture = first.texture.as_ref().expect("a page");
        assert_eq!(texture.source, TextureSource::FontPage { font: 4, page: 0 });
        assert_eq!(texture.uv[3], [6.0 / 64.0, 10.0 / 32.0]);
    }
}

#[rstest]
#[case::no_string_given(4, None, "its text is set at run time; none given")]
#[case::no_font_read(5, Some("A"), "its Font 5 has no font read")]
fn a_text_object_without_its_string_or_font_is_skipped(
    #[case] font: i32,
    #[case] text: Option<&str>,
    #[case] why: &str,
) {
    let screen = screen_with(&[], |builder, root| {
        builder.object(
            root,
            "m",
            "cGUIObjText",
            &[
                ("Font", P::Int(font)),
                ("Size", P::Vector([100.0, 40.0, 0.0, 0.0])),
                ("FontFilter0", P::Int(3)),
            ],
        );
    })
    .build();
    let mut request = request(0.0, None);
    if let Some(text) = text {
        request.texts.insert("m".to_owned(), text.to_owned());
    }
    let assets = Assets {
        fonts: BTreeMap::from([(4, face())]),
        ..Assets::default()
    };
    let scene = scene(&screen, &request, &blends(), &assets);
    assert_eq!(scene.report.drawn.len(), 0);
    assert_eq!(scene.report.skipped[0].why, why);
}

#[test]
fn a_font_filter_is_listed_unread() {
    let screen = screen_with(&[], |builder, root| {
        builder.object(
            root,
            "m",
            "cGUIObjMessage",
            &[
                ("Font", P::Int(4)),
                ("Size", P::Vector([100.0, 40.0, 0.0, 0.0])),
                ("FontFilter0", P::Int(3)),
            ],
        );
    })
    .build();
    let mut request = request(0.0, None);
    request.texts.insert("m".to_owned(), "A".to_owned());
    let assets = Assets {
        fonts: BTreeMap::from([(4, face())]),
        ..Assets::default()
    };
    let scene = scene(&screen, &request, &blends(), &assets);
    assert_eq!(
        scene.report.unread.get("font filter (FontFilter0 3)"),
        Some(&1)
    );
    assert_eq!(scene.report.drawn.len(), 1);
}
