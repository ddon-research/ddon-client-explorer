//! An enemy's spawn montages: the bits the spawn montage and the status changes that apply at
//! once give, the montage whose colours the spawn writes, and the archive list that names an
//! enemy's resources.

use ddon_client::enemy::{self, SpawnBits};
use ddon_client::montage::parts::MontageRecord;
use ddon_client::montage_em::{MontageBits, MontageEm};
use ddon_client::tbl2::types::{Array, Bool, F32};
use ddon_client::tbl2::{BitTable, CBitTable, CEnemyStatusChange, EnemyStatusChange, Tbl2Body};
use rstest::rstest;

/// A status change of `mChangeStatus` 10 of check `check` with `wait`, in group `group`,
/// selecting the bit table's record 0 with command 4 (the record's own).
fn change(check: u32, wait: f32, group: u32) -> CEnemyStatusChange {
    CEnemyStatusChange {
        group_no: group,
        group_sub_no: 0,
        next_group_sub_no: 0,
        next_group_sub_one_go: Bool(false),
        select_no: 0,
        type_: check,
        repeat_setting: 0,
        change_status: 10,
        system_param_wait: F32(wait),
        param: Array([F32(0.0); 2]),
        system_param: Array([F32(0.0); 3]),
        bit_contrl_command: 4,
        type_reverse: Bool(false),
    }
}

fn changes(records: Vec<CEnemyStatusChange>) -> EnemyStatusChange {
    EnemyStatusChange::V9(Tbl2Body { head: (), records })
}

/// A bit table whose record 0 ORs montage 10.
fn table() -> BitTable {
    BitTable::V2(Tbl2Body {
        head: (),
        records: vec![CBitTable {
            bit_data: 1 << 10,
            command_type: 1,
        }],
    })
}

fn spawned(bits: u64, applied: &[usize], later: &[usize]) -> SpawnBits {
    SpawnBits {
        bits: MontageBits(bits),
        applied: applied.to_vec(),
        later: later.to_vec(),
    }
}

#[rstest]
#[case::no_status_change(0, vec![], spawned(1, &[], &[]))]
#[case::the_spawn_number_modulo_5(7, vec![], spawned(1 << 2, &[], &[]))]
#[case::a_frame_check_with_no_wait(0, vec![change(11, 0.0, 0)], spawned(1 | 1 << 10, &[0], &[]))]
#[case::a_setup_check(0, vec![change(13, 2.0, 0)], spawned(1 | 1 << 10, &[0], &[]))]
#[case::a_frame_check_that_waits(0, vec![change(11, 2.0, 0)], spawned(1, &[], &[0]))]
#[case::another_group(0, vec![change(11, 0.0, 1)], spawned(1, &[], &[0]))]
#[case::another_check(0, vec![change(4, 0.0, 0)], spawned(1, &[], &[0]))]
fn spawn_bits(
    #[case] spawn: u32,
    #[case] records: Vec<CEnemyStatusChange>,
    #[case] expected: SpawnBits,
) {
    let changes = changes(records);
    let table = table();
    assert_eq!(
        enemy::spawn_bits(spawn, Some(&changes), Some(&table)).expect("applies"),
        expected
    );
}

#[test]
fn without_a_bit_table_no_status_change_applies() {
    let changes = changes(vec![change(11, 0.0, 0)]);
    assert_eq!(
        enemy::spawn_bits(0, Some(&changes), None).expect("applies"),
        spawned(1, &[], &[0])
    );
}

/// A montage file whose `mindex` is `mindex`, each `MONTAGE` its own number as `id`.
fn montage(mindex: &[Option<u32>], count: u32) -> MontageEm {
    MontageEm {
        color_num: 0,
        material_num: 0,
        parts: Vec::new(),
        mindex: mindex.to_vec(),
        montages: (0..count)
            .map(|id| MontageRecord {
                kind: [0; 32],
                id,
                model_color: -1,
            })
            .collect(),
        cindex: Vec::new(),
    }
}

#[rstest]
#[case::one_montage(&[Some(0)], 3, Some(0))]
#[case::the_spawn_within_the_row(&[Some(0), Some(1), Some(2)], 2, Some(2))]
#[case::the_spawn_past_the_row(&[Some(0), Some(1), None, Some(2)], 3, Some(1))]
#[case::the_row_ends_at_4(&[Some(0), Some(1), Some(2), Some(3), Some(4), Some(5)], 4, Some(4))]
#[case::a_spawn_of_5_takes_the_table(&[Some(0), Some(1), None, None, None, None], 7, Some(1))]
#[case::a_null_entry_falls_back_to_0(&[Some(1), None, None, None, None, None], 7, Some(1))]
#[case::no_montage(&[None], 0, None)]
fn first_set(#[case] mindex: &[Option<u32>], #[case] spawn: u32, #[case] expected: Option<u32>) {
    let montage = montage(mindex, 6);
    assert_eq!(
        enemy::first_set(&montage, spawn).map(|record| record.id),
        expected
    );
}

#[rstest]
#[case::a_tag_in_list_25(0x01_0110, "EM010110", "ala\\25")]
#[case::a_tag_in_list_74(0x01_0161, "EM010161", "ala\\74")]
#[case::upper_case_hex(0x01_abcd, "EM01ABCD", "")]
fn the_archive_and_its_list(#[case] id: u32, #[case] name: &str, #[case] list: &str) {
    assert_eq!(enemy::archive_name(id), name);
    if !list.is_empty() {
        assert_eq!(enemy::list_path(enemy::tag(id)), list);
    }
}

#[rstest]
#[case::the_goblin_s_flag_is_0(0x01_0100, false)]
#[case::a_flag_of_0x460(0x01_5720, true)]
#[case::the_last_row_with_0x400(0x07_0950, true)]
#[case::a_flag_of_0x80(0x01_5700, false)]
#[case::an_id_the_table_lacks(0x01_5723, false)]
fn the_eyelids_montage_can_apply(#[case] id: u32, #[case] expected: bool) {
    assert_eq!(enemy::eyelids_montage(id), expected);
}
