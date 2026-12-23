//! The Direct3D 9 spellings of what a function reads: a packed constant buffer variable as a
//! component of its buffer's `__packed` vector, a texture and the sampler it is sampled
//! through as one combined sampler, and the declarations of each.

use super::{Dialect, Names, semantic as format_semantic, text_of};
use crate::shader::{Effect, ObjectBody, TEXTURE, Variable};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// `nDraw::VARIABLE_ATTRIBUTE`'s bit of a variable packed into its buffer's vectors.
const PACKED: u32 = 0x8000;

/// Whether `var` is a packed scalar or vector occupying components inside a 4-word slot.
pub(super) const fn is_packed_member(var: &Variable) -> bool {
    var.attr & PACKED != 0 && matches!(var.ctype, 2 | 3) && (var.type_info >> 20) <= 1
}

/// Whether `members` describes a semantic-free parameter struct whose packed fields lower
/// into `__packed<reg>` vectors in Direct3D 9 output.
pub(super) fn is_packed_struct(members: &[Variable]) -> bool {
    members.iter().all(|m| m.sname.is_none())
}

/// Returns `"int4"` or `"uint4"` when every variable residing in `variables`'s 4-word slot `reg`
/// is a packed scalar/vector of that single integer scalar type, and `"float4"` otherwise.
pub(super) fn packed_slot_vector_type_in(variables: &[Variable], reg: u16) -> &'static str {
    let mut slot_dtype: Option<u32> = None;
    for var in variables {
        if var.offset / 4 != reg {
            continue;
        }
        if !is_packed_member(var) {
            return "float4";
        }
        let dtype = var.type_info & 0xf;
        if !matches!(dtype, 4 | 5) {
            return "float4";
        }
        match slot_dtype {
            None => slot_dtype = Some(dtype),
            Some(prev) if prev == dtype => {}
            Some(_) => return "float4",
        }
    }
    match slot_dtype {
        Some(4) => "int4",
        Some(5) => "uint4",
        _ => "float4",
    }
}

/// Returns `"int4"` or `"uint4"` when every variable residing in `buffer`'s 4-word slot `reg`
/// is a packed scalar/vector of that single integer scalar type, and `"float4"` otherwise.
pub(super) fn packed_slot_vector_type(effect: &Effect, buffer: u16, reg: u16) -> &'static str {
    let Some(cb) = effect
        .object(usize::from(buffer))
        .and_then(|obj| obj.constant_buffer())
    else {
        return "float4";
    };
    packed_slot_vector_type_in(&cb.variables, reg)
}

/// Returns the swizzled packed member access (`__packed<reg>.<comps>`) for a packed variable.
pub(super) fn packed_field_access(var: &Variable) -> (u16, String) {
    let first = usize::from(var.offset % 4);
    let count = if var.ctype == 2 {
        1
    } else {
        usize::try_from((var.type_info >> 4) & 0xf).unwrap_or(1)
    };
    let reg = var.offset / 4;
    let components = "xyzw".get(first..(first + count).min(4)).unwrap_or("x");
    (reg, components.to_owned())
}

/// The system-value semantics and their shader model 3 names (`SV_Target` is `COLOR`,
/// `SV_IsFrontFace` is `VFACE`), as the HLSL semantics reference maps them.
const SEMANTICS: [(&str, &str); 4] = [
    ("SV_TARGET", "COLOR"),
    ("SV_POSITION", "POSITION"),
    ("SV_DEPTH", "DEPTH"),
    ("SV_ISFRONTFACE", "VFACE"),
];

/// A semantic's shader model 3 name: a system value's, any other as written.
pub(super) fn semantic(name: &str) -> &str {
    SEMANTICS
        .iter()
        .find(|(system, _)| system.eq_ignore_ascii_case(name))
        .map_or(name, |(_, model3)| model3)
}

/// The shader stage and direction a semantic appears in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SemanticRole {
    /// Vertex shader input (entry parameters and input structs).
    VertexInput,
    /// Vertex shader output (entry return value/struct and `out` parameters).
    VertexOutput,
    /// Pixel shader input (entry parameters and input structs).
    PixelInput,
    /// Pixel shader output (entry return value/struct and `out` parameters).
    PixelOutput,
    /// Unstaged Direct3D 9 structure or signature.
    General,
}

