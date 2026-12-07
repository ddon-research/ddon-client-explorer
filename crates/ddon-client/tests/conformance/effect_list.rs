//! rEffectList's reach census (037 EFL-REACH-1): every loose `.efl` file and every archive entry
//! of the class, each parameter buffer walked from its index and head offsets with its records
//! typed at their DWARF sizes ([`reach`]), and the bytes no record reaches counted by place.
//! It measures and asserts only that every file reads: the census is the report's evidence.

mod reach;
mod table;

use crate::support::{archive_names, dti_id, read, walked};
use ddon_client::Layout;
use ddon_client::container::{Archive, Cipher};
use ddon_client::core::Resource;
use ddon_client::effect_list::EffectList;
use crate::support::ddon_client_fs::FsSource;
use reach::{Buffer, Census};
use std::path::Path;

/// Walks one file's buffer into `census`; `false` for another version.
fn census_of(bytes: &[u8], census: &mut Census) -> bool {
    let EffectList::V20120306(header) = EffectList::read(bytes, Layout::Pc).expect("reads") else {
        return false;
    };
    reach::walk(
        &Buffer {
            params: &header.params,
            list_num: header.list_num,
            unit_generator_type: header.unit_generator_type,
            unit_move_type: header.unit_move_type,
            heads: header.offsets,
        },
        census,
    );
    true
}

/// The census's lines, each `conformance: efl reach (<set>): …`.
fn report(set: &str, census: &Census) {
    let line = |text: String| eprintln!("conformance: efl reach ({set}): {text}");
    let unreached = census.bytes - census.typed - census.keys;
    line(format!(
        "{} files, {} buffer bytes: {} typed, {} keyframe keys, {} unreached",
        census.files, census.bytes, census.typed, census.keys, unreached
    ));
    for ((kind, name), count) in &census.records {
        line(format!("record {kind} {name}: {count}"));
    }
    for ((kind, code), count) in &census.untyped {
        line(format!("untyped {kind} type {code}: {count}"));
    }
    line(format!(
        "files with a shared record: {}; conflicting structs at one offset: {}",
        census.shared_files, census.conflicts
    ));
    for (name, count) in &census.shared_records {
        line(format!("shared {name}: {count}"));
    }
    for (name, count) in &census.repeated_records {
        line(format!("repeated bytes at another offset {name}: {count}"));
    }
    for (name, count) in &census.overlaps {
        line(format!("overlapping or past the end {name}: {count}"));
    }
    for (field, count) in &census.past_end {
        line(format!("offset past the buffer {field}: {count}"));
    }
    for (field, count) in &census.by_name {
        line(format!("keyframe offset by its name, no getter, {field}: {count}"));
    }
    for ((field, widths), count) in &census.key_widths {
        line(format!("keyframes {field} widths {widths:?}: {count}"));
    }
    for ((place, zero), (regions, bytes)) in &census.unreached {
        let zero = if *zero { "zeros" } else { "non-zero" };
        line(format!("unreached {place} ({zero}): {regions} regions, {bytes} bytes"));
    }
    for (len, count) in &census.after_index {
        line(format!("after the index: {len} bytes in {count} files"));
    }
    for ((name, value, len), count) in &census.after_selected {
        line(format!("after {name} selector {value}: {len} bytes, {count} records"));
    }
}

#[test]
#[ignore = "milestone: every rEffectList file, loose and in every archive"]
fn every_effect_list_buffer_is_walked_by_its_records() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let mut loose = Census::default();
    for path in paths
        .iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "efl"))
    {
        census_of(&read(path).expect("reads"), &mut loose);
    }
    report("loose", &loose);
    let class = dti_id("rEffectList");
    let cipher = Cipher::pc().expect("the PC key suits Blowfish");
    let source = FsSource::archives(&rom);
    let mut entries = Census::default();
    for name in archive_names(&rom) {
        let path = source.path(&name).expect("an archive's path");
        let bytes = read(Path::new(&path)).expect("reads");
        let Ok(Archive::Resources(archive)) = Archive::read(&bytes, &cipher) else {
            continue;
        };
        for entry in archive.entries.iter().filter(|e| e.info().type_id == class) {
            let data = entry.inflate().expect("inflates").data;
            census_of(&data, &mut entries);
        }
    }
    report("archive entries", &entries);
    assert_eq!(loose.files, 17_181);
    assert_eq!(entries.files, 17_181);
}
