//! An archive's table from a prefix of its file, one entry's content from its stored bytes, and
//! a record's resource key.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::container::{
    Archive, ArchiveTable, Cipher, Ciphering, ContainerError, Entry, EntryName, HEADER_SIZE,
    IdList, RESOURCE_INFO_SIZE, ResourceArchive, ResourceInfo, entry_content,
};
use ddon_client::dti::ResPathId;
use rstest::rstest;

const TEXTURE: u32 = 0x241f_5deb;

fn cipher() -> Cipher {
    Cipher::pc().expect("the PC key suits Blowfish")
}

/// The kinds of archive: two entries in ARC and ARCC, three ids in ARCS.
#[derive(Debug, Clone, Copy)]
enum Kind {
    Plain,
    Ciphered,
    Ids,
}

const CONTENTS: [(&str, &[u8]); 2] = [("a\\one", b"first entry"), ("a\\two", b"second, longer")];

fn archive(kind: Kind) -> Archive {
    let ciphering = match kind {
        Kind::Ids => return Archive::Ids(IdList::new(vec![1, 2, 3])),
        Kind::Plain => Ciphering::Plain,
        Kind::Ciphered => Ciphering::Blowfish,
    };
    let mut archive = ResourceArchive::new(ciphering);
    for (path, data) in CONTENTS {
        let name = EntryName {
            path,
            type_id: TEXTURE,
            quality: 2,
        };
        archive
            .entries
            .push(Entry::new(name, data).expect("the entry compresses"));
    }
    archive.relayout().expect("the archive lays out");
    Archive::Resources(archive)
}

/// The bytes the table of `kind` takes: the header and two records, or three ids.
fn table_len(kind: Kind) -> usize {
    match kind {
        Kind::Ids => HEADER_SIZE + 3 * 8,
        Kind::Plain | Kind::Ciphered => HEADER_SIZE + 2 * RESOURCE_INFO_SIZE,
    }
}

#[rstest]
#[case::plain(Kind::Plain)]
#[case::ciphered(Kind::Ciphered)]
#[case::ids(Kind::Ids)]
fn an_exact_prefix_gives_the_whole_table(#[case] kind: Kind) {
    let archive = archive(kind);
    let bytes = archive.write(&cipher()).expect("the archive writes");
    let table = ArchiveTable::read(&bytes[..table_len(kind)], &cipher()).expect("the table reads");
    match (&archive, table) {
        (Archive::Ids(list), ArchiveTable::Ids(read)) => assert_eq!(&read, list),
        (
            Archive::Resources(archive),
            ArchiveTable::Resources {
                ciphering, records, ..
            },
        ) => {
            assert_eq!(ciphering, archive.ciphering);
            let expected: Vec<ResourceInfo> =
                archive.entries.iter().map(|entry| *entry.info()).collect();
            assert_eq!(records, expected);
        }
        (archive, table) => assert_eq!(format!("{table:?}"), format!("{archive:?}")),
    }
}

#[rstest]
#[case::plain_short_by_one(Kind::Plain, 1)]
#[case::ciphered_short_by_one(Kind::Ciphered, 1)]
#[case::ids_short_by_one(Kind::Ids, 1)]
#[case::the_header_alone(Kind::Plain, 2 * RESOURCE_INFO_SIZE)]
fn a_prefix_short_of_the_table_names_the_bytes_it_needs(#[case] kind: Kind, #[case] short: usize) {
    let bytes = archive(kind).write(&cipher()).expect("the archive writes");
    let needed = table_len(kind);
    let have = needed - short;
    assert_eq!(
        ArchiveTable::read(&bytes[..have], &cipher()),
        Err(ContainerError::ShortPrefix { needed, have })
    );
}

#[rstest]
#[case::empty(0)]
#[case::short_of_the_header(HEADER_SIZE - 1)]
fn a_prefix_short_of_the_header_needs_the_header(#[case] have: usize) {
    let bytes = archive(Kind::Plain)
        .write(&cipher())
        .expect("the archive writes");
    assert_eq!(
        ArchiveTable::read(&bytes[..have], &cipher()),
        Err(ContainerError::ShortPrefix {
            needed: HEADER_SIZE,
            have
        })
    );
}

#[rstest]
#[case::plain(Kind::Plain)]
#[case::ciphered(Kind::Ciphered)]
fn each_entry_reads_from_its_stored_bytes_alone(#[case] kind: Kind) {
    let bytes = archive(kind).write(&cipher()).expect("the archive writes");
    let ArchiveTable::Resources {
        ciphering, records, ..
    } = ArchiveTable::read(&bytes, &cipher()).expect("the table reads")
    else {
        return assert!(matches!(kind, Kind::Ids), "a resource archive reads as one");
    };
    for (info, (_, data)) in records.iter().zip(CONTENTS) {
        let (offset, len) = info.stored_range();
        let start = usize::try_from(offset).expect("a small offset");
        let stored = &bytes[start..start + len];
        assert_eq!(
            entry_content(info, stored, ciphering, &cipher()).as_deref(),
            Ok(data)
        );
        assert!(matches!(
            entry_content(info, &stored[1..], ciphering, &cipher()),
            Err(ContainerError::OutOfBounds { .. })
        ));
    }
}

#[rstest]
#[case::a_model(
    "obj\\aa\\aa200000\\model\\aa200000_00",
    0x58a1_5856,
    0x58a1_5856_b302_2ec9
)]
#[case::the_empty_path("", TEXTURE, u64::from(TEXTURE) << 32 | 0xffff_ffff)]
fn a_record_s_key_is_its_class_and_the_jamcrc_of_its_path(
    #[case] path: &str,
    #[case] type_id: u32,
    #[case] key: u64,
) {
    let entry = Entry::new(
        EntryName {
            path,
            type_id,
            quality: 2,
        },
        b"x",
    )
    .expect("the entry compresses");
    assert_eq!(entry.info().resource_key(), ResPathId(key));
}