/// Canonical SM3 semantic base names used to track register-slot occupancy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Base {
    Position,
    PositionT,
    BlendWeight,
    BlendIndices,
    Normal,
    PSize,
    TexCoord,
    Tangent,
    Binormal,
    TessFactor,
    Color,
    Fog,
    VPos,
    VFace,
    Depth,
}

impl Base {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Position => "POSITION",
            Self::PositionT => "POSITIONT",
            Self::BlendWeight => "BLENDWEIGHT",
            Self::BlendIndices => "BLENDINDICES",
            Self::Normal => "NORMAL",
            Self::PSize => "PSIZE",
            Self::TexCoord => "TEXCOORD",
            Self::Tangent => "TANGENT",
            Self::Binormal => "BINORMAL",
            Self::TessFactor => "TESSFACTOR",
            Self::Color => "COLOR",
            Self::Fog => "FOG",
            Self::VPos => "VPOS",
            Self::VFace => "VFACE",
            Self::Depth => "DEPTH",
        }
    }

    fn parse_std(upper: &str) -> Option<Self> {
        Some(match upper {
            "POSITION" => Self::Position,
            "POSITIONT" => Self::PositionT,
            "BLENDWEIGHT" => Self::BlendWeight,
            "BLENDINDICES" => Self::BlendIndices,
            "NORMAL" => Self::Normal,
            "PSIZE" => Self::PSize,
            "TEXCOORD" => Self::TexCoord,
            "TANGENT" => Self::Tangent,
            "BINORMAL" => Self::Binormal,
            "TESSFACTOR" => Self::TessFactor,
            "COLOR" => Self::Color,
            "FOG" => Self::Fog,
            "VPOS" => Self::VPos,
            "VFACE" => Self::VFace,
            "DEPTH" => Self::Depth,
            _ => return None,
        })
    }

    const fn format(self, index: u16) -> Option<u16> {
        match self {
            Self::VPos | Self::VFace | Self::Fog | Self::PositionT => None,
            _ => Some(index),
        }
    }
}

/// Allocates non-colliding shader model 3 semantics for one stage signature or structure.
pub(super) struct SemanticPool {
    role: SemanticRole,
    used: BTreeSet<(Base, u16)>,
}

impl SemanticPool {
    pub(super) fn new(role: SemanticRole) -> Self {
        Self {
            role,
            used: BTreeSet::new(),
        }
    }

    fn reserve(&mut self, base: Base, first: u16, slots: u16) -> bool {
        let count = slots.max(1);
        for offset in 0..count {
            if self.used.contains(&(base, first + offset)) {
                return false;
            }
        }
        for offset in 0..count {
            self.used.insert((base, first + offset));
        }
        true
    }

    fn alloc_from(&mut self, candidates: &[(Base, u16, u16)], slots: u16) -> Option<(Base, u16)> {
        let count = slots.max(1);
        for &(base, lo, hi) in candidates {
            if hi + 1 < count {
                continue;
            }
            for idx in lo..=hi + 1 - count {
                if self.reserve(base, idx, count) {
                    return Some((base, idx));
                }
            }
        }
        None
    }

    /// Lowers a variable's MFX semantic (`sname` + `sindex`) into a valid SM3 semantic
    /// (`POSITION`, `TEXCOORDn`, `COLORn`, `VPOS`, `VFACE`, `DEPTH`, etc.) without colliding
    /// with earlier allocations in this pool.
    pub(super) fn assign(&mut self, name: &str, sindex: u8, slots: u16) -> (String, Option<u16>) {
        let idx = u16::from(sindex);
        let upper = name.to_ascii_uppercase();
        let (base, out_idx) = self.pick(&upper, idx, slots.max(1));
        (
            base.as_str().to_owned(),
            base.format(out_idx).filter(|&i| i != 0),
        )
    }

