//! rShaderPackage (`.spkg`): the compiled shader programs, the input layouts built from them
//! and the hash table from a shader request's id to a ready shader. The PC client's are
//! `sc\DX9\root.spkg` in `sa\DX9\root.arc` and the launcher's in `sa\DX9\launcher.arc`; the
//! programs are Direct3D 9 shader model 3 token streams on the PC, `OrbShdr` containers on the
//! PS4.
//!
//! `rShaderPackage::load` reads `rShaderPackage::HEADER`, refuses the file unless the magic is
//! `SPK\0`, `version` is `DATA_VERSION` (36) and the file ends at `body_offset` plus
//! `body_size`, then reads the core (`rShaderPackage::CORE`) to `body_offset`, and the body.
//! The header is `magic`, `shader_version`, `version`, the counts `shader_num`, `vs_num`,
//! `ps_num`, `gs_num` and `ia_num` (`u16`), `table_num`, `resource_num`, `body_size` (`u32`)
//! and `body_offset` (`uintptr`: 4 bytes on the PC, 8 on the PS4).
//!
//! The core's pointers are offsets from its start, pointer-wide: `params`, `resources`,
//! `ia_list`, `vs_list`, `ps_list`, `gs_list` and `tables`, then `ptable[4096]`, each the index
//! of its bucket's first `SHADER_TABLE`, then `shader_num` `nDraw::SHADER`s. The lists follow
//! in that order, each where the one before it ends:
//!
//! - the parameters (`nDraw::SHADER_PARAM`), kept as bytes, to `resources`;
//! - `resource_num` `SO_HANDLE`s;
//! - `ia_num` `nDraw::SHADER_INPUT`s: four `SO_HANDLE`s, `crc`, and `playout`, which the load
//!   fills (0 in the file; on the PS4 after four bytes of padding);
//! - `vs_num`, `ps_num` and `gs_num` `nDraw::SHADER_CODE`s: a word of `reserved:1`,
//!   `compiled:1`, `regcount:8` and `codesize:22`, `crc`, and `pcode`, the program's offset in
//!   the body (pointer-wide);
//! - `table_num` `SHADER_TABLE`s: `id` (`u64`), `next`, and a word of `index:31` and
//!   `conflict:1`.
//!
//! The body is the programs, each list's in its order, one after another. The shaders
//! (`nDraw::SHADER`, whose PC form is not the PS4's) are kept as bytes. The writer lays the
//! lists and the body out again and computes every count, pointer, `pcode` and `codesize`, so
//! a program can be replaced and the package written again.

use crate::core::{Ctx, FieldTable, Parsed, Ps4Route, Resource, VersionStatus};
use crate::stream::{Reader, Writer, bits, narrow, pack};
use crate::{Error, FieldRow, Layout, expect, wide};
use serde::{Deserialize, Serialize};

/// `magic`, `SPK\0`.
pub const MAGIC: u32 = 0x004b_5053;
/// `rShaderPackage::DATA_VERSION`.
pub const VERSION: u16 = 36;
/// `rShaderPackage::TABLE_SIZE`: the hash table's buckets.
pub const TABLE_SIZE: usize = 4096;

/// What a refusal names for a program whose `codesize` runs past the body.
pub const PROGRAM_PAST_BODY: &str = "a program";

/// A shader package: its `shader_version`, then the version that selects its layout.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShaderPackage {
    /// `shader_version`, the effect file's.
    pub shader_version: u32,
    pub data: PackageData,
}

/// The file after `shader_version`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackageData {
    /// `version` 36, which the season 2 build loads.
    V36(Package),
    /// Another version, with no layout here, kept as bytes.
    Unknown {
        version: u16,
        #[serde(with = "crate::bytes")]
        bytes: Vec<u8>,
    },
}

/// Version 36's counts, core and programs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Package {
    /// `shader_num`: the shaders `shaders` holds.
    pub shader_num: u16,
    /// `ptable`: each bucket's first table entry.
    pub buckets: Vec<u64>,
    /// The `shader_num` `nDraw::SHADER`s, kept as bytes.
    #[serde(with = "crate::bytes")]
    pub shaders: Vec<u8>,
    /// The parameters, kept as bytes.
    #[serde(with = "crate::bytes")]
    pub params: Vec<u8>,
    /// `resources`: object handles.
    pub resources: Vec<u32>,
    /// `ia_list`.
    pub inputs: Vec<ShaderInput>,
    /// `vs_list`.
    pub vertex: Vec<Program>,
    /// `ps_list`.
    pub pixel: Vec<Program>,
    /// `gs_list`.
    pub geometry: Vec<Program>,
    /// `tables`.
    pub tables: Vec<ShaderTable>,
}

