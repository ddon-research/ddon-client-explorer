//! The render states an effect file defines, read field by field: a blend state
//! (`nDraw::BLEND_DESC`, `nDrawBlendState.h`) and a depth and stencil state
//! (`nDraw::DEPTHSTENCIL_DESC`, `nDrawDepthStencilState.h`), and the object a state handle names.
//!
//! `BLEND_DESC` is 16 bytes. Its first word holds, from the lowest bit, `atc_enable:1`,
//! `blend_enable:8` (a bit per render target), `blend_src:8`, `blend_dest:8` and `blend_op:7`;
//! its second `blend_asrc:8`, `blend_adest:8` and `blend_aop:7`. Then `wmask[8]`, a byte per
//! render target: at byte 7 in the PS4 layout, where it fills the second word's top byte and
//! leaves byte 15 as padding, and at byte 8 in the PC layout, whose byte 7 is 0.
//! `nDraw::BlendState::BlendState` maps `blend_src` and `blend_dest` 0 to 12 to the factors of
//! [`BlendFactor`] and `blend_op` 0 to 4 to the operations of [`BlendOp`]; for `Min` and `Max` it
//! takes both factors as `One`. The alpha uses the colour's equation unless its fields are
//! neither (`One`, `Zero`, `Add`) nor the colour's.
//!
//! `DEPTHSTENCIL_DESC` is 8 bytes in both layouts. Its first word holds `depth_enable:1`,
//! `depth_wmask:1`, `depth_func:4`, `stencil_enable:1`, `stencil_rmask:8`, `stencil_wmask:8`,
//! `fface_op_fail:4` and `fface_op_dfail:4`; its second `fface_op_pass:4`, `fface_func:4`,
//! `bface_op_fail:4`, `bface_op_dfail:4`, `bface_op_pass:4` and `bface_func:4`. The functions
//! are `nDraw::COMPARISON_FUNC`s ([`ComparisonFunc`]).
//!
//! A state object is read field by field where it has no annotations and its fields hold every
//! bit of its bytes; otherwise it is kept as bytes.
//!
//! A state handle (`SO_HANDLE`) holds the object's id in its top 20 bits and its index in the
//! table in its low 12. An object's id is the low 20 bits of the jamcrc of its name, and
//! `sShader2::remapObjectHandle` finds the object a handle names by that id alone.

use super::{Effect, Object, ObjectBody, Rasterizer};
use crate::core::{Bits, JAMCRC, bit_field, model, pack_bits};
use crate::{Error, Layout};
use std::borrow::Cow;

/// A `BLEND_DESC`'s size in both layouts.
pub const BLEND_DESC_SIZE: usize = 16;
/// A `DEPTHSTENCIL_DESC`'s size in both layouts.
pub const DEPTHSTENCIL_DESC_SIZE: usize = 8;
/// The bits of a state handle below the object's id.
pub const HANDLE_ID_SHIFT: u32 = 12;
/// The bits of an object's id: the low bits of its name's jamcrc.
const ID_MASK: u32 = 0xf_ffff;

/// The refusal of a handle whose id is no object's.
pub const UNRESOLVED_HANDLE: Error = Error::Invalid {
    what: "a state handle",
    why: "no object of the effect file has its id",
};

/// `nDraw::PASS_TYPE`'s names, by value (`nDraw.h`).
pub const PASS_TYPES: [&str; 25] = [
    "PASS_SUBSCENE",
    "PASS_BEGIN",
    "PASS_BACKFACE_ZPASS",
    "PASS_ZPREPASS",
    "PASS_GBUFFER",
    "PASS_GBUFFER_OVERLAP",
    "PASS_LIGHT_MASK",
    "PASS_LIGHTING",
    "PASS_GBUFFER_TRANS",
    "PASS_LIGHTING_TRANS",
    "PASS_AMBIENT_MASK",
    "PASS_TANGENT",
    "PASS_SOLID",
    "PASS_ALPHA_MASK",
    "PASS_FILL",
    "PASS_OVERLAP",
    "PASS_WATER",
    "PASS_TRANSPARENT",
    "PASS_ZPOSTPASS",
    "PASS_EFFECT",
    "PASS_PREFILTER",
    "PASS_DISTORTION",
    "PASS_FILTER",
    "PASS_SCREEN",
    "PASS_END",
];