    fn pick(&mut self, upper: &str, idx: u16, slots: u16) -> (Base, u16) {
        if matches!(upper, "SV_POSITION" | "SVPOSITION") {
            if self.role == SemanticRole::PixelInput {
                let _ = self.reserve(Base::VPos, 0, 1);
                return (Base::VPos, 0);
            }
            if self.reserve(Base::Position, idx, slots) {
                return (Base::Position, idx);
            }
            return self.fallback(slots);
        }
        if upper == "POSITION" && idx == 0 && self.role == SemanticRole::PixelInput {
            let _ = self.reserve(Base::VPos, 0, 1);
            return (Base::VPos, 0);
        }
        if upper == "SV_TARGET" {
            let max_idx = match self.role {
                SemanticRole::PixelOutput | SemanticRole::General => 3,
                _ => 1,
            };
            if idx + slots - 1 <= max_idx && self.reserve(Base::Color, idx, slots) {
                return (Base::Color, idx);
            }
        }
        if upper == "SV_DEPTH"
            && matches!(self.role, SemanticRole::PixelOutput | SemanticRole::General)
        {
            let _ = self.reserve(Base::Depth, 0, 1);
            return (Base::Depth, 0);
        }
        if upper == "SV_ISFRONTFACE"
            && matches!(self.role, SemanticRole::PixelInput | SemanticRole::General)
        {
            let _ = self.reserve(Base::VFace, 0, 1);
            return (Base::VFace, 0);
        }

        if let Some(std_base) = Base::parse_std(upper)
            && let Some(max_idx) = max_index_for(self.role, std_base)
            && idx + slots - 1 <= max_idx
            && self.reserve(std_base, idx, slots)
        {
            return (std_base, idx);
        }

        if let Some((alias, alias_idx)) = alias_for(self.role, upper, idx)
            && let Some(max_idx) = max_index_for(self.role, alias)
            && alias_idx + slots - 1 <= max_idx
            && self.reserve(alias, alias_idx, slots)
        {
            return (alias, alias_idx);
        }

        self.fallback(slots)
    }

    fn fallback(&mut self, slots: u16) -> (Base, u16) {
        let candidates: &[(Base, u16, u16)] = match self.role {
            SemanticRole::VertexInput => &[
                (Base::TexCoord, 0, 15),
                (Base::Color, 0, 15),
                (Base::Position, 1, 15),
                (Base::Normal, 0, 15),
                (Base::Tangent, 0, 15),
                (Base::Binormal, 0, 15),
                (Base::BlendWeight, 0, 15),
                (Base::BlendIndices, 0, 15),
            ],
            SemanticRole::VertexOutput | SemanticRole::PixelInput => &[
                (Base::TexCoord, 0, 9),
                (Base::Color, 0, 1),
                (Base::TexCoord, 10, 15),
            ],
            SemanticRole::PixelOutput => &[(Base::Color, 0, 3)],
            SemanticRole::General => &[(Base::TexCoord, 0, 15), (Base::Color, 0, 15)],
        };
        self.alloc_from(candidates, slots)
            .or_else(|| self.alloc_from(candidates, 1))
            .unwrap_or((Base::TexCoord, 0))
    }
}

const fn max_index_for(role: SemanticRole, base: Base) -> Option<u16> {
    match role {
        SemanticRole::VertexInput => match base {
            Base::Position
            | Base::BlendWeight
            | Base::BlendIndices
            | Base::Normal
            | Base::PSize
            | Base::TexCoord
            | Base::Tangent
            | Base::Binormal
            | Base::TessFactor
            | Base::Color => Some(15),
            Base::PositionT => Some(0),
            Base::Fog | Base::VPos | Base::VFace | Base::Depth => None,
        },
        SemanticRole::VertexOutput => match base {
            Base::Position | Base::PSize => Some(0),
            Base::Color => Some(1),
            Base::TexCoord => Some(15),
            Base::Fog
            | Base::PositionT
            | Base::BlendWeight
            | Base::BlendIndices
            | Base::Normal
            | Base::Tangent
            | Base::Binormal
            | Base::TessFactor
            | Base::VPos
            | Base::VFace
            | Base::Depth => None,
        },
        SemanticRole::PixelInput => match base {
            Base::VPos | Base::VFace => Some(0),
            Base::Color => Some(1),
            Base::TexCoord => Some(15),
            Base::Position
            | Base::PositionT
            | Base::BlendWeight
            | Base::BlendIndices
            | Base::Normal
            | Base::PSize
            | Base::Tangent
            | Base::Binormal
            | Base::TessFactor
            | Base::Fog
            | Base::Depth => None,
        },
        SemanticRole::PixelOutput => match base {
            Base::Color => Some(3),
            Base::Depth => Some(0),
            _ => None,
        },
        SemanticRole::General => match base {
            Base::Position
            | Base::BlendWeight
            | Base::BlendIndices
            | Base::Normal
            | Base::PSize
            | Base::TexCoord
            | Base::Tangent
            | Base::Binormal
            | Base::TessFactor
            | Base::Color => Some(15),
            Base::PositionT | Base::Fog | Base::VPos | Base::VFace | Base::Depth => Some(0),
        },
    }
}

