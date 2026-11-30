//! rMaterial (`.mrl`): a model's materials and the textures they sample, 14,122 loose files on
//! the PC client.
//!
//! `rMaterial::load` (`recompilation/src/XFramework/rMaterial.cpp:60`, its types in
//! `rMaterial.h` from DWARF) reads the whole file as one block, `mpHeader`, and turns its
//! offsets into pointers; `loadEnd` (line 137) builds each material from its `MATERIAL_INFO`,
//! its states and its animation list. The file is that block:
//!
//! 1. `HEADER`: `magic` (`MRL\0`), `version` (34), `material_num`, `texture_num`,
//!    `shader_version` (which must be the shader archive's: 0x4363cdf4 in every PC file) and
//!    the offsets of the texture and material tables; 0x1c bytes on the PC, whose 32-bit build
//!    has no `padding1` (every PC file's texture table is at 0x1c);
//! 2. `texture_num` `TEXTURE_INFO`s: `dti`, the `ptex` and `plut` pointers the load fills
//!    (zero in the file) and a union of `rpath[64]`, a texture's path, for a `dti` that is not
//!    zero and `LUT_INFO`, a lookup table's curve, for a `dti` of zero; 0x4c bytes on the PC;
//! 3. `material_num` `MATERIAL_INFO`s: `dti`, `name`, `state_bufsize`, the three state
//!    handles, two words of bit fields, `blend_factor`, `animation_bufsize` and the offsets of
//!    the material's states and animation list; 0x3c bytes on the PC;
//! 4. the data the materials' offsets point into: each material's state block (`state_num`
//!    `nDraw::Material::STATE`s and its constant buffers) and animation list.
//!
//! The tables follow one another in every PC file (the writer computes their offsets). The
//! data after them is kept as bytes, each material's offsets into it as the file holds them:
//! its records hold pointers (`STATE`'s `nDraw::SHADER_STATE`, 0xc bytes on the PC and 0x18
//! on the PS4; the animation lists' `nDraw::Animation` records) that a crossing would widen,
//! and this reader does not decode them yet. So this class reads and writes the PC layout
//! only, and refuses the PS4 one.
//! In a path the bytes after its NUL are the tool's fill (`0xcd` in most files) and are kept.

use crate::stream::{Reader, Writer, bits, narrow, pack};
use crate::{Error, FieldRow, Layout, Text, expect, wide};
use serde::{Deserialize, Serialize};

/// `magic`, `MRL\0`.
pub const MAGIC: u32 = 0x004c_524d;
/// `rMaterial::DATA_VERSION`.
pub const VERSION: u32 = 34;
const HEADER: usize = 0x1c;
const TEXTURE_INFO: usize = 0x4c;
const MATERIAL_INFO: usize = 0x3c;
/// `rpath`'s and `LUT_INFO`'s size.
const PATH: usize = 64;

/// The PS4 layout's refusal.
pub const PS4_REFUSED: Error = Error::Invalid {
    what: "rMaterial's PS4 layout",
    why: "its state blocks and animation lists hold pointers kept as bytes",
};

/// A material file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Material {
    /// `shader_version`.
    pub shader_version: u32,
    pub textures: Vec<TextureInfo>,
    pub materials: Vec<MaterialInfo>,
    /// The state blocks and animation lists the materials point into, from the end of the
    /// material table to the end of the file.
    #[serde(with = "crate::bytes")]
    pub data: Vec<u8>,
}

/// `rMaterial::TEXTURE_INFO`: a texture by its class and path, or a lookup table.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextureInfo {
    /// A `dti` that is not zero: the texture's class and `rpath`.
    Path {
        dti: u32,
        /// `rpath` to its NUL.
        path: Text,
        /// The bytes of `rpath` after the NUL, as the file holds them.
        #[serde(with = "crate::bytes")]
        fill: Vec<u8>,
    },
    /// A `dti` of zero: `lutinfo`.
    Lut(LutInfo),
}

