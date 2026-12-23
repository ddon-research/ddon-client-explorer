# PS4 `rShader2` (`.mfx`) 64-bit Loader Layout Audit

**Target Database**: Private read-only copy `D:/ddon-client-explorer/target/ida/ps4-02020005-mfx/DDOORBIS.elf.i64` (copied from `D:\research\DDON-binaries\IDA9.5\PS4_DDON_02020005_2016_12_21\DDOORBIS.elf.i64`, 64-bit x86-64 ELF, image base `0x0`, input SHA-256 `4236f598acc8f15893181455ed195e39dfa4dbfda4eeda8b56fcbd82312c63c0` verified by `private_copy.py`), opened read-only via headless IDA 9.5 (`idapro`) with `run_auto_analysis=False`, closed with `save=False`, and deleted after audit.

**Cross-Checked Functions**:
- `rShader2::load` (`0x11dff10..0x11e0292`, switch jump table `jpt_11E0079` at `0x11e0294`)
- `rShader2::mapVariables` (`0x11dfe30..0x11dff0c`)
- `rShader2::mapStatement` (`0x11dfc10..0x11dfe04`, switch jump table `jpt_11DFC59` at `0x11dfe04`)
- `rShader2::mapInitValues` (`0x11df980`)
- `rShader2::freeVariable` (`0x11df770`), `rShader2::freeStatement` (`0x11df800`), `rShader2::clear` (`0x11df3c0`)
- `sShader2::initShader` (`0x127acc0`), `sShader2::initObjectTable` (`0x127c1a0`)
- `nDraw::SamplerState::SamplerState` (`0x1349580`), `nDraw::RasterizerState::RasterizerState` (`0x115d950`), `nDraw::BlendState::BlendState` (`0x1159a50`), `nDraw::DepthStencilState::DepthStencilState` (`0x115b7f0`)

**Cross-Checked Rust Code**:
- `crates/ddon-schema/src/shader.rs`
- `crates/ddon-schema/src/shader/{object,records,states,flat,structure,technique,function,statement,statement_codec}.rs`

> **Environment / Sample Availability Note**:
> No PS4 `.mfx` sample files exist on this host (only PC builds `DDON_02030004`, `DDON_02030010`, `DDON_03040008`). Every struct size, field offset, bitfield, pointer width, alignment, and padding slot below is proven directly from `DDOORBIS.elf.i64` DWARF-derived local types and verified against disassembly of `rShader2::load`, `mapVariables`, `mapStatement`, and `sShader2::initShader`. Runtime **byte values** written into padding slots and exact **stream adjacency/alignment** emitted by Capcom's offline PS4 `.mfx` compiler **cannot** be determined from the loader alone and are flagged explicitly in §11 and §12.

---

## 0. Summary Table: PS4 64-bit Struct Sizes, Alignments & Padding

| Struct | `sizeof` | `effalign` | Last Field End | Tail Pad | Interior Pad Fields |
|---|---|---|---|---|---|
| `rShader2::HEADER` | `0x20` (32) | 8 | `0x20` | 0 | none (flexible `pobjects[1]` at `+0x18`) |
| `nDraw::OBJECT` | `0x28` (40) | 8 | `0x28` | 0 | `+0x1c` `u32 padding1` |
| `nDraw::VARIABLE` | `0x30` (48) | 8 | `0x30` | 0 | `+0x1c` `u32 padding1` |
| `nDraw::CBUFFER` | `0x40` (64) | 8 | `0x40` | 0 | none beyond `OBJECT` |
| `nDraw::INPUTLAYOUT` | `0x48` (72) | 8 | `0x48` | 0 | `+0x2c` `u32 padding1` (flexible `elements[1]` at `+0x38`) |
| `nDraw::INPUT_ELEMENT` | `0x10` (16) | 8 | `0x10` | 0 | `+0x0c` `u32 padding1` |
| `nDraw::TEXTURE` | `0x40` (64) | 8 | `0x3c` | **4** | **`+0x3c..+0x40` implicit tail pad** |
| `nDraw::SAMPLER_DESC` | **`0x38` (56)** | 8 | `0x38` | 0 | **`+0x08` `u32 padding1`, `+0x14` implicit 4B align pad, `+0x18` `u64 padding2`, `+0x20` `u64 padding3`** |
| `nDraw::SAMPLER_STATE` | `0x60` (96) | 8 | `0x60` | 0 | `OBJECT` (`0x28`) + `SAMPLER_DESC` (`0x38`) |
| `nDraw::RASTERIZER_DESC` | `0x10` (16) | 4 | `0x10` | 0 | none (21 unused bits in word 0) |
| `nDraw::RASTERIZER_STATE` | `0x38` (56) | 8 | `0x38` | 0 | `OBJECT` (`0x28`) + `RASTERIZER_DESC` (`0x10`) |
| `nDraw::BLEND_DESC` | `0x10` (16) | 4 | `0x0f` | 1 | `wmask[8]` at `+0x07`; byte `+0x0f` unused tail pad |
| `nDraw::BLEND_STATE` | `0x38` (56) | 8 | `0x38` | 0 | `OBJECT` (`0x28`) + `BLEND_DESC` (`0x10`) |
| `nDraw::DEPTHSTENCIL_DESC` | `0x08` (8) | 4 | `0x07` | 1 | byte `+0x07` unused (top 8 bits of word 1) |
| `nDraw::DEPTHSTENCIL_STATE` | `0x30` (48) | 8 | `0x30` | 0 | `OBJECT` (`0x28`) + `DEPTHSTENCIL_DESC` (`0x08`) |
| `nDraw::STRUCT` | `0x38` (56) | 8 | `0x38` | 0 | `+0x2c` `u32 padding1` |
| `nDraw::TECHNIQUE` | `0x60` (96) | 8 | `0x60` | 0 | `+0x2c` `u32 padding1` (flexible `passes[1]` at `+0x30`) |
| `nDraw::PASS` | `0x30` (48) | 8 | `0x30` | 0 | none |
| `nDraw::FUNCTION` | `0x90` (144) | 8 | `0x90` | 0 | `+0x34` `u32 padding1` |
| `nDraw::ST_BASE` | `0x04` (4) | 4 | `0x04` | 0 | none |
| `nDraw::ST_BLOCK` | `0x10` (16) | 8 | `0x10` | 0 | `+0x04` `u32 padding1` |
| `nDraw::ST_DECLARATION` | `0x10` (16) | 8 | `0x10` | 0 | `+0x04` `u32 padding1` |
| `nDraw::ST_EXPRESSION` | `0x0c` (12) | 4 | `0x0c` | 0 | **`+0x04` `u32 padding1`** (`sequences[1]` at `+0x08`) |
| `nDraw::ST_IF` | `0x20` (32) | 8 | `0x20` | 0 | `+0x04` `u32 padding1` |
| `nDraw::ST_WHILE` | `0x18` (24) | 8 | `0x18` | 0 | `+0x04` `u32 padding1` |
| `nDraw::ST_FOR` | `0x20` (32) | 8 | `0x20` | 0 | `+0x04` `u32 padding1` |
| `nDraw::ST_DO` | `0x18` (24) | 8 | `0x18` | 0 | `+0x04` `u32 padding1` |
| `nDraw::ST_SWITCH` | `0x18` (24) | 8 | `0x18` | 0 | `+0x04` `u32 padding1` |
| `nDraw::ST_CASE` | `0x08` (8) | 4 | `0x08` | 0 | **none** (`s32 value` at `+0x04`) |
| `nDraw::ST_RETURN` | `0x10` (16) | 8 | `0x10` | 0 | `+0x04` `u32 padding1` |
| `nDraw::SQ_*` (all 14) | `0x04` (4) | 4 | `0x04` | 0 | identical to PC |

