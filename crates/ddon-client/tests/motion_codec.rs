//! rMotionList's tracks: each key codec decoded and encoded back, the frames fields, the
//! track and motion views over a synthetic list, and sampling.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod motion_builder;

use ddon_client::Error;
use ddon_client::motion_list::codec::{self, Key, ParamEx, RawKey, TrackType};
use ddon_client::motion_list::track::Usage;
use motion_builder::{MotionSpec, TrackSpec, motions, one};
use rstest::rstest;
use std::f32::consts::FRAC_1_SQRT_2;

/// A range and bottom whose components differ, so a component read from the wrong place shows.
const EX: ParamEx = ParamEx {
    range: [2.0, 4.0, 8.0, 0.5],
    bottom: [-1.0, -2.0, 0.25, 0.5],
};

/// Where a key stores a value: `count` bits of component `component` (4 for the frames) from
/// its bit `from`, at bit `to` of the key read as a little-endian number.
struct Bits {
    component: usize,
    from: u32,
    count: u32,
    to: u32,
}

const fn bits(component: usize, from: u32, count: u32, to: u32) -> Bits {
    Bits {
        component,
        from,
        count,
        to,
    }
}

const FRAMES: usize = 4;

/// Each quantised type's key size, scale and bit layout (bit 0 the least significant).
fn layout(kind: TrackType) -> (usize, f64, Vec<Bits>) {
    match kind {
        TrackType::LinearKey16 => (
            8,
            65520.0,
            vec![
                bits(0, 0, 16, 0),
                bits(1, 0, 16, 16),
                bits(2, 0, 16, 32),
                bits(FRAMES, 0, 16, 48),
            ],
        ),
        TrackType::LinearKey8 => (
            4,
            240.0,
            vec![
                bits(0, 0, 8, 0),
                bits(1, 0, 8, 8),
                bits(2, 0, 8, 16),
                bits(FRAMES, 0, 8, 24),
            ],
        ),
        TrackType::Polar3Key32 => (
            4,
            112.0,
            vec![
                bits(0, 0, 7, 21),
                bits(1, 0, 7, 14),
                bits(2, 0, 7, 7),
                bits(3, 0, 7, 0),
                bits(FRAMES, 0, 4, 28),
            ],
        ),
        TrackType::QAxisX32 | TrackType::QAxisY32 | TrackType::QAxisZ32 => (
            4,
            16368.0,
            vec![
                bits(axis(kind), 0, 14, 0),
                bits(3, 0, 14, 14),
                bits(FRAMES, 0, 4, 28),
            ],
        ),
        TrackType::QuatKey48 => (
            6,
            2032.0,
            vec![
                bits(0, 0, 11, 0),
                bits(1, 6, 5, 11),
                bits(1, 0, 6, 16),
                bits(2, 1, 10, 22),
                bits(2, 0, 1, 32),
                bits(3, 0, 11, 33),
                bits(FRAMES, 0, 4, 44),
            ],
        ),
        TrackType::QuatKey40 => (
            5,
            496.0,
            vec![
                bits(0, 1, 8, 0),
                bits(0, 0, 1, 8),
                bits(1, 2, 7, 9),
                bits(1, 0, 2, 16),
                bits(2, 3, 6, 18),
                bits(2, 0, 3, 24),
                bits(3, 4, 5, 27),
                bits(3, 0, 4, 32),
                bits(FRAMES, 0, 4, 36),
            ],
        ),
        TrackType::Polar3Key => (
            8,
            4096.0,
            vec![
                bits(0, 0, 14, 42),
                bits(1, 0, 14, 28),
                bits(2, 0, 14, 14),
                bits(3, 0, 14, 0),
                bits(FRAMES, 0, 8, 56),
            ],
        ),
        _ => (0, 1.0, Vec::new()),
    }
}

const fn axis(kind: TrackType) -> usize {
    match kind {
        TrackType::QAxisY32 => 1,
        TrackType::QAxisZ32 => 2,
        _ => 0,
    }
}

