//! What the class tests share: the round trip through both layouts and JSON, a
//! file's words, a field table's rows and a file of another version.

use ddon_client::core::{Ps4Route, Resource};
use ddon_client::{Error, FieldRow, Layout};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::fmt::Debug;

/// The model written in each layout reads back as itself and writes the same bytes again; its
/// PC file crosses to the PS4 layout and back; it reads back through JSON. A class whose PS4
/// route is refused stays in the PC layout. The PC bytes.
pub fn round_trip<T>(model: &T) -> Vec<u8>
where
    T: Resource + PartialEq + Debug + Serialize + DeserializeOwned,
{
    let refused = matches!(T::PS4, Ps4Route::Refused { .. });
    let layouts = Layout::ALL
        .into_iter()
        .filter(|layout| !(refused && *layout == Layout::Ps4));
    for layout in layouts {
        let bytes = model.write(layout).expect("writes");
        let read = T::read(&bytes, layout).expect("reads");
        assert_eq!(&read, model, "{layout}");
        assert_eq!(read.write(layout), Ok(bytes), "{layout}");
    }
    let pc = model.write(Layout::Pc).expect("writes");
    if !refused {
        let ps4 = T::read(&pc, Layout::Pc)
            .and_then(|read| read.write(Layout::Ps4))
            .expect("crosses to the PS4");
        let back = T::read(&ps4, Layout::Ps4).and_then(|read| read.write(Layout::Pc));
        assert_eq!(back.as_ref(), Ok(&pc));
    }
    let json = serde_json::to_string(model).expect("serializes");
    assert_eq!(&serde_json::from_str::<T>(&json).expect("and back"), model);
    pc
}

/// The little-endian word at `at` of `bytes`.
pub fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
}

/// `bytes` with the little-endian word at `at` replaced by `value`.
pub fn set_word(mut bytes: Vec<u8>, at: usize, value: u32) -> Vec<u8> {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    bytes
}

/// The row of `record`'s `name` in `rows`.
pub fn row<'a>(rows: &'a [FieldRow], record: &str, name: &str) -> &'a FieldRow {
    rows.iter()
        .find(|row| (row.record, row.name) == (record, name))
        .expect("the member's row")
}

/// Each class's file with its version word replaced by `version`, as read, with its bytes.
pub fn with_version<T: Resource>(model: &T, version: u32) -> (Result<T, Error>, Vec<u8>) {
    let bytes = set_word(model.write(Layout::Pc).expect("writes"), 4, version);
    (T::read(&bytes, Layout::Pc), bytes)
}