/// How many semantic slots `variable` occupies (arrays, matrices, and struct fields).
pub(super) fn semantic_slots(variable: &Variable, structs: &BTreeMap<usize, Vec<Variable>>) -> u16 {
    let info = variable.type_info;
    let elements = u16::try_from(info >> 20).unwrap_or(1).max(1);
    if variable.ctype == 5 {
        let slot = usize::try_from(info & 0xfff).unwrap_or(0);
        let member_slots: u16 = structs.get(&slot).map_or(1, |members| {
            members
                .iter()
                .map(|member| semantic_slots(member, structs))
                .sum::<u16>()
                .max(1)
        });
        return member_slots.saturating_mul(elements);
    }
    let rows = if variable.ctype == 4 {
        u16::try_from((info >> 8) & 0xf).unwrap_or(1).max(1)
    } else {
        1
    };
    rows.saturating_mul(elements)
}

/// A semantic lowered to Direct3D 9 shader model 3 using `pool` to avoid register collisions.
pub(super) fn semantic_with_pool(
    variable: &Variable,
    pool: &mut SemanticPool,
    structs: &BTreeMap<usize, Vec<Variable>>,
) -> String {
    variable.sname.as_ref().map_or_else(String::new, |sname| {
        let sname = text_of(sname);
        let slots = semantic_slots(variable, structs);
        let (base, index) = pool.assign(&sname, variable.sindex, slots);
        match index {
            Some(index) => format!(" : {base}{index}"),
            None => format!(" : {base}"),
        }
    })
}

/// Writes one `struct` declaration in `dialect`, lowering member semantics through `pool`
/// when given.
pub(super) fn write_struct(
    effect: &Effect,
    slot: usize,
    members: &[Variable],
    dialect: Dialect,
    mut pool: Option<&mut SemanticPool>,
    structs: &BTreeMap<usize, Vec<Variable>>,
) -> String {
    let name = u16::try_from(slot).map_or_else(|_| String::new(), |slot| effect.object_name(slot));
    let mut text = format!("struct {name}\n{{\n");
    let mut emitted_packed = BTreeSet::new();
    let pack = dialect == Dialect::Direct3D9 && is_packed_struct(members);
    for member in members {
        if pack && is_packed_member(member) {
            let reg = member.offset / 4;
            if emitted_packed.insert(reg) {
                let slot_ty = packed_slot_vector_type_in(members, reg);
                let _ = writeln!(text, "    {slot_ty} __packed{reg};");
            }
            continue;
        }
        let sem = match (dialect, pool.as_deref_mut()) {
            (Dialect::Direct3D9, Some(pool)) => semantic_with_pool(member, pool, structs),
            _ => format_semantic(member, dialect),
        };
        let _ = writeln!(text, "    {}{sem};", effect.declaration(member));
    }
    text.push_str("};\n");
    text
}

/// Canonical Direct3D 9 vertex-input semantic (`BASE<index>`) for an input-element semantic
/// name and index, matching standard shader model 3 semantics and vertex-input aliases.
pub(crate) fn vertex_input_semantic(name: &str, sindex: u8) -> String {
    let upper = name.to_ascii_uppercase();
    if Base::parse_std(&upper).is_some() {
        return format!("{upper}{sindex}");
    }
    if let Some((base, idx)) = alias_for(SemanticRole::VertexInput, &upper, u16::from(sindex)) {
        return format!("{}{idx}", base.as_str());
    }
    format!("{upper}{sindex}")
}

fn alias_for(role: SemanticRole, upper: &str, idx: u16) -> Option<(Base, u16)> {
    match upper {
        "UV_PRIMARY" | "UV_BASEMAP" if idx == 0 => Some((Base::TexCoord, 0)),
        "UV_SECONDARY" | "UV_NORMALMAP" if idx == 0 => Some((Base::TexCoord, 1)),
        "UV_UNIQUE" if idx == 0 => Some((Base::TexCoord, 2)),
        "UV_EXTEND" | "UV_ALPHAMAP" if idx == 0 => Some((Base::TexCoord, 3)),
        "VERTEXCOLOR" => Some((Base::Color, idx)),
        "VERTEXALPHA" if idx == 0 => Some((Base::Color, 1)),
        "WEIGHT" if matches!(role, SemanticRole::VertexInput | SemanticRole::General) => {
            Some((Base::BlendWeight, idx))
        }
        "JOINT" if matches!(role, SemanticRole::VertexInput | SemanticRole::General) => {
            Some((Base::BlendIndices, idx))
        }
        "OS_POSITION" | "VTXPOSITION"
            if matches!(role, SemanticRole::VertexInput | SemanticRole::General) =>
        {
            Some((Base::Position, idx))
        }
        _ => None,
    }
}

