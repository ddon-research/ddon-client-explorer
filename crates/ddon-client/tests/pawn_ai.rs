//! rPriorityThink and rPawnAIAction: a pawn's priority codes and actions read and write back
//! with their commands, each behind the DTI id of its class; an action's command interface may
//! be none, behind `MtObject`'s id. An id no class has and a trailing byte are refused, and
//! another version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

#[expect(
    dead_code,
    reason = "with_version sets the word after a magic, and these classes start with their version"
)]
mod support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::dti::class_id;
use ddon_client::tbl2::types::{Bool, F32, List, Words};
use ddon_client::tbl2::{
    CPawnAIActInter, CPawnAIAction, CPawnActInterBaseByDti, CPawnActInterPhotoAction,
    CPrioThkCmdAddEnemyHp, CPrioThkCmdAddEnemyRange, CPrioThkCmdByDti, CPrioThkCmdIsBase,
    CPrioThkCmdIsPhotoAct, CPrioThkCode, PawnAIAction, PawnAIActionHead, PriorityThink,
    PriorityThinkHead, Tbl2Body,
};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, word};

/// One command of each class whose load the PC build gives, then one of the sources'.
fn commands() -> Vec<CPrioThkCmdByDti> {
    vec![
        CPrioThkCmdByDti::CPrioThkCmdIsPhotoAct(CPrioThkCmdIsPhotoAct { is: Bool(true) }),
        CPrioThkCmdByDti::CPrioThkCmdAddEnemyHp(CPrioThkCmdAddEnemyHp {
            filter: Bool(true),
            is_max: Bool(false),
        }),
        CPrioThkCmdByDti::CPrioThkCmdAddEnemyRange(CPrioThkCmdAddEnemyRange {
            filter: Bool(false),
            is_far: Bool(true),
        }),
        CPrioThkCmdByDti::CPrioThkCmdIsBase(CPrioThkCmdIsBase { is: Bool(false) }),
    ]
}

fn code(id: u32, commands: Vec<CPrioThkCmdByDti>) -> CPrioThkCode {
    CPrioThkCode {
        commands: List(commands),
        prio: -1,
        id,
        disable_order: Words(vec![3]),
        disable_type_flag: Words(vec![]),
        code_flag: 2,
    }
}

fn priorities(codes: Vec<CPrioThkCode>) -> PriorityThink {
    PriorityThink::V47(Tbl2Body {
        head: PriorityThinkHead {
            magic_act: 0x7470_6b00,
        },
        records: codes,
    })
}

/// A code's width without its commands: the count, `mPrio`, `mID`, one word and no words, and
/// `mCodeFlag`.
const CODE: usize = 4 + 4 + 4 + 8 + 4 + 4;
/// The offset of the first code's first command id, after the version, the head, the count and
/// the code's command count.
const FIRST_COMMAND: usize = 4 + 4 + 4 + 4;

/// The photo action's interface, with its constructor's values.
fn photo() -> CPawnActInterBaseByDti {
    CPawnActInterBaseByDti::CPawnActInterPhotoAction(CPawnActInterPhotoAction {
        life_frame: F32(150.0),
        disable_notice: 0,
    })
}

/// An action whose interfaces hold `commands`, each named by its index; every list of words
/// empty.
fn action(id: u32, commands: Vec<CPawnActInterBaseByDti>) -> CPawnAIAction {
    let inters = commands
        .into_iter()
        .zip(0..)
        .map(|(mp_cmd_inter, name_id)| CPawnAIActInter {
            name_id,
            mp_cmd_inter,
        })
        .collect();
    CPawnAIAction {
        pawn_act_id: id,
        group: Words(vec![]),
        life_frame: F32(60.0),
        stand_off_frame: F32(0.0),
        pawn_ai_act_com_ctrl_flag: Words(vec![]),
        pawn_ai_act_com_ctrl_order_id: 0,
        pawn_ai_act_cancel_flag: Words(vec![]),
        mp_act_inters: List(inters),
        pawn_ai_act_com_enable_flag: Words(vec![]),
        pawn_ai_act_com_disable_flag: Words(vec![]),
        proper_target_type: 1,
        stamina_rate_min: F32(0.0),
        stamina_rate_max: F32(1.0),
        use_rate_from_stamina_very_low: F32(0.1),
        use_rate_from_stamina_low: F32(0.2),
        use_rate_from_stamina_middle_low: F32(0.3),
        use_rate_from_stamina_middle_high: F32(0.4),
        use_rate_from_stamina_high: F32(0.5),
        use_rate_from_stamina_very_high: F32(0.6),
        support_hp_rate_min: F32(0.0),
        support_hp_rate_max: F32(1.0),
        support_pawn_act_flag: Words(vec![]),
        enable_job_flag: 0xff,
        use_rate: 100,
        use_range_min: F32(0.0),
        use_range_max: F32(10.0),
        enable_job_charge: 0,
        just_range_act_no: -1,
        just_range_job: -1,
        ai_pawn_group_think_id: 7,
    }
}