/// The key bytes of `kind` storing `stored` (x, y, z, w) for `frames` frames.
fn key_bytes(kind: TrackType, stored: [i32; 4], frames: u32) -> Vec<u8> {
    let (size, _, layout) = layout(kind);
    let mut word = 0u64;
    for place in layout {
        let value = if place.component == FRAMES {
            u64::from(frames)
        } else {
            u64::from_le_bytes(i64::from(stored[place.component]).to_le_bytes())
        };
        word |= (value >> place.from & ((1 << place.count) - 1)) << place.to;
    }
    word.to_le_bytes()[..size].to_vec()
}

/// The components a type stores.
fn stored_components(kind: TrackType) -> Vec<usize> {
    let (_, _, layout) = layout(kind);
    let mut components: Vec<usize> = layout
        .iter()
        .map(|place| place.component)
        .filter(|&component| component != FRAMES)
        .collect();
    components.dedup();
    components
}

fn near(actual: [f32; 4], expected: [f64; 4]) -> bool {
    actual
        .iter()
        .zip(expected)
        .all(|(actual, expected)| (f64::from(*actual) - expected).abs() <= 1e-5)
}

#[rstest]
#[case::linearkey_16_bottom(TrackType::LinearKey16, 8)]
#[case::linearkey_16_middle(TrackType::LinearKey16, 32768)]
#[case::linearkey_16_top(TrackType::LinearKey16, 65528)]
#[case::linearkey_8_bottom(TrackType::LinearKey8, 8)]
#[case::linearkey_8_middle(TrackType::LinearKey8, 128)]
#[case::linearkey_8_top(TrackType::LinearKey8, 248)]
#[case::polar3key_32_bottom(TrackType::Polar3Key32, 8)]
#[case::polar3key_32_middle(TrackType::Polar3Key32, 64)]
#[case::polar3key_32_top(TrackType::Polar3Key32, 120)]
#[case::qaxis_x_bottom(TrackType::QAxisX32, 8)]
#[case::qaxis_x_middle(TrackType::QAxisX32, 8192)]
#[case::qaxis_x_top(TrackType::QAxisX32, 16376)]
#[case::qaxis_y_middle(TrackType::QAxisY32, 8192)]
#[case::qaxis_z_top(TrackType::QAxisZ32, 16376)]
#[case::quatkey_48_bottom(TrackType::QuatKey48, 8)]
#[case::quatkey_48_middle(TrackType::QuatKey48, 1024)]
#[case::quatkey_48_top(TrackType::QuatKey48, 2040)]
#[case::quatkey_40_bottom(TrackType::QuatKey40, 8)]
#[case::quatkey_40_middle(TrackType::QuatKey40, 256)]
#[case::quatkey_40_top(TrackType::QuatKey40, 504)]
fn a_quantised_key_decodes_and_encodes_back(#[case] kind: TrackType, #[case] stored: i32) {
    let (_, scale, _) = layout(kind);
    let components = stored_components(kind);
    // Each stored component one step apart, so a swapped pair shows.
    let mut raw = [None; 4];
    let mut values = [stored; 4];
    let mut expected = EX.bottom.map(f64::from);
    if !kind.is_rotation() {
        expected[3] = 0.0;
    }
    for (step, &component) in (0..).zip(&components) {
        let value = if stored > 8 {
            stored - step
        } else {
            stored + step
        };
        values[component] = value;
        raw[component] = u16::try_from(value).ok();
        expected[component] = f64::from(EX.bottom[component])
            + f64::from(EX.range[component]) * f64::from(value - 8) / scale;
    }
    let bytes = key_bytes(kind, values, 3);
    let key = codec::decode(kind, &bytes, Some(&EX)).expect("decodes");
    assert_eq!((key.frames, key.raw), (3, RawKey::Quantised(raw)));
    assert!(near(key.value, expected), "{:?} {expected:?}", key.value);
    assert_eq!(
        codec::encode(kind, key.value, key.frames, Some(&EX)),
        Ok(bytes)
    );
}

