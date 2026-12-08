//! rEffectList's reach census: every loose `.efl` file and every archive entry
//! of the class, each parameter buffer walked from its index and head offsets with its records
//! typed at their DWARF sizes ([`reach`]), and the bytes no record reaches counted by place.
//! It measures and asserts only that every file reads: the census is the report's evidence.

mod reach;
mod table;

use crate::support::{archive_names, dti_id, read, walked};
use ddon_client::Layout;
use ddon_client::container::{Archive, Cipher};
use ddon_client::core::Resource;
use ddon_client::effect_list::{EffectList, Heads, Record};
use crate::support::ddon_client_fs::FsSource;
use reach::{Buffer, Census};
use std::path::Path;

/// Walks one file's buffer into `census` and checks that the model writes the file back;
/// `false` for another version.
fn census_of(bytes: &[u8], census: &mut Census) -> bool {
    let model = EffectList::read(bytes, Layout::Pc).expect("reads");
    assert_eq!(model.write(Layout::Pc).as_deref(), Ok(bytes), "writes back");
    let EffectList::V20120306(header) = model else {
        return false;
    };
    let heads = Heads {
        unit_move_type: header.unit_move_type,
        offsets: header.offsets,
    };
    let params = header.params.to_bytes(&heads).expect("writes");
    let walked = reach::walk(
        &Buffer {
            params: &params,
            list_num: u16::try_from(header.params.index.len()).expect("ListNum"),
            joint_num: u16::try_from(header.params.joints.len()).expect("JointNum"),
            unit_generator_type: header.unit_generator_type,
            unit_move_type: header.unit_move_type,
            heads: header.offsets,
        },
        census,
    );
    let records = &header.params.records;
    census.model_typed += records.first().map_or(params.len(), |first| first.offset as usize);
    let mut before = "the joint index".to_owned();
    for (n, placed) in records.iter().enumerate() {
        let start = placed.offset as usize;
        let end = records.get(n + 1).map_or(params.len(), |next| next.offset as usize);
        let name = if let Record::Unknown { .. } = &placed.record {
            let place = walked
                .get(&start)
                .map_or_else(|| format!("after {before}"), |name| (*name).to_owned());
            let entry = census.model_bytes.entry(place).or_default();
            entry.0 += 1;
            entry.1 += end - start;
            "bytes".to_owned()
        } else {
            census.model_typed += end - start;
            let name = format!("{:?}", placed.record);
            let name = name.split('(').next().unwrap_or_default().to_owned();
            *census.model_records.entry(name.clone()).or_default() += 1;
            name
        };
        before = name;
    }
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
    line(format!(
        "model: {} typed, {} kept as bytes",
        census.model_typed,
        census.bytes - census.model_typed
    ));
    for (name, count) in &census.model_records {
        line(format!("model record {name}: {count}"));
    }
    for (place, (regions, bytes)) in &census.model_bytes {
        line(format!("model bytes at {place}: {regions} regions, {bytes} bytes"));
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
    assert_eq!(loose.model_typed, loose.bytes);
    assert_eq!(entries.model_typed, entries.bytes);
}