fn actions(records: Vec<CPawnAIAction>) -> PawnAIAction {
    PawnAIAction::V68(Tbl2Body {
        head: PawnAIActionHead {
            unused: 0,
            unused_2: 0,
        },
        records,
    })
}

/// An action's width without its interfaces: 6 lists of words, each empty, 23 values of four
/// bytes and the interfaces' count.
const ACTION: usize = 6 * 4 + 23 * 4 + 4;
/// The offset of the first action's first interface's command id: after the version, the head,
/// the count, the action's values before its interfaces, their count and the first interface's
/// `mNameID`.
const FIRST_INTER: usize = 4 + 8 + 4 + 7 * 4 + 4 + 4;

#[rstest]
#[case::no_code(vec![], 12)]
#[case::a_code_without_commands(vec![code(0, vec![])], 12 + CODE)]
#[case::one_command(vec![code(1, commands().split_off(3))], 12 + CODE + 4 + 1)]
#[case::many(
    vec![code(0, vec![]), code(1, commands()), code(2, vec![])],
    12 + 3 * CODE + 4 * 4 + 1 + 2 + 2 + 1
)]
fn a_priority_table_round_trips(#[case] codes: Vec<CPrioThkCode>, #[case] len: usize) {
    let count = codes.len();
    let model = priorities(codes);
    let bytes = round_trip(&model);
    assert_eq!(bytes.len(), len);
    assert_eq!(
        (word(&bytes, 0), word(&bytes, 8)),
        (47, u32::try_from(count).expect("small"))
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[rstest]
#[case::the_photo_action_test(0, "cPrioThkCmdIsPhotoAct", 0x6901_500b, &[1])]
#[case::the_enemy_s_hp(1, "cPrioThkCmdAddEnemyHp", 0x7a2a_12d8, &[1, 0])]
#[case::the_enemy_s_range(2, "cPrioThkCmdAddEnemyRange", 0x370d_ecb3, &[0, 1])]
#[case::the_sources_class(3, "cPrioThkCmdIsBase", 0x0366_9abc, &[0])]
fn a_command_is_its_class_s_dti_id_then_its_reads(
    #[case] index: usize,
    #[case] class: &str,
    #[case] id: u32,
    #[case] reads: &[u8],
) {
    let command = commands().swap_remove(index);
    let bytes = priorities(vec![code(0, vec![command])])
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(word(&bytes, FIRST_COMMAND - 4), 1, "the command count");
    assert_eq!(word(&bytes, FIRST_COMMAND), id);
    assert_eq!(class_id(class), id);
    assert_eq!(&bytes[FIRST_COMMAND + 4..][..reads.len()], reads);
}

#[rstest]
#[case::no_action(vec![], 16)]
#[case::an_action_without_interfaces(vec![action(0, vec![])], 16 + ACTION)]
#[case::the_photo_action(vec![action(1, vec![photo()])], 16 + ACTION + 4 + 4 + 8)]
#[case::many(
    vec![action(0, vec![]), action(1, vec![photo(), CPawnActInterBaseByDti::None]), action(2, vec![])],
    16 + 3 * ACTION + (4 + 4 + 8) + (4 + 4)
)]
fn an_action_table_round_trips(#[case] records: Vec<CPawnAIAction>, #[case] len: usize) {
    let count = records.len();
    let model = actions(records);
    let bytes = round_trip(&model);
    assert_eq!(bytes.len(), len);
    assert_eq!(
        (word(&bytes, 0), word(&bytes, 12)),
        (68, u32::try_from(count).expect("small"))
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[rstest]
#[case::the_photo_action(photo(), "cPawnActInterPhotoAction", 0x1392_b6e7, &[150.0_f32.to_bits(), 0])]
#[case::none(CPawnActInterBaseByDti::None, "MtObject", 0x2ea1_0ceb, &[])]
fn an_interface_is_its_class_s_dti_id_then_its_reads(
    #[case] command: CPawnActInterBaseByDti,
    #[case] class: &str,
    #[case] id: u32,
    #[case] reads: &[u32],
) {
    let bytes = actions(vec![action(0, vec![command])])
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(word(&bytes, FIRST_INTER), id);
    assert_eq!(class_id(class), id);
    let words: Vec<u32> = (0..reads.len())
        .map(|index| word(&bytes, FIRST_INTER + 4 + 4 * index))
        .collect();
    assert_eq!(words, reads);
    assert_eq!(bytes.len(), 16 + ACTION + 4 + 4 + 4 * reads.len());
}

/// The class's file with one command or interface, and the offset of that one's id.
fn file(class: &str) -> (Vec<u8>, usize) {
    if class == "rPriorityThink" {
        let bytes = priorities(vec![code(0, commands().split_off(3))])
            .write(Layout::Pc)
            .expect("writes");
        (bytes, FIRST_COMMAND)
    } else {
        let bytes = actions(vec![action(0, vec![photo()])])
            .write(Layout::Pc)
            .expect("writes");
        (bytes, FIRST_INTER)
    }
}

#[rstest]
#[case::empty_priorities("rPriorityThink", |_, _| vec![], Error::Truncated { what: "rPriorityThink", at: 0 })]
#[case::empty_actions("rPawnAIAction", |_, _| vec![], Error::Truncated { what: "rPawnAIAction", at: 0 })]
#[case::a_command_id_no_class_has(
    "rPriorityThink",
    |b, at| set_word(b, at, 0x1234_5678),
    Error::Binary { at: Some(FIRST_COMMAND), why: String::new() }
)]
#[case::an_interface_id_no_class_has(
    "rPawnAIAction",
    |b, at| set_word(b, at, 0x1234_5678),
    Error::Binary { at: Some(FIRST_INTER), why: String::new() }
)]
#[case::a_trailing_byte_after_the_codes(
    "rPriorityThink",
    |mut b: Vec<u8>, _| { b.push(0); b },
    Error::Trailing { at: 12 + CODE + 4 + 1, count: 1 }
)]
#[case::a_trailing_byte_after_the_actions(
    "rPawnAIAction",
    |mut b: Vec<u8>, _| { b.push(0); b },
    Error::Trailing { at: 16 + ACTION + 4 + 4 + 8, count: 1 }
)]
fn a_malformed_table_is_refused(
    #[case] class: &str,
    #[case] spoil: fn(Vec<u8>, usize) -> Vec<u8>,
    #[case] expected: Error,
) {
    let (bytes, at) = file(class);
    let spoiled = spoil(bytes, at);
    let read = match class {
        "rPriorityThink" => PriorityThink::read(&spoiled, Layout::Pc).map(drop),
        _ => PawnAIAction::read(&spoiled, Layout::Pc).map(drop),
    };
    // A refused id names each class it is not; the place is what the row checks.
    let read = read.map_err(|error| match error {
        Error::Binary { at, .. } => Error::Binary {
            at,
            why: String::new(),
        },
        other => other,
    });
    assert_eq!(read, Err(expected));
}