#[rstest]
#[case::negative(-4096, -1.0)]
#[case::zero(0, 0.0)]
#[case::positive(4096, 1.0)]
fn a_polar3key_decodes_signed_and_encodes_back(#[case] stored: i32, #[case] value: f32) {
    let stored = [stored, stored / 2, -stored / 4, stored / 8];
    let bytes = key_bytes(TrackType::Polar3Key, stored, 7);
    let key = codec::decode(TrackType::Polar3Key, &bytes, None).expect("decodes");
    let raw = stored.map(|value| i16::try_from(value).expect("14 bits"));
    assert_eq!((key.frames, key.raw), (7, RawKey::Signed(raw)));
    assert_eq!(key.value, [value, value / 2.0, -value / 4.0, value / 8.0]);
    assert_eq!(
        codec::encode(TrackType::Polar3Key, key.value, 7, None),
        Ok(bytes)
    );
}

fn float_key(values: &[f32], frames: Option<u32>) -> Vec<u8> {
    let mut bytes: Vec<u8> = values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    bytes.extend(frames.iter().flat_map(|frames| frames.to_le_bytes()));
    bytes
}

#[rstest]
#[case::linearkey(TrackType::LinearKey, float_key(&[1.5, -2.0, 3.25], Some(9)), [1.5, -2.0, 3.25, 0.0], 9)]
#[case::vector3(TrackType::Vector3, float_key(&[1.5, -2.0, 3.25], None), [1.5, -2.0, 3.25, 0.0], 1)]
#[case::quaternion4(TrackType::Quaternion4, float_key(&[0.5, -0.5, 0.5, 0.5], None), [0.5, -0.5, 0.5, 0.5], 1)]
fn a_float_key_decodes_and_encodes_back(
    #[case] kind: TrackType,
    #[case] bytes: Vec<u8>,
    #[case] value: [f32; 4],
    #[case] frames: u32,
) {
    let key = codec::decode(kind, &bytes, None).expect("decodes");
    assert_eq!(
        key,
        Key {
            frames,
            value,
            raw: RawKey::Float
        }
    );
    assert_eq!(codec::encode(kind, value, frames, None), Ok(bytes));
}

fn past(why: &'static str) -> Error {
    Error::Invalid {
        what: "a key's frames",
        why,
    }
}

const PAST_4: &str = "it is past what a 4-bit frames field holds";
const PAST_8: &str = "it is past what a u8 frames field holds";
const PAST_16: &str = "it is past what a u16 frames field holds";

#[rstest]
#[case::linearkey_16(TrackType::LinearKey16, 0xffff, PAST_16)]
#[case::linearkey_8(TrackType::LinearKey8, 0xff, PAST_8)]
#[case::polar3key(TrackType::Polar3Key, 0xff, PAST_8)]
#[case::polar3key_32(TrackType::Polar3Key32, 0xf, PAST_4)]
#[case::qaxis_x(TrackType::QAxisX32, 0xf, PAST_4)]
#[case::qaxis_y(TrackType::QAxisY32, 0xf, PAST_4)]
#[case::qaxis_z(TrackType::QAxisZ32, 0xf, PAST_4)]
#[case::quatkey_48(TrackType::QuatKey48, 0xf, PAST_4)]
#[case::quatkey_40(TrackType::QuatKey40, 0xf, PAST_4)]
fn a_frames_field_holds_zero_one_and_its_maximum(
    #[case] kind: TrackType,
    #[case] max: u32,
    #[case] why: &'static str,
) {
    let value = [0.0, 0.0, 0.25, 0.5];
    let ex = Some(&EX);
    for frames in [0, 1, max] {
        let bytes = codec::encode(kind, value, frames, ex).expect("encodes");
        let key = codec::decode(kind, &bytes, ex).expect("decodes");
        assert_eq!(key.frames, frames);
    }
    assert_eq!(codec::encode(kind, value, max + 1, ex), Err(past(why)));
}

