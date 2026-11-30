//! The archive's records as binrw types: `rArchive::ARCHIVE_HDR`, `rArchive::RESOURCE_INFO` and
//! its packed size word. The layouts are DWARF facts of the season 2 PS4 ELF's `rArchive`,
//! read in `rArchive::load`'s order, as ddon-data-s2's `docs/reference/formats/archive.md`
//! records them; all values are little-endian.

use binrw::binrw;

/// `rArchive::DATA_VERSION`: the only version `rArchive::load` accepts.
pub const DATA_VERSION: u16 = 7;

/// The size of [`ArcHeader`] in the file.
pub const HEADER_SIZE: usize = 8;

/// The size of one [`ResourceInfo`] in the file.
pub const RESOURCE_INFO_SIZE: usize = 0x50;

/// The bytes of [`ResourceInfo::path`]: `char[64]`.
pub const PATH_SIZE: usize = 64;

/// What an archive holds, from its magic.
#[binrw]
#[brw(little)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArcKind {
    /// `ARC\0`: entry records, then the entries' data.
    #[brw(magic = b"ARC\0")]
    Plain,
    /// `ARCC`: the same, the records and the data Blowfish-enciphered.
    #[brw(magic = b"ARCC")]
    Ciphered,
    /// `ARCS`: resource ids of resources loaded elsewhere.
    #[brw(magic = b"ARCS")]
    Ids,
}

impl ArcKind {
    /// Every kind, in a fixed order.
    pub const ALL: [Self; 3] = [Self::Plain, Self::Ciphered, Self::Ids];

    /// The magic's text, as reports name the kind.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Plain => "ARC",
            Self::Ciphered => "ARCC",
            Self::Ids => "ARCS",
        }
    }
}

/// `rArchive::ARCHIVE_HDR`, 8 bytes: the magic, the version and the record count.
#[binrw]
#[brw(little)]
#[br(assert(version == DATA_VERSION, "ARCHIVE_HDR.version {} is not {}", version, DATA_VERSION))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArcHeader {
    /// The magic.
    pub kind: ArcKind,
    /// [`DATA_VERSION`] in every file `rArchive::load` accepts.
    pub version: u16,
    /// The number of entry records, or of ids in an ARCS file.
    pub resource_num: u16,
}

pub use packed::PackedSize;

mod packed {
    #![expect(
        clippy::expect_used,
        reason = "modular-bitfield's generated accessors expect conversions its widths make infallible"
    )]
    use modular_bitfield::prelude::*;

    /// `RESOURCE_INFO`'s word at 0x48: `orgsize:29`, then `quality:3`.
    #[bitfield(bits = 32)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct PackedSize {
        /// The entry's size after decompression, bits 0-28.
        pub orgsize: B29,
        /// A quality added to the archive's own, bits 29-31.
        pub quality: B3,
    }
}

/// `rArchive::RESOURCE_INFO`, 0x50 bytes: one entry's record.
#[binrw]
#[brw(little)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceInfo {
    /// The resource path without its extension, NUL-terminated; the bytes after the NUL are
    /// kept as the file has them.
    pub path: [u8; PATH_SIZE],
    /// The entry class's DTI id.
    pub type_id: u32,
    /// The stored (compressed, and in ARCC enciphered) size.
    pub datasize: u32,
    /// `orgsize` and `quality`.
    #[br(map = PackedSize::from_bytes)]
    #[bw(map = |size: &PackedSize| size.into_bytes())]
    pub size: PackedSize,
    /// Where the stored data starts, from the start of the file; zero is a valid offset.
    pub offset: u32,
}

impl ResourceInfo {
    /// The path up to its first NUL, each byte a character (the client's paths are ASCII).
    pub fn path_text(&self) -> String {
        let end = self
            .path
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(PATH_SIZE);
        self.path[..end].iter().copied().map(char::from).collect()
    }
}
