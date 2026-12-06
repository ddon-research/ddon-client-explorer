//! The shared core: the binary building blocks, a version as a variant with a raw fallback, and
//! the `Resource` trait's read and write, on a synthetic class.

use binrw::binrw;
use ddon_schema_api::core::{
    Family, Magic, Parsed, Ps4Route, ReadContext, RelBounds, RelOffset, Resource, Rest, Version16,
    Version32, VersionStatus, Word, Zeros, parse_binrw,
};
use ddon_schema_api::{Error, Layout, SEASON2, VersionInfo};
use rstest::rstest;

/// `'TST\0'`.
const TST: u32 = 0x0054_5354;

/// A header of every building block.
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[derive(Debug, Clone, PartialEq, Eq)]
struct Header {
    magic: Magic<TST>,
    version: Version16<0x67>,
    #[brw(args_raw = ctx)]
    word: Word,
    padding: Zeros<2>,
    #[brw(args_raw = RelBounds::new(ctx, 0, Some(0x100), "a relocated offset"))]
    offset: RelOffset,
}

/// A synthetic class: its header, the layout taken from the context.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Synthetic(Header);

impl Resource for Synthetic {
    const CLASS: &'static str = "rSynthetic";
    const EXTENSION: &'static str = "syn";
    const PS4: Ps4Route = Ps4Route::Direct;
    const VERSIONS: &'static [VersionInfo] = &[VersionInfo {
        word: 0x67,
        builds: SEASON2,
        source: "the header",
    }];

    fn parse(bytes: &[u8], ctx: &ReadContext) -> Result<Parsed<Self>, Error> {
        let Parsed { value, end } = parse_binrw::<Header>(bytes, *ctx, "the header")?;
        Ok(Parsed {
            value: Self(value),
            end,
        })
    }

    fn emit(&self, ctx: &ReadContext) -> Result<Vec<u8>, Error> {
        let mut cursor = std::io::Cursor::new(Vec::new());
        binrw::BinWrite::write_le_args(&self.0, &mut cursor, *ctx)?;
        Ok(cursor.into_inner())
    }
}

const fn header(word: u64, offset: Option<u32>) -> Synthetic {
    Synthetic(Header {
        magic: Magic,
        version: Version16,
        word: Word(word),
        padding: Zeros,
        offset: RelOffset(offset),
    })
}

/// The PC file of `header(0x1234, Some(0x20))`.
const PC: [u8; 16] = [
    0x54, 0x53, 0x54, 0x00, 0x67, 0x00, 0x34, 0x12, 0x00, 0x00, 0x00, 0x00, 0x20, 0x00, 0x00, 0x00,
];

/// The PS4 file of the same header: both words 8 bytes wide.
const PS4: [u8; 24] = [
    0x54, 0x53, 0x54, 0x00, 0x67, 0x00, 0x34, 0x12, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x20, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

#[rstest]
#[case::pc(Layout::Pc, &PC)]
#[case::ps4(Layout::Ps4, &PS4)]
fn a_file_reads_and_writes_back_in_each_layout(#[case] layout: Layout, #[case] bytes: &[u8]) {
    let read = Synthetic::read(bytes, layout).expect("the file reads");
    assert_eq!(read, header(0x1234, Some(0x20)));
    assert_eq!(read.write(layout).expect("it writes"), bytes);
    assert_eq!(
        read.version_status(&ReadContext::of_layout(layout)),
        VersionStatus::Expected
    );
}

#[test]
fn a_pc_file_converts_to_the_ps4_layout() {
    let read = Synthetic::read(&PC, Layout::Pc).expect("the file reads");
    assert_eq!(read.write(Layout::Ps4).expect("it widens"), PS4);
}

#[test]
fn a_null_offset_reads_as_none_and_writes_as_zero() {
    let mut bytes = PC;
    bytes[12] = 0;
    let read = Synthetic::read(&bytes, Layout::Pc).expect("the file reads");
    assert_eq!(read, header(0x1234, None));
    assert_eq!(read.write(Layout::Pc).expect("it writes"), bytes);
}

fn spoiled(at: usize, byte: u8) -> Vec<u8> {
    let mut bytes = PC.to_vec();
    bytes[at] = byte;
    bytes
}

#[rstest]
#[case::empty(vec![], Error::Truncated { what: "the header", at: 0 })]
#[case::one_byte_short(PC[..15].to_vec(), Error::Truncated { what: "the header", at: 0 })]
#[case::a_trailing_byte(
    [PC.as_slice(), &[0]].concat(),
    Error::Trailing { at: 16, count: 1 }
)]
#[case::another_magic(
    spoiled(0, 0x55),
    Error::Unexpected { what: "magic", at: 0, found: 0x0054_5355, expected: TST.into() }
)]
#[case::another_version(
    spoiled(4, 0x68),
    Error::Unexpected { what: "version", at: 4, found: 0x68, expected: 0x67 }
)]
#[case::a_non_zero_pad(spoiled(11, 1), Error::NonZero { what: "padding", at: 11 })]
#[case::an_offset_past_the_data(
    spoiled(13, 1),
    Error::Invalid {
        what: "a relocated offset",
        why: "it does not point into the data after the tables",
    }
)]
fn a_file_its_write_would_not_give_back_is_refused(
    #[case] bytes: Vec<u8>,
    #[case] expected: Error,
) {
    assert_eq!(Synthetic::read(&bytes, Layout::Pc), Err(expected));
}

