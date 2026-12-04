//! rCharParamEnemy: an enemy's parameters read and write back with and without the flight
//! settings, the flag and the arrays' counts the writer's; a count past the end, a bool that
//! is neither 0 nor 1 and a trailing byte are refused, and another version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::char_param_enemy::{
    CharParam, CharParamEnemy, Enemy, EnemyFly, GuardCounter, JumpAttackSpeed,
};
use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::tbl2::types::{Array, Bool, F32, List};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn floats(count: u8) -> List<F32> {
    List((0..count).map(|i| F32(f32::from(i) + 0.5)).collect())
}

fn enemy(jobs: u8, sexes: u8) -> Enemy {
    let jump = |valid: bool| JumpAttackSpeed {
        is_valid: Bool(valid),
        speed_z: F32(10.0),
        speed_y: F32(35.0),
        gravity: F32(-3.0),
    };
    let guard = |times: u8| GuardCounter {
        times,
        percent: 100 - times,
    };
    Enemy {
        attack_base_phys: F32(170.0),
        attack_base_magic: F32(160.0),
        attack_wep_phys: F32(120.0),
        attack_wep_magic: F32(120.0),
        defence_base_phys: F32(120.0),
        defence_base_magic: F32(120.0),
        defence_wep_phys: F32(0.0),
        defence_wep_magic: F32(0.0),
        power: F32(50.0),
        weight: F32(10.0),
        guard_attack_base: F32(50.0),
        guard_defence_base: F32(330.0),
        guard_defence_wep: F32(330.0),
        weapon_type_se: 1,
        enemy_body_size_se: 1,
        push_group: 2,
        scr_adjust_type: 4,
        scr_adjust_size: 1,
        shake_cure_rate_rage: F32(0.001),
        jump_attack_speed: Array([jump(false), jump(true), jump(false), jump(true)]),
        fall_damage_check_height: F32(3000.0),
        use_motion_blend_num: 1,
        use_motion_history: Bool(true),
        use_motion_history_num: 1,
        return_territory_cont_time: F32(5400.0),
        beardown_effective: 255,
        guard_counter: Array([0, 1, 2, 3, 4, 5, 6, 7, 8, 9].map(guard)),
        guard_reaction_check_type: 0,
        enemy_scale_base: F32(1.0),
        enemy_scale_think_table: F32(1.0),
        is_shaked_action_enemy: Bool(true),
        hangd_type: 0,
        think_mgr_scale_param: F32(1.0),
        enemy_link_radius_a: F32(2000.0),
        enemy_link_radius_b_on: Bool(false),
        enemy_link_radius_b: F32(1000.0),
        evaluation_pl_jobs: floats(jobs),
        evaluation_pl_sex: floats(sexes),
        down_performance_off: Bool(false),
        is_disp_down_guage: Bool(true),
        is_none_adbantage_bgm: Bool(false),
        is_use_enchant: Bool(true),
        enchant_type: 2,
        damage_special_adj_type: 0,
        damage_bounis_flag: u32::MAX,
        shrink_bounis_shake_rate: F32(0.2),
        shake_rate_sequence: F32(2.5),
    }
}

fn fly(altitudes: u8) -> EnemyFly {
    EnemyFly {
        hover_speed: F32(100.0),
        hover_altitude: floats(altitudes),
        hover_level_max: 2,
        hover_level_range: -50,
        fly_speed: F32(500.0),
        fly_altitude: F32(0.0),
    }
}

fn param(enemy: Enemy, fly: Option<EnemyFly>) -> CharParamEnemy {
    CharParamEnemy::V10(Box::new(CharParam {
        enemy,
        fly,
        scale_disp_gui: F32(1.0),
    }))
}

/// The offset of `mFlgEnemyFly`, after the magic and the version.
const FLAG: usize = 8;
/// The offset of the first jump attack speed's `mIsValid`: the flag, thirteen floats, five
/// words and a float.
const FIRST_IS_VALID: usize = 9 + 52 + 20 + 4;
/// The offset of `mEvaluationPLJobs`' count.
const JOBS_COUNT: usize = 205;
/// A file's length with ten jobs, two sexes and no flight settings.
const GROUND: usize = 289;
/// What the flight settings add with four altitudes.
const FLIGHT: usize = 40;

