//! Archives the schema writes, read back and written again: the round trip, the layout, the
//! refusals of a malformed file and the entries' compression.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::container::{
    ArcKind, Archive, Cipher, Ciphering, ContainerError, DATA_ALIGNMENT, Direction, Entry,
    EntryName, HEADER_SIZE, IdList, RESOURCE_INFO_SIZE, ResourceArchive, deflate, inflate,
};
use rstest::rstest;

fn cipher() -> Cipher {
    Cipher::pc().expect("the PC key suits Blowfish")
}

fn name(path: &str) -> EntryName<'_> {
    EntryName {
        path,
        type_id: 0x4046_f1e1,
        quality: 2,
    }
}

/// An archive of `count` entries, each a few hundred bytes of text, laid out.
fn archive(ciphering: Ciphering, count: usize) -> ResourceArchive {
    let mut archive = ResourceArchive::new(ciphering);
    for index in 0..count {
        let data = format!("entry {index} ").repeat(40 + index);
        let path = format!("ui\\entry{index}");
        archive
            .entries
            .push(Entry::new(name(&path), data.as_bytes()).expect("a short ASCII path"));
    }
    archive.relayout().expect("a small archive fits");
    archive
}

fn resources(archive: Archive) -> ResourceArchive {
    match archive {
        Archive::Resources(archive) => Some(archive),
        Archive::Ids(_) => None,
    }
    .expect("a resource archive reads as one")
}

fn write(archive: &Archive) -> Vec<u8> {
    archive.write(&cipher()).expect("the model writes")
}

#[rstest]
#[case::plain_empty(Ciphering::Plain, 0)]
#[case::plain_one(Ciphering::Plain, 1)]
#[case::plain_many(Ciphering::Plain, 5)]
#[case::ciphered_empty(Ciphering::Blowfish, 0)]
#[case::ciphered_one(Ciphering::Blowfish, 1)]
#[case::ciphered_many(Ciphering::Blowfish, 5)]
fn an_archive_reads_back_to_its_model_and_writes_its_bytes(
    #[case] ciphering: Ciphering,
    #[case] count: usize,
) {
    let model = Archive::Resources(archive(ciphering, count));
    let bytes = write(&model);
    let read = Archive::read(&bytes, &cipher()).expect("the written file reads");
    assert_eq!(read, model);
    assert_eq!(write(&read), bytes);
    let read = resources(read);
    for (index, entry) in read.entries.iter().enumerate() {
        let data = format!("entry {index} ").repeat(40 + index);
        assert_eq!(entry.inflate().expect("it inflates").data, data.as_bytes());
        assert_eq!(entry.info().path_text(), format!("ui\\entry{index}"));
        assert_eq!(entry.info().size.quality(), 2);
    }
}

#[rstest]
#[case::plain(Ciphering::Plain, ArcKind::Plain, *b"ARC\0", "ARC")]
#[case::ciphered(Ciphering::Blowfish, ArcKind::Ciphered, *b"ARCC", "ARCC")]
fn the_magic_names_the_ciphering(
    #[case] ciphering: Ciphering,
    #[case] kind: ArcKind,
    #[case] magic: [u8; 4],
    #[case] name: &str,
) {
    let model = Archive::Resources(archive(ciphering, 1));
    assert_eq!(model.kind(), kind);
    assert_eq!(write(&model)[..4], magic);
    assert_eq!(kind.name(), name);
}

#[test]
fn the_records_and_the_data_are_enciphered_in_an_arcc_file() {
    let plain = write(&Archive::Resources(archive(Ciphering::Plain, 2)));
    let ciphered = write(&Archive::Resources(archive(Ciphering::Blowfish, 2)));
    assert_eq!(plain.len(), ciphered.len());
    assert_eq!(plain[4..HEADER_SIZE], ciphered[4..HEADER_SIZE]);
    let mut table = ciphered[HEADER_SIZE..HEADER_SIZE + 2 * RESOURCE_INFO_SIZE].to_vec();
    assert_ne!(
        table,
        plain[HEADER_SIZE..HEADER_SIZE + 2 * RESOURCE_INFO_SIZE]
    );
    cipher()
        .apply(&mut table, Direction::Decipher)
        .expect("whole blocks");
    assert_eq!(
        table,
        plain[HEADER_SIZE..HEADER_SIZE + 2 * RESOURCE_INFO_SIZE]
    );
    assert_ne!(plain[DATA_ALIGNMENT..], ciphered[DATA_ALIGNMENT..]);
}

#[rstest]
#[case::one_entry(1)]
#[case::many_entries(4)]
fn a_relayout_starts_the_data_at_the_alignment_and_packs_it(#[case] count: usize) {
    let archive = archive(Ciphering::Blowfish, count);
    let mut expected = DATA_ALIGNMENT;
    for entry in &archive.entries {
        assert_eq!(entry.info().offset as usize, expected);
        assert_eq!(entry.info().datasize as usize, entry.stored().len());
        assert_eq!(entry.stored().len() % 8, 0);
        expected += entry.stored().len();
    }
    assert_eq!(archive.len(), expected);
    assert!(!archive.is_empty());
}

