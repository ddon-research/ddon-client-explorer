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
//! - the parameters, `nDraw::SHADER_PARAM` words, to `resources`: each shader's `params` is
//!   the index of its first, and the load copies them whole without reading one;
//! - `resource_num` `SO_HANDLE`s;
//! - `ia_num` `nDraw::SHADER_INPUT`s: four `SO_HANDLE`s, `crc`, and `playout`, which the load
//!   fills (0 in the file; on the PS4 after four bytes of padding);
//! - `vs_num`, `ps_num` and `gs_num` `nDraw::SHADER_CODE`s: a word of `reserved:1`,
//!   `compiled:1`, `regcount:8` and `codesize:22`, `crc`, and `pcode`, the program's offset in
//!   the body (pointer-wide);
//! - `table_num` `SHADER_TABLE`s: `id` (`u64`), `next`, and a word of `index:31` and
//!   `conflict:1`.
//!
//! The body is the programs, each list's in its order, one after another. The shaders are
//! read field by field ([`Shader`], whose PC form is not the PS4's). The writer lays the

pub mod hlsl;
pub mod key;
pub mod program;
mod shader;
pub mod sm3;
pub mod synth;

use crate::core::model;
use crate::core::{
    Bits, FieldTable, KNOWN_VERSION, Parsed, Ps4Route, Ps4Zeros, ReadContext, Resource, Rest,
    VersionStatus, Word, at, bit_field, emit_binrw, pack_bits, parse_binrw, position, refused,
    stream_end,
};
use crate::shader::{count_at, expect_at, read_bytes};
use crate::{Error, FieldRow, Layout, SEASON1_TO_2, VersionInfo, wide};
use binrw::{BinRead, BinResult, BinWrite, Endian, binrw};
pub use shader::{ProgramIndex, Shader, ShaderId, TABLE_PAST_THE_LISTS, UNKNOWN_SHADER_ID};
use std::io::{Read, Seek, Write};

/// `magic`, `SPK\0`.
pub const MAGIC: u32 = 0x004b_5053;
/// `rShaderPackage::DATA_VERSION`.
pub const VERSION: u16 = 36;
/// `rShaderPackage::TABLE_SIZE`: the hash table's buckets.
pub const TABLE_SIZE: usize = 4096;

/// What a refusal names for the parameters.
const PARAMS: &str = "the parameters";

/// The refusal of parameters that are not whole `nDraw::SHADER_PARAM` words.
pub const PARAMS_NOT_WORDS: Error = Error::Invalid {
    what: PARAMS,
    why: "they are not whole 4-byte nDraw::SHADER_PARAM words",
};

/// What a refusal names for a program whose `codesize` runs past the body.
pub const PROGRAM_PAST_BODY: &str = "a program";

/// A shader package: `magic`, `shader_version`, then the version that selects its layout.
#[binrw]
#[brw(little, magic = 0x004b_5053_u32, import_raw(ctx: ReadContext))]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ShaderPackage {
    /// `shader_version`, the effect file's.
    pub shader_version: u32,
    #[brw(args_raw = ctx)]
    pub data: PackageData,
}

/// The file after `shader_version`.
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub enum PackageData {
    /// `rShaderPackage::DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 36u16)]
    V36(#[brw(args_raw = ctx)] Package),
    /// Another version, with no layout here, kept as bytes.
    Unknown {
        #[br(assert(version != VERSION, KNOWN_VERSION))]
        version: u16,
        bytes: Rest,
    },
}

/// Version 36's counts, core and programs.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Package {
    /// `ptable`: each bucket's first table entry.
    pub buckets: Vec<u64>,
    /// The `shader_num` `nDraw::SHADER`s.
    pub shaders: Vec<Shader>,
    /// `params`: the `nDraw::SHADER_PARAM` words, each shader's from its `params` index. A
    /// word is the shader stage's constant, sampler or texture binding (`slot:6`, `index:10`
    /// and `size:16` in the PS4 layout); the load copies the list whole without reading one.
    pub params: Vec<u32>,
    /// `resources`: object references for each shader's `resources..resources + resource_num`
    /// slice. PC entries are direct `Effect::objects` indices (`raw >> 12 == 0`); entries with
    /// non-zero top 20 bits are `SO_HANDLE`s resolved by object id.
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
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShaderInput {
    /// `layouts`: the effect file's input-layout handles.
    pub layouts: [u32; 4],
    pub crc: u32,
}

/// `nDraw::SHADER_CODE` and its program.
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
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
    #[schemars(extend("x-edit" = {"kind": "payload", "route": "shader pack"}))]
    pub code: Vec<u8>,
}

/// `rShaderPackage::SHADER_TABLE`: one entry of the hash table.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