#[rstest]
#[case::a_ground_enemy(param(enemy(10, 2), None), 0, GROUND)]
#[case::a_flying_enemy(param(enemy(10, 2), Some(fly(4))), 1, GROUND + FLIGHT)]
#[case::no_weight(param(enemy(0, 0), Some(fly(0))), 1, GROUND + FLIGHT - 4 * 16)]
#[case::one_weight(param(enemy(1, 1), None), 0, GROUND - 4 * 10)]
fn an_enemys_parameters_round_trip(
    #[case] model: CharParamEnemy,
    #[case] flag: u8,
    #[case] length: usize,
) {
    let bytes = round_trip(&model);
    assert_eq!(bytes[FLAG], flag, "mFlgEnemyFly");
    assert_eq!(bytes.len(), length);
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn the_writer_counts_the_weights() {
    let bytes = round_trip(&param(enemy(10, 2), None));
    assert_eq!(word(&bytes, JOBS_COUNT), 10);
    assert_eq!(word(&bytes, JOBS_COUNT + 4 + 40), 2);
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rCharParamEnemy", at: 0 })]
#[case::a_weight_count_past_the_end(
    |b: Vec<u8>| set_word(b, JOBS_COUNT, 1000),
    Error::Truncated { what: "a list's count", at: JOBS_COUNT }
)]
#[case::a_flag_that_is_no_bool(
    |mut b: Vec<u8>| { b[FLAG] = 2; b },
    Error::Unexpected { what: "a bool", at: FLAG, found: 2, expected: 1 }
)]
#[case::a_member_that_is_no_bool(
    |mut b: Vec<u8>| { b[FIRST_IS_VALID] = 3; b },
    Error::Unexpected { what: "a bool", at: FIRST_IS_VALID, found: 3, expected: 1 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: GROUND, count: 1 }
)]
fn malformed_parameters_are_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = param(enemy(10, 2), None).write(Layout::Pc).expect("writes");
    assert_eq!(
        CharParamEnemy::read(&spoil(bytes), Layout::Pc),
        Err(expected)
    );
}

#[test]
fn a_flag_set_with_no_flight_settings_is_refused() {
    let mut bytes = param(enemy(10, 2), None).write(Layout::Pc).expect("writes");
    bytes[FLAG] = 1;
    let refused = CharParamEnemy::read(&bytes, Layout::Pc);
    assert!(
        matches!(refused, Err(Error::Truncated { .. })),
        "{refused:?}"
    );
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&param(enemy(10, 2), None), 11);
    let model = read.expect("reads");
    assert_eq!(
        model,
        CharParamEnemy::Unknown {
            version: 11,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(11)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_flag("rCharParamEnemy", "mFlgEnemyFly", Some(0x70), Some(8))]
#[case::the_enemy("rCharParamEnemy", "mpCharParamEnemy", Some(0x78), Some(9))]
#[case::the_first_member("cCharParamEnemy", "mAttackBasePhys", Some(0xc), Some(0))]
#[case::after_the_jump_speeds("cCharParamEnemy", "mFallDamageCheckHeight", Some(0xb8), Some(128))]
#[case::the_first_counted_array("cCharParamEnemy", "mEvaluationPLJobs", Some(0x194), Some(196))]
#[case::after_a_counted_array("cCharParamEnemy", "mShakeRateSequence", Some(0x1d8), None)]
#[case::a_jump_speed("cCharParamEnemy::cJumpAttackSpeed", "mGravity", Some(0x14), Some(9))]
#[case::a_guard_counter("cCharParamEnemy::cGuardCounter", "mPercent", Some(0x9), Some(1))]
#[case::a_flight_setting("cCharParamEnemyFly", "mHoverLevelRange", Some(0x200), None)]
#[case::the_last_value("rCharParamEnemy", "mpCharParamEnemy->mScaleDispGui", None, None)]
fn the_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] member_offset: Option<usize>,
    #[case] offset: Option<usize>,
) {
    let rows = CharParamEnemy::field_table(Layout::Pc);
    let found = row(&rows, record, name);
    assert_eq!((found.member_offset, found.offset), (member_offset, offset));
}