/// A texture's dimension as the `sampler*` types and `tex*` intrinsics spell it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Dimension {
    One,
    Two,
    Three,
    Cube,
}

impl Dimension {
    /// `nDraw::TEXTURE_TYPE`'s dimension: 1D, 2D (and its arrays and multisampled kinds), 3D
    /// and cube (and its array); `None` for `TT_UNDEFINED` and past the table.
    const fn of(ttype: u8) -> Option<Self> {
        Some(match ttype {
            1 | 4 => Self::One,
            2 | 5 | 8 | 9 => Self::Two,
            3 => Self::Three,
            6 | 7 => Self::Cube,
            _ => return None,
        })
    }

    /// The suffix of `sampler*` and `tex*`.
    pub(super) const fn suffix(self) -> &'static str {
        match self {
            Self::One => "1D",
            Self::Two => "2D",
            Self::Three => "3D",
            Self::Cube => "CUBE",
        }
    }

    /// How many coordinates a sample takes.
    pub(super) const fn coordinates(self) -> usize {
        match self {
            Self::One => 1,
            Self::Two => 2,
            Self::Three | Self::Cube => 3,
        }
    }
}

/// A texture an expression samples: its object, name and dimension.
pub(super) struct Texture {
    pub(super) index: u16,
    pub(super) name: String,
    pub(super) dimension: Dimension,
}

/// A global a function reads. The writer declares the constant buffers' globals before the
/// textures', each kind object by object in the order the function first reads the objects,
/// and an object's globals by their word offset: fxc gives the registers in that order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Global {
    /// What it belongs to.
    pub owner: Owner,
    /// The index of its constant buffer or texture in the object table.
    pub object: u16,
    /// Its word offset in a constant buffer; for a texture 0 for its sampler and 1 for its
    /// inverse size.
    pub offset: u16,
    /// The declaration, with its `;`.
    pub declaration: String,
}

/// What a global belongs to; the constant buffers' are declared first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Owner {
    /// A constant buffer: a variable or a packed vector.
    ConstantBuffer,
    /// A texture: its combined sampler or its inverse size.
    Texture,
}

/// `<owner> <object> <offset> <declaration>`, the owner as `buffer` or `texture`: the line a
/// consumer that merges several functions' globals sorts by.
impl std::fmt::Display for Global {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let owner = match self.owner {
            Owner::ConstantBuffer => "buffer",
            Owner::Texture => "texture",
        };
        write!(
            f,
            "{owner} {} {} {}",
            self.object, self.offset, self.declaration
        )
    }
}

/// `globals`, in the order first read, in the order the writer declares them: the constant
/// buffers' then the textures', by the object first read, then by offset.
pub(super) fn in_declaration_order(mut globals: Vec<Global>) -> Vec<Global> {
    let mut objects: Vec<(Owner, u16)> = Vec::new();
    for global in &globals {
        let key = (global.owner, global.object);
        if !objects.contains(&key) {
            objects.push(key);
        }
    }
    globals.sort_by_key(|global| {
        let key = (global.owner, global.object);
        let rank = objects.iter().position(|entry| *entry == key);
        (global.owner, rank, global.offset)
    });
    globals
}

/// Collects globals across `events` in statement-execution pre-order, starting at `entry`.
pub(super) fn collect_preorder_globals(
    entry: usize,
    events: &BTreeMap<usize, Vec<super::GlobalEvent>>,
) -> Vec<Global> {
    let mut globals = Vec::new();
    let mut seen_fns = BTreeSet::new();
    let mut seen_globals = BTreeSet::new();
    expand_preorder_globals(
        entry,
        events,
        &mut seen_fns,
        &mut seen_globals,
        &mut globals,
    );
    globals
}

fn expand_preorder_globals(
    index: usize,
    events: &BTreeMap<usize, Vec<super::GlobalEvent>>,
    seen_fns: &mut BTreeSet<usize>,
    seen_globals: &mut BTreeSet<(Owner, u16, u16, String)>,
    out: &mut Vec<Global>,
) {
    if !seen_fns.insert(index) {
        return;
    }
    let Some(fn_events) = events.get(&index) else {
        return;
    };
    for ev in fn_events {
        match ev {
            super::GlobalEvent::Global(global) => {
                let key = (
                    global.owner,
                    global.object,
                    global.offset,
                    global.declaration.clone(),
                );
                if seen_globals.insert(key) {
                    out.push(global.clone());
                }
            }
            super::GlobalEvent::Call(callee) => {
                expand_preorder_globals(*callee, events, seen_fns, seen_globals, out);
            }
        }
    }
}

