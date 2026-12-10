//! rGUIMessage's derived key fields: an edited document, its hashes, flags, links and hash
//! table left out, writes a file whose lookup finds every key; a derived field the document
//! gives is checked against the names. The lookup here walks the written file by the
//! client's rule, independently of the writer.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::core::Resource;
use ddon_client::gui_message::{GuiMessage, HashNode, Index, MAX_HASH, Package};
use ddon_client::{Error, Layout, Text};
use rstest::rstest;

/// The keys in the package; enough that many buckets chain several.
const KEYS: u32 = 600;

const JAMCRC: crc::Crc<u32> = crc::Crc::<u32>::new(&crc::CRC_32_JAMCRC);

/// jamcrc over `name` repeated `times`.
fn jamcrc(name: &[u8], times: usize) -> u32 {
    JAMCRC.checksum(&name.repeat(times))
}

fn bucket(name: &[u8]) -> usize {
    usize::try_from(jamcrc(name, 1)).expect("fits") % MAX_HASH
}

/// The entry a link or node names: 0 for none, -1 for entry 0.
fn entry(link: i64) -> Option<usize> {
    match link {
        0 => None,
        -1 => Some(0),
        link => usize::try_from(link).ok(),
    }
}

fn package_of(model: Result<GuiMessage, Error>) -> Package {
    match model {
        Ok(GuiMessage::V10302(package)) => Some(package),
        _ => None,
    }
    .expect("a version 0x10302 package")
}

fn write(package: &Package) -> Result<Vec<u8>, Error> {
    GuiMessage::V10302(package.clone()).write(Layout::Pc)
}

/// The message `name` finds in the file `package` was read from: its bucket's chain walked
/// to the key whose hashes and name are `name`'s.
fn lookup(package: &Package, name: &[u8]) -> Option<u32> {
    let table = package.hash_table.as_ref()?;
    let mut next = entry(table.get(bucket(name))?.offset.0);
    let mut steps = 0;
    while let Some(at) = next {
        let key = package.indices.get(at)?;
        if key.hash_a == Some(jamcrc(name, 2))
            && key.hash_b == Some(jamcrc(name, 3))
            && key.name.as_bytes() == name
        {
            return Some(key.index);
        }
        steps += 1;
        if steps > package.indices.len() {
            return None;
        }
        next = entry(key.link?);
    }
    None
}

fn key(index: u32, name: &str) -> Index {
    Index {
        index,
        same_hash_different_name: None,
        hash_a: None,
        hash_b: None,
        name: Text::from(name),
        link: None,
    }
}

/// [`KEYS`] keys `KEY_n` naming message `n + 1` of `KEYS + 1`, with no derived field.
fn stripped() -> Package {
    Package {
        language_id: 1,
        update_time: 2,
        package_name: Text::from("keys"),
        indices: (0..KEYS)
            .map(|at| key(at + 1, &format!("KEY_{at}")))
            .collect(),
        hash_table: None,
        messages: (0..=KEYS)
            .map(|at| Text::from(format!("message {at}").as_str()))
            .collect(),
    }
}

/// The package as it reads back from its file, every derived field filled in.
fn filled() -> Package {
    package_of(GuiMessage::read(
        &write(&stripped()).expect("writes"),
        Layout::Pc,
    ))
}

/// The package with its derived fields left out.
fn strip(package: &mut Package) {
    package.hash_table = None;
    for key in &mut package.indices {
        key.same_hash_different_name = None;
        key.hash_a = None;
        key.hash_b = None;
        key.link = None;
    }
}

/// The first bucket chaining three keys or more, and its keys in chain order.
fn long_chain(package: &Package) -> (usize, Vec<usize>) {
    let table = package.hash_table.as_ref().expect("a table");
    (0..MAX_HASH)
        .map(|bucket| {
            let mut chain = vec![];
            let mut next = entry(table[bucket].offset.0);
            while let Some(at) = next {
                chain.push(at);
                next = package.indices[at].link.and_then(entry);
            }
            (bucket, chain)
        })
        .find(|(_, chain)| chain.len() >= 3)
        .expect("a bucket of three keys")
}

fn link(entry: Option<&usize>) -> i64 {
    match entry {
        None => 0,
        Some(0) => -1,
        Some(at) => i64::try_from(*at).expect("fits"),
    }
}

fn rename_a_key(package: &mut Package) {
    strip(package);
    package.indices[3].name = Text::from("RENAMED");
}

