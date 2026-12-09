//! The byte-source conformance suite over every source: in memory, on disk, counted, boxed;
//! the counting source's tallies per file; a synthetic client's source and install folder.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::index::{ByteSource, SourceName};
use ddon_client::source::MemorySource;
use ddon_client::{BuildNumber, ClientBuild, Platform};
use ddon_client_fs::FsSource;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::count::{Counted, Tally};
use ddon_client_test::fixture::archive::{ArchiveEntry, texture};
use ddon_client_test::source::{Check, Held, check, sample};
use rstest::rstest;
use std::io::Read;

const PC: ClientBuild = ClientBuild {
    platform: Platform::Pc,
    number: None,
};

/// A source of each kind, holding `held`; a source on disk keeps its folder alive beside it.
#[derive(Debug, Clone, Copy)]
enum Kind {
    Memory,
    Disk,
    Counted,
    Boxed,
}

fn source(kind: Kind, held: &[Held]) -> (Box<dyn ByteSource>, Option<tempfile::TempDir>) {
    let memory = || {
        MemorySource::new(
            PC,
            held.iter()
                .map(|file| (file.name.clone(), file.bytes.clone())),
        )
    };
    match kind {
        Kind::Memory => (Box::new(memory()), None),
        Kind::Counted => (Box::new(Counted::new(memory())), None),
        Kind::Boxed => (Box::new(Box::new(memory()) as Box<dyn ByteSource>), None),
        Kind::Disk => {
            let dir = tempfile::tempdir().expect("a scratch folder");
            let native = dir.path().join("nativePC");
            for file in held {
                let path = match &file.name {
                    SourceName::Archive(path) => native.join("rom").join(path),
                    SourceName::NativeArchive(path) | SourceName::Loose(path) => native.join(path),
                };
                std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
                std::fs::write(&path, &file.bytes).expect("the file writes");
            }
            let dirs = ddon_client_fs::ClientDirs {
                rom: native.join("rom"),
                native,
            };
            (Box::new(FsSource::client(&dirs)), Some(dir))
        }
    }
}

#[rstest]
fn every_source_passes_every_check(
    #[values(Kind::Memory, Kind::Disk, Kind::Counted, Kind::Boxed)] kind: Kind,
    #[values(
        Check::Names,
        Check::Whole,
        Check::Stamp,
        Check::Range,
        Check::PastEnd,
        Check::Stream,
        Check::StreamCutShort,
        Check::Missing
    )]
    which: Check,
) {
    let held = sample();
    let (source, _dir) = source(kind, &held);
    assert_eq!(check(which, source.as_ref(), &held), Ok(()), "{kind:?}");
}

/// A source that gives each file's bytes reversed, and one that lists no file.
struct Wrong {
    inner: MemorySource,
    fault: Fault,
}

#[derive(Debug, Clone, Copy)]
enum Fault {
    Reversed,
    Unlisted,
}

impl ByteSource for Wrong {
    fn read_range(&self, name: &SourceName, offset: u64, len: usize) -> std::io::Result<Vec<u8>> {
        let mut bytes = self.inner.read_range(name, offset, len)?;
        if matches!(self.fault, Fault::Reversed) {
            bytes.reverse();
        }
        Ok(bytes)
    }

    fn stamp(&self, name: &SourceName) -> Option<ddon_client::index::Stamp> {
        self.inner.stamp(name)
    }

    fn names(&self) -> std::io::Result<Vec<SourceName>> {
        match self.fault {
            Fault::Reversed => self.inner.names(),
            Fault::Unlisted => Ok(Vec::new()),
        }
    }
}

#[rstest]
#[case::reversed_bytes_fail_the_whole_read(Fault::Reversed, Check::Whole)]
#[case::reversed_bytes_fail_a_range(Fault::Reversed, Check::Range)]
#[case::no_names_fail_the_listing(Fault::Unlisted, Check::Names)]
fn a_source_that_differs_fails_the_check(#[case] fault: Fault, #[case] which: Check) {
    let held = sample();
    let inner = MemorySource::new(
        PC,
        held.iter()
            .map(|file| (file.name.clone(), file.bytes.clone())),
    );
    let failed = check(which, &Wrong { inner, fault }, &held).expect_err("the check fails");
    assert_eq!(failed.check, which);
}

#[rstest]
#[case::never_read(0, 0, Tally::default())]
#[case::one_range(1, 0, Tally { reads: 1, bytes: 10 })]
#[case::two_ranges(2, 0, Tally { reads: 2, bytes: 20 })]
#[case::one_stream(0, 1, Tally { reads: 1, bytes: 5_000 })]
fn the_count_tallies_each_file(
    #[case] ranges: usize,
    #[case] streams: usize,
    #[case] expected: Tally,
) {
    let held = sample();
    let source = Counted::new(MemorySource::new(
        PC,
        held.iter()
            .map(|file| (file.name.clone(), file.bytes.clone())),
    ));
    let many = SourceName::Loose("sound/se/many.sngw".to_owned());
    for _ in 0..ranges {
        source.read_range(&many, 100, 10).expect("the range reads");
    }
    for _ in 0..streams {
        let mut bytes = Vec::new();
        source
            .stream(&many, 0, 5_000)
            .expect("the stream opens")
            .read_to_end(&mut bytes)
            .expect("the stream reads");
    }
    assert_eq!(source.tally(&many), expected);
    assert_eq!(source.bytes_read(), expected.bytes);
    let other = SourceName::Loose("sound/one.sngw".to_owned());
    assert_eq!(source.tally(&other), Tally::default());
    assert_eq!(source.tallies().len(), usize::from(ranges + streams > 0));
}

#[rstest]
#[case::no_number(None, None)]
#[case::a_number(Some("02030004"), Some(b"02030004".as_slice()))]
fn a_synthetic_client_holds_its_archives_loose_files_and_version_list(
    #[case] number: Option<&str>,
    #[case] version_list: Option<&[u8]>,
) {
    let number: Option<BuildNumber> = number.map(|text| text.parse().expect("a build number"));
    let client = SyntheticClient::pc(number)
        .archive(
            "obj/m01.arc",
            &[ArchiveEntry {
                path: "obj\\m01\\m01_BM",
                class: "rTexture",
                bytes: texture(),
            }],
        )
        .loose("sound/a.sngw", b"OggS".to_vec());
    let source = client.source();
    assert_eq!(source.client_build(), client.build());
    assert_eq!(
        source.names().expect("the names list"),
        [
            SourceName::Archive("obj/m01.arc".to_owned()),
            SourceName::Loose("sound/a.sngw".to_owned()),
        ]
    );
    let cipher = ddon_client::container::Cipher::pc().expect("the PC key suits Blowfish");
    let index = source.index(&cipher);
    assert_eq!(index.archives(), ["obj/m01.arc"], "the archive indexes");
    assert_eq!(index.records(), 1);
    assert_eq!(client.version_list().as_deref(), version_list);
    let paths: Vec<String> = client
        .install_files()
        .into_iter()
        .map(|file| file.path)
        .collect();
    let mut expected = vec!["nativePC/rom/obj/m01.arc", "nativePC/sound/a.sngw"];
    if version_list.is_some() {
        expected.insert(0, "dlinfo/versionlist");
    }
    assert_eq!(paths, expected);
}