#[rstest]
#[case::linearkey_any_count(TrackType::LinearKey, u32::MAX, Ok(()))]
#[case::vector3_one_frame(TrackType::Vector3, 1, Ok(()))]
#[case::vector3_holds(TrackType::Vector3, 0, Err(ONE_FRAME))]
#[case::quaternion4_two_frames(TrackType::Quaternion4, 2, Err(ONE_FRAME))]
fn a_float_key_s_frames(
    #[case] kind: TrackType,
    #[case] frames: u32,
    #[case] expected: Result<(), Error>,
) {
    let encoded = codec::encode(kind, [1.0, 0.0, 0.0, 0.0], frames, None);
    assert_eq!(encoded.as_ref().map(|_| ()), expected.as_ref().copied());
    if let Ok(bytes) = encoded {
        assert_eq!(
            codec::decode(kind, &bytes, None).map(|key| key.frames),
            Ok(frames)
        );
    }
}

const ONE_FRAME: Error = Error::Invalid {
    what: "a key's frames",
    why: "a T_VECTOR3 or T_QUATERNION4 key lasts one frame",
};
const OUTSIDE: Error = Error::Invalid {
    what: "a key component",
    why: "it lies outside what its field holds",
};

#[rstest]
#[case::below_the_bottom(TrackType::LinearKey8, [-2.0, 0.0, 1.0, 0.0], Some(EX), Err(OUTSIDE))]
#[case::past_the_top(TrackType::QuatKey40, [9.0, 0.0, 1.0, 0.5], Some(EX), Err(OUTSIDE))]
#[case::past_14_signed_bits(TrackType::Polar3Key, [2.0, 0.0, 0.0, 0.0], None, Err(OUTSIDE))]
#[case::no_range_and_bottom(
    TrackType::Polar3Key32,
    [0.0; 4],
    None,
    Err(Error::Invalid { what: "a track's pparamex", why: "its type's keys need a range and bottom" })
)]
#[case::a_zero_range_stores_8(
    TrackType::LinearKey8,
    [7.0, 0.0, 1.25, 0.0],
    Some(ParamEx { range: [0.0, 4.0, 8.0, 0.0], bottom: [0.0, -2.0, 0.25, 0.0] }),
    Ok(vec![8, 128, 38, 0])
)]
fn a_value_its_field_cannot_hold(
    #[case] kind: TrackType,
    #[case] value: [f32; 4],
    #[case] ex: Option<ParamEx>,
    #[case] expected: Result<Vec<u8>, Error>,
) {
    assert_eq!(codec::encode(kind, value, 0, ex.as_ref()), expected);
}

#[rstest]
#[case::a_short_key(TrackType::QuatKey48, vec![0; 5], SHORT)]
#[case::a_long_key(TrackType::LinearKey8, vec![0; 5], SHORT)]
#[case::a_constant_type(TrackType::Vector3Const, vec![], CONSTANT)]
#[case::polar3(TrackType::Polar3, vec![0; 4], no_codec("T_POLAR3 has no key decoder"))]
#[case::hermite3(TrackType::Hermite3, vec![0; 4], no_codec("T_HERMITE3 has no key decoder"))]
#[case::smallest3(TrackType::Smallest3, vec![0; 4], no_codec("T_SMALLEST3 has no key decoder"))]
#[case::t_unknown(TrackType::TUnknown, vec![0; 4], no_codec("T_UNKNOWN has no key decoder"))]
#[case::an_unnamed_type(TrackType::Unknown(18), vec![0; 4], no_codec("a type nMotion.h does not name"))]
fn a_key_with_no_decoding_is_refused(
    #[case] kind: TrackType,
    #[case] bytes: Vec<u8>,
    #[case] expected: Error,
) {
    assert_eq!(
        codec::decode(kind, &bytes, Some(&EX)),
        Err(expected.clone())
    );
    if kind.key_size().is_err() {
        assert_eq!(codec::encode(kind, [0.0; 4], 0, Some(&EX)), Err(expected));
    }
}

const SHORT: Error = Error::Invalid {
    what: "a key",
    why: "its bytes are not its type's key size",
};
const CONSTANT: Error = Error::Invalid {
    what: "a track's type",
    why: "a constant type has no keys",
};

