//! `Resolver::read_content` reads the first resolved archive holder without scanning duplicate
//! holders for differing content.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::container::{Archive, Cipher, Ciphering, Entry, EntryName, ResourceArchive};
use ddon_client::deps::ResourceKey;
use ddon_client::index::{ArchiveIndex, ByteSource, ClientBuild, SourceName};
use ddon_client::resolve::{ClientArchives, Origin, Resolver};
use ddon_client::source::MemorySource;
use ddon_client::{BuildNumber, Platform};
use ddon_client_test::count::Counted;

const TEXTURE: u32 = 0x241f_5deb;

fn build() -> ClientBuild {
    ClientBuild {
        platform: Platform::Pc,
        number: BuildNumber::new(2_030_004),
    }
}

fn archive(cipher: &Cipher, entries: &[(&str, u32, &[u8])]) -> Vec<u8> {
    let mut arc = ResourceArchive::new(Ciphering::Plain);
    for &(path, type_id, data) in entries {
        let name = EntryName {
            path,
            type_id,
            quality: 2,
        };
        arc.entries
            .push(Entry::new(name, data).expect("the entry compresses"));
    }
    arc.relayout().expect("the archive lays out");
    Archive::Resources(arc)
        .write(cipher)
        .expect("archive writes")
}

#[test]
fn read_content_reads_first_holder_without_scanning_duplicates() {
    let cipher = Cipher::pc().expect("PC cipher");
    let arc_a = archive(&cipher, &[("tex\\shared", TEXTURE, b"first")]);
    let arc_b = archive(&cipher, &[("tex\\shared", TEXTURE, b"second")]);
    let arc_c = archive(&cipher, &[("tex\\shared", TEXTURE, b"third")]);
    let memory = MemorySource::new(
        build(),
        [
            (SourceName::Archive("a.arc".to_owned()), arc_a),
            (SourceName::Archive("b.arc".to_owned()), arc_b),
            (SourceName::Archive("c.arc".to_owned()), arc_c),
        ],
    );
    let names = memory.names().expect("names");
    let index = ArchiveIndex::build(&memory, &names, &cipher, build());
    let counted = Counted::new(memory);
    let resolver = Resolver {
        archives: Some(ClientArchives {
            index: &index,
            source: &counted,
            cipher: &cipher,
            own: None,
        }),
        ..Resolver::default()
    };
    let key = ResourceKey::Path {
        type_id: TEXTURE,
        path: "tex\\shared".to_owned(),
    };

    let fast = resolver.read_content(&key);
    assert_eq!(fast.bytes.as_deref().ok(), Some(&b"first"[..]));
    assert_eq!(
        fast.origin,
        Some(Origin::Indexed {
            archive: "a.arc".to_owned(),
            record: 0,
            differing: Vec::new(),
        })
    );
    assert_eq!(
        counted
            .tally(&SourceName::Archive("a.arc".to_owned()))
            .reads,
        1
    );
    assert_eq!(
        counted
            .tally(&SourceName::Archive("b.arc".to_owned()))
            .reads,
        0
    );
    assert_eq!(
        counted
            .tally(&SourceName::Archive("c.arc".to_owned()))
            .reads,
        0
    );

    let compared = resolver.lookup(&key);
    assert_eq!(compared.bytes.as_deref().ok(), Some(&b"first"[..]));
    assert_eq!(
        compared.origin,
        Some(Origin::Indexed {
            archive: "a.arc".to_owned(),
            record: 0,
            differing: vec!["b.arc".to_owned(), "c.arc".to_owned()],
        })
    );
    assert_eq!(
        counted
            .tally(&SourceName::Archive("b.arc".to_owned()))
            .reads,
        1
    );
    assert_eq!(
        counted
            .tally(&SourceName::Archive("c.arc".to_owned()))
            .reads,
        1
    );
}