/// A packed `SO_HANDLE`: 20-bit object id in the high bits and 12-bit table index in the low bits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ObjectHandle(pub u32);

impl ObjectHandle {
    /// Mask of the 12-bit object table index in the low bits.
    pub const INDEX_MASK: u32 = 0xfff;
    /// Mask of the 20-bit object id in the high bits.
    pub const ID_BITS: u32 = !Self::INDEX_MASK;

    /// Constructs a handle from a 20-bit object `id` and 12-bit table `index`.
    pub const fn from_parts(id: u32, index: u32) -> Self {
        Self(((id & ID_MASK) << HANDLE_ID_SHIFT) | (index & Self::INDEX_MASK))
    }

    /// Constructs a handle for `id` with table index `0`.
    pub const fn from_id(id: u32) -> Self {
        Self((id & ID_MASK) << HANDLE_ID_SHIFT)
    }

    /// Returns the packed 32-bit `SO_HANDLE` value.
    pub const fn raw(self) -> u32 {
        self.0
    }

    /// Returns the 20-bit object id (`raw >> 12`), matching [`object_id`].
    pub const fn id(self) -> u32 {
        self.0 >> HANDLE_ID_SHIFT
    }

    /// Returns the 12-bit object table index (`raw & 0xfff`).
    pub const fn index(self) -> u32 {
        self.0 & Self::INDEX_MASK
    }

    /// Returns the 12-bit object table index as `usize`.
    pub const fn index_usize(self) -> usize {
        let low = (self.0 & Self::INDEX_MASK) as u16;
        low as usize
    }

    /// Returns `true` when the handle is zero (unset).
    pub const fn is_null(self) -> bool {
        self.0 == 0
    }

    /// Returns a copy of this handle with its low 12 index bits replaced by `index`.
    #[must_use]
    pub const fn with_index(self, index: u32) -> Self {
        Self((self.0 & Self::ID_BITS) | (index & Self::INDEX_MASK))
    }
}

impl From<u32> for ObjectHandle {
    fn from(value: u32) -> Self {
        Self(value)
    }
}

impl From<ObjectHandle> for u32 {
    fn from(value: ObjectHandle) -> Self {
        value.0
    }
}

impl std::fmt::Display for ObjectHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "0x{:08x}", self.0)
    }
}

/// Scene render pass type (`nDraw::PASS_TYPE`, `nDraw.h`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PassType(pub u8);

impl PassType {
    /// Returns the raw `nDraw::PASS_TYPE` index.
    pub const fn raw(self) -> u8 {
        self.0
    }

    /// Returns `true` when `nDraw::MaterialStd::setDeferredLightingState` lights this pass with
    /// the deferred lights (`PASS_SOLID`, `PASS_ALPHA_MASK`, `PASS_OVERLAP`, `PASS_TRANSPARENT`).
    pub const fn is_deferred(self) -> bool {
        matches!(self.0, 12 | 13 | 15 | 17)
    }

    /// Returns the `PASS_*` constant name when in range of [`PASS_TYPES`].
    pub fn name(self) -> Option<&'static str> {
        PASS_TYPES.get(usize::from(self.0)).copied()
    }
}

impl From<u8> for PassType {
    fn from(value: u8) -> Self {
        Self(value)
    }
}

impl From<PassType> for u8 {
    fn from(value: PassType) -> Self {
        value.0
    }
}

impl std::fmt::Display for PassType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.name() {
            Some(name) => f.write_str(name),
            None => write!(f, "pass {}", self.0),
        }
    }
}