#[test]
fn another_version_is_kept_as_bytes() {
    let bytes = set_word(
        priorities(vec![code(0, vec![])])
            .write(Layout::Pc)
            .expect("writes"),
        0,
        46,
    );
    let model = PriorityThink::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(
        model,
        PriorityThink::Unknown {
            version: 46,
            bytes: Rest(bytes[4..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(46)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_photo_action_test("rPriorityThink", "cPrioThkCmdIsPhotoAct", "mIs", Some(0x8))]
#[case::the_enemy_s_hp("rPriorityThink", "cPrioThkCmdAddEnemyHp", "mIsMax", Some(0x9))]
#[case::the_code_s_commands("rPriorityThink", "cPrioThkCode", "mCommands", Some(0x8))]
#[case::the_photo_action_s_frame(
    "rPawnAIAction",
    "cPawnActInterPhotoAction",
    "mLifeFrame",
    Some(0x8)
)]
#[case::the_photo_action_s_notice(
    "rPawnAIAction",
    "cPawnActInterPhotoAction",
    "mDisableNotice",
    Some(0xc)
)]
#[case::the_interface_s_command("rPawnAIAction", "cPawnAIActInter", "mpCmdInter", Some(0x10))]
fn the_field_table_names_each_member(
    #[case] class: &str,
    #[case] record: &str,
    #[case] name: &str,
    #[case] member_offset: Option<usize>,
) {
    let rows = match class {
        "rPriorityThink" => PriorityThink::field_table(Layout::Pc),
        _ => PawnAIAction::field_table(Layout::Pc),
    };
    assert_eq!(row(&rows, record, name).member_offset, member_offset);
}