Also confirmed: `rShader2::HEADER` requires `magic == 0x0058464d` (`"MFX\0"`), `major_version == 0x4035` (`16437`), `minor_version == 33` (`0x21`). `rShader2::load` allocates the file buffer with 16-byte alignment (`Allocator->alloc(size, 16)` at `0x11dff45`) and iterates `v12 = 1 .. object_num - 1` (slot 0 is always skipped/null).

---

## 1. `nDraw::OBJECT` (confirmed `0x28` bytes)

Type `[42670]` `nDraw::OBJECT` (`size=0x28`, `effalign=8`, `tail_pad=0`):

| Offset | Size | Type | Field | Notes |
|---|---|---|---|---|
| `+0x00` | `0x08` | `MT_CTSTR` | `name` | String pool offset (64-bit), mapped via `string_pool + name` (`0x11e0006`) |
| `+0x08` | `0x08` | `MT_CTSTR` | `sname` | String pool offset (64-bit), mapped via `string_pool + sname` (`0x11e001d`) |
| `+0x10` | `0x04` | `u32` | `type:6` (`+0x10.0`), `attr:16` (`+0x10.6`), `annotation_num:10` (`+0x12.6`) | `rShader2::load` checks `type = word & 0x3f` (`0x11e005f`), `annotation_num = word >> 22` (`0x11e0051`) |
| `+0x14` | `0x02` | `u16` | `sindex` | `unsigned __int32 : 16` |
| `+0x16` | `0x02` | `u16` | `index` | `unsigned __int32 : 16` |
| `+0x18` | `0x04` | `u32` | `hash` | Object hash |
| `+0x1c` | `0x04` | `u32` | **`padding1`** | Never read by `rShader2::load` |
| `+0x20` | `0x08` | `nDraw::VARIABLE*` | `annotations` | File offset (64-bit), mapped via `mpHeader + annotations` (`0x11e0036`) |

**Comparison with `object.rs`**: Exact match (`ObjectRecord` places `padding: u32` at `+0x1c` and `annotations: Word` at `+0x20`, total `0x28`).

---

## 2. `OT_TEXTURE` (`nDraw::TEXTURE`)

Type `[51808]` `nDraw::TEXTURE` (`size=0x40`, `effalign=8`, `last_end=0x3c`, **`tail_pad=4`**). No separate `TEXTURE_DESC` type exists in `DDOORBIS.elf.i64`; `nDraw::TEXTURE` embeds `nDraw::OBJECT` directly.

| Offset (from `OBJECT`) | Body Offset (after `0x28`) | Size | Type | Field | Notes |
|---|---|---|---|---|---|
| `+0x00` | — | `0x28` | `nDraw::OBJECT` | base | |
| `+0x28` | `+0x00` | `0x04` | `u32` bitfield | `ttype:8` (`+0x28.0`), `dtype:8` (`+0x29.0`), `row_num:4` (`+0x2a.0`), `col_num:4` (`+0x2a.4`), `reserved:8` (`+0x2b.0`) | Note DWARF `ttype` is **8 bits**, not 4 |
| `+0x2c` | `+0x04` | `0x10` | `MtFloat4` | `null_value` | `{ f32 x, y, z, w; }` (4-byte aligned, NOT 16-byte aligned) |
| **`+0x3c`** | **`+0x14`** | **`0x04`** | **implicit pad** | *(tail padding)* | Rounds `0x3c` up to multiple of `effalign=8` (`0x40`) |