/// A blend factor, by its `blend_src`, `blend_dest`, `blend_asrc` or `blend_adest` value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum BlendFactor {
    Zero,
    One,
    SrcColor,
    OneMinusSrcColor,
    SrcAlpha,
    OneMinusSrcAlpha,
    DestAlpha,
    OneMinusDestAlpha,
    DestColor,
    OneMinusDestColor,
    SrcAlphaSaturate,
    /// The draw's blend factor.
    ConstantColor,
    OneMinusConstantColor,
    /// A value the constructor's table does not hold.
    Other(u8),
}

impl BlendFactor {
    /// The factor of desc value `value`.
    pub const fn of(value: u8) -> Self {
        match value {
            0 => Self::Zero,
            1 => Self::One,
            2 => Self::SrcColor,
            3 => Self::OneMinusSrcColor,
            4 => Self::SrcAlpha,
            5 => Self::OneMinusSrcAlpha,
            6 => Self::DestAlpha,
            7 => Self::OneMinusDestAlpha,
            8 => Self::DestColor,
            9 => Self::OneMinusDestColor,
            10 => Self::SrcAlphaSaturate,
            11 => Self::ConstantColor,
            12 => Self::OneMinusConstantColor,
            other => Self::Other(other),
        }
    }
}

/// A blend operation, by its `blend_op` or `blend_aop` value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum BlendOp {
    Add,
    Subtract,
    ReverseSubtract,
    Min,
    Max,
    /// A value the constructor's table does not hold.
    Other(u8),
}

impl BlendOp {
    /// The operation of desc value `value`.
    pub const fn of(value: u8) -> Self {
        match value {
            0 => Self::Add,
            1 => Self::Subtract,
            2 => Self::ReverseSubtract,
            3 => Self::Min,
            4 => Self::Max,
            other => Self::Other(other),
        }
    }
}

/// `nDraw::COMPARISON_FUNC` (`nDraw.h`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum ComparisonFunc {
    Never,
    Less,
    Equal,
    LessEqual,
    Greater,
    NotEqual,
    GreaterEqual,
    Always,
    /// A value the enumeration does not name.
    Other(u8),
}

impl ComparisonFunc {
    /// The function of value `value`.
    pub const fn of(value: u8) -> Self {
        match value {
            0 => Self::Never,
            1 => Self::Less,
            2 => Self::Equal,
            3 => Self::LessEqual,
            4 => Self::Greater,
            5 => Self::NotEqual,
            6 => Self::GreaterEqual,
            7 => Self::Always,
            other => Self::Other(other),
        }
    }
}

/// One blend equation: `src · source op dest · destination`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct BlendEquation {
    pub src: BlendFactor,
    pub dest: BlendFactor,
    pub op: BlendOp,
}

impl BlendEquation {
    /// The equation of desc values `src`, `dest` and `op`, both factors `One` for `Min` and
    /// `Max`.
    pub const fn of(src: u8, dest: u8, op: u8) -> Self {
        let op = BlendOp::of(op);
        let (src, dest) = match op {
            BlendOp::Min | BlendOp::Max => (BlendFactor::One, BlendFactor::One),
            _ => (BlendFactor::of(src), BlendFactor::of(dest)),
        };
        Self { src, dest, op }
    }
}

/// `nDraw::BLEND_DESC`.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlendDesc {
    /// `atc_enable`, 1 bit: alpha to coverage.
    pub atc_enable: bool,
    /// `blend_enable`, 8 bits: a bit per render target that blends, the first lowest.
    pub blend_enable: u8,
    /// `blend_src`, 8 bits.
    pub blend_src: u8,
    /// `blend_dest`, 8 bits.
    pub blend_dest: u8,
    /// `blend_op`, 7 bits.
    pub blend_op: u8,
    /// `blend_asrc`, 8 bits.
    pub blend_asrc: u8,
    /// `blend_adest`, 8 bits.
    pub blend_adest: u8,
    /// `blend_aop`, 7 bits.
    pub blend_aop: u8,
    /// `wmask`: each render target's written channels, a byte each.
    pub wmask: [WriteMask; 8],
}

