//! rRenderTargetTexture (`.rtex`): a render target's description, 1,773 loose files on the PC
//! client, each rTexture's 16-byte `HEADER` and nothing more.
//!
//! `rRenderTargetTexture::load` (`recompilation/src/XFramework/rRenderTargetTexture.cpp:26`)
//! reads 16 bytes as `rTexture::HEADER` (DWARF, `rTexture.h`; its bit fields are
//! [`crate::texture::BITS`]) and refuses a magic other than `RTX\0`, a version other than 0x9e
//! or a header without `render_target`; it then creates the target from the header's type,
//! size, levels and format. `rRenderTargetTexture::save` (line 62) writes the same 16 bytes.
//! A byte after them is refused here. The header has no pointer, so the two layouts are the
//! same bytes.

use crate::core::{Ctx, FieldTable, Parsed, Ps4Route, Resource, version16};
use crate::stream::{Reader, Writer};
use crate::texture::Header;
use crate::{Error, FieldRow, Layout, expect};
use serde::{Deserialize, Serialize};

/// `HEADER::magic`, `RTX\0`.
pub const MAGIC: u32 = 0x0058_5452;
/// The version the load takes.
pub const VERSION: u16 = 0x9e;

/// A render target: its header.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenderTarget {
    pub header: Header,
}

impl RenderTarget {
    /// Reads a `.rtex` file; both layouts are the same bytes.
    fn read_file(bytes: &[u8], _layout: Layout) -> Result<Self, Error> {
        let mut reader = Reader::new(bytes);
        let magic = reader.u32("the magic")?;
        expect("the magic", 0, magic.into(), MAGIC.into())?;
        let words = [
            reader.u32("the header")?,
            reader.u32("the header")?,
            reader.u32("the header")?,
        ];
        reader.finish()?;
        let target = Self {
            header: Header::from_words(words),
        };
        target.check()?;
        Ok(target)
    }

    fn check(&self) -> Result<(), Error> {
        let version = self.header.version;
        expect("the version", 4, version.into(), VERSION.into())?;
        if self.header.render_target {
            Ok(())
        } else {
            Err(Error::Invalid {
                what: "render_target",
                why: "the load refuses a header without it",
            })
        }
    }

    /// Writes the file; both layouts are the same bytes.
    fn write_file(&self, _layout: Layout) -> Result<Vec<u8>, Error> {
        self.check()?;
        let mut writer = Writer::default();
        writer.u32(MAGIC);
        for word in self.header.words()? {
            writer.u32(word);
        }
        Ok(writer.bytes)
    }

    /// The field table: rTexture's header.
    fn fields(layout: Layout) -> Vec<FieldRow> {
        let rows = crate::texture::Texture::field_table(layout);
        rows.into_iter()
            .filter(|row| row.record == "HEADER")
            .collect()
    }
}

impl Resource for RenderTarget {
    const CLASS: &'static str = "rRenderTargetTexture";
    const EXTENSION: &'static str = "rtex";
    const PS4: Ps4Route = Ps4Route::Same;
    const SEASON2_VERSION: Option<u32> = Some(version16(VERSION));

    fn parse(bytes: &[u8], ctx: Ctx) -> Result<Parsed<Self>, Error> {
        Ok(Parsed::whole(Self::read_file(bytes, ctx.layout)?, bytes))
    }

    fn emit(&self, ctx: Ctx) -> Result<Vec<u8>, Error> {
        self.write_file(ctx.layout)
    }
}

impl FieldTable for RenderTarget {
    fn field_table(layout: Layout) -> Vec<FieldRow> {
        Self::fields(layout)
    }
}

#[cfg(test)]
mod tests {
    use super::{MAGIC, RenderTarget, VERSION};
    use crate::core::{FieldTable, Resource};
    use crate::texture::Header;
    use crate::{Error, Layout};
    use rstest::rstest;

    fn target(width: u16, auto_resize: bool) -> RenderTarget {
        RenderTarget {
            header: Header {
                version: VERSION,
                attr: 0,
                prebias: 0,
                kind: 2,
                level_count: 1,
                width,
                height: 512,
                array_count: 1,
                format: 7,
                depth: 1,
                auto_resize,
                render_target: true,
                use_vtf: false,
            },
        }
    }

    #[rstest]
    #[case::a_fixed_size(target(1024, false))]
    #[case::a_ratio_of_the_screen(target(4096, true))]
    fn a_target_round_trips_in_both_layouts(#[case] target: RenderTarget) {
        let pc = target.write(Layout::Pc).expect("writes");
        assert_eq!(pc.len(), 16);
        assert_eq!(&pc[..4], &MAGIC.to_le_bytes());
        for layout in Layout::ALL {
            let read = RenderTarget::read(&pc, layout).expect("reads");
            assert_eq!(read, target, "{layout}");
            assert_eq!(read.write(layout), Ok(pc.clone()), "{layout}");
        }
        let json = serde_json::to_string(&target).expect("serializes");
        assert_eq!(
            serde_json::from_str::<RenderTarget>(&json).expect("and back"),
            target
        );
    }

    #[rstest]
    #[case::empty(|_: Vec<u8>| Vec::new(), Error::Truncated { what: "the magic", at: 0 })]
    #[case::a_texture(
        |mut bytes: Vec<u8>| { bytes[0] = b'T'; bytes[1] = b'E'; bytes },
        Error::Unexpected { what: "the magic", at: 0, found: 0x0058_4554, expected: MAGIC.into() }
    )]
    #[case::another_version(
        |mut bytes: Vec<u8>| { bytes[4] = 0x9d; bytes },
        Error::Unexpected { what: "the version", at: 4, found: 0x9d, expected: 0x9e }
    )]
    #[case::not_a_render_target(
        |mut bytes: Vec<u8>| { bytes[15] &= !0x40; bytes },
        Error::Invalid { what: "render_target", why: "the load refuses a header without it" }
    )]
    #[case::a_trailing_byte(
        |mut bytes: Vec<u8>| { bytes.push(0); bytes },
        Error::Trailing { at: 16, count: 1 }
    )]
    fn a_malformed_file_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
        let bytes = target(1024, false).write(Layout::Pc).expect("writes");
        assert_eq!(RenderTarget::read(&spoil(bytes), Layout::Pc), Err(expected));
    }

    #[test]
    fn a_model_past_a_bit_field_is_refused() {
        let mut target = target(1024, false);
        target.header.width = 8192;
        assert_eq!(
            target.write(Layout::Pc),
            Err(Error::Overflow { what: "width" })
        );
        assert_eq!(RenderTarget::field_table(Layout::Pc).len(), 14);
    }
}
