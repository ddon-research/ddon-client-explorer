# PC `.spkg` Parameter & Input Layout Specification (`sub_12E3200` / `sub_122CB10` / `sub_1614230`)

**Target Binary:** `02030004.expanded.pe.i64` (PC `DDO.exe`, imagebase `0x400000`, read-only `idalib` analysis; private copy deleted after verification)  
**Cross-Checked Assets:** `D:\DDON_02030004\nativePC\sa\DX9\root\sc\DX9\root.spkg` (`6,738` shaders, `13,476` stages, `75` `ia_list` entries) & `D:\DDON_02030004\nativePC\usershader\DDOShaderPackage.mfx` (`2,905` objects)

---

## 1. Key Corrections to `spec-045-forensics.md` §2.2

Forensic inspection of `sub_12E3200` (`CTAB -> SHADER::params` builder), `sub_12E4460` (cbuffer variable lookup), and `sub_122CB10` (runtime DX9 draw-time binder) corrects three bitfield widths previously estimated from samples:

1. **`param_info[stage]` (`u32`) splits the upper bits into THREE distinct counts (`int4`, `bool`, `texsize`), not `hi8:8 | hi4:4`:**
   - `float_num` is **7 bits** (`12..19`), not 8 bits (`12..20`).
   - `bits 19..32` are `int_num:4 @ 19..23 | bool_num:5 @ 23..28 | texsize_num:4 @ 28..32`.
   - In `root.spkg`, `int_num == 0` and `bool_num == 0` across all `13,476` stages, which masked the `float_num` width difference; `1,665` shaders (`1,671` stages, `2,017` words) have `texsize_num > 0` (`1..3`).
2. **Float4 / Int4 / Bool parameter words (`u32`) use `res_idx:5` and `cbuf_word_offset:10` (in 32-bit `u32` words, NOT `vec4`s!):**
   - `bit 0` is `is_int_or_bool` (`D3DXPT_BOOL == 1 || D3DXPT_INT == 2`), **NOT** `is_texsize`.
   - `bits 1..6` (`5` bits, `& 0x1F`) is `cbuf_res_idx`; `bits 6..16` (`10` bits, `& 0x3FF`) is `cbuf_word_offset` in **32-bit words** (`Variable::offset` directly, `4 * word_offset` bytes into the cbuffer). `root.spkg` has `32` float words with `cbuf_word_offset >= 256` (`sLightParam6` at `288`, `sLightParam7` at `336`), proving bits `14..15` belong to `cbuf_word_offset`.
   - `root.spkg` also has `6` float words (`CBDevelopFlags__packed0` in `TDevelop:0`) with `bit 0 == 1` (`0x1010005`, `0x1020005`), where `sub_122CB10` converts 4 `i32`s from the CPU cbuffer to `float4` before `SetPixelShaderConstantF`.
3. **TexSize parameter words (`__<tex>__size` / `__<tex>__invsize`) live in Section 5 (`texsize_num`, bits `28..32`) with their own layout:**
   - `bits 1..8` (`7` bits, `& 0x7F`) is `tex_res_idx` (`4` entries in `root.spkg` use `tex_res_idx >= 32`).
   - `bits 8..16` (`8` bits) is `kind` (`3` = `__invsize`, `7` = `__size`).

---

## 2. Exact Bitfield Layouts (`nDraw::SHADER` / `Package::params`)

### 2.1 `SHADER::desc` (`u32`, `sub_12E3200` `0x12e3ac3`–`0x12e3af5`)

Filled from PS `D3DXGetShaderOutputSemantics` (`a6 == 1` only):
- `bits 0..8`: **bitmask** of `D3DDECLUSAGE_COLOR` (`10`) indices (`|= 1 << UsageIndex`), e.g. `oC0` -> `0x001`, `oC0 + oC1` -> `0x003`.
- `bit 8` (`0x100`): `1` if `D3DDECLUSAGE_DEPTH` (`12`) (`oDepth`) is present, e.g. `oC0 + oDepth` -> `0x101`.
- Measured in `root.spkg`: `{0x1, 0x3, 0x101}` (`6,738 / 6,738`).

### 2.2 `SHADER::param_info[2]` (`[0]` = VS, `[1]` = PS)