impl ShaderTable {
    /// Returns the typed [`ShaderId`] for this table entry.
    pub const fn shader_id(&self) -> ShaderId {
        ShaderId(self.id)
    }
}

/// The core's seven list pointers, in the file's order.
const LISTS: usize = 7;
/// The lists' names, in the file's order.
const LIST_NAMES: [&str; LISTS] = [
    "params",
    "resources",
    "ia_list",
    "vs_list",
    "ps_list",
    "gs_list",
    "tables",
];

/// The header's counts and sizes after `version`.
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
struct Counts {
    shader_num: u16,
    vs_num: u16,
    ps_num: u16,
    gs_num: u16,
    ia_num: u16,
    table_num: u32,
    resource_num: u32,
    body_size: u32,
    #[brw(args_raw = ctx)]
    body_offset: Word,
}

/// The header's bytes after `version`, to `body_offset` (0x16 bytes and a pointer).
const COUNTS: u64 = 0x16;

/// `nDraw::SHADER_INPUT` as the file holds it.
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
struct InputRecord {
    layouts: [u32; 4],
    crc: u32,
    #[brw(args_raw = ctx)]
    padding: Ps4Zeros<4>,
    /// `playout`, which the load fills: 0 in the file.
    #[brw(args_raw = ctx)]
    playout: Word,
}

/// `nDraw::SHADER_CODE` as the file holds it.
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
struct CodeRecord {
    /// `reserved:1`, `compiled:1`, `regcount:8`, `codesize:22`.
    bits: u32,
    crc: u32,
    #[brw(args_raw = ctx)]
    pcode: Word,
}

/// `rShaderPackage::SHADER_TABLE` as the file holds it.
#[binrw]
#[brw(little)]
struct TableRecord {
    id: u64,
    next: u32,
    /// `index:31`, `conflict:1`.
    bits: u32,
}

/// `nDraw::SHADER_INPUT`'s width in `layout`.
const fn input_width(layout: Layout) -> u64 {
    match layout {
        Layout::Pc => 0x18,
        Layout::Ps4 => 0x20,
    }
}

/// `nDraw::SHADER_CODE`'s width in `layout`.
const fn code_width(layout: Layout) -> u64 {
    match layout {
        Layout::Pc => 0xc,
        Layout::Ps4 => 0x10,
    }
}

/// `SHADER_TABLE`'s width.
const TABLE_WIDTH: u64 = 0x10;

/// A `SHADER_CODE` as the file holds it, with where its `pcode` is.
struct Code {
    program: Program,
    size: u64,
    at: u64,
    pcode: u64,
}

impl BinRead for Package {
    type Args<'a> = ReadContext;

    fn read_options<R: Read + Seek>(
        reader: &mut R,
        _: Endian,
        ctx: ReadContext,
    ) -> BinResult<Self> {
        let counts = Counts::read_le_args(reader, ctx)?;
        let core = position(reader)?;
        let end = stream_end(reader)?;
        let max_cap = |count: u64, elem: u64, here: u64| {
            usize::try_from(count.min(end.saturating_sub(here) / elem)).unwrap_or(0)
        };
        let width = wide(ctx.pointer_width());
        let mut lists = [0u64; LISTS];
        for list in &mut lists {
            *list = Word::read_le_args(reader, ctx)?.0;
        }
        let mut buckets = Vec::with_capacity(TABLE_SIZE);
        for _ in 0..TABLE_SIZE {
            buckets.push(Word::read_le_args(reader, ctx)?.0);
        }
        let [_, resources, ..] = lists;
        // Each list starts where the one before it ends, at the offset the core holds for it.
        let placed = |reader: &mut R, slot: usize| -> BinResult<()> {
            let here = position(reader)?;
            expect_at(
                LIST_NAMES[slot],
                core + width * wide(slot),
                lists[slot],
                here.saturating_sub(core),
            )
        };
        let mut shaders = Vec::with_capacity(usize::from(counts.shader_num));
        for _ in 0..counts.shader_num {
            shaders.push(Shader::read_le_args(reader, ctx)?);
        }
        placed(reader, 0)?;
        let here = position(reader)?;
        let params = read_params(reader, core.saturating_add(resources).saturating_sub(here))?;
        placed(reader, 1)?;
        let handles_here = position(reader)?;
        let mut handles = Vec::with_capacity(max_cap(counts.resource_num.into(), 4, handles_here));
        for _ in 0..counts.resource_num {
            handles.push(u32::read_le(reader)?);
        }
        placed(reader, 2)?;
        let ia_here = position(reader)?;
        let mut inputs = Vec::with_capacity(max_cap(
            counts.ia_num.into(),
            input_width(ctx.layout()),
            ia_here,
        ));
        for _ in 0..counts.ia_num {
            let record = InputRecord::read_le_args(reader, ctx)?;
            expect_at("playout", position(reader)? - width, record.playout.0, 0)?;
            inputs.push(ShaderInput {
                layouts: record.layouts,
                crc: record.crc,
            });
        }
        let code_elem = code_width(ctx.layout());
        let mut codes = Vec::with_capacity(3);
        for (slot, count) in [(3, counts.vs_num), (4, counts.ps_num), (5, counts.gs_num)] {
            placed(reader, slot)?;
            let code_here = position(reader)?;
            let mut programs = Vec::with_capacity(max_cap(count.into(), code_elem, code_here));
            for _ in 0..count {
                programs.push(read_code(reader, ctx)?);
            }
            codes.push(programs);
        }
        placed(reader, 6)?;
        let tables = read_tables(reader, counts.table_num, end)?;
        expect_at("body_offset", 0x20, counts.body_offset.0, position(reader)?)?;
        let mut lists = read_body(reader, codes, counts.body_size, end)?.into_iter();
        Ok(Self {
            buckets,
            shaders,
            params,
            resources: handles,
            inputs,
            vertex: lists.next().unwrap_or_default(),
            pixel: lists.next().unwrap_or_default(),
            geometry: lists.next().unwrap_or_default(),
            tables,
        })
    }
}

