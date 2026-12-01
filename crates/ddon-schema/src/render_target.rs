//! rRenderTargetTexture (`.rtex`): a render target's description, rTexture's 16-byte `HEADER`
//! and nothing more.
//!
//! `rRenderTargetTexture::load` reads 16 bytes as `rTexture::HEADER` (`rTexture.h`; its bit
//! fields are [`crate::texture::Header`]'s), takes the magic `RTX\0` and the version 0x9e, and
//! creates the target from the header's type, size, levels and format;
//! `rRenderTargetTexture::save` writes the same 16 bytes. The header has no pointer, so the two
//! layouts are the same bytes.

use crate::core::{FieldTable, Ps4Route, Rest, resource};
use crate::texture::Header;
use serde::{Deserialize, Serialize};

/// `HEADER::magic`, `RTX\0`.
pub const MAGIC: u32 = 0x0058_5452;
/// The version the season 2 build loads.
pub const VERSION: u16 = 0x9e;

/// A render target file: `HEADER::magic`, then the version that selects its layout.
#[resource(
    class = "rRenderTargetTexture",
    ext = "rtex",
    magic = 0x0058_5452_u32,
    ps4 = Ps4Route::Same,
    season2 = V9e
)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, FieldTable)]
#[field_table(record = "HEADER", version_kind = "u32 : 16")]
pub enum RenderTarget {
    /// [`VERSION`]: the header's bit fields after the version.
    #[brw(magic = 0x9eu16)]
    V9e(Header),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u16, bytes: Rest },
}
