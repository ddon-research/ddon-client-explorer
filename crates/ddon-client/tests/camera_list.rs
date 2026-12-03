//! rCameraList: the header and its slots, each track type and curve type the files use read and
//! written back byte for byte, the refusals, the crossing to the PS4 layout and back, and a
//! camera's view.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::camera_list::{Camera, CameraList, Cameras};
use ddon_client::core::Resource;
use ddon_client::motion_list::codec::{self, Key, ParamEx, TrackType};
use ddon_client::motion_list::curve::{self, Curve, CurveKey, CurveType};
use ddon_client::motion_list::param::{Param, Usage};
use ddon_client::{Error, Layout};
use rstest::rstest;

const EX: ParamEx = ParamEx {
    range: [2.0, 4.0, 8.0, 0.5],
    bottom: [-1.0, -2.0, 0.25, 0.5],
};

/// A constant track holding `value`.
fn constant(kind: TrackType, value: [f32; 4]) -> Param {
    Param {
        kind,
        usage: Usage::JointTranslation,
        jnt_type: 0,
        jnt_no: 0,
        weight: 1.0,
        value,
        ex: None,
        keys: Vec::new(),
    }
}

/// A keyed track of `kind` whose keys are `bytes`, each `size` long.
fn keyed(kind: TrackType, bytes: &[&[u8]], ex: Option<ParamEx>) -> Param {
    let keys = bytes
        .iter()
        .map(|key| codec::decode(kind, key, ex.as_ref()).expect("the key decodes"))
        .collect();
    Param {
        ex,
        keys,
        ..constant(kind, [0.0; 4])
    }
}

const fn fov_const(value: f32) -> Curve {
    Curve {
        kind: CurveType::FloatConst,
        usage: 0,
        curve_type: 0,
        curve_no: 0,
        bottom: value,
        range: 0.0,
        keys: Vec::new(),
    }
}

/// A camera of `slot` with a constant eye and quaternion and a keyed target.
fn camera(slot: u16) -> Camera {
    Camera {
        slot,
        userdata: [0; 8],
        frame_num: 3,
        fovtype: 1,
        aspect: 1.7778,
        pos: constant(TrackType::Vector3Const, [1.0, 2.0, 3.0, 0.0]),
        target: keyed(
            TrackType::LinearKey,
            &[&linear(0.0, 2), &linear(4.0, 0)],
            None,
        ),
        quat: constant(TrackType::Quaternion3Const, [0.0, 0.0, 0.0, 1.0]),
        fov: fov_const(45.0),
    }
}

/// A `T_LINEARKEY` key of x `x` for `frames` frames.
fn linear(x: f32, frames: u32) -> Vec<u8> {
    codec::encode(TrackType::LinearKey, [x, 0.0, 0.0, 0.0], frames, None).expect("encodes")
}

fn list(camera_num: u16, cameras: Vec<Camera>) -> CameraList {
    CameraList::V5(Cameras {
        camera_num,
        cameras,
    })
}

/// `model` written and read back: the same model, and the same bytes again.
fn round_trip(model: &CameraList) -> Vec<u8> {
    let bytes = model.write(Layout::Pc).expect("the list writes");
    let read = CameraList::read(&bytes, Layout::Pc).expect("the list reads");
    assert_eq!(&read, model);
    assert_eq!(read.write(Layout::Pc).expect("writes again"), bytes);
    bytes
}

#[rstest]
#[case::no_camera(list(256, vec![]), 8 + 4 * 256)]
#[case::one(list(256, vec![camera(0)]), 0x4e0)]
#[case::many(list(4, vec![camera(0), camera(1), camera(3)]), 0x280)]
#[case::an_empty_slot_between(list(3, vec![camera(0), camera(2)]), 0x1b0)]
fn a_list_reads_and_writes_back(#[case] model: CameraList, #[case] len: usize) {
    let bytes = round_trip(&model);
    assert_eq!(bytes.len(), len);
}

/// A one-camera list's bytes, changed by `change`.
fn changed(change: fn(&mut Vec<u8>)) -> Vec<u8> {
    let mut bytes = list(2, vec![camera(0)]).write(Layout::Pc).expect("writes");
    change(&mut bytes);
    bytes
}

