//! The Direct3D 9 spellings of what a function reads: a packed constant buffer variable as a
//! component of its buffer's `__packed` vector, a texture and the sampler it is sampled
//! through as one combined sampler, and the declarations of each.

use super::{Names, text_of};
use crate::shader::{ObjectBody, TEXTURE, Variable};

/// `nDraw::VARIABLE_ATTRIBUTE`'s bit of a variable packed into its buffer's vectors.
const PACKED: u32 = 0x8000;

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
    let mut objects: Vec<u16> = Vec::new();
    for global in &globals {
        if !objects.contains(&global.object) {
            objects.push(global.object);
        }
    }
    globals.sort_by_key(|global| {
        let rank = objects.iter().position(|object| *object == global.object);
        (global.owner, rank, global.offset)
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
        let elements = variable.type_info >> 20;
        if variable.attr & PACKED == 0 || !matches!(variable.ctype, 2 | 3) || elements > 1 {
            let declaration = format!("{};", self.effect.declaration(variable));
            self.declare(Owner::ConstantBuffer, buffer, variable.offset, declaration);
            return name;
        }
        let first = usize::from(variable.offset % 4);
        let count = if variable.ctype == 2 {
            1
        } else {
            usize::try_from((variable.type_info >> 4) & 0xf).unwrap_or(1)
        };
        let packed = format!(
            "{}__packed{}",
            self.effect.object_name(buffer).trim_start_matches('$'),
            variable.offset / 4
        );
        self.declare(
            Owner::ConstantBuffer,
            buffer,
            variable.offset / 4 * 4,
            format!("float4 {packed};"),
        );
        let components = "xyzw".get(first..(first + count).min(4)).unwrap_or("x");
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

    /// The vector of `texture`'s inverse size (`SST_TEX_INVSIZE`), declared.
    pub(super) fn inverse_size(&self, texture: &Texture) -> String {
        let name = format!("__{}__invsize", texture.name);
        self.declare(Owner::Texture, texture.index, 1, format!("float4 {name};"));
        name
    }
}