const fn no_codec(why: &'static str) -> Error {
    Error::Invalid {
        what: "a track's type",
        why,
    }
}

#[rstest]
#[case::t_unknown(0, TrackType::TUnknown, "UNKNOWN")]
#[case::a_constant(1, TrackType::Vector3Const, "VECTOR3_CONST")]
#[case::a_codec(14, TrackType::QuatKey48, "QUATKEY_48")]
#[case::the_last_named(17, TrackType::Smallest3, "SMALLEST3")]
#[case::the_first_unnamed(18, TrackType::Unknown(18), "(unnamed)")]
#[case::the_largest(255, TrackType::Unknown(255), "(unnamed)")]
fn a_type_code_names_its_type_and_back(
    #[case] code: u8,
    #[case] kind: TrackType,
    #[case] name: &str,
) {
    assert_eq!(TrackType::from_code(code), kind);
    assert_eq!((kind.code(), kind.name()), (code, name));
}

#[rstest]
#[case::without(TrackType::Quaternion3Const, false)]
#[case::linearkey_8(TrackType::LinearKey8, true)]
#[case::polar3key(TrackType::Polar3Key, false)]
#[case::quatkey_40(TrackType::QuatKey40, true)]
#[case::polar3(TrackType::Polar3, true)]
#[case::unnamed(TrackType::Unknown(40), false)]
fn the_types_outside_the_load_s_mask_carry_a_range_and_bottom(
    #[case] kind: TrackType,
    #[case] has_ex: bool,
) {
    assert_eq!(kind.has_ex(), has_ex);
}

#[rstest]
#[case::joint_rotation(0, Usage::JointRotation)]
#[case::root_translation(4, Usage::RootTranslation)]
#[case::passed_over(5, Usage::Other(5))]
fn a_usage_code_names_its_usage(#[case] code: u8, #[case] usage: Usage) {
    assert_eq!((Usage::from_code(code), usage.code()), (usage, code));
}

/// A track of `kind` whose keys hold `keys`, `(value, frames)` each, with `ex` as its range
/// and bottom.
fn track(kind: TrackType, keys: &[([f32; 4], u32)], ex: Option<ParamEx>) -> TrackSpec {
    let bytes = keys
        .iter()
        .flat_map(|&(value, frames)| {
            codec::encode(kind, value, frames, ex.as_ref()).expect("the key encodes")
        })
        .collect();
    TrackSpec::keyed(kind.code(), bytes, ex)
}

#[rstest]
#[case::a_null_entry(0, None)]
#[case::the_motion(1, Some(1))]
#[case::a_d_motion_entry_reads_the_same_motion(2, Some(1))]
#[case::past_the_table(3, None)]
fn a_motion_reads_its_info(#[case] index: usize, #[case] duplicate: Option<u8>) {
    let info = 0x1234 | 5 << 16 | 3 << 21 | 1 << 24;
    let spec = MotionSpec {
        info,
        loop_frame: 4,
        ..MotionSpec::of(30, vec![track(TrackType::Vector3Const, &[], None)])
    };
    let list = motions(&[spec], &[None, Some(0), Some(0)]);
    let motion = list.motion(index).expect("reads");
    assert_eq!(motion.map(|motion| motion.duplicate), duplicate);
    if let Some(motion) = motion {
        assert_eq!(
            (motion.param_num, motion.frame_num, motion.loop_frame),
            (1, 30, 4)
        );
        assert_eq!((motion.attr, motion.kf_num, motion.seq_num), (0x1234, 5, 3));
        assert_eq!(
            (motion.base_trans, motion.base_quat),
            ([1.0, 2.0, 3.0, 0.0], [0.0, 0.0, 0.0, 1.0])
        );
    }
}