| Bits | Mask | Width | Field | Meaning (`sub_12E3200` & `sub_122CB10`) | `root.spkg` max |
|---|---|---|---|---|---|
| `0..8` | `0x0000_00FF` | `8` | `total` | Total `u32` words in this stage's `params` slice (`sum` of the 5 counts) | `<= 49` (`0` mismatches / `13,476`) |
| `8..12` | `0x0000_0F00` | `4` | `sampler_num` | Section 1 count (`D3DXRS_SAMPLER == 3`) | `14` |
| `12..19` | `0x0007_F000` | `7` | `float_num` | Section 2 count (`D3DXRS_FLOAT4 == 2`, `!Name.starts_with("__")`) | `41` |
| `19..23` | `0x0078_0000` | `4` | `int_num` | Section 3 count (`D3DXRS_INT4 == 1`, `!Name.starts_with("__")`) | `0` |
| `23..28` | `0x0F80_0000` | `5` | `bool_num` | Section 4 count (`D3DXRS_BOOL == 0`, `!Name.starts_with("__")`) | `0` |
| `28..32` | `0xF000_0000` | `4` | `texsize_num` | Section 5 count (`D3DXRS_FLOAT4 == 2`, `__<tex>__size` / `__<tex>__invsize`) | `3` (`1,671` stages / `1,665` shaders) |

Slice offsets into `Package::params`:
- VS slice: `params[shader.params .. shader.params + (param_info[0] & 0xFF)]`
- PS slice: `params[shader.params + (param_info[0] & 0xFF) .. + (param_info[1] & 0xFF)]`

### 2.3 Per-Section `params` Word Formats (Ordered Strictly 1 → 5 Within Each Stage)

