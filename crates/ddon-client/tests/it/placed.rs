//! What the tests of the classes whose PS4 layout is refused share: the round trip through the
//! PC layout and JSON, a file's words and a field table's rows.

use ddon_client::core::Resource;
use ddon_client::{Error, FieldRow, Layout};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::fmt::Debug;

/// The model written in the PC layout reads back as itself and writes the same bytes again;
/// it reads back through JSON; the PS4 layout refuses its write and its read with `refused`.
/// The PC bytes.
pub(crate) fn pc_round_trip<T>(model: &T, refused: &Error) -> Vec<u8>
where
    T: Resource + PartialEq + Debug + Serialize + DeserializeOwned,
{
    let bytes = model.write(Layout::Pc).expect("writes");
    let read = T::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(&read, model);
    assert_eq!(read.write(Layout::Pc).as_ref(), Ok(&bytes));
    let json = serde_json::to_string(model).expect("serializes");
    assert_eq!(&serde_json::from_str::<T>(&json).expect("and back"), model);
    assert_eq!(model.write(Layout::Ps4).as_ref(), Err(refused));
    assert_eq!(T::read(&bytes, Layout::Ps4).as_ref(), Err(refused));
    bytes
}

pub(crate) fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
}

pub(crate) fn set_word(mut bytes: Vec<u8>, at: usize, value: u32) -> Vec<u8> {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    bytes
}

/// The row of `record`'s `name` in `rows`.
pub(crate) fn row<'a>(rows: &'a [FieldRow], record: &str, name: &str) -> &'a FieldRow {
    rows.iter()
        .find(|row| (row.record, row.name) == (record, name))
        .expect("the member's row")
}