/// `nDraw::SHADER_INPUT`: up to four vertex streams' input layouts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShaderInput {
    /// `layouts`: the effect file's input-layout handles.
    pub layouts: [u32; 4],
    pub crc: u32,
}

/// `nDraw::SHADER_CODE` and its program.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Program {
    /// `reserved`, 1 bit.
    pub reserved: bool,
    /// `compiled`, 1 bit.
    pub compiled: bool,
    /// `regcount`, 8 bits.
    pub regcount: u8,
    pub crc: u32,
    /// The program's bytes, `codesize` of them.
    #[serde(with = "crate::bytes")]
    pub code: Vec<u8>,
}

/// `rShaderPackage::SHADER_TABLE`: one entry of the hash table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShaderTable {
    /// `id`: the request's 64-bit shader id.
    pub id: u64,
    /// `next`: the next entry in the bucket.
    pub next: u32,
    /// `index`, 31 bits: the shader's index.
    pub index: u32,
    /// `conflict`, 1 bit: two requests share the id.
    pub conflict: bool,
}

/// The core's seven list pointers, in the file's order.
const LISTS: usize = 7;

impl ShaderPackage {
    fn read_file(bytes: &[u8], layout: Layout) -> Result<Self, Error> {
        let mut reader = Reader::new(bytes);
        let magic = reader.u32("magic")?;
        expect("magic", 0, magic.into(), MAGIC.into())?;
        let shader_version = reader.u32("shader_version")?;
        let version = reader.u16("version")?;
        let data = if version == VERSION {
            PackageData::V36(Package::read(&mut reader, layout)?)
        } else {
            let rest = reader.take(reader.remaining(), "the file")?;
            PackageData::Unknown {
                version,
                bytes: rest.to_vec(),
            }
        };
        Ok(Self {
            shader_version,
            data,
        })
    }

    fn write_file(&self, layout: Layout) -> Result<Vec<u8>, Error> {
        let mut writer = Writer::default();
        writer.u32(MAGIC);
        writer.u32(self.shader_version);
        match &self.data {
            PackageData::V36(package) => {
                writer.u16(VERSION);
                package.write(&mut writer, layout)?;
            }
            PackageData::Unknown { version, bytes } => {
                if *version == VERSION {
                    return Err(crate::core::KNOWN_VERSION);
                }
                writer.u16(*version);
                writer.bytes.extend_from_slice(bytes);
            }
        }
        Ok(writer.bytes)
    }
}

/// The header's counts and sizes after `version`.
struct Counts {
    shader_num: u16,
    vs_num: u16,
    ps_num: u16,
    gs_num: u16,
    ia_num: u16,
    table_num: u32,
    resource_num: u32,
    body_size: u32,
    body_offset: u64,
}

/// `nDraw::SHADER_INPUT`'s width in `layout`.
const fn input_width(layout: Layout) -> usize {
    match layout {
        Layout::Pc => 0x18,
        Layout::Ps4 => 0x20,
    }
}

/// `nDraw::SHADER_CODE`'s width in `layout`.
const fn code_width(layout: Layout) -> usize {
    match layout {
        Layout::Pc => 0xc,
        Layout::Ps4 => 0x10,
    }
}

/// A `SHADER_CODE` as the file holds it.
struct Code {
    program: Program,
    size: usize,
    at: usize,
    pcode: u64,
}

