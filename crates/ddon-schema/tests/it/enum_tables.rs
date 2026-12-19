//! Case tables for centralized GUI, scheduler, rasterizer, and object-collision enums.

use ddon_schema::gui::{KeyMode, ParamType, PoolKind};
use ddon_schema::obj_collision::{ObjCollisionShapeKind, Shape};
use ddon_schema::scheduler::{Key, KeyframeMode, TrackType, Value};
use ddon_schema::shader::{CullMode, FillMode, Rasterizer, RasterizerSwitches};
use rstest::rstest;

#[rstest]
#[case::unknown(0, ParamType::Unknown, PoolKind::Inline)]
#[case::int(1, ParamType::Int, PoolKind::Values32)]
#[case::float(2, ParamType::Float, PoolKind::Values32)]
#[case::bool_val(3, ParamType::Bool, PoolKind::Values8)]
#[case::vector(4, ParamType::Vector, PoolKind::Values128)]
#[case::resource(5, ParamType::Resource, PoolKind::Inline)]
#[case::string(6, ParamType::String, PoolKind::Values32)]
#[case::init_bool(17, ParamType::InitBool, PoolKind::Inline)]
#[case::init_int(18, ParamType::InitInt, PoolKind::Inline)]
#[case::general_resource(19, ParamType::GeneralResource, PoolKind::Values32)]
#[case::other(42, ParamType::Other(42), PoolKind::Inline)]
fn gui_param_type_round_trips_and_maps_pool(
    #[case] raw: u8,
    #[case] expected: ParamType,
    #[case] expected_pool: PoolKind,
) {
    let parsed = ParamType::from_raw(raw);
    assert_eq!(parsed, expected);
    assert_eq!(parsed.to_raw(), raw);
    assert_eq!(parsed.pool_kind(), expected_pool);
}

#[rstest]
#[case::constant(0, KeyMode::Constant, false)]
#[case::offset(1, KeyMode::Offset, false)]
#[case::trigger(2, KeyMode::Trigger, false)]
#[case::linear(3, KeyMode::Linear, true)]
#[case::offset_f(4, KeyMode::OffsetF, false)]
#[case::hermite(5, KeyMode::Hermite, true)]
#[case::ease_in(6, KeyMode::EaseIn, true)]
#[case::ease_out(7, KeyMode::EaseOut, true)]
#[case::hermite2(8, KeyMode::Hermite2, true)]
#[case::other(9, KeyMode::Other(9), false)]
fn gui_key_mode_round_trips_and_reports_interpolation(
    #[case] raw: u8,
    #[case] expected: KeyMode,
    #[case] interpolated: bool,
) {
    let parsed = KeyMode::from_raw(raw);
    assert_eq!(parsed, expected);
    assert_eq!(parsed.to_raw(), raw);
    assert_eq!(parsed.is_interpolated(), interpolated);
}

#[rstest]
#[case::constant(0, KeyframeMode::Constant)]
#[case::offset(1, KeyframeMode::Offset)]
#[case::trigger(2, KeyframeMode::Trigger)]
#[case::linear(3, KeyframeMode::Linear)]
#[case::offset_float(4, KeyframeMode::OffsetFloat)]
#[case::hermite(5, KeyframeMode::Hermite)]
#[case::other(6, KeyframeMode::Other(6))]
fn scheduler_keyframe_mode_round_trips(#[case] raw: u8, #[case] expected: KeyframeMode) {
    let parsed = KeyframeMode::of(raw);
    assert_eq!(parsed, expected);
    assert_eq!(parsed.to_raw(), raw);

    let key = Key {
        frame: Some(10),
        mode: Some(raw),
        value: Value::Bool(true),
    };
    assert_eq!(key.mode_kind(), Some(expected));
}

#[test]
fn scheduler_key_without_mode_and_track_type_serde() {
    let key = Key {
        frame: None,
        mode: None,
        value: Value::Int(7),
    };
    assert_eq!(key.mode_kind(), None);
    assert_eq!(
        serde_json::to_string(&TrackType::Unit).expect("serializes"),
        "\"unit\""
    );
    assert_eq!(
        serde_json::to_string(&KeyframeMode::OffsetFloat).expect("serializes"),
        "\"offset_float\""
    );
}

#[rstest]
#[case::none_solid(0, 0, FillMode::Solid, CullMode::None, true)]
#[case::front_point(1, 1, FillMode::Point, CullMode::Front, false)]
#[case::back_wireframe(2, 2, FillMode::Wireframe, CullMode::Back, false)]
#[case::other(3, 3, FillMode::Other(3), CullMode::Other(3), false)]
fn rasterizer_helpers_decode_fill_cull_and_double_sided(
    #[case] fill_mode: u8,
    #[case] cull_mode: u8,
    #[case] expected_fill: FillMode,
    #[case] expected_cull: CullMode,
    #[case] double_sided: bool,
) {
    let rast = Rasterizer {
        fill_mode,
        cull_mode,
        switches: RasterizerSwitches::default(),
        reserved: 0,
        dbias: 0,
        dbias_clamp: 0.0,
        dbias_slope: 0.0,
        annotations: Vec::new(),
    };
    assert_eq!(rast.fill(), expected_fill);
    assert_eq!(rast.cull(), expected_cull);
    assert_eq!(rast.is_double_sided(), double_sided);
}

#[rstest]
#[case::sphere(0, ObjCollisionShapeKind::Sphere)]
#[case::capsule(1, ObjCollisionShapeKind::Capsule)]
#[case::box_shape(2, ObjCollisionShapeKind::Box)]
#[case::other(7, ObjCollisionShapeKind::Other(7))]
fn obj_collision_shape_kind_round_trips(#[case] raw: u8, #[case] expected: ObjCollisionShapeKind) {
    let shape = Shape {
        node: 0,
        node_id: 0,
        geometry: 0,
        kind: raw,
        radius: 1.0,
        offsets: [[0.0; 3]; 2],
        extent: [0.0; 3],
        joints: [0, 0],
    };
    assert_eq!(shape.kind_enum(), expected);
    assert_eq!(expected.to_raw(), raw);
}
