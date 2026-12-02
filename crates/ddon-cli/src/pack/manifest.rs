//! An archive's manifest (`<archive>.arc.json`): what its folder's files do not hold. It names
//! the magic and the header's version, and lists an ARC or ARCC archive's entries in record
//! order (each one's path, type id and quality, its offset where the archive is not laid out
//! afresh, and the stored stream it keeps while its file is unchanged) or an ARCS file's ids.

use crate::modding::sha256;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ddon_client::container::{Ciphering, DATA_VERSION, Entry, IdList, ResourceArchive};
use serde::{Deserialize, Serialize};

/// An archive's table of contents, as `extract` writes it and `pack` reads it.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Manifest {
    /// The archive's magic.
    pub(super) kind: ManifestKind,
    /// The header's version; without it, [`DATA_VERSION`].
    #[serde(default = "data_version")]
    pub(super) version: u16,
    /// An ARC or ARCC archive's entries, in record order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) entries: Option<Vec<ManifestEntry>>,
    /// An ARCS file's ids, in the file's order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) ids: Option<Vec<HexId>>,
}

/// An archive's magic, spelled as the file has it.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(super) enum ManifestKind {
    /// `ARC\0`: plain.
    #[serde(rename = "ARC")]
    Plain,
    /// `ARCC`: Blowfish-enciphered.
    #[serde(rename = "ARCC")]
    Ciphered,
    /// `ARCS`: resource ids.
    #[serde(rename = "ARCS")]
    Ids,
}

/// One entry's record but its sizes, which the content gives.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ManifestEntry {
    /// The resource path without its extension, `\`-separated.
    pub(super) path: String,
    /// The entry class's DTI id; without it, the one the entry file's extension names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) type_id: Option<u32>,
    /// The quality bits, 0-7.
    pub(super) quality: u8,
    /// Where the entry's stored bytes start in the file. Every entry has one or none does;
    /// without them the archive is laid out afresh.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) offset: Option<u32>,
    /// The stored stream of an entry whose content, compressed afresh, gives other bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) stream: Option<KeptStream>,
}

/// An entry's stored bytes, kept for the content whose SHA-256 they name: an entry whose file
/// has that hash is written with them, any other content is compressed afresh.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct KeptStream {
    /// The SHA-256 of the entry's content, in lowercase hex.
    pub(super) sha256: String,
    /// The stored bytes, deciphered (the zlib stream and its padding), in standard base64.
    pub(super) zlib: String,
}

/// An ARCS id as 16 lowercase hex digits, which every JSON reader keeps exact.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub(super) struct HexId(pub(super) u64);

impl TryFrom<String> for HexId {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let digits = text.len() == 16 && text.bytes().all(|byte| byte.is_ascii_hexdigit());
        u64::from_str_radix(&text, 16)
            .ok()
            .filter(|_| digits)
            .map(Self)
            .ok_or_else(|| format!("the id `{text}` is not 16 hex digits"))
    }
}

impl From<HexId> for String {
    fn from(id: HexId) -> Self {
        format!("{:016x}", id.0)
    }
}

fn data_version() -> u16 {
    DATA_VERSION
}

impl Manifest {
    /// The manifest of `archive`, with the stream each entry keeps (`kept`, in record order).
    pub(crate) fn of(archive: &ResourceArchive, kept: Vec<Option<KeptStream>>) -> Self {
        let offsets = !archive.has_fresh_layout();
        let entries = archive
            .entries
            .iter()
            .zip(kept.into_iter().chain(std::iter::repeat_with(|| None)))
            .map(|(entry, stream)| ManifestEntry {
                path: entry.info().path_text(),
                type_id: Some(entry.info().type_id),
                quality: entry.info().size.quality(),
                offset: offsets.then_some(entry.info().offset),
                stream,
            })
            .collect();
        Self {
            kind: match archive.ciphering {
                Ciphering::Plain => ManifestKind::Plain,
                Ciphering::Blowfish => ManifestKind::Ciphered,
            },
            version: archive.version,
            entries: Some(entries),
            ids: None,
        }
    }

    /// The manifest of the ARCS file `list`.
    pub(crate) fn of_ids(list: &IdList) -> Self {
        Self {
            kind: ManifestKind::Ids,
            version: list.version,
            entries: None,
            ids: Some(list.ids.iter().copied().map(HexId).collect()),
        }
    }

    /// The manifest as JSON text.
    pub(crate) fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self).map(|text| text + "\n")
    }

    /// The manifest in `text`, or why it does not parse, naming the field.
    pub(super) fn parse(text: &[u8]) -> Result<Self, String> {
        let mut reader = serde_json::Deserializer::from_slice(text);
        serde_path_to_error::deserialize(&mut reader).map_err(|error| error.to_string())
    }
}

impl KeptStream {
    /// The stream `entry` keeps for its `content`: none when the content, compressed afresh,
    /// gives the entry's stored bytes back.
    pub(crate) fn of(entry: &Entry, content: &[u8]) -> Option<Self> {
        (!entry.recompresses_to_stored(content)).then(|| Self {
            sha256: sha256(content),
            zlib: STANDARD.encode(entry.stored()),
        })
    }

    /// The stored bytes, when `content` is the content they were kept for.
    pub(super) fn stored_for(&self, content: &[u8]) -> Result<Option<Vec<u8>>, String> {
        if sha256(content) != self.sha256 {
            return Ok(None);
        }
        STANDARD
            .decode(&self.zlib)
            .map(Some)
            .map_err(|error| format!("the kept stream is not base64: {error}"))
    }
}
