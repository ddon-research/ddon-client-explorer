//! The records of the resources a screen names, as the PC file holds them (`nGUI.h`): each
//! union of an offset and a pointer is the offset's `u32`, and each pointer the load fills in
//! is zero. A path's or name's offset is into the string pool. The member offsets are the PS4
//! build's.

use crate::core::model;
use crate::core::{Bits, FieldTable, Zeros, bit_field, pack_bits};
use binrw::binrw;

/// `nGUI::TEXTURE`: a texture the screen draws from, its path and name offsets in the string
/// pool, 0xffffffff for none. The PC record is 0x40 bytes like the PS4's: its last 12 are zero.
#[derive(FieldTable)]
#[field_table(record = "TEXTURE", layout = "pc")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Texture {
    #[field(member_offset = 0)]
    pub id: u32,
    #[field(bits = "rtype:2, resize:1, padding:29", member_offset = 4)]
    #[br(temp, assert(word >> 3 == 0, crate::Error::Invalid {
        what: "TEXTURE's bits after resize", why: "they are not zero"
    }))]
    #[bw(try_calc = pack_bits(&[
        Bits { name: "rtype", value: (*rtype).into(), width: 2 },
        Bits { name: "resize", value: (*resize).into(), width: 1 },
    ]))]
    word: u32,
    /// `rtype`, 2 bits: `RTYPE_TEXTURE` 0, `RTYPE_RENDERTARGET` 1.
    #[field(skip)]
    #[br(calc = bit_field(word, 0, 2))]
    #[bw(ignore)]
    pub rtype: u8,
    /// `resize`, 1 bit.
    #[field(skip)]
    #[br(calc = bit_field::<u8>(word, 2, 1) != 0)]
    #[bw(ignore)]
    pub resize: bool,
    /// `l`, 16 bits: the rectangle's left edge in the texture's pixels.
    #[field(member_offset = 8)]
    pub l: i16,
    /// `t`, 16 bits.
    #[field(member_offset = 8)]
    pub t: i16,
    /// `r`, 16 bits.
    #[field(member_offset = 0xc)]
    pub r: i16,
    /// `b`, 16 bits.
    #[field(member_offset = 0xc)]
    pub b: i16,
    #[field(kind = "f32[4]", member_offset = 0x10)]
    #[serde(with = "crate::float::array")]
    pub clamp: [f32; 4],
    /// `invSize`: one over the texture's width and height.
    #[field(name = "invSize", kind = "f32[2]", member_offset = 0x20)]
    #[serde(with = "crate::float::array")]
    pub inv_size: [f32; 2],
    #[field(name = "pTexture", kind = "u32", member_offset = 0x28)]
    #[br(temp)]
    #[bw(calc = Zeros)]
    texture: Zeros<4>,
    /// `pathOffset`.
    #[field(name = "pathOffset", member_offset = 0x30)]
    pub path_offset: u32,
    /// `nameOffset`.
    #[field(name = "nameOffset", member_offset = 0x38)]
    pub name_offset: u32,
    #[field(name = "padding", kind = "u8[12]")]
    #[br(temp)]
    #[bw(calc = Zeros)]
    padding: Zeros<12>,
}

/// `nGUI::FONT`, `nGUI::MESSAGE` and `nGUI::GUIRESOURCE`: an rGUIFont, rGUIMessage or rGUI
/// the screen loads, by id and path; the load fills in the pointer.
#[derive(FieldTable)]
#[field_table(record = "FONT", layout = "pc")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Linked {
    #[field(member_offset = 0)]
    pub id: u32,
    #[field(name = "pFont", kind = "u32", member_offset = 8)]
    #[br(temp)]
    #[bw(calc = Zeros)]
    resource: Zeros<4>,
    /// `pathOffset`, 0xffffffff for a path set at run time.
    #[field(name = "pathOffset", member_offset = 0x10)]
    pub path_offset: u32,
}

/// `nGUI::GENERALRESOURCE`: a resource of any class the screen loads, by id, class and path.
#[derive(FieldTable)]
#[field_table(record = "GENERALRESOURCE", layout = "pc")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneralResource {
    #[field(member_offset = 0)]
    pub id: u32,
    /// `dtiId`: the resource's class.
    #[field(name = "dtiId", member_offset = 4)]
    pub dti_id: u32,
    #[field(name = "pResource", kind = "u32", member_offset = 8)]
    #[br(temp)]
    #[bw(calc = Zeros)]
    resource: Zeros<4>,
    /// `pathOffset`.
    #[field(name = "pathOffset", member_offset = 0x10)]
    pub path_offset: u32,
}

/// `nGUI::CAMERA_SETTING`: a 3D screen's camera.
#[derive(FieldTable)]
#[field_table(record = "CAMERA_SETTING", layout = "pc")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CameraSetting {
    #[field(member_offset = 0)]
    pub id: u32,
    #[field(name = "nearPlane", member_offset = 4)]
    #[serde(with = "crate::float")]
    pub near_plane: f32,
    #[field(name = "farPlane", member_offset = 8)]
    #[serde(with = "crate::float")]
    pub far_plane: f32,
    #[field(name = "cameraPos", kind = "MtFloat3", member_offset = 0xc)]
    #[serde(with = "crate::float::array")]
    pub camera_pos: [f32; 3],
    #[field(name = "targetPos", kind = "MtFloat3", member_offset = 0x18)]
    #[serde(with = "crate::float::array")]
    pub target_pos: [f32; 3],
    #[field(name = "cameraUp", kind = "MtFloat3", member_offset = 0x24)]
    #[serde(with = "crate::float::array")]
    pub camera_up: [f32; 3],
    /// `nameOffset`.
    #[field(name = "nameOffset", member_offset = 0x30)]
    pub name_offset: u32,
}