#[test]
fn an_empty_archive_is_its_header() {
    let empty = archive(Ciphering::Plain, 0);
    assert!(empty.is_empty());
    assert_eq!(write(&Archive::Resources(empty)), b"ARC\0\x07\0\0\0");
}

#[test]
fn a_hole_between_entries_reads_and_writes_back_and_a_relayout_closes_it() {
    let mut model = archive(Ciphering::Blowfish, 3);
    let moved = model.entries[2].info().offset + 0x40;
    let bytes = {
        let mut bytes = write(&Archive::Resources(model.clone()));
        let last = bytes.split_off(model.entries[2].info().offset as usize);
        bytes.extend_from_slice(&[0; 0x40]);
        bytes.extend_from_slice(&last);
        rewrite_offset(&mut bytes, 2, moved);
        bytes
    };
    let read = Archive::read(&bytes, &cipher()).expect("a zero hole reads");
    assert_eq!(write(&read), bytes);
    let mut read = resources(read);
    assert_eq!(read.entries[2].info().offset, moved);
    read.relayout().expect("it fits");
    model.relayout().expect("it fits");
    assert_eq!(read, model);
}

/// Sets record `index`'s offset in an ARCC file's bytes.
fn rewrite_offset(bytes: &mut [u8], index: usize, offset: u32) {
    let start = HEADER_SIZE + index * RESOURCE_INFO_SIZE;
    let record = &mut bytes[start..start + RESOURCE_INFO_SIZE];
    cipher()
        .apply(record, Direction::Decipher)
        .expect("whole blocks");
    record[0x4c..0x50].copy_from_slice(&offset.to_le_bytes());
    cipher()
        .apply(record, Direction::Encipher)
        .expect("whole blocks");
}

#[test]
fn new_content_is_recompressed_and_placed_again() {
    let mut model = archive(Ciphering::Blowfish, 3);
    let longer = b"changed ".repeat(4000);
    model.entries[1]
        .set_content(&longer)
        .expect("it fits a record");
    model.relayout().expect("it fits");
    let bytes = write(&Archive::Resources(model.clone()));
    let read = resources(Archive::read(&bytes, &cipher()).expect("it reads"));
    assert_eq!(read.entries[1].inflate().expect("it inflates").data, longer);
    assert_eq!(read.entries[1].info().size.orgsize() as usize, longer.len());
    assert_eq!(
        read.entries[2].info().offset,
        read.entries[1].info().offset + read.entries[1].info().datasize
    );
}

#[rstest]
#[case::empty(&[], 0)]
#[case::one(&[0x1234_5678_9abc_def0], 1)]
#[case::many(&[1, 2, u64::MAX], 3)]
fn an_id_list_round_trips(#[case] ids: &[u64], #[case] count: u16) {
    let model = Archive::Ids(IdList::new(ids.to_vec()));
    let bytes = write(&model);
    assert_eq!(bytes.len(), HEADER_SIZE + 8 * ids.len());
    assert_eq!(bytes[..4], *b"ARCS");
    assert_eq!(bytes[6..8], count.to_le_bytes());
    assert_eq!(model.kind(), ArcKind::Ids);
    assert_eq!(Archive::read(&bytes, &cipher()), Ok(model));
}

#[rstest]
#[case::ciphered(Archive::Resources(archive(Ciphering::Blowfish, 2)))]
#[case::ids(Archive::Ids(IdList::new(vec![1, 2])))]
fn another_version_reads_and_writes_back(#[case] model: Archive) {
    let mut bytes = write(&model);
    bytes[4] = 8;
    let read = Archive::read(&bytes, &cipher()).expect("another version reads");
    let version = match &read {
        Archive::Resources(archive) => archive.version,
        Archive::Ids(list) => list.version,
    };
    assert_eq!(version, 8);
    assert_eq!(write(&read), bytes);
}

/// A malformed file, made from a valid ARCC file of two entries by `edit`.
fn malformed(edit: fn(&mut Vec<u8>)) -> Result<Archive, ContainerError> {
    let mut bytes = write(&Archive::Resources(archive(Ciphering::Blowfish, 2)));
    edit(&mut bytes);
    Archive::read(&bytes, &cipher())
}