impl Package {
    fn read(reader: &mut Reader<'_>, layout: Layout) -> Result<Self, Error> {
        let counts = Counts {
            shader_num: reader.u16("shader_num")?,
            vs_num: reader.u16("vs_num")?,
            ps_num: reader.u16("ps_num")?,
            gs_num: reader.u16("gs_num")?,
            ia_num: reader.u16("ia_num")?,
            table_num: reader.u32("table_num")?,
            resource_num: reader.u32("resource_num")?,
            body_size: reader.u32("body_size")?,
            body_offset: reader.word(layout, "body_offset")?,
        };
        let core = reader.at();
        let width = layout.pointer_width();
        let mut lists = [0u64; LISTS];
        for list in &mut lists {
            *list = reader.word(layout, "a core list")?;
        }
        let mut buckets = Vec::with_capacity(TABLE_SIZE);
        for _ in 0..TABLE_SIZE {
            buckets.push(reader.word(layout, "ptable")?);
        }
        let [params, resources, ia, vs, ps, gs, tables] = lists;
        let shaders_end = to_usize(params).saturating_add(core);
        let shaders = reader
            .take(shaders_end.saturating_sub(reader.at()), "the shaders")?
            .to_vec();
        let list = |slot: usize| core + width * slot;
        expect("params", list(0), params, wide(reader.at() - core))?;
        let params_end = to_usize(resources).saturating_add(core);
        let params = reader
            .take(params_end.saturating_sub(reader.at()), "the parameters")?
            .to_vec();
        expect("resources", list(1), resources, wide(reader.at() - core))?;
        let mut handles = Vec::new();
        for _ in 0..counts.resource_num {
            handles.push(reader.u32("a resource")?);
        }
        expect("ia_list", list(2), ia, wide(reader.at() - core))?;
        let mut inputs = Vec::with_capacity(counts.ia_num.into());
        for _ in 0..counts.ia_num {
            inputs.push(read_input(reader, layout)?);
        }
        let mut codes = Vec::new();
        for (slot, pointer, count) in [
            (3, vs, counts.vs_num),
            (4, ps, counts.ps_num),
            (5, gs, counts.gs_num),
        ] {
            let name = ["vs_list", "ps_list", "gs_list"][slot - 3];
            expect(name, list(slot), pointer, wide(reader.at() - core))?;
            let mut programs = Vec::with_capacity(count.into());
            for _ in 0..count {
                programs.push(read_code(reader, layout)?);
            }
            codes.push(programs);
        }
        expect("tables", list(6), tables, wide(reader.at() - core))?;
        let mut entries = Vec::new();
        for _ in 0..counts.table_num {
            entries.push(read_table(reader)?);
        }
        expect("body_offset", 0x20, counts.body_offset, wide(reader.at()))?;
        let mut lists = read_body(reader, codes, counts.body_size)?.into_iter();
        Ok(Self {
            shader_num: counts.shader_num,
            buckets,
            shaders,
            params,
            resources: handles,
            inputs,
            vertex: lists.next().unwrap_or_default(),
            pixel: lists.next().unwrap_or_default(),
            geometry: lists.next().unwrap_or_default(),
            tables: entries,
        })
    }

    fn write(&self, writer: &mut Writer, layout: Layout) -> Result<(), Error> {
        let width = layout.pointer_width();
        if self.buckets.len() != TABLE_SIZE {
            return Err(Error::Invalid {
                what: "ptable",
                why: "it has 4096 buckets",
            });
        }
        let core_at = 0x20 + width;
        let lists_at = core_at;
        let shaders_at = lists_at + LISTS * width + TABLE_SIZE * width;
        let params = shaders_at + self.shaders.len() - core_at;
        let resources = params + self.params.len();
        let ia = resources + 4 * self.resources.len();
        let vs = ia + input_width(layout) * self.inputs.len();
        let ps = vs + code_width(layout) * self.vertex.len();
        let gs = ps + code_width(layout) * self.pixel.len();
        let tables = gs + code_width(layout) * self.geometry.len();
        let body_offset = core_at + tables + 16 * self.tables.len();
        let programs = || self.vertex.iter().chain(&self.pixel).chain(&self.geometry);
        let body_size: usize = programs().map(|program| program.code.len()).sum();
        writer.u16(self.shader_num);
        writer.u16(crate::core::count(self.vertex.len(), "vs_num")?);
        writer.u16(crate::core::count(self.pixel.len(), "ps_num")?);
        writer.u16(crate::core::count(self.geometry.len(), "gs_num")?);
        writer.u16(crate::core::count(self.inputs.len(), "ia_num")?);
        writer.u32(Writer::len32(self.tables.len(), "table_num")?);
        writer.u32(Writer::len32(self.resources.len(), "resource_num")?);
        writer.u32(Writer::len32(body_size, "body_size")?);
        writer.word(wide(body_offset), layout, "body_offset")?;
        for list in [params, resources, ia, vs, ps, gs, tables] {
            writer.word(wide(list), layout, "a core list")?;
        }
        for bucket in &self.buckets {
            writer.word(*bucket, layout, "ptable")?;
        }
        writer.bytes.extend_from_slice(&self.shaders);
        writer.bytes.extend_from_slice(&self.params);
        for handle in &self.resources {
            writer.u32(*handle);
        }
        for input in &self.inputs {
            for handle in input.layouts {
                writer.u32(handle);
            }
            writer.u32(input.crc);
            if layout == Layout::Ps4 {
                writer.zeros(4);
            }
            writer.word(0, layout, "playout")?;
        }
        let mut pcode = 0usize;
        for program in programs() {
            let size = u32::try_from(program.code.len())
                .map_err(|_| Error::Overflow { what: "codesize" })?;
            writer.u32(
                u32::from(program.reserved)
                    | (u32::from(program.compiled) << 1)
                    | (u32::from(program.regcount) << 2)
                    | pack(size, 10, 22, "codesize")?,
            );
            writer.u32(program.crc);
            writer.word(wide(pcode), layout, "pcode")?;
            pcode += program.code.len();
        }
        for table in &self.tables {
            writer.u64(table.id);
            writer.u32(table.next);
            writer.u32(
                pack(table.index, 0, 31, "a table's index")? | (u32::from(table.conflict) << 31),
            );
        }
        for program in programs() {
            writer.bytes.extend_from_slice(&program.code);
        }
        Ok(())
    }
}