fn put(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// The first record's offset in a two-slot list, and its target track's `pparam`.
const RECORD: usize = 8 + 4 * 2;
const TARGET: usize = RECORD + 0x50;

#[rstest]
#[case::past_the_end(
    changed(|bytes| put(bytes, 8, 0x1000)),
    Error::Invalid { what: "pcamera", why: "it runs past the file's end" }
)]
#[case::into_a_record(
    changed(|bytes| put(bytes, 8, 0x14)),
    Error::Invalid { what: "a track's pparamex", why: "it runs past the file's end" }
)]
#[case::a_byte_after_the_last_block(
    changed(|bytes| bytes.push(0)),
    Error::Unexpected {
        what: "a byte where rCameraList's writer places its records and blocks",
        at: 0xe0,
        found: 0,
        expected: u64::MAX,
    }
)]
#[case::param_size_of_no_whole_keys(
    changed(|bytes| put(bytes, TARGET + 8, 0x18)),
    Error::Invalid {
        what: "a track's param_size",
        why: "it is not a whole number of its type's keys",
    }
)]
#[case::an_unknown_curve_type(
    changed(|bytes| bytes[RECORD + 0x98] = 9),
    Error::Invalid { what: "a curve's type", why: "a type nMotion.h does not name" }
)]
#[case::a_curve_type_without_keys(
    changed(|bytes| bytes[RECORD + 0x98] = 1),
    Error::Invalid { what: "a curve's type", why: "T_FLOAT has no key record in nMotion.h" }
)]
fn a_malformed_list_is_refused(#[case] bytes: Vec<u8>, #[case] error: Error) {
    assert_eq!(CameraList::read(&bytes, Layout::Pc), Err(error));
}

#[test]
fn another_version_is_kept_as_bytes() {
    let mut bytes = list(2, vec![camera(0)]).write(Layout::Pc).expect("writes");
    bytes[4] = 4;
    let model = CameraList::read(&bytes, Layout::Pc).expect("reads");
    assert!(matches!(model, CameraList::Unknown { version: 4, .. }));
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

/// A key of a quantised type whose stored components are all `stored`, for 1 frame.
fn stored(kind: TrackType, stored: u32) -> Vec<u8> {
    let key = match kind {
        TrackType::LinearKey16 => {
            let half = u16::try_from(stored).expect("fits").to_le_bytes();
            [half, half, half, 1u16.to_le_bytes()].concat()
        }
        TrackType::LinearKey8 => {
            let byte = u8::try_from(stored).expect("fits");
            vec![byte, byte, byte, 1]
        }
        TrackType::Polar3Key32 => (1 << 28 | stored << 21 | stored << 14 | stored << 7 | stored)
            .to_le_bytes()
            .to_vec(),
        TrackType::QAxisX32 | TrackType::QAxisY32 | TrackType::QAxisZ32 => {
            (1 << 28 | stored << 14 | stored).to_le_bytes().to_vec()
        }
        TrackType::QuatKey48 => {
            let value = (0..4).fold(0u64, |word, at| word | u64::from(stored) << (11 * at));
            let word = value | 1 << 44;
            word.to_le_bytes()[..6].to_vec()
        }
        TrackType::QuatKey40 => {
            let value = (0..4).fold(0u64, |word, at| word | u64::from(stored) << (9 * at));
            let word = value | 1 << 36;
            word.to_le_bytes()[..5].to_vec()
        }
        _ => Vec::new(),
    };
    key
}

/// A camera whose quaternion track is `quat`.
fn with_quat(quat: Param) -> CameraList {
    list(1, vec![Camera { quat, ..camera(0) }])
}

/// A camera whose eye track is `pos`.
fn with_pos(pos: Param) -> CameraList {
    list(1, vec![Camera { pos, ..camera(0) }])
}

#[rstest]
#[case::vector_const(with_pos(constant(TrackType::Vector3Const, [1.0, -2.0, 3.5, 0.0])))]
#[case::float_keys(with_pos(keyed(TrackType::LinearKey, &[&linear(1.5, 2), &linear(-1.0, 0)], None)))]
#[case::linear_16_at_0(with_pos(keyed(TrackType::LinearKey16, &[&stored(TrackType::LinearKey16, 0)], Some(EX))))]
#[case::linear_16_at_the_bias(with_pos(keyed(TrackType::LinearKey16, &[&stored(TrackType::LinearKey16, 8)], Some(EX))))]
#[case::linear_16_at_its_maximum(with_pos(keyed(TrackType::LinearKey16, &[&stored(TrackType::LinearKey16, 0xffff)], Some(EX))))]
#[case::linear_8_at_0(with_pos(keyed(TrackType::LinearKey8, &[&stored(TrackType::LinearKey8, 0)], Some(EX))))]
#[case::linear_8_at_its_maximum(with_pos(keyed(TrackType::LinearKey8, &[&stored(TrackType::LinearKey8, 0xff)], Some(EX))))]
#[case::quaternion_const(with_quat(constant(TrackType::Quaternion3Const, [0.0, 0.6, 0.0, 0.8])))]
#[case::polar(with_quat(keyed(TrackType::Polar3Key, &[&(1u64 << 56 | 0x1000).to_le_bytes()], None)))]
#[case::polar_32_at_0(with_quat(keyed(TrackType::Polar3Key32, &[&stored(TrackType::Polar3Key32, 0)], Some(EX))))]
#[case::polar_32_at_its_maximum(with_quat(keyed(TrackType::Polar3Key32, &[&stored(TrackType::Polar3Key32, 0x7f)], Some(EX))))]
#[case::qaxis_x_at_the_bias(with_quat(keyed(TrackType::QAxisX32, &[&stored(TrackType::QAxisX32, 8)], Some(EX))))]
#[case::qaxis_y_at_its_maximum(with_quat(keyed(TrackType::QAxisY32, &[&stored(TrackType::QAxisY32, 0x3fff)], Some(EX))))]
#[case::qaxis_z_at_0(with_quat(keyed(TrackType::QAxisZ32, &[&stored(TrackType::QAxisZ32, 0)], Some(EX))))]
#[case::quat_48_at_its_maximum(with_quat(keyed(TrackType::QuatKey48, &[&stored(TrackType::QuatKey48, 0x7ff)], Some(EX))))]
#[case::quat_40_at_the_bias(with_quat(keyed(TrackType::QuatKey40, &[&stored(TrackType::QuatKey40, 8)], Some(EX))))]
fn each_track_type_reads_and_writes_back(#[case] model: CameraList) {
    round_trip(&model);
}

#[rstest]
#[case::a_quantised_type_without_its_range(
    {
        let mut quat = keyed(TrackType::QuatKey40, &[&stored(TrackType::QuatKey40, 8)], Some(EX));
        quat.ex = None;
        with_quat(quat)
    },
    Error::Invalid {
        what: "a track's pparamex",
        why: "its type's keys need a range and bottom",
    }
)]
#[case::keys_on_a_constant_type(
    {
        let mut pos = keyed(TrackType::LinearKey, &[&linear(1.0, 0)], None);
        pos.kind = TrackType::Vector3Const;
        with_pos(pos)
    },
    Error::Invalid { what: "a track's keys", why: "a constant type has no keys" }
)]
#[case::a_value_its_stored_components_do_not_give(
    {
        let mut pos = keyed(TrackType::LinearKey16, &[&stored(TrackType::LinearKey16, 8)], Some(EX));
        pos.keys[0].value[0] += 1.0;
        with_pos(pos)
    },
    Error::Invalid {
        what: "a key",
        why: "its value, raw form or frames are not what its stored components decode to",
    }
)]
fn a_track_the_writer_cannot_lay_out_is_refused(#[case] model: CameraList, #[case] error: Error) {
    let refused = model.write(Layout::Pc).expect_err("refused");
    assert_eq!(refused, error);
}