impl BlendDesc {
    /// The desc in `bytes`, `None` where they are not 16 bytes or hold a bit no field does.
    pub fn read(bytes: &[u8], layout: Layout) -> Option<Self> {
        let bytes: &[u8; BLEND_DESC_SIZE] = bytes.try_into().ok()?;
        let [a0, a1, a2, a3, b0, b1, b2, b3, ..] = *bytes;
        let first = u32::from_le_bytes([a0, a1, a2, a3]);
        let second = u32::from_le_bytes([b0, b1, b2, b3]);
        let at = wmask_at(layout);
        let masks: [u8; 8] = bytes.get(at..at + 8)?.try_into().ok()?;
        let wmask = masks.map(WriteMask::from_bits);
        let desc = Self {
            atc_enable: bit_field::<u8>(first, 0, 1) != 0,
            blend_enable: bit_field(first, 1, 8),
            blend_src: bit_field(first, 9, 8),
            blend_dest: bit_field(first, 17, 8),
            blend_op: bit_field(first, 25, 7),
            blend_asrc: bit_field(second, 0, 8),
            blend_adest: bit_field(second, 8, 8),
            blend_aop: bit_field(second, 16, 7),
            wmask,
        };
        (desc.bytes(layout).ok().as_ref() == Some(bytes)).then_some(desc)
    }

    /// The desc's bytes in `layout`, refused where a field does not fit its width.
    pub fn bytes(&self, layout: Layout) -> Result<[u8; BLEND_DESC_SIZE], Error> {
        let first = pack_bits(&[
            Bits {
                name: "atc_enable",
                value: self.atc_enable.into(),
                width: 1,
            },
            Bits {
                name: "blend_enable",
                value: self.blend_enable.into(),
                width: 8,
            },
            Bits {
                name: "blend_src",
                value: self.blend_src.into(),
                width: 8,
            },
            Bits {
                name: "blend_dest",
                value: self.blend_dest.into(),
                width: 8,
            },
            Bits {
                name: "blend_op",
                value: self.blend_op.into(),
                width: 7,
            },
        ])?;
        let second = pack_bits(&[
            Bits {
                name: "blend_asrc",
                value: self.blend_asrc.into(),
                width: 8,
            },
            Bits {
                name: "blend_adest",
                value: self.blend_adest.into(),
                width: 8,
            },
            Bits {
                name: "blend_aop",
                value: self.blend_aop.into(),
                width: 7,
            },
        ])?;
        let mut bytes = [0; BLEND_DESC_SIZE];
        bytes[..4].copy_from_slice(&first.to_le_bytes());
        bytes[4..8].copy_from_slice(&second.to_le_bytes());
        let at = wmask_at(layout);
        for (byte, mask) in bytes[at..at + 8].iter_mut().zip(self.wmask) {
            *byte = mask.bits().ok_or(Error::Invalid {
                what: "wmask",
                why: "a mask's other bits do not fit their 4",
            })?;
        }
        Ok(bytes)
    }

    /// Whether render target `target` blends: its bit of `blend_enable`.
    pub fn blends(&self, target: u32) -> bool {
        self.blend_enable
            .checked_shr(target)
            .is_some_and(|bits| bits & 1 != 0)
    }

    /// The colour's equation.
    pub const fn color(&self) -> BlendEquation {
        BlendEquation::of(self.blend_src, self.blend_dest, self.blend_op)
    }

    /// The alpha's equation: the colour's unless the alpha fields are neither (`One`, `Zero`,
    /// `Add`) nor the colour's.
    pub const fn alpha(&self) -> BlendEquation {
        let own = (self.blend_asrc, self.blend_adest, self.blend_aop);
        let color = (self.blend_src, self.blend_dest, self.blend_op);
        let shared =
            matches!(own, (1, 0, 0)) || (own.0 == color.0 && own.1 == color.1 && own.2 == color.2);
        if shared {
            self.color()
        } else {
            BlendEquation::of(self.blend_asrc, self.blend_adest, self.blend_aop)
        }
    }
}