fn read_table(reader: &mut Reader<'_>) -> Result<ShaderTable, Error> {
    let id = reader.u64("a table's id")?;
    let next = reader.u32("a table's next")?;
    let word = reader.u32("a table's index and conflict")?;
    Ok(ShaderTable {
        id,
        next,
        index: bits(word, 0, 31),
        conflict: bits(word, 31, 1) != 0,
    })
}

/// The body: each list's programs in turn, each at the `pcode` its entry names, `body_size`
/// bytes in all.
fn read_body(
    reader: &mut Reader<'_>,
    codes: Vec<Vec<Code>>,
    body_size: u32,
) -> Result<Vec<Vec<Program>>, Error> {
    let mut offset = 0usize;
    let mut lists = Vec::with_capacity(codes.len());
    for programs in codes {
        let mut read = Vec::with_capacity(programs.len());
        for mut code in programs {
            expect("pcode", code.at, code.pcode, wide(offset))?;
            code.program.code = reader.take(code.size, PROGRAM_PAST_BODY)?.to_vec();
            offset += code.size;
            read.push(code.program);
        }
        lists.push(read);
    }
    expect("body_size", 0x1c, body_size.into(), wide(offset))?;
    Ok(lists)
}

fn read_input(reader: &mut Reader<'_>, layout: Layout) -> Result<ShaderInput, Error> {
    let mut layouts = [0; 4];
    for handle in &mut layouts {
        *handle = reader.u32("an input's layout")?;
    }
    let crc = reader.u32("an input's crc")?;
    if layout == Layout::Ps4 {
        reader.zeros(4, "an input's padding")?;
    }
    let at = reader.at();
    let playout = reader.word(layout, "playout")?;
    expect("playout", at, playout, 0)?;
    Ok(ShaderInput { layouts, crc })
}

fn read_code(reader: &mut Reader<'_>, layout: Layout) -> Result<Code, Error> {
    let word = reader.u32("a program's bit fields")?;
    let crc = reader.u32("a program's crc")?;
    let at = reader.at();
    let pcode = reader.word(layout, "pcode")?;
    Ok(Code {
        program: Program {
            reserved: bits(word, 0, 1) != 0,
            compiled: bits(word, 1, 1) != 0,
            regcount: narrow(bits(word, 2, 8)),
            crc,
            code: Vec::new(),
        },
        size: to_usize(bits(word, 10, 22).into()),
        at,
        pcode,
    })
}

/// A file offset as a `usize`, saturating where it cannot be one.
fn to_usize(value: u64) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

impl ShaderPackage {
    /// The package's core and programs, `None` for a version kept as bytes.
    pub const fn package(&self) -> Option<&Package> {
        match &self.data {
            PackageData::V36(package) => Some(package),
            PackageData::Unknown { .. } => None,
        }
    }

    /// The package's core and programs to change, `None` for a version kept as bytes.
    pub const fn package_mut(&mut self) -> Option<&mut Package> {
        match &mut self.data {
            PackageData::V36(package) => Some(package),
            PackageData::Unknown { .. } => None,
        }
    }
}

impl Package {
    /// The programs of every list, vertex first, then pixel, then geometry.
    pub fn programs(&self) -> impl Iterator<Item = &Program> {
        self.vertex.iter().chain(&self.pixel).chain(&self.geometry)
    }
}

impl FieldTable for ShaderPackage {
    fn field_table(layout: Layout) -> Vec<FieldRow> {
        crate::shader::fields::package(layout)
    }
}

impl Resource for ShaderPackage {
    const CLASS: &'static str = "rShaderPackage";
    const EXTENSION: &'static str = "spkg";
    const PS4: Ps4Route = Ps4Route::Direct;
    const SEASON2_VERSION: Option<u32> = Some(crate::core::version16(VERSION));

    fn parse(bytes: &[u8], ctx: Ctx) -> Result<Parsed<Self>, Error> {
        Ok(Parsed::whole(Self::read_file(bytes, ctx.layout)?, bytes))
    }

    fn emit(&self, ctx: Ctx) -> Result<Vec<u8>, Error> {
        self.write_file(ctx.layout)
    }

    fn version_status(&self) -> VersionStatus {
        match &self.data {
            PackageData::V36(_) => VersionStatus::Season2,
            PackageData::Unknown { version, .. } => VersionStatus::Unknown((*version).into()),
        }
    }
}
