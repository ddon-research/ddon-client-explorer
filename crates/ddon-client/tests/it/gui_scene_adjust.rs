//! A screen's draw list (`gui_scene::scene`) where its quads' colour is adjusted and its text
//! comes from a message package: `cGUIObjColorAdjust`'s colour adjusts, as their children's
//! quads carry them and as the pixel shader applies them, and a text object's message by its
//! `MESSAGE` record and key.

use ddon_client::gui_message::{Index, Package};
use ddon_client::gui_scene::blend::BlendStates;
use ddon_client::gui_scene::{
    Assets, ColorAdjust, MessageRef, Request, Scene, Step, message_of, scene,
};
use ddon_client::shader::{BlendDesc, WriteMask};
use ddon_client::{Text, gui::Screen};
use ddon_client_test::fixture::gui_screen::{P, ScreenBuilder};
use rstest::rstest;
use std::collections::BTreeMap;

/// `BSBlendAlpha`'s desc: SrcAlpha, InvSrcAlpha, Add.
const BLEND_ALPHA: BlendDesc = BlendDesc {
    atc_enable: false,
    blend_enable: 1,
    blend_src: 4,
    blend_dest: 5,
    blend_op: 0,
    blend_asrc: 1,
    blend_adest: 0,
    blend_aop: 0,
    wmask: [WriteMask::ALL; 8],
};

fn blends() -> BlendStates {
    BlendStates::from_descs((0..21).map(|_| Some(BLEND_ALPHA)).collect())
}

fn request() -> Request {
    Request {
        sequence: "DEFAULT".to_owned(),
        frame: 0.0,
        size: None,
        hidden: Vec::new(),
        texts: BTreeMap::new(),
        messages: BTreeMap::new(),
    }
}

/// One animation instance whose root's objects `objects` builds.
fn screen(objects: impl FnOnce(&mut ScreenBuilder, usize)) -> Screen {
    let mut builder = ScreenBuilder::new();
    let top = builder.instance("Null", "cGUIInstNull", &[], None);
    let root = builder.animation(3, "anim", &[("DEFAULT", 100)]);
    builder.instance(
        "inst",
        "cGUIInstAnimation",
        &[("AnimationId", P::Int(3)), ("ResourceId", P::Int(-1))],
        Some(top),
    );
    objects(&mut builder, root);
    builder.build()
}

fn polygon() -> Vec<(&'static str, P)> {
    vec![
        ("Size", P::Vector([4.0, 4.0, 0.0, 0.0])),
        ("VertexColor", P::Vector([255.0; 4])),
        ("BlendState", P::InitInt(1)),
    ]
}

/// Each drawn quad's node name and colour adjust.
fn adjusts(scene: &Scene) -> Vec<(String, ColorAdjust)> {
    scene
        .steps
        .iter()
        .filter_map(|step| match step {
            Step::Draw(quad) => Some((
                quad.node.rsplit('/').next().unwrap_or_default().to_owned(),
                quad.adjust,
            )),
            Step::BeginMask { .. } | Step::EndMask => None,
        })
        .collect()
}

const HALF: [f32; 4] = [0.5, 0.5, 0.5, 0.5];

fn adjust(scale: [f32; 4], ambient: [f32; 4], saturation: Option<f32>) -> ColorAdjust {
    ColorAdjust {
        scale,
        ambient,
        saturation,
    }
}

/// An adjust `a` over a polygon `inside` and, where `nested`, an adjust `b` under it over a
/// polygon `deeper`; then a polygon `after` beside `a`.
#[rstest]
#[case::scale_and_ambient(
    &[("ColorControl", P::Int(0)), ("ColorScale", P::Vector(HALF)), ("AmbientColor", P::Vector([51.0, 0.0, 255.0, 0.0]))],
    None,
    &[adjust(HALF, [0.2, 0.0, 1.0, 0.0], None)],
)]
#[case::unset_is_none(&[], None, &[ColorAdjust::NONE])]
#[case::nested_multiplies_and_adds(
    &[("ColorScale", P::Vector(HALF)), ("AmbientColor", P::Vector([51.0; 4]))],
    Some(&[("ColorScale", P::Vector(HALF)), ("AmbientColor", P::Vector([102.0; 4]))][..]),
    &[adjust(HALF, [0.2; 4], None), adjust([0.25; 4], [0.4; 4], None)],
)]
#[case::saturation_sets_the_scale_w(
    &[("ColorControl", P::Int(1)), ("ColorScale", P::Vector([1.0, 1.0, 1.0, 0.25])), ("Saturation", P::Float(0.75))],
    None,
    &[adjust([1.0; 4], [0.0; 4], Some(0.75))],
)]
#[case::scale_w_after_saturation(
    &[("ColorControl", P::Int(1)), ("Saturation", P::Float(0.75)), ("ColorScale", P::Vector([1.0, 1.0, 1.0, 0.25]))],
    None,
    &[adjust([1.0; 4], [0.0; 4], Some(0.25))],
)]
#[case::saturation_ends_with_the_inner(
    &[("ColorControl", P::Int(1)), ("Saturation", P::Float(0.5))],
    Some(&[("ColorControl", P::Int(1)), ("Saturation", P::Float(0.25))][..]),
    &[adjust([1.0; 4], [0.0; 4], Some(0.5)), adjust([1.0; 4], [0.0; 4], Some(0.25))],
)]
#[case::another_control_does_nothing(
    &[("ColorControl", P::Int(2)), ("ColorScale", P::Vector(HALF))],
    None,
    &[ColorAdjust::NONE],
)]
fn a_colour_adjust_changes_its_childrens_colour(
    #[case] outer: &[(&str, P)],
    #[case] inner: Option<&[(&str, P)]>,
    #[case] expected: &[ColorAdjust],
) {
    let screen = screen(|builder, root| {
        let a = builder.object(root, "a", "cGUIObjColorAdjust", outer);
        builder.object(a, "inside", "cGUIObjPolygon", &polygon());
        if let Some(inner) = inner {
            let b = builder.object(a, "b", "cGUIObjColorAdjust", inner);
            builder.object(b, "deeper", "cGUIObjPolygon", &polygon());
        }
        builder.object(root, "after", "cGUIObjPolygon", &polygon());
    });
    let scene = scene(&screen, &request(), &blends(), &Assets::default());
    let mut want: Vec<(String, ColorAdjust)> = vec![("inside".to_owned(), expected[0])];
    if let Some(deeper) = expected.get(1) {
        want.push(("deeper".to_owned(), *deeper));
    }
    want.push(("after".to_owned(), ColorAdjust::NONE));
    assert_eq!(adjusts(&scene), want);
    assert!(
        scene
            .report
            .unread
            .keys()
            .all(|feature| !feature.contains("ColorAdjust"))
    );
}

