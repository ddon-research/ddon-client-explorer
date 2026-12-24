//! The rTbl2 tables: every class with loose files that the generated table reads round-trips
//! every one of them (the whole folder's check), at least as many classes as below; the weather
//! table, the pawns' actions and the pawns' priorities, whose commands a DTI id chooses, are
//! each read from a named file and written back.

use crate::support::{FamilyInfo, rom};
use ddon_schema::Layout;
use ddon_schema::core::Resource;
use ddon_schema::tbl2::{
    CPawnActInterBaseByDti, CPrioThkCmdByDti, CWeatherScriptCmdByDti, PawnAIAction,
    PriorityThink, WeatherInfoTbl,
};
use std::collections::BTreeMap;

pub(crate) const FAMILY: FamilyInfo = FamilyInfo {
    least: Some(("rTbl2", 160)),
    ..FamilyInfo::NONE
};

#[test]
fn the_weather_table_gives_its_commands_by_class_and_writes_back() {
    let Some(rom) = rom() else {
        return;
    };
    let bytes = crate::support::read(rom.join("weather/scr/sky/weathertbl.wta")).expect("reads");
    let model = WeatherInfoTbl::read(&bytes, Layout::Pc).expect("reads");
    let records = match &model {
        WeatherInfoTbl::V16(table) => table.records.as_slice(),
        WeatherInfoTbl::Unknown { .. } => &[],
    };
    let mut classes = BTreeMap::<&str, usize>::new();
    for record in records {
        let lists = [
            &record.scripts_efc_scripts_elems_1,
            &record.scripts_efc_scripts_elems_2,
            &record.scripts_efc_scripts_elems_3,
            &record.scripts_sound_scripts_elems_1,
            &record.scripts_sound_scripts_elems_2,
            &record.scripts_sound_scripts_elems_3,
        ];
        for command in lists.into_iter().flat_map(|list| &list.0) {
            let class = match command {
                CWeatherScriptCmdByDti::CWSCEpv(_) => "cWSCEpv",
                CWeatherScriptCmdByDti::CWSCSound(_) => "cWSCSound",
                CWeatherScriptCmdByDti::CWSCSoundRnd(_) => "cWSCSoundRnd",
                CWeatherScriptCmdByDti::CWSCSoundVolume(_) => "cWSCSoundVolume",
                CWeatherScriptCmdByDti::CWSCTimer(_) => "cWSCTimer",
                CWeatherScriptCmdByDti::CWeatherScriptCmd(_) => "cWeatherScriptCmd",
            };
            *classes.entry(class).or_default() += 1;
        }
    }
    eprintln!(
        "conformance: tbl2: weathertbl.wta: {} records, commands {classes:?}",
        records.len()
    );
    assert_eq!(records.len(), 4);
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[test]
fn the_pawns_actions_give_their_interfaces_and_write_back() {
    let Some(rom) = rom() else {
        return;
    };
    let bytes = crate::support::read(rom.join("pawn/pw/pwact_tbl.paa")).expect("reads");
    let model = PawnAIAction::read(&bytes, Layout::Pc).expect("reads");
    let records = match &model {
        PawnAIAction::V68(table) => table.records.as_slice(),
        PawnAIAction::V52(_) | PawnAIAction::Unknown { .. } => &[],
    };
    let inters = records.iter().flat_map(|record| &record.mp_act_inters.0);
    let none = inters
        .clone()
        .filter(|inter| inter.mp_cmd_inter == CPawnActInterBaseByDti::None)
        .count();
    let photos: Vec<_> = inters
        .clone()
        .filter_map(|inter| match &inter.mp_cmd_inter {
            CPawnActInterBaseByDti::CPawnActInterPhotoAction(photo) => Some(photo),
            _ => None,
        })
        .collect();
    eprintln!(
        "conformance: tbl2: pwact_tbl.paa: {} actions, {} interfaces, {none} without a command, \
         photo actions {photos:?}",
        records.len(),
        inters.count()
    );
    assert_eq!(records.len(), 354);
    assert_eq!(photos.len(), 1);
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[test]
fn the_pawns_priorities_give_their_commands_and_write_back() {
    let Some(rom) = rom() else {
        return;
    };
    let bytes = crate::support::read(rom.join("pawn/pw/priothk.ptk")).expect("reads");
    let model = PriorityThink::read(&bytes, Layout::Pc).expect("reads");
    let codes = match &model {
        PriorityThink::V47(table) => table.records.as_slice(),
        PriorityThink::V40(_) | PriorityThink::Unknown { .. } => &[],
    };
    let commands = codes.iter().flat_map(|code| &code.commands.0);
    let photos = commands
        .clone()
        .filter(|command| matches!(command, CPrioThkCmdByDti::CPrioThkCmdIsPhotoAct(_)))
        .count();
    eprintln!(
        "conformance: tbl2: priothk.ptk: {} codes, {} commands, {photos} photo action tests",
        codes.len(),
        commands.count()
    );
    assert_eq!(codes.len(), 192);
    assert_ne!(photos, 0);
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}