/// `globals` in statement-execution pre-order by object first read then offset, with
/// `CBHDRFactor`, `CBScreen`, and `CBROPTest` ordered ahead of body constants and
/// `Owner::ConstantBuffer` ahead of `Owner::Texture`.
pub(super) fn in_program_declaration_order(
    mut globals: Vec<Global>,
    effect: &Effect,
) -> Vec<Global> {
    let mut objects: Vec<(Owner, u16)> = Vec::new();
    for global in &globals {
        let key = (global.owner, global.object);
        if !objects.contains(&key) {
            objects.push(key);
        }
    }
    globals.sort_by_key(|global| {
        let bucket = if global.owner == Owner::ConstantBuffer {
            match effect.object_name(global.object).as_str() {
                "CBHDRFactor" => 0u8,
                "CBScreen" => 1,
                "CBROPTest" => 2,
                _ if global.declaration.contains("fScreenHalfPixelOffset") => 1,
                _ => 3,
            }
        } else {
            0
        };
        let key = (global.owner, global.object);
        let rank = objects.iter().position(|entry| *entry == key);
        (global.owner, bucket, rank, global.offset)
    });
    globals
}

impl Names<'_> {
    /// Adds a global to the function's, once, in the order first read.
    pub(super) fn declare(&self, owner: Owner, object: u16, offset: u16, declaration: String) {
        let global = Global {
            owner,
            object,
            offset,
            declaration,
        };
        self.events
            .borrow_mut()
            .push(super::GlobalEvent::Global(global.clone()));
        let mut globals = self.globals.borrow_mut();
        if !globals.contains(&global) {
            globals.push(global);
        }
    }

    /// A constant buffer's variable: a packed scalar or vector as the components of its
    /// buffer's `<buffer>__packed<register>` vector that its word offset gives (the buffer's
    /// name without the `$` of `$Globals`); any other variable by its own name. Either is
    /// declared.
    pub(super) fn buffer_variable(&self, buffer: u16, variable: &Variable, name: String) -> String {
        if !is_packed_member(variable) {
            let declaration = format!("{};", self.effect.declaration(variable));
            self.declare(Owner::ConstantBuffer, buffer, variable.offset, declaration);
            return name;
        }
        let (reg, components) = packed_field_access(variable);
        let packed = format!(
            "{}__packed{reg}",
            self.effect.object_name(buffer).trim_start_matches('$')
        );
        let slot_ty = packed_slot_vector_type(self.effect, buffer, reg);
        self.declare(
            Owner::ConstantBuffer,
            buffer,
            reg * 4,
            format!("{slot_ty} {packed};"),
        );
        format!("{packed}.{components}")
    }

    /// The texture an operand's text names, when it names one.
    pub(super) fn texture(&self, text: &str) -> Option<Texture> {
        let index = *self.objects.borrow().get(text)?;
        let object = self.effect.object(usize::from(index))?;
        let ttype = match &object.body {
            ObjectBody::Texture(texture) => texture.ttype,
            ObjectBody::Kept(kept) if object.kind == TEXTURE => *kept.bytes.first()? & 0xf,
            _ => return None,
        };
        Some(Texture {
            index,
            name: object.name.as_ref().map(text_of)?,
            dimension: Dimension::of(ttype)?,
        })
    }

    /// The combined sampler of `sampler` and `texture`, declared.
    pub(super) fn combined_sampler(&self, sampler: &str, texture: &Texture) -> String {
        let name = format!("{sampler}__{}", texture.name);
        let declaration = format!("sampler{} {name};", texture.dimension.suffix());
        self.declare(Owner::Texture, texture.index, 0, declaration);
        name
    }

    /// The vector of `texture`'s inverse size (`SST_TEX_INVSIZE`), declared inline with
    /// constant-buffer globals.
    pub(super) fn inverse_size(&self, texture: &Texture) -> String {
        let name = format!("__{}__invsize", texture.name);
        self.declare(
            Owner::ConstantBuffer,
            texture.index,
            1,
            format!("float4 {name};"),
        );
        name
    }
}