/// `rMaterial::LUT_INFO`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LutInfo {
    pub kind: u32,
    pub format: u32,
    pub width: u32,
    pub height: u32,
    #[serde(with = "crate::float")]
    pub min_value: f32,
    #[serde(with = "crate::float")]
    pub max_value: f32,
    #[serde(with = "crate::float")]
    pub param1: f32,
    #[serde(with = "crate::float")]
    pub param2: f32,
    pub hermite_x: [u16; 8],
    pub hermite_y: [u16; 8],
}

/// `rMaterial::MATERIAL_INFO`, its bit fields apart.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the one-bit fields of MATERIAL_INFO, as DWARF declares them"
)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaterialInfo {
    /// The material's class, by DTI id.
    pub dti: u32,
    /// The hash of its name.
    pub name: u32,
    pub state_bufsize: u32,
    pub bsstate: u32,
    pub dsstate: u32,
    pub rsstate: u32,
    /// 12 bits.
    pub state_num: u16,
    pub reserved1: bool,
    pub id: u16,
    pub fog: bool,
    pub tangent: bool,
    pub half_lambert: bool,
    pub stencil_ref: u8,
    pub alphatest_ref: u8,
    /// 4 bits.
    pub polygon_offset: u8,
    pub alphatest: bool,
    /// 3 bits.
    pub alphatest_func: u8,
    /// 5 bits.
    pub draw_pass: u8,
    /// 2 bits.
    pub layer_id: u8,
    pub deferred_lighting: bool,
    #[serde(with = "crate::float::array")]
    pub blend_factor: [f32; 4],
    pub animation_bufsize: u32,
    /// `states`: the state block's offset in [`Material::data`], `None` for a null pointer.
    pub states: Option<u32>,
    /// `animation_list`: the animation list's offset in [`Material::data`], `None` for none.
    pub animation_list: Option<u32>,
}

/// The data's start: the end of the material table.
fn data_start(textures: usize, materials: usize) -> Result<usize, Error> {
    textures
        .checked_mul(TEXTURE_INFO)
        .zip(materials.checked_mul(MATERIAL_INFO))
        .and_then(|(t, m)| (HEADER + t).checked_add(m))
        .ok_or(Error::Overflow {
            what: "the material table",
        })
}

impl Material {
    /// Reads a `.mrl` file in the PC layout; the PS4 one is refused ([`PS4_REFUSED`]).
    pub fn read(bytes: &[u8], layout: Layout) -> Result<Self, Error> {
        if layout == Layout::Ps4 {
            return Err(PS4_REFUSED);
        }
        let mut reader = Reader::new(bytes);
        let magic = reader.u32("magic")?;
        expect("magic", 0, magic.into(), MAGIC.into())?;
        let version = reader.u32("version")?;
        expect("version", 4, version.into(), VERSION.into())?;
        let material_num = to_usize(reader.u32("material_num")?);
        let texture_num = to_usize(reader.u32("texture_num")?);
        let shader_version = reader.u32("shader_version")?;
        let textures_at = reader.u32("textures")?;
        expect("textures", 0x14, textures_at.into(), wide(HEADER))?;
        let materials_at = reader.u32("materials")?;
        let expected = HEADER + texture_num.saturating_mul(TEXTURE_INFO);
        expect("materials", 0x18, materials_at.into(), wide(expected))?;
        let start = data_start(texture_num, material_num)?;
        if start > bytes.len() {
            return Err(Error::Truncated {
                what: "the material table",
                at: expected,
            });
        }
        let mut textures = Vec::new();
        for _ in 0..texture_num {
            textures.push(read_texture(&mut reader)?);
        }
        let mut materials = Vec::new();
        for _ in 0..material_num {
            materials.push(read_material(&mut reader, start, bytes.len())?);
        }
        let data = reader.take(reader.remaining(), "the data")?.to_vec();
        Ok(Self {
            shader_version,
            textures,
            materials,
            data,
        })
    }

