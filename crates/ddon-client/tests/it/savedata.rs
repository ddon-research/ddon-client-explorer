//! The PC client's local save files: a synthetic file of each kind read, decoded and written
//! back byte for byte, its digest checked, and each truncation refused.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::savedata::{
    FieldValue, HEADER_SIZE, SaveDataType, SaveDocument, SaveError, SaveFile, data_digest,
    file_of_document, key_hash, key_name,
};
use rstest::rstest;

/// The save versions the bodies are written with.
const MAIN_VERSION: u32 = 0x100_001A;
const EDIT_VERSION: u32 = 0x100_001A;

/// One entry as the client writes it: the key's hash, its type, its value and its bytes.
struct Written<'a> {
    key: &'a str,
    value_type: u32,
    value: u64,
    data: Vec<u8>,
}

fn number(key: &str, value: u32) -> Written<'_> {
    Written {
        key,
        value_type: 4,
        value: value.into(),
        data: Vec::new(),
    }
}

fn binary(key: &str, data: Vec<u8>) -> Written<'_> {
    Written {
        key,
        value_type: 12,
        value: u64::try_from(data.len()).expect("a size"),
        data,
    }
}

/// A file as `sSavedata::writeData` lays it out, with the stream's unwritten `tail`.
fn file(app_version: u32, user_header: &[u8], values: &mut [Written<'_>], tail: &[u8]) -> Vec<u8> {
    values.sort_by_key(|value| key_hash(value.key));
    let count = u32::try_from(values.len()).expect("a count");
    let mut data = Vec::new();
    data.extend_from_slice(
        &u32::try_from(user_header.len())
            .expect("a size")
            .to_le_bytes(),
    );
    data.extend_from_slice(user_header);
    let mut at = HEADER_SIZE + data.len() + values.len() * 4;
    for value in values.iter() {
        data.extend_from_slice(&u32::try_from(at).expect("an offset").to_le_bytes());
        at += 16 + value.data.len();
    }
    for value in values.iter() {
        data.extend_from_slice(&key_hash(value.key).to_le_bytes());
        data.extend_from_slice(&value.value_type.to_le_bytes());
        data.extend_from_slice(&value.value.to_le_bytes());
        data.extend_from_slice(&value.data);
    }
    let data_size = u32::try_from(data.len() - user_header.len() - 4).expect("a size");
    let mut bytes = Vec::new();
    for word in [1, app_version, count * 4] {
        bytes.extend_from_slice(&u32::to_le_bytes(word));
    }
    bytes.extend_from_slice(&[0; 20]);
    bytes.extend_from_slice(&data_size.to_le_bytes());
    bytes.extend_from_slice(&1_u32.to_le_bytes());
    bytes.extend_from_slice(&[0; 24]);
    bytes.extend_from_slice(&data);
    let digest = data_digest(&bytes, data_size).expect("the data");
    for (index, word) in digest.iter().enumerate() {
        let at = 12 + index * 4;
        bytes
            .get_mut(at..at + 4)
            .expect("the header")
            .copy_from_slice(&word.to_le_bytes());
    }
    bytes.extend_from_slice(tail);
    bytes
}

/// `cStorageData::save`'s body: the members, an empty pad list and one key setting of one key.
fn storage_body() -> Vec<u8> {
    let mut body = vec![7, 0x34, 0x12, 0x78, 0x56, 0x34, 0x12];
    body.extend((0..50).map(|index| u8::try_from(index).expect("a byte")));
    body.push(10);
    body.extend([1; 10]);
    body.extend([1, 0]);
    body.extend([0; 21 * 4]);
    body.extend([0; 4]);
    body.extend(0x69A7_89D6_u32.to_le_bytes());
    body.extend(0_u32.to_le_bytes());
    body.push(12);
    body.extend(b"KCM\0");
    body.extend(21_u32.to_le_bytes());
    body.extend(1_u16.to_le_bytes());
    body.extend([0, 0]);
    body.push(0xFF);
    body.extend("Config1\0".as_bytes());
    body.push(1);
    body.push(20);
    body.extend([3, 1, 0x05, 0, 0x20, 0, 0x40, 0, 0x01, 0, 0, 0]);
    body.extend(0x3F_u32.to_le_bytes());
    body.extend(0x3F_u32.to_le_bytes());
    body.resize(10_240, 0);
    body
}

fn main_save(tail: &[u8]) -> Vec<u8> {
    main_save_of(MAIN_VERSION, tail)
}

fn main_save_of(version: u32, tail: &[u8]) -> Vec<u8> {
    file(
        version,
        &[],
        &mut [
            number("DATA_VERSION", version),
            binary("DATA_BODY", storage_body()),
            number("DATA_LAUNCHER_VERSION", 0),
            binary("DATA_LAUNCHER_BODY", vec![0; 1024]),
        ],
        tail,
    )
}

/// `cStorageDataEdit::save`'s body.
fn edit_body() -> Vec<u8> {
    let mut body = b"Name\0Comment\0".to_vec();
    body.push(1);
    for index in 0..61_i32 {
        if (4..=4).contains(&index) || (9..54).contains(&index) {
            body.extend((f32::from(u8::try_from(index).expect("a byte")) / 2.0).to_le_bytes());
        } else {
            body.extend(index.to_le_bytes());
        }
    }
    body.resize(10_240, 0);
    body
}

/// `cStorageDataEdit::saveUserHeader`'s bytes.
fn edit_header() -> Vec<u8> {
    let mut header = 1_u32.to_le_bytes().to_vec();
    let mut name = b"Name".to_vec();
    name.resize(64, 0);
    let mut comment = b"Comment".to_vec();
    comment.resize(128, 0);
    header.extend(name);
    header.extend(comment);
    header.extend(1_722_000_000_i64.to_le_bytes());
    header.push(1);
    header.extend([0; 7]);
    header
}

fn edit_save(tail: &[u8]) -> Vec<u8> {
    let mut sub_title = b"Edit Data".to_vec();
    sub_title.resize(512, 0);
    let mut detail = b"Author:Name".to_vec();
    detail.resize(1024, 0);
    file(
        EDIT_VERSION,
        &edit_header(),
        &mut [
            number("DATA_VERSION", EDIT_VERSION),
            binary("DATA_BODY", edit_body()),
            binary("SubTitle", sub_title),
            binary("Detail", detail),
        ],
        tail,
    )
}

#[rstest]
#[case::main_save_without_a_tail(main_save(&[]))]
#[case::main_save_with_a_tail(main_save(&[0xAA; 0x2C90]))]
#[case::edit_preset(edit_save(&[0x55; 0x2E90]))]
fn a_file_writes_back_byte_for_byte(#[case] bytes: Vec<u8>) {
    let read = SaveFile::read(&bytes).expect("the file reads");
    assert_eq!(read.write().expect("the file writes"), bytes);
    let document = SaveDocument::read(&bytes).expect("the document reads");
    assert_eq!(document.digest_matches, Some(true));
    let json = serde_json::to_string(&document).expect("JSON");
    let back = file_of_document(json.as_bytes()).expect("the document parses");
    assert_eq!(back.write().expect("the file writes"), bytes);
}

#[rstest]
#[case::the_header(10)]
#[case::the_label_table(HEADER_SIZE + 6)]
#[case::an_entry(HEADER_SIZE + 4 + 16 + 3)]
#[case::a_binary_value(HEADER_SIZE + 4 + 16 + 16 + 100)]
fn a_truncated_file_is_refused(#[case] len: usize) {
    let bytes = main_save(&[]);
    let cut = bytes.get(..len).expect("a prefix");
    assert!(matches!(
        SaveFile::read(cut),
        Err(SaveError::Truncated { .. })
    ));
}

#[test]
fn a_changed_byte_of_data_breaks_the_digest() {
    let mut bytes = main_save(&[]);
    let at = bytes.len() - 100;
    bytes[at] ^= 1;
    let document = SaveDocument::read(&bytes).expect("the document reads");
    assert_eq!(document.digest_matches, Some(false));
}

#[test]
fn a_binary_size_unlike_its_bytes_is_refused_on_write() {
    let mut file = SaveFile::read(&main_save(&[])).expect("the file reads");
    let entry = file
        .entries
        .iter_mut()
        .find(|entry| entry.is_binary())
        .expect("a binary entry");
    entry.data.0.pop();
    assert!(matches!(file.write(), Err(SaveError::Inconsistent { .. })));
}

#[rstest]
#[case::version("DATA_VERSION", 0x48AC_518B)]
#[case::body("DATA_BODY", 0x1A1B_0E44)]
#[case::launcher_version("DATA_LAUNCHER_VERSION", 0xE6F9_AD4C)]
#[case::launcher_body("DATA_LAUNCHER_BODY", 0xD495_837C)]
fn a_key_hash_names_its_key(#[case] name: &str, #[case] hash: u32) {
    assert_eq!(key_hash(name), hash);
    assert_eq!(key_name(hash), Some(name));
}

#[test]
fn the_main_save_decodes_its_options_and_key_settings() {
    let document = SaveDocument::read(&main_save(&[])).expect("the document reads");
    let decoded = document.decoded;
    assert!(decoded.problems.is_empty(), "{:?}", decoded.problems);
    assert_eq!(decoded.save_type, Some(SaveDataType::Main));
    assert_eq!(decoded.data_version, Some(MAIN_VERSION));
    assert_eq!(decoded.launcher_body_zero, Some(true));
    let data = decoded.storage_data.expect("the body");
    assert_eq!(
        data.data.get("mDataU16"),
        Some(&FieldValue::Unsigned(0x1234))
    );
    assert_eq!(
        data.option_sys.get("mUILarge"),
        Some(&FieldValue::Unsigned(49))
    );
    assert_eq!(data.key_job_links, vec![1; 10]);
    let keys = data.input_key_config.expect("the key settings");
    assert_eq!((keys.magic.as_str(), keys.version), ("KCM", 21));
    let setting = keys.settings.first().expect("a setting");
    assert_eq!(setting.user_name, "Config1");
    assert_eq!(setting.keys.first().map(|key| key.pad2), Some(0x3F));
    assert_eq!(data.unread_nonzero, 0);
}

#[test]
fn an_edit_preset_decodes_its_face_and_header() {
    let document = SaveDocument::read(&edit_save(&[])).expect("the document reads");
    let decoded = document.decoded;
    assert!(decoded.problems.is_empty(), "{:?}", decoded.problems);
    assert_eq!(decoded.save_type, Some(SaveDataType::Edit));
    let edit = decoded.edit.expect("the body");
    assert_eq!(
        edit.fields.get("mPlayerName"),
        Some(&FieldValue::Text("Name".to_owned()))
    );
    assert_eq!(edit.fields.get("mScar"), Some(&FieldValue::Signed(3)));
    assert_eq!(edit.fields.get("mElfmimi"), Some(&FieldValue::Float(15.0)));
    assert_eq!(
        edit.fields.get("mColorMakeup"),
        Some(&FieldValue::Signed(60))
    );
    assert_eq!(edit.unread_nonzero, 0);
    let header = decoded.user_header.expect("the user header");
    assert_eq!((header.player_name.as_str(), header.body_type), ("Name", 1));
    assert_eq!(decoded.sub_title.as_deref(), Some("Edit Data"));
}

#[rstest]
#[case::the_writers_version(MAIN_VERSION, true)]
#[case::an_older_version(0x100_0010, true)]
#[case::a_later_builds_version(MAIN_VERSION + 1, false)]
fn a_main_body_decodes_up_to_the_writers_version(#[case] version: u32, #[case] decodes: bool) {
    let document = SaveDocument::read(&main_save_of(version, &[])).expect("the document reads");
    let decoded = document.decoded;
    assert_eq!(decoded.storage_data.is_some(), decodes);
    assert_eq!(
        decoded.problems.is_empty(),
        decodes,
        "{:?}",
        decoded.problems
    );
}