- `rShader2::load` (`jpt_11E0079` entry `OT=1` → `0x11e0260`): default no-op (no internal pointers past `OBJECT`).
- `sShader2::initShader` (`0x127acc0`, `case 1`): sets `mShaderStates[i].ivalue = 0; crc = 0;`.
- `nDraw::TEXTURE_TYPE` (`[65536]`): `TT_UNDEFINED=0`, `TT_1D=1`, `TT_2D=2`, `TT_3D=3`, `TT_1DARRAY=4`, `TT_2DARRAY=5`, `TT_CUBE=6`, `TT_CUBEARRAY=7`, `TT_2DMS=8`, `TT_2DMSARRAY=9`.

**Comparison with `flat.rs`**:
1. **Body size caveat**: PC `TEXTURE_DESC_SIZE` is `20` (`0x14`); PS4 `sizeof(nDraw::TEXTURE) - sizeof(nDraw::OBJECT)` is **`24` (`0x18`)** due to the 4-byte trailing struct pad at `+0x3c..+0x40`. Must confirm on a real PS4 `.mfx` whether the exporter wrote 20 or 24 bytes before `annotations` (and what fills `+0x3c..+0x40`).
2. **Bitfield doc caveat**: Rust `Texture` splits the first word as `ttype:4` + `bits:28`. Byte layout is identical, and all defined `TEXTURE_TYPE` values (`0..=9`) fit in 4 bits, so keeping the public struct intact preserves every bit verbatim via `ttype | (bits << 4)` — though semantically `dtype` is bits `8..16`, `row_num` `16..20`, `col_num` `20..24`, `reserved` `24..32`, and `ttype` is 8 bits (`0..8`).

---

## 3. `OT_SAMPLER` (3) & `OT_SAMPLERCMP` (10) (`nDraw::SAMPLER_STATE` / `nDraw::SAMPLER_DESC`)

Type `[51824]` `nDraw::SAMPLER_STATE` (`size=0x60`, `effalign=8`, `tail_pad=0`) = `nDraw::OBJECT` (`+0x00`, `0x28`) + `nDraw::SAMPLER_DESC desc` (`+0x28`, `0x38`).
Type `[42826]` `nDraw::SAMPLER_DESC` (**`size=0x38` = 56 bytes**, `effalign=8`, `tail_pad=0`):

| Offset (in `SAMPLER_DESC`) | Offset (from `OBJECT`) | Size | Type | Field | Notes |
|---|---|---|---|---|---|
| `+0x00` | `+0x28` | `0x04` | `u32` bitfield | `filter:8` (`+0x00.0`), `address_u:3` (`+0x01.0`), `address_v:3` (`+0x01.3`), `address_w:3` (`+0x01.6`), `max_aniso:5` (`+0x02.1`), `cmp_func:4` (`+0x02.6`) | Top 6 bits (`26..32`) unused |
| `+0x04` | `+0x2c` | `0x04` | `f32` | `lod_bias` | |
| **`+0x08`** | **`+0x30`** | **`0x04`** | **`u32`** | **`padding1`** | Explicit padding field; unused by `SamplerState` |
| `+0x0c` | `+0x34` | `0x04` | `f32` | `lod_min` | |
| `+0x10` | `+0x38` | `0x04` | `f32` | `lod_max` | |
| **`+0x14`** | **`+0x3c`** | **`0x04`** | **implicit pad** | *(alignment pad)* | Compiler pad aligning `u64 padding2` to `+0x18` |
| **`+0x18`** | **`+0x40`** | **`0x08`** | **`u64`** | **`padding2`** | Explicit 8-byte padding field; unused by `SamplerState` |
| **`+0x20`** | **`+0x48`** | **`0x08`** | **`u64`** | **`padding3`** | Explicit 8-byte padding field; unused by `SamplerState` |
| **`+0x28`** | **`+0x50`** | **`0x10`** | **`f32[4]`** | **`border_color`** | Ends at `+0x38` (object offset `+0x60`) |

- `rShader2::load` (`jpt_11E0079` entry `OT=3` → `0x11e0260`; `OT=10 > 9` → default `0x11e0260`): no-op.
- `sShader2::initShader` (`case 3`, `case 0xA`): passes `(const nDraw::SAMPLER_DESC *)&v5[1]` (`obj + 0x28`) to `nDraw::SamplerState::SamplerState` (`0x1349580`).
- `nDraw::SamplerState::SamplerState` (`0x1349580`): copies all 56 bytes verbatim into `this->mDesc` (including `padding1`, the 4-byte gap at `+0x14`, `padding2`, `padding3`), and only inspects the bitfield word (`+0x00`), `lod_bias` (`+0x04`), `lod_min` (`+0x0c`), `lod_max` (`+0x10`), and `border_color[0..4]` (`+0x28..+0x38`). Note `SamplerState::SamplerState` extracts `cmp_func` as `(word >> 22) & 0xf`.

**Comparison with `flat.rs`**:
- **Major difference**: PS4 `SAMPLER_DESC` is **56 bytes (`0x38`)**, NOT 32 bytes (PC) and NOT 44 bytes (three `u32` pads). There are **24 bytes** of padding between/around `lod_bias..lod_max` and `border_color`: `padding1: u32` at `+0x08`, implicit 4-byte align pad at `+0x14`, `padding2: u64` at `+0x18`, `padding3: u64` at `+0x20`.
- **Public API note**: `Sampler` in `flat.rs` holds no fields for `padding1`, `+0x14`, `padding2`, or `padding3`. If a PS4 `.mfx` file ever has non-zero bytes in any of those 24 bytes (e.g., `out.fill` or stale memory), `Sampler` cannot round-trip them without either verifying they are always `0` / `fill` or keeping such objects as `Kept`.