    /// Writes the file in the PC layout; the PS4 one is refused ([`PS4_REFUSED`]).
    pub fn write(&self, layout: Layout) -> Result<Vec<u8>, Error> {
        if layout == Layout::Ps4 {
            return Err(PS4_REFUSED);
        }
        let start = data_start(self.textures.len(), self.materials.len())?;
        let mut writer = Writer::default();
        writer.u32(MAGIC);
        writer.u32(VERSION);
        writer.u32(Writer::len32(self.materials.len(), "material_num")?);
        writer.u32(Writer::len32(self.textures.len(), "texture_num")?);
        writer.u32(self.shader_version);
        writer.u32(Writer::len32(HEADER, "textures")?);
        let materials_at = HEADER + self.textures.len() * TEXTURE_INFO;
        writer.u32(Writer::len32(materials_at, "materials")?);
        for texture in &self.textures {
            write_texture(&mut writer, texture)?;
        }
        let end = start + self.data.len();
        for material in &self.materials {
            write_material(&mut writer, material, start, end)?;
        }
        writer.bytes.extend_from_slice(&self.data);
        Ok(writer.bytes)
    }

    /// The field table of the PC layout's `HEADER`, `TEXTURE_INFO`, `LUT_INFO` and
    /// `MATERIAL_INFO`, each field's PS4 offset from DWARF beside it.
    pub fn field_table(_layout: Layout) -> Vec<FieldRow> {
        FIELDS
            .iter()
            .map(|&(record, name, kind, offset, width, member)| FieldRow {
                record,
                name,
                kind,
                offset: Some(offset),
                width: Some(width),
                member_offset: Some(member),
            })
            .collect()
    }
}

/// The PC layout's fields: record, name, type, offset, width and DWARF's member offset.
const FIELDS: [(&str, &str, &str, usize, usize, usize); 33] = [
    ("HEADER", "magic", "u32", 0, 4, 0),
    ("HEADER", "version", "u32", 4, 4, 4),
    ("HEADER", "material_num", "u32", 8, 4, 8),
    ("HEADER", "texture_num", "u32", 0xc, 4, 0xc),
    ("HEADER", "shader_version", "u32", 0x10, 4, 0x10),
    ("HEADER", "textures", "u32", 0x14, 4, 0x18),
    ("HEADER", "materials", "u32", 0x18, 4, 0x20),
    ("TEXTURE_INFO", "dti", "u32", 0, 4, 0),
    ("TEXTURE_INFO", "ptex", "u32", 4, 4, 8),
    ("TEXTURE_INFO", "plut", "u32", 8, 4, 0x10),
    ("TEXTURE_INFO", "rpath", "char[64]", 0xc, PATH, 0x18),
    ("LUT_INFO", "type", "u32", 0, 4, 0),
    ("LUT_INFO", "format", "u32", 4, 4, 4),
    ("LUT_INFO", "width", "u32", 8, 4, 8),
    ("LUT_INFO", "height", "u32", 0xc, 4, 0xc),
    ("LUT_INFO", "min_value", "f32", 0x10, 4, 0x10),
    ("LUT_INFO", "max_value", "f32", 0x14, 4, 0x14),
    ("LUT_INFO", "param1", "f32", 0x18, 4, 0x18),
    ("LUT_INFO", "param2", "f32", 0x1c, 4, 0x1c),
    ("LUT_INFO", "hermite_x", "u16[8]", 0x20, 0x10, 0x20),
    ("LUT_INFO", "hermite_y", "u16[8]", 0x30, 0x10, 0x30),
    ("MATERIAL_INFO", "dti", "u32", 0, 4, 0),
    ("MATERIAL_INFO", "name", "u32", 4, 4, 8),
    ("MATERIAL_INFO", "state_bufsize", "u32", 8, 4, 0xc),
    ("MATERIAL_INFO", "bsstate", "SO_HANDLE", 0xc, 4, 0x10),
    ("MATERIAL_INFO", "dsstate", "SO_HANDLE", 0x10, 4, 0x14),
    ("MATERIAL_INFO", "rsstate", "SO_HANDLE", 0x14, 4, 0x18),
    ("MATERIAL_INFO", "state_num:…:half_lambert", "u32", 0x18, 4, 0x1c),
    ("MATERIAL_INFO", "stencil_ref:…:deferred_lighting", "u32", 0x1c, 4, 0x20),
    ("MATERIAL_INFO", "blend_factor", "MtFloat4", 0x20, 0x10, 0x24),
    ("MATERIAL_INFO", "animation_bufsize", "u32", 0x30, 4, 0x34),
    ("MATERIAL_INFO", "states", "u32", 0x34, 4, 0x38),
    ("MATERIAL_INFO", "animation_list", "u32", 0x38, 4, 0x40),
];