fn add_a_key(package: &mut Package) {
    strip(package);
    package.indices.push(key(0, "ADDED"));
}

fn remove_a_key(package: &mut Package) {
    strip(package);
    package.indices.remove(0);
}

/// Message 0, which no key names, goes; every key's message moves down one, its derived
/// fields kept as they were.
fn remove_a_message(package: &mut Package) {
    package.messages.remove(0);
    for key in &mut package.indices {
        key.index -= 1;
    }
}

/// A chain given in the reverse of the writer's order is written as given.
fn reverse_a_chain(package: &mut Package) {
    let (bucket, chain) = long_chain(package);
    let reversed: Vec<usize> = chain.into_iter().rev().collect();
    if let Some(table) = package.hash_table.as_mut() {
        table[bucket] = HashNode {
            offset: ddon_client::core::SignedWord(link(reversed.first())),
        };
    }
    for (place, &at) in reversed.iter().enumerate() {
        package.indices[at].link = Some(link(reversed.get(place + 1)));
    }
}

/// Two keys of one name and one message: the lookup finds the first.
fn add_a_key_of_a_name_already_held(package: &mut Package) {
    strip(package);
    let name = package.indices[5].name.clone();
    let index = package.indices[5].index;
    package.indices.push(Index {
        name,
        ..key(index, "")
    });
}

#[rstest]
#[case::rename_a_key(rename_a_key, &["KEY_3"])]
#[case::add_a_key(add_a_key, &[])]
#[case::remove_a_key(remove_a_key, &["KEY_0"])]
#[case::remove_a_message(remove_a_message, &[])]
#[case::reverse_a_chain(reverse_a_chain, &[])]
#[case::add_a_key_of_a_name_already_held(add_a_key_of_a_name_already_held, &[])]
fn an_edited_package_writes_a_file_whose_lookup_finds_every_key(
    #[case] edit: fn(&mut Package),
    #[case] gone: &[&str],
) {
    let mut package = filled();
    edit(&mut package);
    let read = package_of(GuiMessage::read(
        &write(&package).expect("writes"),
        Layout::Pc,
    ));
    assert_eq!(read.indices.len(), package.indices.len());
    for key in &package.indices {
        let name = key.name.as_bytes();
        assert_eq!(lookup(&read, name), Some(key.index), "{:?}", key.name);
        assert!(
            usize::try_from(key.index).is_ok_and(|index| index < read.messages.len()),
            "{:?}",
            key.name
        );
    }
    for name in gone {
        assert_eq!(lookup(&read, name.as_bytes()), None, "{name}");
    }
    // What was given is kept: the derived fields written back are those read.
    assert_eq!(write(&read), write(&package));
}

#[rstest]
#[case::an_index_past_the_messages(
    |package: &mut Package| package.indices[0].index = KEYS + 1,
    Error::Field {
        record: "the key KEY_0".to_owned(),
        field: "index",
        why: format!("is {}, past the package's {} messages", KEYS + 1, KEYS + 1),
    }
)]
#[case::a_hash_a_that_disagrees(
    |package: &mut Package| package.indices[2].hash_a = package.indices[2].hash_a.map(|hash| hash ^ 1),
    Error::Field {
        record: "the key KEY_2".to_owned(),
        field: "hashA",
        why: format!(
            "is {}, not the computed {}",
            jamcrc(b"KEY_2", 2) ^ 1,
            jamcrc(b"KEY_2", 2)
        ),
    }
)]
#[case::a_hash_b_that_disagrees(
    |package: &mut Package| package.indices[2].hash_b = Some(0),
    Error::Field {
        record: "the key KEY_2".to_owned(),
        field: "hashB",
        why: format!("is 0, not the computed {}", jamcrc(b"KEY_2", 3)),
    }
)]
#[case::a_renamed_key_with_its_old_hashes(
    |package: &mut Package| package.indices[0].name = Text::from("RENAMED"),
    Error::Field {
        record: "the key RENAMED".to_owned(),
        field: "hashA",
        why: format!(
            "is {}, not the computed {}",
            jamcrc(b"KEY_0", 2),
            jamcrc(b"RENAMED", 2)
        ),
    }
)]
#[case::a_flag_no_other_key_explains(
    |package: &mut Package| package.indices[1].same_hash_different_name = Some(true),
    Error::Field {
        record: "the key KEY_1".to_owned(),
        field: "isSameHashDiffName",
        why: "is true, not the computed false".to_owned(),
    }
)]
#[case::links_without_the_table(
    |package: &mut Package| package.hash_table = None,
    Error::Invalid {
        what: "the hash table and the links",
        why: "they are given together or left out together",
    }
)]
#[case::a_key_left_out_of_its_chain(
    |package: &mut Package| {
        let (_, chain) = long_chain(package);
        package.indices[chain[0]].link = Some(0);
    },
    Error::Field {
        record: "the key KEY_?".to_owned(),
        field: "linkOffst",
        why: "leaves it out of its bucket's chain".to_owned(),
    }
)]
fn an_edit_a_derived_field_disagrees_with_is_refused(
    #[case] edit: fn(&mut Package),
    #[case] expected: Error,
) {
    let mut package = filled();
    edit(&mut package);
    let refused = write(&package);
    match (&refused, &expected) {
        // The key left out is whichever followed the chain's first.
        (
            Err(Error::Field { field, why, .. }),
            Error::Field {
                record: key,
                field: expected_field,
                why: expected_why,
            },
        ) if key == "the key KEY_?" => assert_eq!((field, why), (expected_field, expected_why)),
        _ => assert_eq!(refused, Err(expected)),
    }
}