/// A curve of `kind` whose keys are `bytes`.
fn curve_of(kind: CurveType, bytes: &[&[u8]]) -> Curve {
    let (bottom, range) = (30.0, 20.0);
    let keys: Vec<CurveKey> = bytes
        .iter()
        .map(|key| curve::decode(kind, key, bottom, range).expect("decodes"))
        .collect();
    Curve {
        kind,
        bottom,
        range,
        keys,
        ..fov_const(0.0)
    }
}

fn with_fov(fov: Curve) -> CameraList {
    list(1, vec![Camera { fov, ..camera(0) }])
}

#[rstest]
#[case::constant(fov_const(60.0), 60.0)]
#[case::key_16_at_0(curve_of(CurveType::FloatKey16, &[&[0, 0, 0, 0]]), 30.0 - 20.0 * 8.0 / 65520.0)]
#[case::key_16_at_the_bias(curve_of(CurveType::FloatKey16, &[&[8, 0, 0, 0]]), 30.0)]
#[case::key_16_at_its_maximum(curve_of(CurveType::FloatKey16, &[&[0xff, 0xff, 0, 0]]), 30.0 + 20.0 * 65527.0 / 65520.0)]
#[case::key_8_at_0(curve_of(CurveType::FloatKey8, &[&[0, 0]]), 30.0 - 20.0 * 8.0 / 240.0)]
#[case::key_8_at_its_maximum(curve_of(CurveType::FloatKey8, &[&[0xff, 0]]), 30.0 + 20.0 * 247.0 / 240.0)]
#[case::float_keys(curve_of(CurveType::FloatKey, &[&[0, 0, 0x34, 0x42, 2, 0, 0, 0], &[0, 0, 0x48, 0x42, 0, 0, 0, 0]]), 45.0)]
fn each_curve_type_reads_writes_back_and_samples(#[case] fov: Curve, #[case] at_0: f64) {
    let model = with_fov(fov.clone());
    round_trip(&model);
    let sampled = f64::from(fov.sample(0.0).expect("samples"));
    assert!((sampled - at_0).abs() < 1e-4, "{sampled} against {at_0}");
}