/// Where `wmask` starts in `layout`.
const fn wmask_at(layout: Layout) -> usize {
    match layout {
        Layout::Pc => 8,
        Layout::Ps4 => 7,
    }
}

/// `nDraw::DEPTHSTENCIL_DESC`.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DepthStencilDesc {
    /// `depth_enable`, 1 bit: the depth test.
    pub depth_enable: bool,
    /// `depth_wmask`, 1 bit: the depth write.
    pub depth_wmask: bool,
    /// `depth_func`, 4 bits: an `nDraw::COMPARISON_FUNC`.
    pub depth_func: u8,
    /// `stencil_enable`, 1 bit.
    pub stencil_enable: bool,
    /// `stencil_rmask`, 8 bits.
    pub stencil_rmask: u8,
    /// `stencil_wmask`, 8 bits.
    pub stencil_wmask: u8,
    /// `fface_op_fail`, 4 bits.
    pub fface_op_fail: u8,
    /// `fface_op_dfail`, 4 bits.
    pub fface_op_dfail: u8,
    /// `fface_op_pass`, 4 bits.
    pub fface_op_pass: u8,
    /// `fface_func`, 4 bits.
    pub fface_func: u8,
    /// `bface_op_fail`, 4 bits.
    pub bface_op_fail: u8,
    /// `bface_op_dfail`, 4 bits.
    pub bface_op_dfail: u8,
    /// `bface_op_pass`, 4 bits.
    pub bface_op_pass: u8,
    /// `bface_func`, 4 bits.
    pub bface_func: u8,
}

impl DepthStencilDesc {
    /// The desc in `bytes`, `None` where they are not 8 bytes or hold a bit no field does.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let bytes: &[u8; DEPTHSTENCIL_DESC_SIZE] = bytes.try_into().ok()?;
        let [a0, a1, a2, a3, b0, b1, b2, b3] = *bytes;
        let first = u32::from_le_bytes([a0, a1, a2, a3]);
        let second = u32::from_le_bytes([b0, b1, b2, b3]);
        let desc = Self {
            depth_enable: bit_field::<u8>(first, 0, 1) != 0,
            depth_wmask: bit_field::<u8>(first, 1, 1) != 0,
            depth_func: bit_field(first, 2, 4),
            stencil_enable: bit_field::<u8>(first, 6, 1) != 0,
            stencil_rmask: bit_field(first, 7, 8),
            stencil_wmask: bit_field(first, 15, 8),
            fface_op_fail: bit_field(first, 23, 4),
            fface_op_dfail: bit_field(first, 27, 4),
            fface_op_pass: bit_field(second, 0, 4),
            fface_func: bit_field(second, 4, 4),
            bface_op_fail: bit_field(second, 8, 4),
            bface_op_dfail: bit_field(second, 12, 4),
            bface_op_pass: bit_field(second, 16, 4),
            bface_func: bit_field(second, 20, 4),
        };
        (desc.bytes().ok().as_ref() == Some(bytes)).then_some(desc)
    }

    /// The desc's bytes, refused where a field does not fit its width.
    pub fn bytes(&self) -> Result<[u8; DEPTHSTENCIL_DESC_SIZE], Error> {
        let bits = |name, value: u8, width| Bits {
            name,
            value: value.into(),
            width,
        };
        let first = pack_bits(&[
            bits("depth_enable", self.depth_enable.into(), 1),
            bits("depth_wmask", self.depth_wmask.into(), 1),
            bits("depth_func", self.depth_func, 4),
            bits("stencil_enable", self.stencil_enable.into(), 1),
            bits("stencil_rmask", self.stencil_rmask, 8),
            bits("stencil_wmask", self.stencil_wmask, 8),
            bits("fface_op_fail", self.fface_op_fail, 4),
            bits("fface_op_dfail", self.fface_op_dfail, 4),
        ])?;
        let second = pack_bits(&[
            bits("fface_op_pass", self.fface_op_pass, 4),
            bits("fface_func", self.fface_func, 4),
            bits("bface_op_fail", self.bface_op_fail, 4),
            bits("bface_op_dfail", self.bface_op_dfail, 4),
            bits("bface_op_pass", self.bface_op_pass, 4),
            bits("bface_func", self.bface_func, 4),
        ])?;
        let mut bytes = [0; DEPTHSTENCIL_DESC_SIZE];
        bytes[..4].copy_from_slice(&first.to_le_bytes());
        bytes[4..].copy_from_slice(&second.to_le_bytes());
        Ok(bytes)
    }

    /// The depth test's function.
    pub const fn depth_func(&self) -> ComparisonFunc {
        ComparisonFunc::of(self.depth_func)
    }
}

