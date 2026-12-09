//! A byte source's reads through the trait's own reads: a whole file, a range, a stream cut
//! short, a file the source does not hold and one shorter than its stamp; the same reads
//! through a boxed, a shared and a counted source, and the bytes the count adds up.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_api::{ByteSource, RangeStream, SourceName, Stamp};
use ddon_client_test::count::Counted;
use rstest::rstest;
use std::io::{self, Read};
use std::sync::Arc;

/// One loose file in memory, whose stamp may claim more bytes than it holds.
struct One {
    bytes: Vec<u8>,
    claimed: u64,
}

fn name() -> SourceName {
    SourceName::Loose("sound/se/a.sngw".to_owned())
}

fn one(bytes: &[u8]) -> One {
    One {
        bytes: bytes.to_vec(),
        claimed: u64::try_from(bytes.len()).expect("a length fits"),
    }
}

impl ByteSource for One {
    fn read_range(&self, name: &SourceName, offset: u64, len: usize) -> io::Result<Vec<u8>> {
        if *name != self::name() {
            return Err(ddon_client_api::not_found(name));
        }
        let start =
            usize::try_from(offset).map_or(self.bytes.len(), |start| start.min(self.bytes.len()));
        let end = start.saturating_add(len).min(self.bytes.len());
        Ok(self.bytes.get(start..end).unwrap_or_default().to_vec())
    }

    fn stamp(&self, name: &SourceName) -> Option<Stamp> {
        (*name == self::name()).then_some(Stamp {
            size: self.claimed,
            modified: None,
        })
    }

    fn names(&self) -> io::Result<Vec<SourceName>> {
        Ok(vec![name()])
    }
}

/// How a row reaches the source.
#[derive(Debug, Clone, Copy)]
enum Through {
    Plain,
    Boxed,
    Shared,
    Counted,
}

fn through(how: Through, source: One) -> Box<dyn ByteSource> {
    match how {
        Through::Plain => Box::new(source),
        Through::Boxed => Box::new(Box::new(source) as Box<dyn ByteSource>),
        Through::Shared => Box::new(Arc::new(source)),
        Through::Counted => Box::new(Counted::new(source)),
    }
}

#[rstest]
fn each_route_reads_the_same_bytes(
    #[values(Through::Plain, Through::Boxed, Through::Shared, Through::Counted)] how: Through,
) {
    let source = through(how, one(b"OggS and more"));
    let name = name();
    assert_eq!(
        source.read(&name).expect("the file reads"),
        b"OggS and more"
    );
    assert_eq!(
        source.read_range(&name, 5, 3).expect("a range reads"),
        b"and"
    );
    assert_eq!(
        source.read_range(&name, 9, 100).expect("a range reads"),
        b"more"
    );
    let mut magic = Vec::new();
    source
        .stream(&name, 0, 13)
        .expect("the file streams")
        .take(4)
        .read_to_end(&mut magic)
        .expect("the stream reads");
    assert_eq!(magic, b"OggS");
    assert_eq!(
        source.names().expect("the names list"),
        std::slice::from_ref(&name)
    );
    assert_eq!(source.shown(&name), "sound/se/a.sngw");
    let other = SourceName::Archive("rom/a.arc".to_owned());
    let missing = source.read(&other).expect_err("no such file");
    assert_eq!(missing.kind(), io::ErrorKind::NotFound);
    assert_eq!(missing.to_string(), "no file rom/a.arc");
}

#[rstest]
#[case::a_whole_range(0, 13, Ok(b"OggS and more".to_vec()))]
#[case::a_middle(5, 3, Ok(b"and".to_vec()))]
#[case::nothing(4, 0, Ok(Vec::new()))]
#[case::past_the_end(9, 10, Err(io::ErrorKind::UnexpectedEof))]
fn a_range_streams_in_chunks(
    #[case] offset: u64,
    #[case] len: u64,
    #[case] expected: Result<Vec<u8>, io::ErrorKind>,
) {
    let source = one(b"OggS and more");
    let mut read = Vec::new();
    let result = RangeStream::new(&source, name(), offset, len)
        .read_to_end(&mut read)
        .map(|_| read)
        .map_err(|error| error.kind());
    assert_eq!(result, expected);
}

#[test]
fn a_file_shorter_than_its_stamp_reads_what_it_holds() {
    let source = One {
        bytes: b"short".to_vec(),
        claimed: 64,
    };
    assert_eq!(source.read(&name()).expect("the file reads"), b"short");
}

#[rstest]
#[case::a_range_only(0, 0)]
#[case::a_stream_cut_short(4, 0)]
#[case::both(4, 3)]
fn a_counted_source_adds_up_what_it_gives(#[case] streamed: u64, #[case] ranged: usize) {
    let source = Counted::new(one(b"OggS and more"));
    let mut sink = Vec::new();
    source
        .stream(&name(), 0, 13)
        .expect("the file streams")
        .take(streamed)
        .read_to_end(&mut sink)
        .expect("the stream reads");
    let range = source
        .read_range(&name(), 5, ranged)
        .expect("a range reads");
    assert_eq!(range.len(), ranged);
    let streamed = u64::try_from(sink.len()).expect("a length fits");
    let ranged = u64::try_from(ranged).expect("a length fits");
    assert_eq!(source.bytes_read(), streamed + ranged);
    assert_eq!(source.inner().bytes, b"OggS and more");
    assert_eq!(source.stamp(&name()).map(|stamp| stamp.size), Some(13));
}

#[rstest]
#[case::an_archive(SourceName::Archive("stage/st0100/st0100.arc".to_owned()))]
#[case::a_native_archive(SourceName::NativeArchive("sa/DX9/root.arc".to_owned()))]
#[case::a_loose_file(SourceName::Loose("sound/se/a.sngw".to_owned()))]
fn a_name_shows_its_path(#[case] name: SourceName) {
    assert_eq!(name.to_string(), name.path());
}
