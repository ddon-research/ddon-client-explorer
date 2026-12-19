//! A translation of the client's messages: a CSV with a header row and, per message, its
//! `Index`, `Key`, `MsgJp`, `MsgEn`, `GmdPath`, `ArcPath`, `ArcName` and `ReadIndex`.
//!
//! A message is found by its file and its index in the file's messages (`ReadIndex`). The file
//! is the archive's path without `.arc` and the message file's path inside it, which is the
//! message file's path in a client folder whose archives are unpacked beside them
//! (`\quest\q00000001.arc` and `ui\00_message\quest_info\q00000001_00.gmd` are
//! `quest/q00000001/ui/00_message/quest_info/q00000001_00.gmd`), compared without case.

use rustc_hash::FxHashMap;
use std::borrow::Cow;

/// Why a translation did not read.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum TranslationError {
    #[error("the translation's CSV, row {row}: {why}")]
    Csv { row: u64, why: String },
    #[error("the translation's CSV has no column `{0}`")]
    Column(&'static str),
}

/// One message's text in the translation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Translated {
    pub japanese: String,
    pub english: String,
}

/// The translation's messages, by message file and index.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Translation {
    messages: FxHashMap<String, FxHashMap<u32, Translated>>,
    count: usize,
}

/// The columns a translation needs.
const COLUMNS: [&str; 5] = ["MsgJp", "MsgEn", "GmdPath", "ArcPath", "ReadIndex"];

impl Translation {
    /// The translation a CSV's bytes hold; a row whose index is not a number is passed over.
    pub fn read(bytes: &[u8]) -> Result<Self, TranslationError> {
        let mut reader = csv::ReaderBuilder::new().flexible(true).from_reader(bytes);
        let failed = |error: &csv::Error| TranslationError::Csv {
            row: error.position().map_or(0, csv::Position::line),
            why: error.to_string(),
        };
        let headers = reader.headers().map_err(|error| failed(&error))?.clone();
        let mut at = [0; COLUMNS.len()];
        for (slot, column) in at.iter_mut().zip(COLUMNS) {
            *slot = headers
                .iter()
                .position(|header| header == column)
                .ok_or(TranslationError::Column(column))?;
        }
        let [japanese, english, gmd, arc, index] = at;
        let mut messages: FxHashMap<String, FxHashMap<u32, Translated>> = FxHashMap::default();
        let mut count = 0usize;
        let mut scratch = String::with_capacity(128);
        for record in reader.records() {
            let record = record.map_err(|error| failed(&error))?;
            let field = |column: usize| record.get(column).unwrap_or_default();
            let Ok(message) = field(index).parse::<u32>() else {
                continue;
            };
            write_file_path(field(arc), field(gmd), &mut scratch);
            let file_map = if let Some(existing) = messages.get_mut(scratch.as_str()) {
                existing
            } else {
                messages.entry(scratch.clone()).or_default()
            };
            file_map.entry(message).or_insert_with(|| {
                count += 1;
                Translated {
                    japanese: field(japanese).to_owned(),
                    english: field(english).to_owned(),
                }
            });
        }
        Ok(Self { messages, count })
    }

    /// Message `index` of the message file at `path` in the client folder.
    pub fn text(&self, path: &str, index: u32) -> Option<&Translated> {
        let key = normal_cow(path);
        self.messages
            .get(key.as_ref())
            .and_then(|file| file.get(&index))
    }

    /// How many messages it holds.
    pub fn len(&self) -> usize {
        self.count
    }

    /// Whether it holds no message.
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}

/// Writes the normalized message file path into `out` without extra intermediate allocations.
fn write_file_path(arc: &str, gmd: &str, out: &mut String) {
    out.clear();
    let arc = arc.trim_start_matches(['\\', '/']);
    let arc = arc
        .strip_suffix(".arc")
        .or_else(|| arc.strip_suffix(".ARC"))
        .unwrap_or(arc);
    out.reserve(arc.len() + 1 + gmd.len());
    for byte in arc.bytes() {
        let ch = if byte == b'\\' {
            b'/'
        } else {
            byte.to_ascii_lowercase()
        };
        out.push(ch as char);
    }
    out.push('/');
    for byte in gmd.bytes() {
        let ch = if byte == b'\\' {
            b'/'
        } else {
            byte.to_ascii_lowercase()
        };
        out.push(ch as char);
    }
}

/// A path with forward slashes, in lower case, borrowing when already normalized.
fn normal_cow(path: &str) -> Cow<'_, str> {
    if !path
        .bytes()
        .any(|byte| byte == b'\\' || byte.is_ascii_uppercase())
    {
        return Cow::Borrowed(path);
    }
    Cow::Owned(path.replace('\\', "/").to_ascii_lowercase())
}