fn read_tables<R: Read + Seek>(
    reader: &mut R,
    table_num: u32,
    end: u64,
) -> BinResult<Vec<ShaderTable>> {
    let here = position(reader)?;
    let cap = usize::try_from(u64::from(table_num).min(end.saturating_sub(here) / TABLE_WIDTH))
        .unwrap_or(0);
    let mut tables = Vec::with_capacity(cap);
    for _ in 0..table_num {
        let record = TableRecord::read_le(reader)?;
        tables.push(ShaderTable {
            id: record.id,
            next: record.next,
            index: bit_field(record.bits, 0, 31),
            conflict: bit_field::<u8>(record.bits, 31, 1) != 0,
        });
    }
    Ok(tables)
}

/// `size` bytes of `nDraw::SHADER_PARAM` words, refused unless they are whole words.
fn read_params<R: Read + Seek>(reader: &mut R, size: u64) -> BinResult<Vec<u32>> {
    let here = position(reader)?;
    let bytes = read_bytes(reader, size, PARAMS)?;
    let (words, rest) = bytes.as_chunks::<4>();
    if !rest.is_empty() {
        return Err(refused(here, PARAMS_NOT_WORDS));
    }
    Ok(words.iter().map(|word| u32::from_le_bytes(*word)).collect())
}

fn read_code<R: Read + Seek>(reader: &mut R, ctx: ReadContext) -> BinResult<Code> {
    let record = CodeRecord::read_le_args(reader, ctx)?;
    Ok(Code {
        program: Program {
            reserved: bit_field::<u8>(record.bits, 0, 1) != 0,
            compiled: bit_field::<u8>(record.bits, 1, 1) != 0,
            regcount: bit_field(record.bits, 2, 8),
            crc: record.crc,
            code: Vec::new(),
        },
        size: bit_field::<u32>(record.bits, 10, 22).into(),
        at: position(reader)? - wide(ctx.pointer_width()),
        pcode: record.pcode.0,
    })
}

/// The body: each list's programs in turn, each at the `pcode` its entry names, `body_size`
/// bytes in all.
fn read_body<R: Read + Seek>(
    reader: &mut R,
    codes: Vec<Vec<Code>>,
    body_size: u32,
    end: u64,
) -> BinResult<Vec<Vec<Program>>> {
    let mut offset = 0u64;
    let mut pos = position(reader)?;
    let mut lists = Vec::with_capacity(codes.len());
    for programs in codes {
        let mut read = Vec::with_capacity(programs.len());
        for mut code in programs {
            expect_at("pcode", code.at, code.pcode, offset)?;
            if pos.saturating_add(code.size) > end {
                return Err(refused(
                    pos,
                    Error::Truncated {
                        what: PROGRAM_PAST_BODY,
                        at: at(pos),
                    },
                ));
            }
            let mut bytes = vec![0; at(code.size)];
            reader.read_exact(&mut bytes).map_err(binrw::Error::Io)?;
            code.program.code = bytes;
            pos += code.size;
            offset += code.size;
            read.push(code.program);
        }
        lists.push(read);
    }
    expect_at("body_size", 0x1c, body_size.into(), offset)?;
    Ok(lists)
}