/// `FGUICalcColorScalingOn`, then `FGUICalcColorAttributeOn` where a saturation is set.
#[rstest]
#[case::none(ColorAdjust::NONE, [0.2, 0.4, 0.6, 0.8], [0.2, 0.4, 0.6, 0.8])]
#[case::scaled_plus_ambient(adjust(HALF, [0.1, 0.0, 0.2, 0.1], None), [0.2, 0.4, 0.6, 0.8], [0.2, 0.2, 0.5, 0.5])]
#[case::grey_keeps_its_alpha(adjust([1.0; 4], [0.0; 4], Some(1.0)), [1.0, 0.0, 0.0, 0.5], [0.2989, 0.2989, 0.2989, 0.5])]
#[case::no_saturation(adjust([1.0; 4], [0.0; 4], Some(0.0)), [1.0, 0.0, 0.0, 0.5], [1.0, 0.0, 0.0, 0.5])]
fn the_pixel_shader_applies_an_adjust(
    #[case] adjust: ColorAdjust,
    #[case] colour: [f32; 4],
    #[case] expected: [f32; 4],
) {
    let applied = adjust.apply(colour);
    for (got, want) in applied.iter().zip(expected) {
        assert!((got - want).abs() < 1e-6, "{applied:?} != {expected:?}");
    }
}

/// A package with keys `KEY_A` (message 1) and `KEY_B` (message 5, past its 3 messages).
fn package() -> Package {
    let key = |index: u32, name: &str| Index {
        index,
        same_hash_different_name: None,
        hash_a: None,
        hash_b: None,
        name: Text::from(name),
        link: None,
    };
    Package {
        language_id: 1,
        update_time: 0,
        package_name: Text::from("p"),
        hash_table: None,
        indices: vec![key(1, "KEY_A"), key(5, "KEY_B")],
        messages: vec![Text::from("zero"), Text::from("AB"), Text::from("two")],
    }
}

#[rstest]
#[case::found("KEY_A", Ok("AB"))]
#[case::no_such_key("KEY_C", Err("no key KEY_C"))]
#[case::past_the_messages("KEY_B", Err("key KEY_B names message 5, past the package's"))]
fn a_key_names_its_message(#[case] key: &str, #[case] expected: Result<&str, &str>) {
    let package = package();
    assert_eq!(
        message_of(&package, key).map_err(|error| error.to_string()),
        expected.map_err(str::to_owned)
    );
}

/// A text object `m` whose message the caller names by `MESSAGE` record `id` and `key`, the
/// screen's packages `packages`: what it shows, or why it is skipped.
#[rstest]
#[case::the_keys_message(7, "KEY_A", None, Ok("AB"))]
#[case::the_given_text_wins(7, "KEY_A", Some("B"), Ok("B"))]
#[case::no_package_read(8, "KEY_A", None, Err("its MESSAGE 8 has no message package read"))]
#[case::no_key(7, "KEY_C", None, Err("its MESSAGE 7: no key KEY_C"))]
fn a_text_objects_message_comes_from_its_package(
    #[case] id: u32,
    #[case] key: &str,
    #[case] text: Option<&str>,
    #[case] expected: Result<&str, &str>,
) {
    let screen = screen(|builder, root| {
        builder.object(
            root,
            "m",
            "cGUIObjMessage",
            &[
                ("Font", P::Int(4)),
                ("Size", P::Vector([100.0, 40.0, 0.0, 0.0])),
            ],
        );
    });
    let mut request = request();
    request.messages.insert(
        "m".to_owned(),
        MessageRef {
            id,
            key: key.to_owned(),
        },
    );
    if let Some(text) = text {
        request.texts.insert("m".to_owned(), text.to_owned());
    }
    let assets = Assets {
        messages: BTreeMap::from([(7, package())]),
        ..Assets::default()
    };
    let scene = scene(&screen, &request, &blends(), &assets);
    // No font is read, so a string found is recorded and ends at the font; one not found ends
    // at its message.
    let why = &scene.report.skipped[0].why;
    let shown = scene.report.texts.get("Null/inst/m").map(String::as_str);
    match expected {
        Ok(text) => {
            assert_eq!(shown, Some(text));
            assert_eq!(why, "its Font 4 has no font read");
        }
        Err(expected) => {
            assert_eq!(shown, None);
            assert_eq!(why, expected);
        }
    }
}