fn to_usize(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

fn read_texture(reader: &mut Reader<'_>) -> Result<TextureInfo, Error> {
    let dti = reader.u32("TEXTURE_INFO::dti")?;
    reader.zeros(8, "TEXTURE_INFO's pointers")?;
    if dti != 0 {
        let rpath = reader.take(PATH, "TEXTURE_INFO::rpath")?;
        let length = rpath.iter().position(|byte| *byte == 0).ok_or(Error::Invalid {
            what: "TEXTURE_INFO::rpath",
            why: "it has no NUL in its 64 bytes",
        })?;
        return Ok(TextureInfo::Path {
            dti,
            path: Text::from(&rpath[..length]),
            fill: rpath[length + 1..].to_vec(),
        });
    }
    let mut lut = LutInfo {
        kind: reader.u32("LUT_INFO::type")?,
        format: reader.u32("LUT_INFO::format")?,
        width: reader.u32("LUT_INFO::width")?,
        height: reader.u32("LUT_INFO::height")?,
        min_value: reader.f32("LUT_INFO::min_value")?,
        max_value: reader.f32("LUT_INFO::max_value")?,
        param1: reader.f32("LUT_INFO::param1")?,
        param2: reader.f32("LUT_INFO::param2")?,
        hermite_x: [0; 8],
        hermite_y: [0; 8],
    };
    for value in lut.hermite_x.iter_mut().chain(lut.hermite_y.iter_mut()) {
        *value = reader.u16("LUT_INFO::hermite")?;
    }
    Ok(TextureInfo::Lut(lut))
}

fn write_texture(writer: &mut Writer, texture: &TextureInfo) -> Result<(), Error> {
    match texture {
        TextureInfo::Path { dti, path, fill } => {
            if *dti == 0 {
                return Err(Error::Invalid {
                    what: "TEXTURE_INFO::dti",
                    why: "a path's dti of 0 reads back as a lookup table",
                });
            }
            if path.as_bytes().len() + 1 + fill.len() != PATH {
                return Err(Error::Invalid {
                    what: "TEXTURE_INFO::rpath",
                    why: "the path, its NUL and the fill are not 64 bytes",
                });
            }
            writer.u32(*dti);
            writer.zeros(8);
            writer.cstring(path.as_bytes(), "TEXTURE_INFO::rpath")?;
            writer.bytes.extend_from_slice(fill);
        }
        TextureInfo::Lut(lut) => {
            writer.u32(0);
            writer.zeros(8);
            for word in [lut.kind, lut.format, lut.width, lut.height] {
                writer.u32(word);
            }
            writer.f32s(&[lut.min_value, lut.max_value, lut.param1, lut.param2]);
            for value in lut.hermite_x.iter().chain(&lut.hermite_y) {
                writer.u16(*value);
            }
        }
    }
    Ok(())
}

/// An offset into the data, `None` for 0; one before the data or past the file is refused.
fn offset(value: u32, start: usize, end: usize, what: &'static str) -> Result<Option<u32>, Error> {
    if value == 0 {
        return Ok(None);
    }
    let at = to_usize(value);
    if at < start || at > end {
        return Err(Error::Invalid {
            what,
            why: "it does not point into the data after the material table",
        });
    }
    Ok(Some(Writer::len32(at - start, what)?))
}

fn read_material(reader: &mut Reader<'_>, start: usize, end: usize) -> Result<MaterialInfo, Error> {
    let dti = reader.u32("MATERIAL_INFO::dti")?;
    let name = reader.u32("MATERIAL_INFO::name")?;
    let state_bufsize = reader.u32("state_bufsize")?;
    let bsstate = reader.u32("bsstate")?;
    let dsstate = reader.u32("dsstate")?;
    let rsstate = reader.u32("rsstate")?;
    let first = reader.u32("state_num")?;
    let second = reader.u32("stencil_ref")?;
    let blend_factor = reader.f32s("blend_factor")?;
    let animation_bufsize = reader.u32("animation_bufsize")?;
    let states = offset(reader.u32("states")?, start, end, "states")?;
    let animation_list = offset(reader.u32("animation_list")?, start, end, "animation_list")?;
    Ok(MaterialInfo {
        dti,
        name,
        state_bufsize,
        bsstate,
        dsstate,
        rsstate,
        state_num: narrow(bits(first, 0, 12)),
        reserved1: bits(first, 12, 1) == 1,
        id: narrow(bits(first, 13, 16)),
        fog: bits(first, 29, 1) == 1,
        tangent: bits(first, 30, 1) == 1,
        half_lambert: bits(first, 31, 1) == 1,
        stencil_ref: narrow(bits(second, 0, 8)),
        alphatest_ref: narrow(bits(second, 8, 8)),
        polygon_offset: narrow(bits(second, 16, 4)),
        alphatest: bits(second, 20, 1) == 1,
        alphatest_func: narrow(bits(second, 21, 3)),
        draw_pass: narrow(bits(second, 24, 5)),
        layer_id: narrow(bits(second, 29, 2)),
        deferred_lighting: bits(second, 31, 1) == 1,
        blend_factor,
        animation_bufsize,
        states,
        animation_list,
    })
}

fn write_material(
    writer: &mut Writer,
    m: &MaterialInfo,
    start: usize,
    end: usize,
) -> Result<(), Error> {
    for word in [
        m.dti,
        m.name,
        m.state_bufsize,
        m.bsstate,
        m.dsstate,
        m.rsstate,
    ] {
        writer.u32(word);
    }
    writer.u32(
        pack(m.state_num.into(), 0, 12, "state_num")?
            | u32::from(m.reserved1) << 12
            | u32::from(m.id) << 13
            | u32::from(m.fog) << 29
            | u32::from(m.tangent) << 30
            | u32::from(m.half_lambert) << 31,
    );
    writer.u32(
        u32::from(m.stencil_ref)
            | u32::from(m.alphatest_ref) << 8
            | pack(m.polygon_offset.into(), 16, 4, "polygon_offset")?
            | u32::from(m.alphatest) << 20
            | pack(m.alphatest_func.into(), 21, 3, "alphatest_func")?
            | pack(m.draw_pass.into(), 24, 5, "draw_pass")?
            | pack(m.layer_id.into(), 29, 2, "layer_id")?
            | u32::from(m.deferred_lighting) << 31,
    );
    writer.f32s(&m.blend_factor);
    writer.u32(m.animation_bufsize);
    for (relative, what) in [(m.states, "states"), (m.animation_list, "animation_list")] {
        let absolute = match relative {
            None => 0,
            Some(relative) => {
                let at = start.saturating_add(to_usize(relative));
                if at > end {
                    return Err(Error::Invalid {
                        what,
                        why: "it points past the data",
                    });
                }
                Writer::len32(at, what)?
            }
        };
        writer.u32(absolute);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