---

## 4. `OT_RASTERIZER` (6) (`nDraw::RASTERIZER_STATE` / `nDraw::RASTERIZER_DESC`)

Type `[51804]` `nDraw::RASTERIZER_STATE` (`size=0x38`, `effalign=8`, `tail_pad=0`) = `nDraw::OBJECT` (`+0x00`, `0x28`) + `nDraw::RASTERIZER_DESC desc` (`+0x28`, `0x10`).
Type `[42661]` `nDraw::RASTERIZER_DESC` (`size=0x10` = 16 bytes, `effalign=4`, `tail_pad=0`):

| Offset (in `RASTERIZER_DESC`) | Offset (from `OBJECT`) | Size | Type | Field |
|---|---|---|---|---|
| `+0x00` | `+0x28` | `0x04` | `u32` bitfield | `fill_mode:3` (`+0x00.0`), `cull_mode:3` (`+0x00.3`), `front_counter:1` (`+0x00.6`), `dclip_enable:1` (`+0x00.7`), `scissor_enable:1` (`+0x01.0`), `msaa_enable:1` (`+0x01.1`), `aline_enable:1` (`+0x01.2`); top 21 bits unused |
| `+0x04` | `+0x2c` | `0x04` | `s32` | `dbias` |
| `+0x08` | `+0x30` | `0x04` | `f32` | `dbias_clamp` |
| `+0x0c` | `+0x34` | `0x04` | `f32` | `dbias_slope` |

- `rShader2::load` (`OT=6` → `0x11e0260`): no-op.
- `sShader2::initShader` (`case 6`): passes `(const nDraw::RASTERIZER_DESC *)&v5[1]` (`obj + 0x28`) to `nDraw::RasterizerState::RasterizerState` (`0x115d950`).
- **Zero padding fields** — exact 16-byte match with PC `RasterizerRecord` in `flat.rs`!

*(Cross-check on `BLEND_STATE` / `DEPTHSTENCIL_STATE`)*:
- `nDraw::BLEND_STATE` (`[51805]`, `size=0x38`) = `OBJECT` (`0x28`) + `nDraw::BLEND_DESC` (`[42665]`, `size=0x10`, `wmask[8]` at `+0x07`, byte `+0x0f` tail pad). Matches `states.rs`.
- `nDraw::DEPTHSTENCIL_STATE` (`[51806]`, `size=0x30`) = `OBJECT` (`0x28`) + `nDraw::DEPTHSTENCIL_DESC` (`[42659]`, `size=0x08`, byte `+0x07` unused). Matches `states.rs`.

---

## 5. `nDraw::VARIABLE` (`0x30` bytes) & `rShader2::mapVariables` / `mapInitValues`

Type `[50825]` `nDraw::VARIABLE` (`size=0x30` = 48 bytes, `effalign=8`, `tail_pad=0`):

| Offset | Size | Type | Field |
|---|---|---|---|
| `+0x00` | `0x08` | `MT_CTSTR` | `name` (64-bit string pool offset) |
| `+0x08` | `0x04` | `u32` bitfield | `attr:19` (`+0x08.0`), `ctype:3` (`+0x0a.3`), `size:10` (`+0x0a.6`) |
| `+0x0c` | `0x04` | union | Value: `dtype:4`, `col_num:4`, `row_num:4`, `reserved:8`, `element_num:12`<br>Struct: `hstruct:12`, `padding4:8`, `padding:12`<br>Object: `padding2:12`, `otype:4`, `ttype:4`, `padding3:12` |
| `+0x10` | `0x08` | `MT_CTSTR` | `sname` (64-bit string pool offset) |
| `+0x18` | `0x04` | `u32` bitfield | `sindex:8` (`+0x18.0`), `offset:10` (`+0x19.0`), `svalue:6` (`+0x1a.2`), `annotation_num:8` (`+0x1b.0`) |
| `+0x1c` | `0x04` | `u32` | **`padding1`** (never read by `rShader2::mapVariables`) |
| `+0x20` | `0x08` | `nDraw::VARIABLE*` | `annotations` (64-bit file offset) |
| `+0x28` | `0x08` | `void*` | `pinitvalues` (64-bit file offset) |

**Verified in `rShader2::mapVariables` (`0x11dfe30`)**:
- Advances `rbx` by `0x30` (`48`) per variable (`0x11dfef4`).
- Maps `annotations` (`+0x20`) via `mpHeader + offset`.
- Maps `name` (`+0x00`) and `sname` (`+0x10`) via `string_pool + offset`.
- Maps `pinitvalues` (`+0x28`) via `mpHeader + offset`, and if non-null calls `rShader2::mapInitValues(this, pinitvalues, pval)` (`0x11dfecd`).
- Recurses on `(annotations, *(u8*)(pval + 0x1b))` (`0x11dfee8`).

**Verified in `rShader2::mapInitValues` (`0x11df980`)**:
- Computes `stride_words = ((word0 >> 22) / element_num)` (`0x11df9a4..0x11df9b9`).
- When `ctype` is `2..=4` (scalar/vector/matrix) and `dtype == 7` (string): iterates `stride_words >> 1` entries, reading and patching **64-bit** (`*(_QWORD *)&v12[2 * v13]`, `0x11dfa50`) string pool offsets.
- When `ctype == 5` (struct): recurses over `pobjects[hstruct]`'s `members` (`*(u64*)(v16 + 0x30)`) with stride **`0x30`** (`shl rdx, 4` × 3 = `48`, `0x11dfadd..0x11dfae1`) for `member_num = (*(u32*)(v16 + 0x28) >> 10) & 0xfff` (`0x11dfaed..0x11dfaf2`).
- **Comparison with `records.rs`**: `VariableRecord` matches every single field offset and size (`0x30`). Note `records.rs::Variable::read_list` enforces `annotations` immediately before `initial_values` with **no** alignment gap before `initial_values` — `mapVariables` does NOT check adjacency (it maps `pinitvalues` before recursing into `annotations`, but both are independent pointers). Real PS4 `.mfx` files must be checked to confirm `annotations` vs `initial_values` order and alignment (especially 8-byte alignment for string `pinitvalues`).

