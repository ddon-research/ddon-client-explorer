//! Conformance of `stage_events` on the real client folder `DDON_CLIENT_DIR` names: fast
//! named-stage checks over stages 201, 100, 101 and 403, and a milestone walk over every
//! stage archive in the client.

use crate::support::{PC, archive_names, rom, walked};
use ddon_client::Layout;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::index::{ArchiveIndex, ByteSource, SourceName, stage_infos};
use ddon_client::resolve::ClientArchives;
use ddon_client::stage_events::stage_events;
use ddon_client::stage_info::StageInfo;
use ddon_client_fs::FsSource;
use rstest::rstest;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn folder_archives(rom: &Path, subdir: &str, out: &mut Vec<SourceName>) {
    let dir = rom.join(subdir);
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if Path::new(name)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("arc"))
        {
            out.push(SourceName::Archive(format!("{subdir}/{name}")));
        }
    }
}

#[rstest]
#[case::stage_201(201)]
#[case::stage_100(100)]
#[case::stage_101(101)]
#[case::stage_403(403)]
fn named_stages_extract_event_calls(#[case] number: u32) {
    let Some(rom) = rom() else {
        return;
    };
    let native = rom.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let source = FsSource::archives(&rom);
    let native_source = FsSource::folder(&native);
    let cipher = Cipher::pc().expect("PC cipher");

    let mut names = vec![
        SourceName::Archive("base.arc".to_owned()),
        SourceName::Archive("ui/gui_cmn.arc".to_owned()),
    ];
    folder_archives(&rom, &format!("stage/st{number:04}"), &mut names);
    folder_archives(&rom, &format!("event/st{number:04}"), &mut names);
    names.retain(|name| source.stamp(name).is_some());

    let index = ArchiveIndex::build(&source, &names, &cipher, PC);
    let archives = ClientArchives {
        index: &index,
        source: &source,
        cipher: &cipher,
        own: None,
    };
    let events = stage_events(archives, Some(&native_source), number).expect("stage events");
    assert_eq!(events.number, number);
    assert!(
        !events.archives.is_empty(),
        "stage {number} must resolve at least one stage archive"
    );
    eprintln!(
        "conformance: stage_events {number}: {} fsms, {} calls",
        events.fsm_count,
        events.calls.len()
    );
}

#[test]
#[ignore = "milestone: walks all stage archives for rAIFSM event calls"]
fn all_stages_extract_event_calls() {
    let Some((rom, _)) = walked() else {
        return;
    };
    let native = rom.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let source = FsSource::archives(&rom);
    let native_source = FsSource::folder(&native);
    let cipher = Cipher::pc().expect("PC cipher");
    let index = ArchiveIndex::build(&source, &archive_names(&rom), &cipher, PC);

    let mut stage_numbers = BTreeSet::new();
    for holder in stage_infos(&index) {
        let Ok(bytes) = index.read_entry(holder, &source, &cipher) else {
            continue;
        };
        if let Ok(StageInfo::V81(info)) = StageInfo::read(&bytes, Layout::Pc)
            && let Ok(number) = u32::try_from(info.stage_no)
        {
            stage_numbers.insert(number);
        }
    }

    let mut total_fsms = 0usize;
    let mut total_calls = 0usize;
    for &number in &stage_numbers {
        let archives = ClientArchives {
            index: &index,
            source: &source,
            cipher: &cipher,
            own: None,
        };
        let events = stage_events(archives, Some(&native_source), number).expect("stage events");
        total_fsms += events.fsm_count;
        total_calls += events.calls.len();
    }
    eprintln!(
        "conformance: stage_events: {} stages, {total_fsms} fsms, {total_calls} calls",
        stage_numbers.len()
    );
    assert!(!stage_numbers.is_empty());
}