/// The body of a state object of kind `kind` read from `bytes`, `None` for another kind or
/// bytes its desc does not hold whole.
pub(super) fn read_state(kind: u8, bytes: &[u8], layout: Layout) -> Option<ObjectBody> {
    match kind {
        super::BLEND => BlendDesc::read(bytes, layout).map(ObjectBody::Blend),
        super::DEPTHSTENCIL => DepthStencilDesc::read(bytes).map(ObjectBody::DepthStencil),
        _ => None,
    }
}

/// An object's id: the low 20 bits of its name's jamcrc.
pub fn object_id(name: &[u8]) -> u32 {
    JAMCRC.checksum(name) & ID_MASK
}

impl Object {
    /// The object's blend state, if it is one read field by field.
    pub const fn blend(&self) -> Option<&BlendDesc> {
        match &self.body {
            ObjectBody::Blend(desc) => Some(desc),
            _ => None,
        }
    }

    /// The object's depth and stencil state, if it is one read field by field.
    pub const fn depth_stencil(&self) -> Option<&DepthStencilDesc> {
        match &self.body {
            ObjectBody::DepthStencil(desc) => Some(desc),
            _ => None,
        }
    }
}

/// A resolved render-state object body returned by [`Effect::resolve_blend`],
/// [`Effect::resolve_rasterizer`], or [`Effect::resolve_depth_stencil`].
#[derive(Clone, Debug, PartialEq)]
pub enum ResolvedState<'a, T: Clone> {
    /// The parsed state descriptor (borrowed directly or decoded from kept bytes).
    Decoded(Cow<'a, T>),
    /// The object was kept as opaque bytes of this length that could not be decoded as `T`.
    Kept(usize),
    /// The handle resolved to an object of another `nDraw::OBJECT_TYPE`.
    OtherKind(u8),
}

impl Effect {
    /// The object `handle` names, as `sShader2::remapObjectHandle` finds it: the one whose id
    /// is the handle's top 20 bits, whatever its low 12 bits say. Refused where no object has
    /// the id.
    pub fn object_by_handle(&self, handle: u32) -> Result<&Object, Error> {
        let index = self.object_index_by_handle(handle)?;
        self.object(index).ok_or(UNRESOLVED_HANDLE)
    }

    /// The index in the table of the object `handle` names, found as [`Self::object_by_handle`]
    /// finds it: the handle `sShader2::remapObjectHandle` makes is the id with this index.
    pub fn object_index_by_handle(&self, handle: u32) -> Result<usize, Error> {
        let id = ObjectHandle(handle).id();
        self.objects
            .iter()
            .position(|object| {
                object
                    .as_ref()
                    .and_then(|object| object.name.as_ref())
                    .is_some_and(|name| object_id(name.as_bytes()) == id)
            })
            .ok_or(UNRESOLVED_HANDLE)
    }

    /// Resolves a state handle by matching its object id, falling back to its 12-bit table index.
    fn resolve_state_object(&self, handle: u32) -> Option<&Object> {
        self.object_by_handle(handle)
            .ok()
            .or_else(|| self.object(ObjectHandle(handle).index_usize()))
    }

