//! The rTbl2 tables: every class with loose files that the generated table reads round-trips
//! every one of them (the whole folder's check), at least as many classes as below; the weather
//! table and the pawns' actions, whose commands a DTI id chooses, are each read from a named
//! file and written back.

use crate::support::{FamilyInfo, rom};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::tbl2::{CPawnActInterBaseByDti, CWeatherScriptCmdByDti, PawnAIAction, WeatherInfoTbl};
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
    let bytes = std::fs::read(rom.join("weather/scr/sky/weathertbl.wta")).expect("reads");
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
    let bytes = std::fs::read(rom.join("pawn/pw/pwact_tbl.paa")).expect("reads");
    let model = PawnAIAction::read(&bytes, Layout::Pc).expect("reads");
    let records = match &model {
        PawnAIAction::V68(table) => table.records.as_slice(),
        PawnAIAction::Unknown { .. } => &[],
    };
    let inters = records.iter().flat_map(|record| &record.mp_act_inters.0);
    let none = inters
        .clone()
        .filter(|inter| inter.mp_cmd_inter == CPawnActInterBaseByDti::None)
        .count();
    eprintln!(
        "conformance: tbl2: pwact_tbl.paa: {} actions, {} interfaces, {none} without a command",
        records.len(),
        inters.count()
    );
    assert_eq!(records.len(), 0x162);
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}