impl BinWrite for Package {
    type Args<'a> = ReadContext;

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        _: Endian,
        ctx: ReadContext,
    ) -> BinResult<()> {
        let layout = ctx.layout();
        let width = wide(ctx.pointer_width());
        let start = position(writer)?;
        if self.buckets.len() != TABLE_SIZE {
            return Err(refused(
                start,
                Error::Invalid {
                    what: "ptable",
                    why: "it has 4096 buckets",
                },
            ));
        }
        let core = start + COUNTS + width;
        let shaders = wide(LISTS + TABLE_SIZE) * width;
        let params = shaders + shader::shader_width(layout) * wide(self.shaders.len());
        let resources = params + 4 * wide(self.params.len());
        let ia = resources + 4 * wide(self.resources.len());
        let vs = ia + input_width(layout) * wide(self.inputs.len());
        let ps = vs + code_width(layout) * wide(self.vertex.len());
        let gs = ps + code_width(layout) * wide(self.pixel.len());
        let tables = gs + code_width(layout) * wide(self.geometry.len());
        let body_offset = core + tables + TABLE_WIDTH * wide(self.tables.len());
        let body_size: usize = self.programs().map(|program| program.code.len()).sum();
        Counts {
            shader_num: count_at(writer, self.shaders.len(), "shader_num")?,
            vs_num: count_at(writer, self.vertex.len(), "vs_num")?,
            ps_num: count_at(writer, self.pixel.len(), "ps_num")?,
            gs_num: count_at(writer, self.geometry.len(), "gs_num")?,
            ia_num: count_at(writer, self.inputs.len(), "ia_num")?,
            table_num: count_at(writer, self.tables.len(), "table_num")?,
            resource_num: count_at(writer, self.resources.len(), "resource_num")?,
            body_size: count_at(writer, body_size, "body_size")?,
            body_offset: Word(body_offset),
        }
        .write_le_args(writer, ctx)?;
        for list in [params, resources, ia, vs, ps, gs, tables] {
            Word(list).write_le_args(writer, ctx)?;
        }
        for bucket in &self.buckets {
            Word(*bucket).write_le_args(writer, ctx)?;
        }
        for shader in &self.shaders {
            shader.write_le_args(writer, ctx)?;
        }
        self.params.write_le(writer)?;
        self.resources.write_le(writer)?;
        for input in &self.inputs {
            InputRecord {
                layouts: input.layouts,
                crc: input.crc,
                padding: Ps4Zeros,
                playout: Word(0),
            }
            .write_le_args(writer, ctx)?;
        }
        let mut pcode = 0u64;
        for program in self.programs() {
            write_code(writer, program, pcode, ctx)?;
            pcode += wide(program.code.len());
        }
        for table in &self.tables {
            write_table(writer, table)?;
        }
        for program in self.programs() {
            writer.write_all(&program.code).map_err(binrw::Error::Io)?;
        }
        Ok(())
    }
}

fn write_table<W: Write + Seek>(writer: &mut W, table: &ShaderTable) -> BinResult<()> {
    let here = position(writer)?;
    let bits = pack_bits(&[
        Bits {
            name: "a table's index",
            value: table.index,
            width: 31,
        },
        Bits {
            name: "a table's conflict",
            value: table.conflict.into(),
            width: 1,
        },
    ])
    .map_err(|error| refused(here, error))?;
    TableRecord {
        id: table.id,
        next: table.next,
        bits,
    }
    .write_le(writer)
}

fn write_code<W: Write + Seek>(
    writer: &mut W,
    program: &Program,
    pcode: u64,
    ctx: ReadContext,
) -> BinResult<()> {
    let here = position(writer)?;
    let size: u32 = count_at(writer, program.code.len(), "codesize")?;
    let bits = pack_bits(&[
        Bits {
            name: "reserved",
            value: program.reserved.into(),
            width: 1,
        },
        Bits {
            name: "compiled",
            value: program.compiled.into(),
            width: 1,
        },
        Bits {
            name: "regcount",
            value: program.regcount.into(),
            width: 8,
        },
        Bits {
            name: "codesize",
            value: size,
            width: 22,
        },
    ])
    .map_err(|error| refused(here, error))?;
    CodeRecord {
        bits,
        crc: program.crc,
        pcode: Word(pcode),
    }
    .write_le_args(writer, ctx)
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
    const VERSIONS: &'static [VersionInfo] = &[VersionInfo {
        word: crate::core::version16(VERSION),
        builds: SEASON1_TO_2,
        source: module_path!(),
    }];

    fn parse(bytes: &[u8], ctx: &ReadContext) -> Result<Parsed<Self>, Error> {
        parse_binrw(bytes, *ctx, Self::CLASS)
    }

    fn emit(&self, ctx: &ReadContext) -> Result<Vec<u8>, Error> {
        emit_binrw(self, *ctx)
    }

    fn version_status(&self, ctx: &ReadContext) -> VersionStatus {
        match &self.data {
            PackageData::V36(_) => VersionStatus::of_cited(SEASON1_TO_2, ctx),
            PackageData::Unknown { version, .. } => VersionStatus::Uncited((*version).into()),
        }
    }
}