#[test]
fn a_track_reads_its_header_value_and_range() {
    let constant = TrackSpec {
        usage: 5,
        jnt_type: 23,
        jnt_no: 255,
        value: [1.0, 2.0, 3.0, 4.0],
        ..TrackSpec::keyed(1, Vec::new(), None)
    };
    let keyed = track(
        TrackType::QuatKey40,
        &[([0.0, 0.0, 0.25, 0.5], 4)],
        Some(EX),
    );
    let list = one(MotionSpec::of(5, vec![constant, keyed]));
    let motion = list.motion(0).expect("reads").expect("a motion");
    let tracks = motion.tracks().expect("the tracks read");
    let header: Vec<_> = tracks
        .iter()
        .map(|track| {
            (
                track.kind,
                track.usage,
                track.jnt_type,
                track.jnt_no,
                track.ex,
            )
        })
        .collect();
    assert_eq!(
        header,
        [
            (TrackType::Vector3Const, Usage::Other(5), 23, 255, None),
            (TrackType::QuatKey40, Usage::JointRotation, 0, 3, Some(EX)),
        ]
    );
    assert_eq!(tracks[0].weight.to_bits(), 0.5f32.to_bits());
    assert_eq!(tracks[0].keys(), Ok(Vec::new()));
    assert_eq!(tracks[0].sample(3.0), Ok([1.0, 2.0, 3.0, 4.0]));
    assert_eq!(tracks[1].keys().map(|keys| keys.len()), Ok(1));
    assert_eq!(tracks[1].key_bytes().map(<[u8]>::len), Ok(5));
}

const BEFORE: &str = "it points before the data its records point into";
const PAST_THE_END: &str = "it runs past the file's end";

fn invalid(what: &'static str, why: &'static str) -> Error {
    Error::Invalid { what, why }
}

/// A motion of one `T_QUATKEY_40` track of two keys.
fn quat40() -> MotionSpec {
    let keys = [([0.0, 0.0, 0.25, 0.5], 1), ([0.0, 0.0, 0.25, 0.5], 0)];
    MotionSpec::of(2, vec![track(TrackType::QuatKey40, &keys, Some(EX))])
}

/// `quat40`'s track changed by `change`.
fn quat40_with(change: fn(&mut TrackSpec)) -> MotionSpec {
    let mut spec = quat40();
    spec.tracks.iter_mut().for_each(change);
    spec
}

#[rstest]
#[case::two_keys(quat40(), Ok(2))]
#[case::a_size_of_no_whole_keys(
    quat40_with(|track| track.param_size = Some(9)),
    Err(invalid("a track's param_size", "it is not a whole number of its type's keys"))
)]
#[case::keys_before_the_motions(
    quat40_with(|track| track.pparam = Some(4)),
    Err(invalid("a track's pparam", BEFORE))
)]
#[case::keys_past_the_motions(
    quat40_with(|track| track.pparam = Some(0xffff)),
    Err(invalid("a track's pparam", PAST_THE_END))
)]
#[case::no_range_and_bottom(
    quat40_with(|track| track.ex = None),
    Err(invalid("a track's pparamex", BEFORE))
)]
#[case::tracks_past_the_motions(
    MotionSpec { param: Some(0xffff), ..quat40() },
    Err(invalid("a motion's param", PAST_THE_END))
)]
#[case::polar3(
    quat40_with(|track| track.kind = 10),
    Err(no_codec("T_POLAR3 has no key decoder"))
)]
#[case::hermite3(
    quat40_with(|track| track.kind = 16),
    Err(no_codec("T_HERMITE3 has no key decoder"))
)]
#[case::smallest3(
    quat40_with(|track| track.kind = 17),
    Err(no_codec("T_SMALLEST3 has no key decoder"))
)]
fn a_track_s_keys_read_or_are_refused_by_name(
    #[case] spec: MotionSpec,
    #[case] expected: Result<usize, Error>,
) {
    let list = one(spec);
    let motion = list.motion(0).expect("reads").expect("a motion");
    let keys = motion.tracks().and_then(|tracks| {
        tracks
            .iter()
            .map(|track| track.keys().map(|keys| keys.len()))
            .sum::<Result<usize, Error>>()
    });
    assert_eq!(keys, expected);
}