#[rstest]
#[case::key_16(CurveType::FloatKey16, 65520.0)]
#[case::key_8(CurveType::FloatKey8, 240.0)]
fn a_curve_key_encodes_back_to_its_stored_value(#[case] kind: CurveType, #[case] scale: f32) {
    let key = curve::encode(kind, 40.0, 3, 30.0, 20.0).expect("encodes");
    let read = curve::decode(kind, &key, 30.0, 20.0).expect("decodes");
    assert_eq!(read.frames, 3);
    assert!((read.value - 40.0).abs() <= 20.0 / scale);
    assert_eq!(
        curve::encode(kind, 1000.0, 3, 30.0, 20.0),
        Err(Error::Invalid {
            what: "a curve key's value",
            why: "it lies outside what its field holds",
        })
    );
}

/// The list of cameras 0 and 2 of three slots, one with a key block and `MOTION_PARAM_EX`.
fn two_cameras() -> CameraList {
    let quat = keyed(
        TrackType::QuatKey40,
        &[&stored(TrackType::QuatKey40, 8)],
        Some(EX),
    );
    list(3, vec![camera(0), Camera { quat, ..camera(2) }])
}

#[test]
fn a_list_crosses_to_the_ps4_layout_and_back() {
    let model = two_cameras();
    let pc = model.write(Layout::Pc).expect("writes");
    let ps4 = model.write(Layout::Ps4).expect("widens");
    // Three 8-byte slots, two 0xd8-byte records, then the blocks at the next multiple of 16.
    assert_eq!(u64::from_le_bytes(ps4[8..16].try_into().expect("8")), 0x20);
    assert_eq!(ps4.len() - pc.len(), 0x1d0 - 0x170);
    let back = CameraList::read(&ps4, Layout::Ps4).expect("narrows");
    assert_eq!(back, model);
    assert_eq!(back.write(Layout::Pc), Ok(pc));
}

#[rstest]
#[case::padding_after_aspect(0x20 + 0x2c)]
#[case::padding_after_param_size(0x20 + 0x30 + 0xc)]
#[case::a_slot_s_high_half(8 + 4)]
fn a_ps4_byte_the_crossing_drops_is_refused_unless_zero(#[case] at: usize) {
    let mut ps4 = two_cameras().write(Layout::Ps4).expect("widens");
    ps4[at] = 1;
    assert!(CameraList::read(&ps4, Layout::Ps4).is_err());
}

#[test]
fn a_view_samples_eye_target_up_and_fov_at_a_clamped_frame() {
    let quat = constant(
        TrackType::Quaternion3Const,
        [
            0.0,
            0.0,
            std::f32::consts::FRAC_1_SQRT_2,
            std::f32::consts::FRAC_1_SQRT_2,
        ],
    );
    let camera = Camera { quat, ..camera(0) };
    let view = camera.view(1.0).expect("samples");
    assert_eq!(view.eye, [1.0, 2.0, 3.0]);
    assert_eq!(view.target, [2.0, 0.0, 0.0]);
    let [x, y, z] = view.up;
    assert!(
        (x + 1.0).abs() < 1e-6 && y.abs() < 1e-6 && z.abs() < 1e-6,
        "{:?}",
        view.up
    );
    assert_eq!(view.fov, 45.0);
    assert_eq!(camera.view(10.0).expect("samples").target, [4.0, 0.0, 0.0]);
}

#[test]
fn a_key_encodes_back_from_its_stored_components() {
    let key: Key = codec::decode(
        TrackType::QuatKey48,
        &stored(TrackType::QuatKey48, 0x400),
        Some(&EX),
    )
    .expect("decodes");
    assert_eq!(
        codec::encode_key(TrackType::QuatKey48, &key, Some(&EX)),
        Ok(stored(TrackType::QuatKey48, 0x400))
    );
}