#[rstest]
#[case::a_word_past_u32(header(1 << 32, None), Error::Overflow { what: "a pointer-width word" })]
#[case::an_offset_past_the_data(
    header(0, Some(0x101)),
    Error::Invalid { what: "a relocated offset", why: "it points past the data" }
)]
#[case::offset_zero(
    header(0, Some(0)),
    Error::Invalid {
        what: "a relocated offset",
        why: "offset 0 is the file's start, which the file writes as a null pointer",
    }
)]
fn a_value_the_pc_layout_cannot_hold_is_refused(#[case] model: Synthetic, #[case] expected: Error) {
    assert_eq!(model.write(Layout::Pc), Err(expected));
}

#[test]
fn a_ps4_word_holds_a_value_past_u32() {
    let model = header(1 << 32, None);
    let bytes = model.write(Layout::Ps4).expect("it writes");
    assert_eq!(Synthetic::read(&bytes, Layout::Ps4), Ok(model));
}

/// A class of two versions: version 2 with a cited layout, any other kept as bytes.
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[derive(Debug, Clone, PartialEq, Eq)]
enum Versioned {
    V2 {
        version: Version32<2>,
        #[brw(args_raw = ctx)]
        word: Word,
    },
    Unknown {
        version: u32,
        bytes: Rest,
    },
}

#[rstest]
#[case::the_cited_version(
    &[2, 0, 0, 0, 7, 0, 0, 0],
    Versioned::V2 { version: Version32, word: Word(7) }
)]
#[case::another_version(
    &[3, 0, 0, 0, 7, 0, 0, 0, 9],
    Versioned::Unknown { version: 3, bytes: Rest(vec![7, 0, 0, 0, 9]) }
)]
#[case::the_cited_version_cut_short(
    &[2, 0, 0, 0, 7],
    Versioned::Unknown { version: 2, bytes: Rest(vec![7]) }
)]
#[case::a_version_alone(&[3, 0, 0, 0], Versioned::Unknown { version: 3, bytes: Rest(vec![]) })]
fn every_version_reads_and_writes_back(#[case] bytes: &[u8], #[case] expected: Versioned) {
    let Parsed { value, end } =
        parse_binrw::<Versioned>(bytes, ReadContext::of_layout(Layout::Pc), "the file")
            .expect("it reads");
    assert_eq!((&value, end), (&expected, bytes.len()));
    let mut cursor = std::io::Cursor::new(Vec::new());
    binrw::BinWrite::write_le_args(&value, &mut cursor, ReadContext::of_layout(Layout::Pc))
        .expect("it writes");
    assert_eq!(cursor.into_inner(), bytes);
}

#[test]
fn a_file_shorter_than_its_version_is_truncated() {
    assert_eq!(
        parse_binrw::<Versioned>(&[2, 0], ReadContext::of_layout(Layout::Pc), "the file"),
        Err(Error::Truncated {
            what: "the file",
            at: 0
        })
    );
}

#[rstest]
#[case::an_assertion(
    binrw::Error::AssertFail { pos: 4, message: "count is even".to_owned() },
    Error::Binary { at: Some(4), why: "count is even".to_owned() }
)]
#[case::no_variant(
    binrw::Error::NoVariantMatch { pos: 8 },
    Error::Binary { at: Some(8), why: "no variant matches".to_owned() }
)]
#[case::a_refusal_carried_through(
    binrw::Error::Custom { pos: 2, err: Box::new(Error::NonZero { what: "padding", at: 3 }) },
    Error::NonZero { what: "padding", at: 3 }
)]
#[case::an_io_error(
    binrw::Error::Io(std::io::ErrorKind::UnexpectedEof.into()),
    Error::Binary { at: None, why: "it runs past the end".to_owned() }
)]
fn a_binrw_error_keeps_its_position(#[case] error: binrw::Error, #[case] expected: Error) {
    assert_eq!(Error::from(error), expected);
}

#[rstest]
#[case::same(Ps4Route::Same, false, "same")]
#[case::direct(Ps4Route::Direct, true, "direct")]
#[case::refused(Ps4Route::Refused { what: "w", why: "y" }, false, "refused")]
fn a_route_says_whether_the_layouts_differ(
    #[case] route: Ps4Route,
    #[case] differs: bool,
    #[case] name: &str,
) {
    assert_eq!((route.differs(), route.name()), (differs, name));
}

#[rstest]
#[case::tbl2(Family::Tbl2, "rTbl2")]
#[case::xfs(Family::Xfs, "XFS")]
#[case::texture(Family::Texture, "texture")]
#[case::class(Family::Class, "class")]
fn a_family_has_its_report_name(#[case] family: Family, #[case] name: &str) {
    assert_eq!(family.name(), name);
}