1. **Section 1 — Sampler Word (`sampler_num` words):**
   - `bits 0..12` (`12` bits): `sampler_reg` (`RegisterIndex`; VS binds `D3DVERTEXTEXTURESAMPLER0 + reg = 257 + reg`, PS binds `reg`).
   - `bits 12..22` (`10` bits): `sampler_res_idx` (index into shader's `resources` slice -> `Sampler`/`SamplerCmp` `.mfx` object).
   - `bits 22..32` (`10` bits): `texture_res_idx` (index into shader's `resources` slice -> `Texture` `.mfx` object).
   - `CTAB` name convention (`sub_12E3200` `0x12e3367`–`0x12e33ad`): strip optional `+...` suffix; split on `"__"`: left = sampler name (`OT_SAMPLER`/`OT_SAMPLERCMP`, kind `3`), right = texture name (`OT_TEXTURE`, kind `1`). If no `"__"`, texture name is absent (`texture_res_idx` resolves to resource `0` if empty, though valid samplers pair both).

2. **Sections 2 / 3 / 4 — Constant Buffer Word (`float_num`, then `int_num`, then `bool_num`):**
   - `bit 0` (`1` bit): `is_int_or_bool` (`1` if `D3DXPARAMETER_TYPE` is `D3DXPT_BOOL` (`1`) or `D3DXPT_INT` (`2`), else `0`).
     - In Section 2 (`FLOAT4`): when `bit 0 == 1`, `sub_122CB10` reads `reg_count` consecutive `i32[4]` blocks from `cbuf_ptr + 4 * cbuf_word_offset` (bytes) and converts each `(float)(int)` before `Set{Vertex,Pixel}ShaderConstantF(..., 1)`. When `bit 0 == 0`, passes `cbuf_ptr + 4 * cbuf_word_offset` directly as `float*` (`reg_count` vec4s).
     - In Sections 3 & 4 (`INT4`, `BOOL`): `sub_122CB10` ignores `bit 0` and passes `cbuf_ptr + 4 * cbuf_word_offset` directly to `Set*ShaderConstantI` (`+384`/`+444`) or `Set*ShaderConstantB` (`+392`/`+452`).
   - `bits 1..6` (`5` bits): `cbuf_res_idx` (index into shader's `resources` slice -> `CBUFFER` `.mfx` object; max `31`).
     - Runtime detail (`sub_122CB10` lines `275–290`): the runtime cbuffer handle packs `(base_ptr & 0xFFFF_FFF0) | (clamp_blocks & 0xF)`; if `(handle & 0xF) != 0`, upload count is clamped to `min(reg_count, 16 * (handle & 0xF))`.
   - `bits 6..16` (`10` bits): `cbuf_word_offset` (**32-bit word** offset into the cbuffer, matching `Variable::offset` in `.mfx`; `4 * cbuf_word_offset` bytes).
   - `bits 16..24` (`8` bits): `reg_idx` (`D3DXCONSTANT_DESC::RegisterIndex`).
   - `bits 24..32` (`8` bits): `reg_count` (`D3DXCONSTANT_DESC::RegisterCount`).

3. **Section 5 — TexSize Word (`texsize_num` words):**
   - `bit 0` (`1` bit): `is_int_or_bool` (`0` for `float4`).
   - `bits 1..8` (`7` bits): `tex_res_idx` (index into shader's `resources` slice -> `Texture` `.mfx` object, or `0` if unqualified `__size`/`__invsize`).
   - `bits 8..16` (`8` bits): `kind`:
     - `3` (`__<tex>__invsize`): uploads `[1.0/w, 1.0/h, 1.0/d, 0.0]`
     - `7` (`__<tex>__size`): uploads `[w, h, d, 0.0]`
   - `bits 16..24` (`8` bits): `reg_idx` (`RegisterIndex`).
   - `bits 24..32` (`8` bits): `reg_count` (`RegisterCount`, `1`).

### 2.4 `SHADER::resources` Ordering & Encoding (`sub_12E3200` + `rShaderPackage::load`)

- In `sub_12E3200`:
  1. First pre-registers all non-`"__"` cbuffer objects used by constants (`RegisterSet <= 2`, VS then PS) in CTAB iteration order (`cbuf_idx`), deduplicated in `resources`.
  2. Then, during sampler/constant/texsize passes (VS sections 1–5, then PS sections 1–5), appends any newly referenced sampler, texture, or cbuffer handle in first-seen order.
- On disk in `root.spkg` (`Package::resources`), entries are `.mfx` `Effect::objects` indices directly (`raw >> 12 == 0`, validated by `sub_1614230` — wait: `rShaderPackage::load` does NOT resolve `resources` itself; `sub_12E5860` / runtime `material` or `sShader2` accepts either `SO_HANDLE` `(id << 12) | idx` or direct `.mfx` index `idx`! Wait: check `sub_122CB10` vs `sub_12AF6E0`! In `sub_12AF6E0` line `496`, `v40 = *(res_ptr + 4 * i) & 0xFFF`, indexing `this + 8 * v40 + 504`!). **Therefore, `Package::resources` MUST store `mfx_obj_idx & 0xFFF` (or `(mfx_obj_id << 12) | mfx_obj_idx`, though `root.spkg` writes plain `mfx_obj_idx` with `raw >> 12 == 0` for 100% of `14,333` entries).**

### 2.5 100% `root.spkg` Cross-Check Measurements

Verified by script over `root.spkg` + `DDOShaderPackage.mfx`:
- `param_info` sum check (`total == sampler + float + int + bool + texsize`): **`13,476 / 13,476` stages (`0` mismatches)**.
- `CTAB` section count & `(reg_idx, reg_count, is_int_or_bool)` check across all `13,476` stages: **`0` mismatches**.
- Float word `cbuf_word_offset` vs `.mfx` `Variable::offset` (or `N * 4` for `__packedN`): **`142,519 / 142,519` (`70,074` direct + `72,445` `__packed`, `0` misses)**.
- TexSize word `tex_res_idx` vs `.mfx` `Texture` name: **`2,017 / 2,017` (`100%`)**, all `kind == 3` (`__invsize`).

---

## 3. `nDraw::INPUT_LAYOUT` (`ShaderInput::crc` / `ia_list` / `playout`)

### 3.1 Runtime Consumer Behavior (`sub_1614230`, `sub_12E3080`, `sub_122CB10`)

1. **`rShaderPackage::load` (`sub_1614230` `0x161445c`–`0x16144dc`)**:
   - Loops over `ia_list[0..ia_num]` (`24` bytes per `nDraw::SHADER_INPUT`):
     - Resolves each of `layouts[0..4]` via `sShader2::remapObjectHandle` (`sub_12E5860`), matching `(handle & 0xFFFF_F000)` against `.mfx` `INPUTLAYOUT` object IDs (`jamcrc(name) & 0xFFFFF`), writing `(mfx_obj_idx | (mfx_obj_id << 12))` back in place (or `0`).
     - **Never reads `ShaderInput::crc` (`+0x10`)!**
     - Calls `sub_12E3080(ia_entry, dummy_nonnull)` and stores the resulting `IDirect3DVertexDeclaration9*` at `ia_entry + 0x14` (`playout`).
   - Then patches each `SHADER::playout` (`+0x18`) from `ia_list` index `idx` to `ia_list[idx].playout` (`sub_1614230` line `266`).
2. **`CreateVertexDeclaration` (`sub_12E3080` `0x12e3080`)**:
   - Loops `stream = 0..4` over `layouts[0..4]`. For each non-zero handle, reads the `.mfx` `INPUTLAYOUT` (`type == 9`) pre-converted `D3DVERTEXELEMENT9` pairs and overwrites `Stream = stream`, `Usage = byte_1E6AC50[8 * flat_idx]`, `UsageIndex = byte_1E6AC54[8 * flat_idx]` (`[0..15]` = `POSITION0, NORMAL0, TANGENT0, BINORMAL0, TEXCOORD0..11`). Appends `D3DDECL_END()` (`Stream=0xFF, Type=17`).
3. **`sub_122CB10` (Draw-time bind)**:
   - Reads only `SHADER::playout` (`*(SHADER + 24)`) and calls `SetVertexDeclaration(v5)` (`+348`). `ShaderInput::crc` is never consulted at draw time either.

### 3.2 `ShaderInput::crc` Exact Formula (`75 / 75` in `root.spkg`)

Even though `DDO.exe` ignores `ShaderInput::crc` when loading `.spkg`, every `ia_list` entry in `root.spkg` satisfies:

```text
crc = crc32_be_words(&layouts, 0x334A_6BCE)   // no final XOR
```

where `crc32_be_words` feeds each `u32` of `layouts[0..4]` big-endian (`b3, b2, b1, b0`) into the IEEE 802.3 reflected CRC-32 table (`dword_1E5F710`, polynomial `0xEDB88320`, same byte order as `sub_12A8D90` and `sub_12E2330`). Equivalently, `crc32_be_words(&layouts, 0xFFFF_FFFF) ^ 0xF4B2_1699` (i.e. standard BE-word CRC-32 `^ 0x0B4D_E966`) matches **`75 / 75` (`100%`)** of `root.spkg`'s `ia_list` entries.

*(Note: `sub_12E1C10`, used only in the loose-shader `.mfx` fallback `sub_12E3F10`, hashes `encode_targets` at `rShaderObject + 36` with `vs.crc` as a vertex-declaration cache key; it does not read `ia_list`.)*

---

## 4. Exact Rust Reconstruction Rules (`build_pc_params` & `playout` for `T005`)

### 4.1 `build_pc_params(vs_code, ps_code, effect) -> BuiltPcParams`

Given compiled SM3 VS and PS bytecodes (`vs_code`, `ps_code`) and `effect: &Effect`:

1. **Build `.mfx` lookup indices** (precompute once per `Effect`):
   - `cbuf_vars`: for each `Object` with `ObjectBody::ConstantBuffer(cb)` at `obj_idx`:
     - Store `(obj_idx, cb.variables)` keyed by `cb.name` (also stripping optional leading `'$'` for `$Globals` -> `Globals__packedN` fallback).
     - For `__packedN` names (`prefix__packedN`): resolve `cbuf` by `prefix` (or `"$" + prefix`) and `cbuf_word_offset = N * 4`.
   - `samplers`: map `Object::name -> obj_idx` for `OT_SAMPLER` (`3`) and `OT_SAMPLERCMP` (`10`).
   - `textures`: map `Object::name -> obj_idx` for `OT_TEXTURE` (`1`).

2. **Manage per-shader deduplicated `resources: Vec<u32>`**:
   - Helper `intern_resource(resources, mfx_obj_idx) -> u32`: returns index `pos` if `resources` already contains `mfx_obj_idx`, else pushes `mfx_obj_idx as u32` and returns new index.
   - Pre-pass (matching `sub_12E3200` loop 1): for each stage `(vs, ps)`, iterate `CTAB` constants in `CTAB` order where `reg_set <= 2` (`Bool=0, Int4=1, Float4=2`) and `!name.starts_with("__")`: resolve owning `cbuf` `mfx_obj_idx` and call `intern_resource(&mut resources, cbuf_idx)`.

3. **Build per-stage `params` words and `param_info: u32`** (for stage 0 = VS, stage 1 = PS):
   - Parse `CTAB` constants (`D3DXSHADER_CONSTANTTABLE`) keeping `CTAB` order:
     - **Pass 1 (`sampler_num`, `D3DXRS_SAMPLER == 3`)**:
       - Strip `"+..."` suffix if present; split on `"__"` -> `(samp_name, tex_name)`.
       - `s_res = intern_resource(&mut resources, samplers[samp_name])` (`< 1024`).
       - `t_res = intern_resource(&mut resources, textures[tex_name])` (`< 1024`).
       - Word: `(reg_idx & 0xFFF) | ((s_res & 0x3FF) << 12) | ((t_res & 0x3FF) << 22)`.
     - **Pass 2 (`float_num`, `D3DXRS_FLOAT4 == 2 && !name.starts_with("__")`)**:
       - `is_ib = u32::from(matches!(ctab_type, D3DXPT_BOOL | D3DXPT_INT))`.
       - Resolve `(cbuf_idx, word_offset)` from `cbuf_vars` (exact name match -> `var.offset`, or `prefix__packedN` -> `N * 4`).
       - `c_res = intern_resource(&mut resources, cbuf_idx)` (assert `< 32` — 5 bits!).
       - Word: `is_ib | ((c_res & 0x1F) << 1) | ((word_offset & 0x3FF) << 6) | ((reg_idx & 0xFF) << 16) | ((reg_count & 0xFF) << 24)`.
     - **Pass 3 (`int_num`, `D3DXRS_INT4 == 1 && !name.starts_with("__")`)**:
       - Same word layout as Pass 2 (`is_ib = 1` when `INT`/`BOOL`, `c_res:5`, `word_offset:10`, `reg_idx:8`, `reg_count:8`).
     - **Pass 4 (`bool_num`, `D3DXRS_BOOL == 0 && !name.starts_with("__")`)**:
       - Same word layout as Pass 2.
     - **Pass 5 (`texsize_num`, `D3DXRS_FLOAT4 == 2 && name.starts_with("__")`)**:
       - Strip leading `"__"`, split at trailing `"__size"` (`kind = 7`) or `"__invsize"` (`kind = 3`) -> `tex_name` (if no `"__"`, `t_res = 0`).
       - `t_res = intern_resource(&mut resources, textures[tex_name])` (`< 128` — 7 bits!).
       - Word: `is_ib | ((t_res & 0x7F) << 1) | ((kind & 0xFF) << 8) | ((reg_idx & 0xFF) << 16) | ((reg_count & 0xFF) << 24)`.
   - Pack `param_info[stage]`:
     - `total = sampler_num + float_num + int_num + bool_num + texsize_num` (must fit `u8`, each sub-count checked against bit width: `4, 7, 4, 5, 4`).
     - `(total & 0xFF) | ((sampler_num & 0xF) << 8) | ((float_num & 0x7F) << 12) | ((int_num & 0xF) << 19) | ((bool_num & 0x1F) << 23) | ((texsize_num & 0xF) << 28)`.

4. **Compute `Shader::desc` from PS SM3 output `dcl` tokens**:
   - Scan PS SM3 tokens (`sm3::decode`): for every output declaration (`dcl` on `COLOROUT` `oC#` -> `desc |= 1 << reg`; `DEPTHOUT` `oDepth` -> `desc |= 0x100`).

### 4.2 `Shader::playout` / `ShaderInput` Selection & Synthesis

- **Forking (`shader replace --fork`)**:
  - Keep the source `Shader::playout` index unchanged unless the VS input signature (`layouts: [u32; 4]`) changed.
- **Selecting or synthesizing a `ShaderInput` (`shader add` / changed streams)**:
  - Normalize the 4 stream `SO_HANDLE`s to `(jamcrc(il_name) & 0xF_FFFF) << 12` (with `0` for unused streams; note `root.spkg` keeps the low 12 bits `0` in `ia_list`).
  - Search `pkg.inputs` by `(input.layouts[0] & 0xFFFF_F000, ...)` for an exact 4-slot match and reuse its index as `shader.playout`.
  - If absent, append `ShaderInput { layouts, crc: shader_input_crc(&layouts) }` where `shader_input_crc` computes `crc32_be_words(&layouts, 0x334A_6BCE)` and set `shader.playout` to the new `ia_list` index.