---

## 6. `OT_STRUCT` (8) (`nDraw::STRUCT`)

Type `[50964]` `nDraw::STRUCT` (`size=0x38` = 56 bytes, `effalign=8`, `tail_pad=0`):

| Offset | Body Offset (after `0x28`) | Size | Type | Field |
|---|---|---|---|---|
| `+0x00` | — | `0x28` | `nDraw::OBJECT` | base |
| `+0x28` | `+0x00` | `0x04` | `u32` bitfield | `size:10` (`+0x28.0`), `member_num:12` (`+0x29.2`), `rcount:10` (`+0x2a.6`) |
| **`+0x2c`** | **`+0x04`** | **`0x04`** | **`u32`** | **`padding1`** |
| `+0x30` | `+0x08` | `0x08` | `nDraw::VARIABLE*` | `members` (64-bit file offset) |

**Verified in `rShader2::load` (`0x11e01e7..0x11e0213`)**:
- Relocates `[rbx + 0x30]` via `mpHeader + offset`.
- Extracts `member_num = bextr([rbx + 0x28], start=10, len=12)` (`0x0c0a`).
- Calls `rShader2::mapVariables(this, members, member_num)`.
- **Matches `function.rs::struct_members`** (`at = Layout::Ps4 => 8`).

---

## 7. `OT_TECHNIQUE` (7) (`nDraw::TECHNIQUE`) & `nDraw::PASS`

Type `[51810]` `nDraw::TECHNIQUE` (`size=0x60` = 96 bytes including 1 flexible `PASS`, `effalign=8`, `tail_pad=0`):

| Offset | Body Offset (after `0x28`) | Size | Type | Field |
|---|---|---|---|---|
| `+0x00` | — | `0x28` | `nDraw::OBJECT` | base |
| `+0x28` | `+0x00` | `0x04` | `u32` bitfield | `pass_num:16` (`+0x28.0`), `segmentation:1` (`+0x2a.0`), `reserved2:15` (`+0x2a.1`) |
| **`+0x2c`** | **`+0x04`** | **`0x04`** | **`u32`** | **`padding1`** |
| `+0x30` | `+0x08` | `0x30 * pass_num` | `nDraw::PASS[]` | `passes` |

Type `[50742]` `nDraw::PASS` (**`size=0x30` = 48 bytes**, `effalign=8`, `tail_pad=0`):

| Offset (in `PASS`) | Size | Type | Field |
|---|---|---|---|
| `+0x00` | `0x04` | `SO_HANDLE` (`u32`) | `vs_handle` |
| `+0x04` | `0x04` | `SO_HANDLE` (`u32`) | `ps_handle` |
| `+0x08` | `0x04` | `SO_HANDLE` (`u32`) | `gs_handle` |
| `+0x0c` | `0x04` | `SO_HANDLE` (`u32`) | `hs_handle` |
| `+0x10` | `0x04` | `SO_HANDLE` (`u32`) | `ds_handle` |
| `+0x14` | `0x04` | `SO_HANDLE` (`u32`) | `cs_handle` |
| `+0x18` | `0x04` | union (`u32`) | `blend:10`, `rasterizer:10`, `depthstencil:12` / `u32 states` |
| `+0x1c` | `0x02` | `u16` | `technique` |
| `+0x1e` | `0x02` | `u16` | `annotation_num` |
| `+0x20` | `0x08` | `MT_CTSTR` | `name` (64-bit string pool offset) |
| `+0x28` | `0x08` | `nDraw::VARIABLE*` | `annotations` (64-bit file offset) |

**Verified in `rShader2::load` (`0x11e0165..0x11e01e5`)**:
- Checks `pass_num = *(u16*)(rbx + 0x28)`.
- `r13 = rbx + 0x30` (skips `padding1` at `+0x2c`).
- Loop stride `rax = (r14 + r14 * 2) << 4 = 0x30 * r14` (48 bytes).
- Relocates `name` at `r13 + rax + 0x20` via `string_pool + offset`.
- Relocates `annotations` at `r13 + rax + 0x28` via `mpHeader + offset`.
- Calls `rShader2::mapVariables(this, annotations, *(u16*)(r13 + rax + 0x1e))`.

**Comparison with `technique.rs`**: PC `PASS` is 40 bytes (`name` u32 at `+0x20`, `annotations` u32 at `+0x24`); PS4 `PASS` is **48 bytes** (`name` u64 at `+0x20`, `annotations` u64 at `+0x28`), preceded by `padding1: u32` at `+0x2c` after the technique header word.

---

## 8. `OT_FUNCTION` (2) (`nDraw::FUNCTION`)

Type `[51807]` `nDraw::FUNCTION` (`size=0x90` = 144 bytes, `effalign=8`, `tail_pad=0`):