    /// Resolves `handle` to a blend state, falling back to decoding kept bytes in `kept.layout`.
    #[must_use]
    pub fn resolve_blend(&self, handle: u32) -> Option<(&Object, ResolvedState<'_, BlendDesc>)> {
        let obj = self.resolve_state_object(handle)?;
        let state = match &obj.body {
            ObjectBody::Blend(desc) => ResolvedState::Decoded(Cow::Borrowed(desc)),
            ObjectBody::Kept(kept) if obj.kind == super::BLEND => {
                BlendDesc::read(&kept.bytes, kept.layout)
                    .map_or(ResolvedState::Kept(kept.bytes.len()), |desc| {
                        ResolvedState::Decoded(Cow::Owned(desc))
                    })
            }
            _ => ResolvedState::OtherKind(obj.kind),
        };
        Some((obj, state))
    }

    /// Resolves `handle` to a rasterizer state.
    #[must_use]
    pub fn resolve_rasterizer(
        &self,
        handle: u32,
    ) -> Option<(&Object, ResolvedState<'_, Rasterizer>)> {
        let obj = self.resolve_state_object(handle)?;
        let state = match &obj.body {
            ObjectBody::Rasterizer(rast) => ResolvedState::Decoded(Cow::Borrowed(rast)),
            ObjectBody::Kept(kept) if obj.kind == super::RASTERIZER => {
                ResolvedState::Kept(kept.bytes.len())
            }
            _ => ResolvedState::OtherKind(obj.kind),
        };
        Some((obj, state))
    }

    /// Resolves `handle` to a depth-stencil state, falling back to decoding kept bytes.
    #[must_use]
    pub fn resolve_depth_stencil(
        &self,
        handle: u32,
    ) -> Option<(&Object, ResolvedState<'_, DepthStencilDesc>)> {
        let obj = self.resolve_state_object(handle)?;
        let state = match &obj.body {
            ObjectBody::DepthStencil(desc) => ResolvedState::Decoded(Cow::Borrowed(desc)),
            ObjectBody::Kept(kept) if obj.kind == super::DEPTHSTENCIL => {
                DepthStencilDesc::read(&kept.bytes)
                    .map_or(ResolvedState::Kept(kept.bytes.len()), |desc| {
                        ResolvedState::Decoded(Cow::Owned(desc))
                    })
            }
            _ => ResolvedState::OtherKind(obj.kind),
        };
        Some((obj, state))
    }
}

/// A render target's written channels: a `wmask` byte, red in bit 0, green in bit 1, blue in
/// bit 2 and alpha in bit 3, as the render state the byte sets takes them
/// (`D3D11_COLOR_WRITE_ENABLE`).
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each bool is one channel's bit of the mask"
)]
pub struct WriteMask {
    pub red: bool,
    pub green: bool,
    pub blue: bool,
    pub alpha: bool,
    /// Bits 4 to 7, which no channel takes.
    pub other: u8,
}

impl WriteMask {
    /// Every channel written.
    pub const ALL: Self = Self {
        red: true,
        green: true,
        blue: true,
        alpha: true,
        other: 0,
    };

    /// The mask of the byte `bits`.
    pub const fn from_bits(bits: u8) -> Self {
        Self {
            red: bits & 1 != 0,
            green: bits & 2 != 0,
            blue: bits & 4 != 0,
            alpha: bits & 8 != 0,
            other: bits >> 4,
        }
    }

    /// The byte of the mask, `None` where `other` does not fit its 4 bits.
    pub fn bits(self) -> Option<u8> {
        if self.other > 0xf {
            return None;
        }
        let channels = [self.red, self.green, self.blue, self.alpha];
        let low = (0..)
            .zip(channels)
            .fold(0, |bits, (at, set)| bits | (u8::from(set) << at));
        Some(low | self.other << 4)
    }

    /// Whether channel `channel` (red 0, green 1, blue 2, alpha 3) is written.
    pub const fn writes(self, channel: usize) -> bool {
        match channel {
            0 => self.red,
            1 => self.green,
            2 => self.blue,
            3 => self.alpha,
            _ => false,
        }
    }
}
