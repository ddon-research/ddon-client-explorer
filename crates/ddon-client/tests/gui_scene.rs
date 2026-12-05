//! A screen's draw list (`gui_scene::scene`) over synthetic screens: the sibling order, the
//! anchoring by `Alignment`, `ResolutionAdjust` and `ReferencePosition`, the masks, the keyed
//! parameters at a frame, a mirrored texture rectangle and the blend modes not read.

use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::gui::Gui;
use ddon_client::gui_scene::blend::BlendStates;
use ddon_client::gui_scene::{Request, Scene, Step, scene};
use ddon_client::shader::BlendDesc;
use ddon_client_test::fixture::gui_screen::{K, P, ScreenBuilder};
use rstest::rstest;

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
        drawn(&scene(&screen, &request(0.0, None), &blends())),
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
        drawn(&scene(&screen, &request(0.0, None), &blends())),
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
    let scene = scene(&screen, &request(0.0, None), &blends());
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
    let scene = scene(&screen, &request(0.0, Some([640, 1440])), &blends());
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
    let scene = scene(&builder.build(), &request(0.0, None), &blends());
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
    let scene = scene(&screen, &request(0.0, None), &blends());
    assert_eq!(masks(&scene), steps);
}

#[rstest]
#[case::alpha_map(3)]
#[case::alpha_map_reverse(6)]
fn an_alpha_mask_is_listed_unread_and_its_children_draw(#[case] mask: i32) {
    let screen = screen_with(&[], |builder, root| {
        let mut props = polygon(0.0, 0.0, 8.0, 0);
        props.push(("Mask", P::InitInt(mask)));
        let masking = builder.object(root, "m", "cGUIObjPolygon", &props);
        builder.object(masking, "c", "cGUIObjPolygon", &polygon(0.0, 0.0, 4.0, 0));
    })
    .build();
    let scene = scene(&screen, &request(0.0, None), &blends());
    assert_eq!(masks(&scene), ["c"]);
    assert_eq!(
        scene.report.unread.get(&format!("alpha mask type {mask}")),
        Some(&1)
    );
}

/// `PosX` keyed 0 at frame 0 and 100 at frame 100, its first key in `mode`.
#[rstest]
#[case::linear_first(3, 0.0, 0.0, None)]
#[case::linear_mid(3, 40.0, 40.0, None)]
#[case::linear_last(3, 100.0, 100.0, None)]
#[case::linear_past_the_last(3, 150.0, 100.0, None)]
#[case::constant_mid(0, 40.0, 0.0, None)]
#[case::constant_last(0, 100.0, 100.0, None)]
#[case::trigger_mid(2, 40.0, 0.0, None)]
#[case::hermite_mid_drawn_linear(5, 40.0, 40.0, Some("key mode HERMITE"))]
#[case::ease_in_mid_drawn_linear(6, 40.0, 40.0, Some("key mode EASEIN"))]
#[case::offset_held(1, 40.0, 0.0, Some("key mode OFFSET"))]
fn a_keyed_parameter_at_a_frame(
    #[case] mode: u8,
    #[case] frame: f32,
    #[case] x: f32,
    #[case] unread: Option<&str>,
) {
    let screen = screen_with(&[], |builder, root| {
        let object = builder.object(root, "a", "cGUIObjPolygon", &polygon(0.0, 0.0, 4.0, 0));
        builder.keyed(
            object,
            0,
            "PosX",
            &[K(0, mode, P::Float(0.0)), K(100, 3, P::Float(100.0))],
        );
    })
    .build();
    let scene = scene(&screen, &request(frame, None), &blends());
    assert_eq!(bounds(&scene, 0)[0], x);
    let listed: Vec<&str> = scene.report.unread.keys().map(String::as_str).collect();
    assert_eq!(listed, unread.into_iter().collect::<Vec<_>>());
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
    let scene = scene(&screen, &request(0.0, None), &blends());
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
    let scene = scene(&screen, &request(0.0, None), &blends());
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
    let scene = scene(&screen, &request, &blends());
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
    let scene = scene(&builder.build(), &request(0.0, None), &blends());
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
    let expected = scene(&built().build(), &request, &blends()).report;
    assert_eq!(drawn(&scene(&built().build(), &request, &blends())), ["a"]);
    assert_eq!(scene(&read, &request, &blends()).report, expected);
}