| Offset | Body Offset (after `0x28`) | Size | Type | Field |
|---|---|---|---|---|
| `+0x00` | — | `0x28` | `nDraw::OBJECT` | base |
| `+0x28` | `+0x00` | `0x04` | `u32` bitfield | `argument_num:8`, `local_num:12`, `immediate_num:12` |
| `+0x2c` | `+0x04` | `0x04` | `u32` bitfield | `object_num:10`, `depend_num:9`, `direct_call:1`, `attrtype:4`, `attrcount:8` |
| `+0x30` | `+0x08` | `0x04` | `u32` bitfield | `domain:2`, `partitioning:3`, `output_topology:2`, `maxtessfactor:13`, `patchconstant_func:12` |
| **`+0x34`** | **`+0x0c`** | **`0x04`** | **`u32`** | **`padding1`** |
| `+0x38` | `+0x10` | `0x08` | `nDraw::VARIABLE*` | `locals` |
| `+0x40` | `+0x18` | `0x08` | `u32*` | `immediates` |
| `+0x48` | `+0x20` | `0x08` | `nDraw::ST_BASE*` | `pstatement` |
| `+0x50` | `+0x28` | `0x08` | `u16*` | `objects` |
| `+0x58` | `+0x30` | `0x08` | `u16*` | `depends` |
| `+0x60` | `+0x38` | `0x30` | `nDraw::VARIABLE` | `ret` (inline return variable) |

**Verified in `rShader2::load` (`0x11e00b9..0x11e0160`)**:
- Relocates `locals` (`+0x38`), calls `mapVariables(this, locals, bextr([rbx+0x28], 8, 12))`.
- Relocates `immediates` (`+0x40`), `objects` (`+0x50`), `depends` (`+0x58`).
- Relocates `pstatement` (`+0x48`), calls `mapStatement(this, pstatement)`.
- Calls `mapVariables(this, rbx + 0x60, 1)` for inline `ret`.
- **Matches `function.rs`** (`pointers(Layout::Ps4) == 0x10`, `RET` starts at `0x10 + 5*8 = 0x38` body / `0x60` object offset, `variable_width(Layout::Ps4) == 0x30`).
- **Stream order & alignment caveat**: `rShader2::load` does NOT enforce stream order or alignment of `locals`, `immediates`, `objects`, `depends`, `pstatement`, or object annotations (unlike PC `FunctionObject::read` which asserts `ret → locals → immediates → objects (align 4) → depends (align 4) → pstatement → annotations`). Note `objects` and `depends` are `u16*` arrays; on PS4 they might be aligned to 4 or 8 bytes — unverified without a PS4 `.mfx` file.

*(Also cross-checked `OT_CBUFFER` (0) and `OT_INPUTLAYOUT` (9))*:
- `nDraw::CBUFFER` (`[51295]`, `size=0x40`): `OBJECT` (`0x28`), `size:16`/`variable_num:16` (`+0x28`), `crc` (`+0x2c`), `variables*` (`+0x30`), `pinitvalues*` (`+0x38`). Verified in `rShader2::load` (`0x11e007b..0x11e00b4`).
- `nDraw::INPUTLAYOUT` (`[51809]`, `size=0x48`): `OBJECT` (`0x28`), `element_num:16`/`stride:16` (`+0x28`), `padding1` (`+0x2c`), `pdefaultvalues*` (`+0x30`), `elements[1]` (`+0x38`). `nDraw::INPUT_ELEMENT` (`[44171]`, `size=0x10`): `sname*` (`+0x00`), bitfield word (`+0x08`), `padding1` (`+0x0c`). Verified in `rShader2::load` (`0x11e0215..0x11e025e`) and `sShader2::initShader` (`case 9`).

---

## 9. `rShader2::mapStatement` (`0x11dfc10`) — Statements (`ST_*`)

All statement structs are from `nDraw::STATEMENT_TYPE` (`[66021]`). Every statement begins with a 32-bit header word whose low 4 bits (`& 0xf`) are `type`.