#[test]
fn a_package_without_its_derived_fields_writes_the_bytes_it_was_read_from() {
    let bytes = write(&stripped()).expect("writes");
    let mut read = package_of(GuiMessage::read(&bytes, Layout::Pc));
    strip(&mut read);
    assert_eq!(write(&read), Ok(bytes));
}

#[test]
fn a_document_without_its_derived_fields_imports() {
    let json = r#"{"language_id":0,"update_time":0,"package_name":"p","indices":[{"index":0,"name":"A"}],"messages":["m"]}"#;
    let package: Package = serde_json::from_str(json).expect("deserializes");
    let read = package_of(GuiMessage::read(
        &write(&package).expect("writes"),
        Layout::Pc,
    ));
    assert_eq!(lookup(&read, b"A"), Some(0));
}

/// Finds a pair of key names in bucket 0 matching `predicate(first_a, first_b, second_a, second_b)`.
fn find_bucket_pair(predicate: fn(u32, u32, u32, u32) -> bool) -> Option<(String, String)> {
    let mut bucket_zero: Vec<(String, u32, u32)> = Vec::new();
    for i in 0..2000usize {
        let name = format!("B0_{i}");
        if bucket(name.as_bytes()) == 0 {
            let a = jamcrc(name.as_bytes(), 2);
            let b = jamcrc(name.as_bytes(), 3);
            if let Some((prev_name, _, _)) = bucket_zero
                .iter()
                .find(|(_, prev_a, prev_b)| predicate(*prev_a, *prev_b, a, b))
            {
                return Some((prev_name.clone(), name));
            }
            bucket_zero.push((name, a, b));
        }
    }
    None
}

#[rstest]
#[case::both_ge_walks_past(|a0, b0, a1, b1| a1 >= a0 && b1 >= b0, vec![0, 1])]
#[case::a_ge_b_lt_inserts_before(|a0, b0, a1, b1| a1 >= a0 && b1 < b0, vec![1, 0])]
#[case::a_lt_b_ge_inserts_before(|a0, b0, a1, b1| a1 < a0 && b1 >= b0, vec![1, 0])]
#[case::both_lt_inserts_before(|a0, b0, a1, b1| a1 < a0 && b1 < b0, vec![1, 0])]
fn compute_chains_uses_both_ge_insertion_order(
    #[case] predicate: fn(u32, u32, u32, u32) -> bool,
    #[case] expected_chain: Vec<usize>,
) {
    let (first, second) =
        find_bucket_pair(predicate).expect("bucket 0 pair exists within 2000 keys");
    let package = Package {
        language_id: 0,
        update_time: 0,
        package_name: Text::from("p"),
        indices: vec![key(0, &first), key(0, &second)],
        hash_table: None,
        messages: vec![Text::from("m")],
    };
    let read = package_of(GuiMessage::read(
        &write(&package).expect("writes"),
        Layout::Pc,
    ));
    let mut chain = Vec::new();
    let mut next = entry(read.hash_table.as_ref().expect("table")[0].offset.0);
    while let Some(at) = next {
        chain.push(at);
        next = read.indices[at].link.and_then(entry);
    }
    assert_eq!(chain, expected_chain);
}
