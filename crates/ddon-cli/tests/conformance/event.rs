//! The event register: `event list` over the client lists every record of
//! `base/event/event_list.evp` by type, each with or without its archive under `rom/event`,
//! and the event archives no record names.

use crate::support::{FamilyInfo, run_cli};
use ddon_client_fs::{ClientDirs, ClientFolder};

// The register is one rTbl2 file, already read with the tables.
pub(crate) const FAMILY: FamilyInfo = FamilyInfo::NONE;

/// The totals `event list` prints for the client.
const TOTALS: [&str; 7] = [
    "total\tevents\t235",
    "total\tTYPE_CUTIN\t35",
    "total\tTYPE_MOVIE\t12",
    "total\tTYPE_FSM\t188",
    "total\tarchive\t234",
    "total\tno archive\t1",
    "total\tno record\t5",
];

/// The one event with no archive, and the archives with no event.
const NO_ARCHIVE: [&str; 1] = ["st0100ev155"];
const NO_RECORD: [&str; 5] = [
    "st0200ev109",
    "st0201ev109",
    "st0570ev000",
    "st0570ev005",
    "st0920ev000",
];

#[test]
fn event_list_names_each_event_and_its_archive() {
    let ClientFolder::Available(ClientDirs { rom, .. }) = ClientFolder::from_env() else {
        eprintln!("conformance: event: unavailable (DDON_CLIENT_DIR names no folder)");
        return;
    };
    let rom = rom.to_str().expect("the client folder's path is UTF-8");
    let (result, out) = run_cli(&["event", "list", "--rom", rom]);
    assert!(result.is_ok(), "{result:?}");
    let lines: Vec<&str> = out.lines().collect();
    for total in TOTALS {
        assert!(lines.contains(&total), "no `{total}`: {out}");
    }
    let without: Vec<&str> = lines
        .iter()
        .filter(|line| line.ends_with("\tno archive"))
        .filter_map(|line| line.split('\t').nth(1))
        .collect();
    assert_eq!(without, NO_ARCHIVE);
    let unnamed: Vec<&str> = lines
        .iter()
        .filter_map(|line| line.strip_prefix("no record\t"))
        .filter_map(|line| line.split('\t').next())
        .collect();
    assert_eq!(unnamed, NO_RECORD);
    assert!(
        !lines.iter().any(|line| line.starts_with("warning\t")),
        "a record the lookup never finds: {out}"
    );
    eprintln!(
        "conformance: event: {}; without an archive {without:?}; archives with no record \
         {unnamed:?}",
        TOTALS.join(", ").replace('\t', " ")
    );
}