| `type` | Enum Name | Struct (`sizeof`, `effalign`) | `+0x00` Header Word | `+0x04` | `+0x08+` Fields | `mapStatement` Behavior (`jpt_11DFC59`) |
|---|---|---|---|---|---|---|
| `0` | `STT_UNDEFINED` | — | — | — | — | default no-op |
| `1` | `STT_BLOCK` | `nDraw::ST_BLOCK` (`0x10`, 8) | `type:4`, `attrtype:4`, `attrcount:8`, `statement_num:16` | `u32 padding1` | `+0x08`: `ST_BASE* statements[statement_num]` | `0x11dfd1f`: if `word >= 0x10000`, loops `0..*(u16*)(p+2)`, relocates `[p+i*8+8]`, recurses |
| `2` | `STT_DECLARATION` | `nDraw::ST_DECLARATION` (`0x10`, 8) | `type:4`, `variable:14`, `reserved:14` | `u32 padding1` | `+0x08`: `ST_EXPRESSION* pinitializer` | `0x11dfc90`: relocates `[p+8]`, tail-loops on it |
| `3` | `STT_EXPRESSION` | `nDraw::ST_EXPRESSION` (`0x0c`, 4) | `type:4`, `sequence_num:28` | **`u32 padding1`** | `+0x08`: `SQ_BASE sequences[sequence_num]` (4B each) | default no-op |
| `4` | `STT_IF` | `nDraw::ST_IF` (`0x20`, 8) | `type:4`, `attrtype:4`, `attrcount:8`, `reserved:16` | `u32 padding1` | `+0x08`: `pcondition*`, `+0x10`: `pthen*`, `+0x18`: `pelse*` | `0x11dfcae`: relocates `+0x10`, `+0x18`, `+0x08`; recurses `pthen`, `pelse`, tail-loops `pcondition` |
| `5` | `STT_WHILE` | `nDraw::ST_WHILE` (`0x18`, 8) | `type:4`, `attrtype:4`, `attrcount:8`, `reserved:16` | `u32 padding1` | `+0x08`: `pcondition*`, `+0x10`: `pstatement*` | `0x11dfc5b`: relocates `+0x10`, `+0x08`; recurses `pstatement`, tail-loops `pcondition` |
| `6` | `STT_FOR` | `nDraw::ST_FOR` (`0x20`, 8) | `type:4`, `attrtype:4`, `attrcount:8`, `initializer_num:8`, `iterator_num:8` | `u32 padding1` | `+0x08`: `pcondition*`, `+0x10`: `pstatement*`, `+0x18`: `psubstatement[init + iter]` | `0x11dfd67`: relocates `+0x10`, `+0x08`; recurses both; then loops `0..(init+iter)` relocating `[p+i*8+0x18]` and recursing |
| `7` | `STT_DO` | `nDraw::ST_DO` (`0x18`, 8) | `type:4`, `attrtype:4`, `attrcount:8`, `reserved:16` | `u32 padding1` | `+0x08`: `pcondition*`, `+0x10`: `pstatement*` | `0x11dfc5b` (shared with `5`, `8`) |
| `8` | `STT_SWITCH` | `nDraw::ST_SWITCH` (`0x18`, 8) | `type:4`, `attrtype:4`, `attrcount:8`, `reserved:16` | `u32 padding1` | `+0x08`: `pselector*`, `+0x10`: `pstatement*` | `0x11dfc5b` (shared with `5`, `7`) |
| `9` | `STT_CASE` | `nDraw::ST_CASE` (`0x08`, 4) | `type:4`, `reserved:27`, `bdefault:1` | **`s32 value` (NO pad)** | — | default no-op |
| `10` | `STT_BREAK` | `nDraw::ST_BASE` (`0x04`, 4) | `type:4`, `reserved:28` | *(none in struct)* | — | default no-op |
| `11` | `STT_RETURN` | `nDraw::ST_RETURN` (`0x10`, 8) | `type:4`, `reserved:28` | `u32 padding1` | `+0x08`: `ST_EXPRESSION* pstatement` | `0x11dfc90` (shared with `2`) |
| `12` | `STT_CONTINUE` | `nDraw::ST_BASE` (`0x04`, 4) | `type:4`, `reserved:28` | *(none in struct)* | — | default no-op (`> 11` → `ja def_11DFC59`) |
| `13` | `STT_DISCARD` | `nDraw::ST_BASE` (`0x04`, 4) | `type:4`, `reserved:28` | *(none in struct)* | — | default no-op (`> 11` → `ja def_11DFC59`) |

**Key findings for `statement.rs` / `statement_codec.rs`**:
- `ST_EXPRESSION` **does** have `u32 padding1` at `+0x04` and `sequences[]` starts at `+0x08` (`sizeof` header+pad = 8 bytes), matching `statement.rs`'s `head() == 8`.
- `ST_CASE` has **no** `padding1`: `s32 value` is at `+0x04`, total size `0x08`.
- `ST_BREAK` (10), `ST_CONTINUE` (12), `ST_DISCARD` (13) use `ST_BASE` (`sizeof = 4`, `effalign = 4`), so they occupy 4 bytes in C++ — **unverified** whether the PS4 `.mfx` file writer pads them to 8 bytes to align subsequent `ST_*` records.
- `ST_BLOCK` header check in `mapStatement` tests `word >= 0x10000` (equivalent to `statement_num != 0`).
- `ST_FOR` layout matches `statement.rs` / `statement_codec.rs` exactly (`pcondition` at `+0x08`, `pstatement` at `+0x10`, `initializers` then `iterators` at `+0x18`).

---

## 10. `nDraw::SEQUENCE_TYPE` (`SQ_*`) — All 14 Words Identical to PC

Every `nDraw::SQ_*` struct is **4 bytes (`0x04`)**, `effalign=4`, `tail_pad=0`, bit-for-bit identical between PC and PS4:

| `type` | Enum | DWARF Bit Layout (`+0x00..+0x04`) | Match `statement.rs`? |
|---|---|---|---|
| `1` | `SQT_VARIABLE` | `type:4`, `cbuffer:16`, `variable:12` | Exact |
| `2` | `SQT_OPERATOR` | `type:4`, `argument_num:12`, `optype:16` | Exact |
| `3` | `SQT_SUBSCRIPT` | `type:4`, `ss_num:4`, `x:4`, `y:4`, `z:4`, `w:4`, `col_num:4`, `row_num:4` | Exact |
| `4` | `SQT_IMMEDIATE` | `type:4`, `ctype:4`, `dtype:4`, `col_num:4`, `row_num:4`, `offset:12` (union overlay: `padding:8`, `hstruct:12`, `padding2:12`) | Exact |
| `5` | `SQT_FUNCTION` | `type:4`, `argument_num:12`, `function:16` | Exact |
| `6` | `SQT_MFUNCTION` | `type:4`, `argument_num:12`, `mfunction:16` | Exact |
| `7` | `SQT_INTRINSIC` | `type:4`, `argument_num:12`, `intrinsic:16` | Exact |
| `8` | `SQT_CAST` | `type:4`, `ctype:4`, `dtype:4`, `col_num:4`, `row_num:4`, `reserved:12` | Exact |
| `9` | `SQT_STRUCTCAST` | `type:4`, `ctype:4`, `hstruct:16`, `reserved:8` | Exact |
| `10` | `SQT_CONSTRUCT` | `type:4`, `argument_num:12`, `ctype:4`, `dtype:4`, `col_num:4`, `row_num:4` | Exact |
| `11` | `SQT_MEMBER` | `type:4`, `member:12`, `hstruct:16` | Exact |
| `12` | `SQT_SYSTEM` | `type:4`, `sstype:8`, `hobject:10`, `htexture:10` | Exact |
| `13` | `SQT_DEFAULTARG` | `type:4`, `function:16`, `arg_index:12` | Exact |
| `14` | `SQT_IMMEDIATECONSTRUCT` | `type:4`, `argument_num:4`, `array_num:8`, `ctype:4`, `dtype:4`, `col_num:4`, `row_num:4` (union overlay: `_:20`, `hstruct:12`) | Exact |

