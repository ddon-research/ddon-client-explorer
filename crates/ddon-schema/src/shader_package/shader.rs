//! `nDraw::SHADER` (`nDrawShader.h`): one ready shader of a package, the programs and input
//! layout a request draws with, and the lookup `rShaderPackage::getShader` makes by a request's
//! 64-bit id.
//!
//! The PS4 layout is 0x70 bytes: `desc` (`SHADER_DESC`: a word of `colorout:8`, `depthout:1`,
//! `discard:1`, `compiled:1` and `reserved:21`, then a word of padding), `params`, the six
//! `SHADER_PARAMINFO` words (`vs_param`, `ps_param`, `gs_param`, `hs_param`, `ds_param`,
//! `cs_param`: each `param_num:8`, `sampler_num:8`, `texture_num:8`, `cbuffer_num:8`), the six
//! program handles (`pvs`, `pps`, `pgs`, `phs`, `pds`, `pcs`), `playout`, `resources`,
//! `resource_num` and a word of padding, its pointers 8 bytes wide.
//!
//! The PC layout is 36 bytes, nine words: `desc` with no padding, `params`, two parameter
//! words kept as they are, `pvs` (an index into `vs_list`), `pps` (an index into `ps_list`),
//! `playout` (an index into `ia_list`), `resources` (an index into the resource handles) and
//! `resource_num`. It has no geometry, hull, domain or compute stage.
//!
//! `getShader(u64)` takes the bucket `ptable[id & 0xfff]`, an index into `tables`, and walks
//! from that entry along `next` until an entry's `id` is the request's; a `next` of 0 ends the
//! bucket. The entry's `index` is the shader's in `shaders`. An id of 0 finds no shader.

use super::Package;
use crate::core::{ReadContext, Word, model};
use crate::{Error, Layout};
use binrw::binrw;

/// A 64-bit hashed shader request id (`sShader2::calcShaderID`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ShaderId(pub u64);

impl ShaderId {
    /// Returns the raw 64-bit request hash.
    pub const fn raw(self) -> u64 {
        self.0
    }

    /// Returns `true` when the id is zero (reserved / unset).
    pub const fn is_null(self) -> bool {
        self.0 == 0
    }

    /// Returns the hash table bucket index (`raw & 0xfff`).
    pub const fn bucket(self) -> usize {
        let low = (self.0 & 0xfff) as u16;
        low as usize
    }
}

impl From<u64> for ShaderId {
    fn from(value: u64) -> Self {
        Self(value)
    }
}

impl From<ShaderId> for u64 {
    fn from(value: ShaderId) -> Self {
        value.0
    }
}

impl std::fmt::Display for ShaderId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "0x{:016x}", self.0)
    }
}

/// Zero-based index into a shader package stage program list (`vs_list`, `ps_list`, or `gs_list`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProgramIndex(pub u32);

impl ProgramIndex {
    /// Returns the raw 32-bit stage program index.
    pub const fn raw(self) -> u32 {
        self.0
    }
}

impl From<u32> for ProgramIndex {
    fn from(value: u32) -> Self {
        Self(value)
    }
}

impl From<ProgramIndex> for u32 {
    fn from(value: ProgramIndex) -> Self {
        value.0
    }
}

impl std::fmt::Display for ProgramIndex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// The refusal of an id the package's table has no entry for.
pub const UNKNOWN_SHADER_ID: Error = Error::Invalid {
    what: "a shader id",
    why: "no entry of the package's table has it",
};

/// The refusal of a table entry or bucket that names past the package's lists.
pub const TABLE_PAST_THE_LISTS: Error = Error::Invalid {
    what: "a shader table entry",
    why: "it names an entry or a shader past the package's lists",
};

/// `nDraw::SHADER`.
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shader {
    /// `desc`: `SHADER_DESC`'s word of bit fields.
    pub desc: u32,
    /// `SHADER_DESC::padding`, in the PS4 layout only.
    #[brw(if(ctx.layout() == Layout::Ps4))]
    pub desc_padding: u32,
    /// `params`: where the shader's parameters start.
    #[brw(args_raw = ctx)]
    pub params: Word,
    /// `vs_param` and `ps_param` in the PS4 layout; the PC layout's two parameter words.
    pub param_info: [u32; 2],
    /// `gs_param`, `hs_param`, `ds_param` and `cs_param`, in the PS4 layout only.
    #[brw(if(ctx.layout() == Layout::Ps4))]
    pub stage_param_info: [u32; 4],
    /// `pvs`: the vertex program.
    #[brw(args_raw = ctx)]
    pub pvs: Word,
    /// `pps`: the pixel program.
    #[brw(args_raw = ctx)]
    pub pps: Word,
    /// `pgs`, `phs`, `pds` and `pcs`, in the PS4 layout only.
    #[brw(if(ctx.layout() == Layout::Ps4), args_raw = ctx)]
    pub stage_programs: [Word; 4],
    /// `playout`: the input layouts.
    #[brw(args_raw = ctx)]
    pub playout: Word,
    /// `resources`: where the shader's resource handles start.
    #[brw(args_raw = ctx)]
    pub resources: Word,
    /// `resource_num`.
    pub resource_num: u32,
    /// `padding`, in the PS4 layout only.
    #[brw(if(ctx.layout() == Layout::Ps4))]
    pub padding: u32,
}

/// `nDraw::SHADER`'s width in `layout`.
pub(super) const fn shader_width(layout: Layout) -> u64 {
    match layout {
        Layout::Pc => 36,
        Layout::Ps4 => 0x70,
    }
}

impl Shader {
    /// Returns the vertex program index when `pvs` fits in 32 bits.
    pub fn vertex_index(self) -> Option<ProgramIndex> {
        u32::try_from(self.pvs.0).ok().map(ProgramIndex)
    }

    /// Returns the pixel program index when `pps` fits in 32 bits.
    pub fn pixel_index(self) -> Option<ProgramIndex> {
        u32::try_from(self.pps.0).ok().map(ProgramIndex)
    }
}

impl Package {
    /// The shader whose request hashes to `id`, as `rShaderPackage::getShader` finds it.
    /// Refused where no entry of the table has the id, and where the table names past its
    /// own entries or the shaders.
    pub fn shader(&self, id: u64) -> Result<&Shader, Error> {
        let index = self.shader_index(id)?;
        self.shaders.get(index).ok_or(TABLE_PAST_THE_LISTS)
    }

    /// Typed [`ShaderId`] lookup wrapper around [`Self::shader`].
    pub fn shader_by_id(&self, id: ShaderId) -> Result<&Shader, Error> {
        self.shader(id.raw())
    }
}