#[rstest]
#[case::vector3(TrackType::Vector3, [3.0, 4.0, 5.0, 0.0])]
#[case::quaternion4(TrackType::Quaternion4, [0.0, 0.0, 0.0, 1.0])]
fn a_float_track_has_one_key_per_frame(#[case] kind: TrackType, #[case] at_1_5: [f32; 4]) {
    let values = if kind == TrackType::Vector3 {
        [
            [0.0, 0.0, 0.0, 0.0],
            [2.0, 4.0, 6.0, 0.0],
            [4.0, 4.0, 4.0, 0.0],
        ]
    } else {
        [[0.0, 0.0, 0.0, 1.0]; 3]
    };
    let keys = values.map(|value| (value, 1));
    let list = one(MotionSpec::of(3, vec![track(kind, &keys, None)]));
    let motion = list.motion(0).expect("reads").expect("a motion");
    let tracks = motion.tracks().expect("the tracks read");
    let frames: Vec<u32> = tracks[0]
        .keys()
        .expect("the keys read")
        .iter()
        .map(|key| key.frames)
        .collect();
    assert_eq!(frames, [1, 1, 1]);
    let sample = tracks[0].sample(1.5).expect("samples");
    assert!(near(sample, at_1_5.map(f64::from)), "{sample:?}");
}

/// A track of `kind` of two keys, the first `frames` long.
fn two_keys(kind: TrackType, first: [f32; 4], frames: u32, second: [f32; 4]) -> Vec<TrackSpec> {
    vec![track(kind, &[(first, frames), (second, 0)], None)]
}

const ORIGIN: [f32; 4] = [0.0; 4];
const FAR: [f32; 4] = [2.0, 4.0, 6.0, 0.0];
const UNIT: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
/// The rotation of 90° about z, stored negated.
const NEGATED: [f32; 4] = [0.0, 0.0, -0.5, -0.5];

#[rstest]
#[case::at_the_first_key(two_keys(TrackType::LinearKey, ORIGIN, 2, FAR), 0.0, [0.0; 4])]
#[case::before_the_first_key(two_keys(TrackType::LinearKey, ORIGIN, 2, FAR), -1.0, [0.0; 4])]
#[case::between_keys(two_keys(TrackType::LinearKey, ORIGIN, 2, FAR), 1.0, [1.0, 2.0, 3.0, 0.0])]
#[case::at_the_second_key(two_keys(TrackType::LinearKey, ORIGIN, 2, FAR), 2.0, FAR)]
#[case::past_the_last_key(two_keys(TrackType::LinearKey, ORIGIN, 2, FAR), 10.0, FAR)]
#[case::a_key_of_0_frames_holds(two_keys(TrackType::LinearKey, FAR, 0, ORIGIN), 1.0, FAR)]
#[case::a_rotation_key_normalised(
    two_keys(TrackType::Polar3Key, UNIT, 2, NEGATED),
    2.0,
    [0.0, 0.0, -FRAC_1_SQRT_2, -FRAC_1_SQRT_2]
)]
#[case::the_nlerp_flips_a_key_whose_dot_is_negative(
    two_keys(TrackType::Polar3Key, UNIT, 2, NEGATED),
    1.0,
    [0.0, 0.0, 0.382_683_4, 0.923_879_5]
)]
fn a_track_samples_as_calc_motion_key_walks_it(
    #[case] tracks: Vec<TrackSpec>,
    #[case] frame: f32,
    #[case] expected: [f32; 4],
) {
    let list = one(MotionSpec::of(3, tracks));
    let motion = list.motion(0).expect("reads").expect("a motion");
    let sample = motion.tracks().expect("the tracks read")[0]
        .sample(frame)
        .expect("samples");
    assert!(near(sample, expected.map(f64::from)), "{sample:?}");
}

#[test]
fn a_keyed_track_with_no_keys_has_nothing_to_sample() {
    let list = one(MotionSpec::of(
        1,
        vec![track(TrackType::Polar3Key, &[], None)],
    ));
    let motion = list.motion(0).expect("reads").expect("a motion");
    assert_eq!(
        motion.tracks().expect("the tracks read")[0].sample(0.0),
        Err(invalid("a track", "it has no keys to sample"))
    );
}