Enum also defines `SQT_UNDEFINED = 0` and `SQT_DAMMY_2 = 15`.

---

## 11. Padding / `out.fill` Audit & Public-API Implications

None of the PS4 padding fields are inspected by `rShader2::load`, `mapVariables`, `mapStatement`, `mapInitValues`, or `nDraw::*State` constructors:
- `nDraw::OBJECT::padding1` (`+0x1c`, 4B) — already tracked in `Effect::fill` (`object.rs`).
- `nDraw::INPUTLAYOUT::padding1` (`+0x2c`, 4B), `INPUT_ELEMENT::padding1` (`+0x0c`, 4B), `VARIABLE::padding1` (`+0x1c`, 4B) — currently modeled as `Ps4Zeros<4>` in `records.rs`.
- **`nDraw::SAMPLER_DESC` padding (24 bytes!)** — `padding1: u32` (`+0x08`), implicit 4-byte align pad (`+0x14`), `padding2: u64` (`+0x18`), `padding3: u64` (`+0x20`). **Cannot be derived from `Sampler`!** If a real PS4 `.mfx` writes non-zero / `out.fill` / uninitialized bytes there, `flat::read_flat` should reject non-matching padding (falling back to `ObjectBody::Kept`) unless/until verified against real PS4 `.mfx` files.
- **`nDraw::TEXTURE` tail padding (4 bytes at `+0x3c..+0x40`)** — **Cannot be derived from `Texture`!** Same rule: check against `0` (or confirm `out.fill` on real PS4 `.mfx`), falling back to `Kept` if non-zero.
- **`nDraw::STRUCT::padding1` (`+0x2c`, 4B), `TECHNIQUE::padding1` (`+0x2c`, 4B), `FUNCTION::padding1` (`+0x34`, 4B), `ST_*::padding1` (`+0x04`, 4B)** — not present in PC structs; must be verified whether `0` or `out.fill` on real PS4 `.mfx`.
- **`nDraw::BLEND_DESC` tail byte (`+0x0f`) and `DEPTHSTENCIL_DESC` tail byte (`+0x07`)** — already validated as zero on read in `states.rs`.
- **`SAMPLER_DESC_SIZE` / `TEXTURE_DESC_SIZE` constants**: `crates/ddon-schema/src/shader/flat.rs` exports public constants `SAMPLER_DESC_SIZE = 32` and `TEXTURE_DESC_SIZE = 20` (PC sizes). **Do NOT change those values** (that would be a breaking public-API / PC behavior change); keep them for PC and add internal `const` helpers parameterized by `Layout` for PS4 (`0x38` and `0x18`).

---

## 12. Unverified Items Requiring a Real PS4 `.mfx` File

1. **Padding byte values**: Whether `SAMPLER_DESC` (`+0x08`, `+0x14`, `+0x18`, `+0x20`), `TEXTURE` tail (`+0x3c`), `STRUCT::padding1`, `TECHNIQUE::padding1`, `FUNCTION::padding1`, and `ST_*::padding1` are always `0`, always `out.fill`, or sometimes non-zero/garbage in shipped PS4 `.mfx` files.
2. **`OT_TEXTURE` on-disk body size**: `0x18` (24 bytes, full `sizeof(nDraw::TEXTURE) - sizeof(nDraw::OBJECT)`) vs `0x14` (20 bytes, unpadded `ttype..null_value` immediately followed by `annotations`).
3. **Sub-record stream alignment & ordering**:
   - Whether `ST_BREAK`/`ST_CONTINUE`/`ST_DISCARD` (`sizeof(ST_BASE) == 4`) are emitted as 4 bytes or padded to 8 bytes before the next statement.
   - Whether `ST_EXPRESSION` (`sizeof(ST_EXPRESSION) == 0x0c` + 4B per extra sequence) is padded to 8 bytes after an odd number of sequence words.
   - Whether `FunctionObject`'s `objects` / `depends` (`u16[]`) are aligned to 4 bytes (like PC) or 8 bytes.
   - Whether `Variable`'s `annotations` vs `initial_values` order matches PC (`annotations` first, then `initial_values`) and whether `initial_values` is aligned to 4, 8, or 16 bytes (especially for 64-bit string pool offsets).
   - Whether `ST_BLOCK`/`ST_IF`/`ST_FOR`/`ST_WHILE`/`ST_DO`/`ST_SWITCH` child statements follow in the exact same depth-first order as PC `statement_codec.rs`.
4. **Object kinds `11..=15`** (`OT_POINTSTREAM`, `OT_LINESTREAM`, `OT_TRIANGLESTREAM`, `OT_INPUTPATCH`, `OT_OUTPUTPATCH`): Neither `rShader2::load` nor `sShader2::initShader` has cases for them; no DWARF structs exist in `DDOORBIS.elf.i64`.

---

## Cleanup Verification

- Private copy `D:\ddon-client-explorer\target\ida\ps4-02020005-mfx` closed with `save=False` on every query and deleted after generating this report.
- `Test-Path D:\ddon-client-explorer\target\ida\ps4-02020005-mfx` verified `False`.