#[rstest]
#[case::empty(|bytes: &mut Vec<u8>| bytes.clear(), "outside")]
#[case::short_header(|bytes: &mut Vec<u8>| bytes.truncate(7), "outside")]
#[case::unknown_magic(|bytes: &mut Vec<u8>| bytes[3] = b'X', "malformed")]
#[case::records_past_the_end(|bytes: &mut Vec<u8>| bytes.truncate(HEADER_SIZE + RESOURCE_INFO_SIZE), "outside")]
#[case::entry_past_the_end(|bytes: &mut Vec<u8>| { bytes.pop(); }, "outside")]
#[case::non_zero_gap(|bytes: &mut Vec<u8>| bytes[DATA_ALIGNMENT - 1] = 1, "not zero")]
#[case::trailing_bytes(|bytes: &mut Vec<u8>| bytes.push(0), "1 bytes follow")]
#[case::ids_trailing(|bytes: &mut Vec<u8>| { bytes.truncate(HEADER_SIZE + 3); bytes[3] = b'S'; bytes[6] = 0; }, "3 bytes follow")]
fn a_malformed_archive_is_refused(#[case] edit: fn(&mut Vec<u8>), #[case] reason: &str) {
    let error = malformed(edit).expect_err("the file is refused");
    assert!(error.to_string().contains(reason), "{error}");
}

#[rstest]
#[case::one_byte(1)]
#[case::seven_bytes(7)]
#[case::nine_bytes(9)]
fn the_cipher_refuses_a_partial_block(#[case] len: usize) {
    let mut data = vec![0; len];
    assert_eq!(
        cipher().apply(&mut data, Direction::Encipher),
        Err(ContainerError::PartialBlock { len })
    );
}

#[rstest]
#[case::empty(0)]
#[case::one_block(8)]
#[case::many_blocks(80)]
fn the_cipher_is_its_own_inverse(#[case] len: usize) {
    let plain: Vec<u8> = (0..=u8::MAX).cycle().step_by(7).take(len).collect();
    let mut data = plain.clone();
    cipher()
        .apply(&mut data, Direction::Encipher)
        .expect("whole blocks");
    assert_eq!(data == plain, len == 0);
    cipher()
        .apply(&mut data, Direction::Decipher)
        .expect("whole blocks");
    assert_eq!(data, plain);
}

/// Streams stock zlib writes at level 6 (`compress2(…, 6)`; RFC 1950's empty stream).
#[rstest]
#[case::empty(b"", &[0x78, 0x9c, 0x03, 0x00, 0x00, 0x00, 0x00, 0x01])]
#[case::one_byte(b"a", &[0x78, 0x9c, 0x4b, 0x04, 0x00, 0x00, 0x62, 0x00, 0x62])]
fn deflate_writes_stock_zlib_level_6(#[case] data: &[u8], #[case] stream: &[u8]) {
    assert_eq!(deflate(data), stream);
    assert_eq!(
        inflate(stream, data.len()).expect("it inflates").stream_len,
        stream.len()
    );
}

#[rstest]
#[case::not_zlib(&[1, 2, 3, 4], 4, "does not inflate")]
#[case::truncated(&[0x78, 0x9c, 0x4b], 1, "does not inflate")]
#[case::orgsize_too_large(&[0x78, 0x9c, 0x4b, 0x04, 0x00, 0x00, 0x62, 0x00, 0x62], 2, "orgsize is 2")]
#[case::orgsize_too_small(&[0x78, 0x9c, 0x4b, 0x04, 0x00, 0x00, 0x62, 0x00, 0x62], 0, "orgsize is 0")]
fn an_entry_that_does_not_inflate_to_its_orgsize_is_refused(
    #[case] stored: &[u8],
    #[case] orgsize: usize,
    #[case] reason: &str,
) {
    let error = inflate(stored, orgsize).expect_err("it is refused");
    assert!(error.to_string().contains(reason), "{error}");
}

#[test]
fn padding_after_the_stream_is_not_part_of_it() {
    let mut stored = deflate(b"padded");
    let stream_len = stored.len();
    stored.resize(stream_len.next_multiple_of(8), 0);
    let inflated = inflate(&stored, 6).expect("it inflates");
    assert_eq!(inflated.data, b"padded");
    assert_eq!(inflated.stream_len, stream_len);
}

#[rstest]
#[case::path_of_64_bytes(EntryName { path: &"p".repeat(64), type_id: 1, quality: 2 }, "path")]
#[case::non_ascii_path(EntryName { path: "ü", type_id: 1, quality: 2 }, "path")]
#[case::quality_past_3_bits(EntryName { path: "p", type_id: 1, quality: 8 }, "quality")]
fn a_new_entry_that_its_record_cannot_hold_is_refused(
    #[case] name: EntryName<'_>,
    #[case] field: &str,
) {
    let error = Entry::new(name, b"x").expect_err("it is refused");
    assert!(error.to_string().contains(field), "{error}");
}

#[test]
fn a_path_of_63_bytes_fits() {
    let path = "p".repeat(63);
    let entry = Entry::new(name(&path), b"x").expect("63 bytes and the NUL fit");
    assert_eq!(entry.info().path_text(), path);
}
