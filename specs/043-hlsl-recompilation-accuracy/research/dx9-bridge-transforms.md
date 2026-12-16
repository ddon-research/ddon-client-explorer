# DX9 Shader Bridge Transforms (`DDOShaderPackage.mfx` → `root.spkg`)

Empirical specification of Capcom's 6 Direct3D 9 shader-bridge transforms (`B2959` / `T011`), derived from `DDOShaderPackage.mfx` (`2,905` objects, `1,815` functions, `70` techniques) and `root.spkg` (`3,104` programs: `1,692` `vs_3_0`, `1,412` `ps_3_0`) via `shader programs --proven` (`small`: `298` targets / `370` hits; `tier1`: `19` targets / `21` hits; `small --client`: `398` targets / `1,094` hits) and `fxc /dumpbin` / `shader hlsl` / `shader source`.

---

## Executive Summary & ROI Ranking

Implementing these 6 transforms in `crates/ddon-schema/src/shader/source/` bridges the gap between raw `.mfx` AST lowering and Capcom's precompiled `root.spkg` SM3 bytecode:

| Rank | Transform | Scope in `root.spkg` / Proven Baseline | Expected Impact on L1–L4 | Difficulty |
|---:|---|---|---|---|
| **1** | **#6 VS→PS Interpolator Packer + `COLOR0 = o0.zw`** | `275 / 298` (`92.3%`) `abi-diff` in `small`; `371 / 398` (`93.2%`) in `small --client`; `1,213 / 1,692` VS emit `o1.xy : COLOR0` | Clears ~90%+ of `abi-diff` (`missing TEXCOORD0/1`, `extra COLOR0`) and unlocks L2 semantic comparisons across VS and PS | Medium |
| **2** | **#4 `encode_targets` (`FOutputEncode*` wrapper)** | `250 / 298` (`83.9%`) targets have `et != 0` in `small` (`0x5`: `613 missing rsq` + `465 missing rcp`) | Eliminates `missing rsq/rcp`, `Depth24` (`0xa`), `RGBI` (`0x4`/`0x9`), `Variance` (`0xc`), and `SRGBRCRGB` (`0x6`) diffs on `oC0` | Low |
| **3** | **#2 `fScreenHalfPixelOffset` VS Clip Offset** | **`1,692 / 1,692` (`100.0%`)** of VS in `root.spkg` | Fixes L2 clip-space `o0.xy` divergence on every single VS (`small`: `52/52` VS, `small --client`: `117/117` VS) | Low |
| **4** | **#5 `playout` Vertex Packing & `IEF_*` Decode** | **`1,685 / 1,692`** VS use packed slots; `973+` `v*2-1`, `403` `U8NL`, `248+` `+32768`, `67` `-128` | Fixes remaining VS `abi-diff` (`POSITION..TEXCOORD5`) and L2 vertex-input divergence | Medium |
| **5** | **#3 `texture_crc` Fetch Decode (`PC_DECODE_MODES` + `0x80`)** | Every textured material / GUI / filter PS (`r*r`, `BCX_NM2`, `BCX_GRAYSCALE`, `BCX_YCCA[_SRGB]`, `RGBI`) | Fixes `missing mul`, `missing add/sqrt` on sampled textures | Low–Med |
| **6** | **#1 `VPOS + 0.5` Pixel-Center Offset** | **`916 / 1,412` (`64.9%`)** PS declare `dcl vPos.xy` (`906` `add 0.5`, `10` `mad 0.5`) | Fixes half-pixel screen-space offset in `VPOS` PS (`PS_MaterialNull`, `PS_SystemClearStencilRouting`, G-buffer dissolve/depth) | Trivial |

*(Note: `small --client` shows `116/117` VS `abi-diff` and `255/281` PS `abi-diff` because #6 and #5 dominate L1/L3 before body parity can even register.)*

---

## Transform 1: `VPOS + 0.5` Pixel-Center Offset

### Gap in Current Lowering (`wrapper.rs`)
- `crates/ddon-schema/src/shader/source/wrapper.rs` (`EntryWrap::detect` lines `101–117`, `widen_xy` lines `455–460`) only wraps `float3`/`float4` `VPOS`/`SV_Position` inputs (`scalar_cols(arg) > 2`), emits `float2 __vpos_x : VPOS`, and pads with `(0.0, 1.0)` **without `+ 0.5`**.
- `float2` `VPOS` inputs (`scalar_cols <= 2`) are not wrapped at all.

### Empirical Ground Truth (`root.spkg`)
- Across all `1,412` PS programs in `root.spkg`, **`916`** declare `dcl vPos.xy` (100% with `.xy` mask `0x3`; zero declare `.x` or `.y` alone).
- **`906 / 916`** emit `add r#.xy, c#.x, vPos` with `c#.x = 0.5f`; the remaining **`10 / 916`** (e.g., `1704_ps`) constant-fold the widening into `mad r#.xyz, vPos.xyxx, float3(1.0, 1.0, 0.0), float3(0.5, 0.5, 1.0)`.
- Concrete verified pairs:
  - `1921_ps` (`PS_SystemClearStencilRouting`, `TSystem:24`): `r0.xy = float2(0.5, 0.5) + vPos;`
  - `2136_ps` (`PS_MaterialNull`, `TMaterialNull:0`): `r0.xy = float2(0.5, 0.5) + vPos;`
  - `1692_ps` (`0000_vs` pair): `r0.xy = float2(0.5, 0.5) + vPos;`
  - `1721_ps`, `1723_ps`, `1751_ps`, `1844_ps`, `1861_ps`, `1898_ps`, `2140_ps`, `2210_ps` (all `TDDMaterialStdEstScr`): `float2(0.5, 0.5) + vPos`.

### Exact Specification
1. Trigger `EntryWrap::PixelVpos` whenever **any** PS entry parameter or struct member has a `VPOS` semantic (`SV_Position` / `SVPosition` / `VPOS` / `POSITION0`), **regardless of component count (`cols >= 2`)**.
2. Declare the entry signature parameter / `__VPOS_*` struct member as `float2 <name> : VPOS`.
3. Unpack with `+ 0.5`:
   - `cols == 2`: `(<raw> + 0.5)` (or `float2(<raw> + 0.5)`)
   - `cols == 3`: `float3(<raw> + 0.5, 0.0)`
   - `cols == 4`: `float4(<raw> + 0.5, 0.0, 1.0)`
   - If the PS reads `.z` or `.w` of the `SV_Position` input (either directly in the `.mfx` body or via `FOutputEncodeDepth24`), `.zw` come from the synthetic `COLOR0.xy = o0.zw` interpolator (see Transform 6).

---

## Transform 2: `fScreenHalfPixelOffset` VS Clip-Space Offset

### Empirical Ground Truth (`root.spkg`)
- **`1,692 / 1,692` (`100.0%`)** of VS programs in `root.spkg` declare `float2 fScreenHalfPixelOffset` in `CTAB` (`0` VS omit it across all techniques: `TGUI:0..3`, `TFilter:0`, `TRadialBlurFilter:0`, `TSky:0..4`, `TSystem:0/1/24`, `TDevelop:0/3`, `TAppCubeMapFilter:1`, `TMaterialVelocity:1`, `TMaterialNull:0`, `TDDMaterialStdEstScr:1/2`).
- In `DDOShaderPackage.mfx`, `fScreenHalfPixelOffset` is already defined in **`CBScreen` (object `368`, offset `8`, `float2`, `attr = 0` non-packed)**.
- **Exact formula observed in dynamic-`w` VS** (`0000_vs`, `0001_vs`, `0029_vs`, `0043_vs`, `0140_vs`, `0176_vs`, `0259_vs`, `0489_vs`, `0491_vs`, `1500_vs`, `1682_vs`):
  ```hlsl
  o0.x = fScreenHalfPixelOffset.x * -pos.w + pos.x;
  o0.y = fScreenHalfPixelOffset.y *  pos.w + pos.y;
  o0.zw = pos.zw;
  ```
  i.e., **`pos.xy += pos.w * float2(-fScreenHalfPixelOffset.x, fScreenHalfPixelOffset.y);`**.
- **Folded form when `pos.w == 1.0` statically** (`0044_vs`, `0050_vs`, `0054_vs`, `0210_vs`, `0335_vs`, `0394_vs`, `0756_vs`, `0823_vs`, `1477_vs`):
  ```hlsl
  o0.x = -fScreenHalfPixelOffset.x + pos.x;
  o0.y =  fScreenHalfPixelOffset.y + pos.y;
  ```

### Exact Specification
1. In **every** `vs_3_0` entry wrapper (`Stage::Vertex`), declare `CBScreen`'s `float2 fScreenHalfPixelOffset;` global if not already declared.
2. Before writing the VS `POSITION0` output (`__out.__pos` / `return`), apply to the un-offset clip-space position `pos` (importantly **after** capturing `pos.zw` for `COLOR0.xy`, though `.zw` is unmodified; note in `0054_vs` `FGUICalcUVAlphaMaskOn` uses un-offset `O.Position`, so applying the offset in the entry wrapper on the returned `POSITION0` preserves all internal uses of `O.Position`!):
   ```hlsl
   __out_pos.xy += __out_pos.w * float2(-fScreenHalfPixelOffset.x, fScreenHalfPixelOffset.y);
   ```
3. **Edge case (`CTAB` constant order):** `fScreenHalfPixelOffset` appears in `CTAB` after `fView`/`fProj`/`fViewProj`/`fViewProjI` (or at `c1` when no transform matrix precedes it, as in `0210_vs`, `0394_vs`, `1477_vs`). Note in `0054_vs`, `fScreenHalfPixelOffset` sits at `c9` between `fProj` (`c5`, `CBViewProjection` `367`) and `fGUIWMatrix` (`c10`, `CBGUIGlobal` `720`); in `1682_vs`, at `c17` between `fProjPF` (`c13`, `369`) and `CBSkinning__packed0` (`c18`). Declaring `float2 fScreenHalfPixelOffset;` at its `Global` owner (`CBScreen`, object `368`, offset `8`) or right after view/proj globals matches FXC's register layout in `0054_vs` (`c9`) and `0394_vs` (`c1`).

---

## Transform 3: `texture_crc` Fetch Decode (`PC_DECODE_MODES` & `0x80` sRGB)

### Texture State Encoding (`crates/ddon-schema/src/shader_package/key.rs`)
- Each sampled texture's state `crc` low byte holds `texture_crc(format, usage) = decode_mode | (srgb ? 0x80 : 0)`:
  - `0x80` bit: set for `PC_SRGB_FORMATS = [9, 20, 22, 24, 35, 36, 40, 47]` when `usage != RENDER_TARGET`.
  - Low bits (`crc & 0x7f`): `PC_DECODE_MODES = [(15, 0xa), (25, 5), (30, 1), (31, 3), (32, 8), (33, 9), (35, 8), (36, 9), (37, 0xf), (41, 0x14), (42, 0x15), (43, 0x16), (47, 0x18)]`.

### Empirically Verified Decode Formulas (`root.spkg`)
All verified directly by comparing `.mfx` sources against `root.spkg` PS variants sharing the same entry and `encode_targets`:

| Mode (`crc & 0xff`) | Format Name (`format.rs`) | Verified `root.spkg` Examples | Exact HLSL Transform on `float4 s = tex*(...)` |
|---|---|---|---|
| `0x00` | Linear (`R8G8B8A8_UNORM`, `BC1/2/3`, etc.) | `1797_ps` (`TGUI:1`), `2839_ps` (`TFilter:0`), `3091_ps` (`TDevelop:2`) | `s` (identity) |
| `0x80` | sRGB (`PC_SRGB_FORMATS`) | `1776_ps`, `1747_ps`, `2225_ps`, `2759_ps`, `3081_ps`, `1692_ps` (`tAlbedoMap`) | `s.xyz = s.xyz * s.xyz;` (`decodeSRGB`, exact `mul`, **not** `pow(2.2)`) |
| `0x03` (`| 0x80` N/A) | `BCX_NM2` (`31`, PC `BC3_UNORM` DXT5nm) | `1704_ps`, `1721_ps`, `1723_ps`, `1898_ps`, `1919_ps`, `2140_ps` (`tNormalMap`, `tNormalBlendMap`, `tDetailNormalMap`) | `s.xy = (s.wy - 127.0 / 255.0) * 2.0; float zz = 1.0 - s.x * s.x - s.y * s.y; s.z = (zz < 0.0001) ? 0.01 : sqrt(zz);` (`127/255 = 0.49803922f`) |
| `0x05` (`0x85` w/ sRGB) | `BCX_GRAYSCALE` (`25`, PC `BC1_UNORM`) | `1747_ps` (`tGUIBaseMap` -> `.yyyy`), `2797_ps` (`PS_DevelopSimple` -> `.yyy`, `.w = .y`) | `s = s.yyyy;` (then `s.xyz *= s.xyz` if `0x80` set) |
| `0x15` | `BCX_YCCA` (`42`, linear) | — (linear twin of `0x16`) | Same YCbCr matrix as `0x16` without `pow(..., 2.2)` |
| `0x16` | `BCX_YCCA_SRGB` (`43`) | `1735_ps` (`tGUIBlendMap`), `1805_ps` (`tGUIBaseMap`) | `Cr = s.x - 123.0/255.0; Cb = s.z - 123.0/255.0; Y = s.w; A = s.y; rgb = saturate(float3(Y + 1.402*Cr, Y - 0.34414*Cb - 0.71414*Cr, Y + 1.772*Cb)); s = float4(pow(rgb, 2.2), A);` (`123/255 = 0.48235294f`) |
| `0x88` (`0x8 \| 0x80`) | RGBI / RGBM sRGB (`35`?) | `2769_ps` (`PS_Filter`, `tBaseMap`) | `s.xyz = (s.xyz * s.xyz) / s.w;` (sRGB square, then divide by intensity `s.w`; inverse of `FOutputEncodeSRGBRGBI`) |

**Unverified `PC_DECODE_MODES` (not observed in `small`/`tier1`/`small_client`):**
- `0x01` (fmt `30`), `0x08` (fmt `32` linear RGBI = `s.xyz / s.w` inferred), `0x09` (fmts `33`, `36`), `0x0a` (fmt `15`), `0x0f` (fmt `37` `BCX_NH`; `format.rs` notes `.xyz` normal + `.w` height), `0x14` (fmt `41`), `0x18` (fmt `47`).
- Note on `tex2D` vs `tex2Dlod` / `texCUBE` / `tex3D`: the decode wrapper applies to the `float4` return value of any texture-sampling intrinsic (`tex2D`, `tex2Dbias`, `tex2Dgrad`, `tex2Dlod`, `tex2Dproj`, `texCUBE*`, `tex3D*`) targeting a texture slot whose state `crc & 0xff` is non-zero.

---

## Transform 4: `encode_targets` RT Output Encoding (`0..13` → `FOutputEncode*`)

### Structure of `encode_targets`
- Contrary to a per-RT 2-bit bitfield hypothesis, `encode_targets` in `RequestHead` is a **single integer index (`0..13`)** selecting one of the **14 `FOutputEncode*` functions defined in `DDOShaderPackage.mfx` (objects `1088..1101`)**.
- Consistent with `pc-ida-shader-audit.md` (`sShader2::initObjectTable` caches 14 `FOutputEncode*` indices at `this+134166`), and across `root.spkg`:
  - Only `11 / 1,412` PS write `oC1` (`MRT`), all with `encode_targets == 0x0`; `0 / 1,412` write `oC2` or `oC3`.
  - When `encode_targets != 0`, the bridge wraps `oC0` (`COLOR0`) in `FOutputEncode*(color, depth)`.

### Empirically Verified `encode_targets` Mapping (`7 / 14` Observed in `root.spkg`)

| `encode_targets` | `DDOShaderPackage.mfx` Function (Object ID) | Verified `root.spkg` Examples | Exact Formula on `float4 color` (`oC0`) |
|---|---|---|---|
| `0x0` (`0`) | `FOutputEncodeNone` (`1088`) | `1748_ps`, `1890_ps`, `2000_ps`, `2759_ps`, `1829_ps`, all `11` MRT PS (`1723`, `1919`, …) | `return color;` |
| `0x4` (`4`) | `FOutputEncodeRGBI` (`1093`) | `2417_ps` (`TAppCubeMapFilter:1`) | `float y = max(1.0 / max(max(max(color.x, color.y), color.z), 1.0), 0.01); return float4(color.xyz * y, y);` |
| `0x5` (`5`) | `FOutputEncodeSRGB` (`1100`) | `1735_ps`, `1744_ps`, `1776_ps`, `2058_ps`, `2225_ps`, `2797_ps`, `3075_ps` | `color.xyz = sqrt(color.xyz); return color;` *(compiles to `rsq` + `rcp`)* |
| `0x6` (`6`) | `FOutputEncodeSRGBRCRGB` (`1097`) | `2136_ps` (`TMaterialNull:0`), `2908_ps` (`TDevelop:2/3`), `2232_ps`, `2249_ps` | `color.xyz *= fHDRCompressEncode; color.xyz = sqrt(color.xyz); return color;` |
| `0x9` (`9`) | `FOutputEncodeSRGBRGBI` (`1101`) | `2769_ps` (`TFilter:0`) | `float y = max(1.0 / max(max(max(color.x, color.y), color.z), 1.0), 0.01); color.xyz = sqrt(color.xyz * y); return float4(color.xyz, y);` |
| `0xa` (`10`) | `FOutputEncodeDepth24` (`1090`) | `1983_ps` (`TMaterialNull:0`), `1704_ps` | `float3 enc = frac(float3(1.0, 255.0, 65025.0) * depth); enc -= enc.yzz * float3(1.0/255.0, 1.0/255.0, 0.0); return float4(enc, fStencilRef);` where `depth = o0.z / o0.w` (`COLOR0.x / COLOR0.y`) |
| `0xc` (`12`) | `FOutputEncodeVariance` (`1096`) | `3017_ps` (`TSystem:12`, cf. `1890_ps` `0x0`) | `return float4(color.xy, 0.0, 1.0);` |

**Remaining 7 `FOutputEncode*` functions in `.mfx` (indices `{1, 2, 3, 7, 8, 11, 13}`, unverified mapping):**
`FOutputEncodeZero` (`1089`, `return 0;`), `FOutputEncodeRCRGB` (`1091`), `FOutputEncodeRRRGB` (`1092`), `FOutputEncodeRRRGBI` (`1094`), `FOutputEncodeNormal` (`1095`), `FOutputEncodeSRGBRRRGBI` (`1098`), `FOutputEncodeSRGBRRRGB` (`1099`). Note: `specs/037` records `13` (`0xd`) when no render target is bound; `0xa` (`FOutputEncodeDepth24`) also triggers the VS→PS `COLOR0.xy = o0.zw` emission (which causes `fxc` to dead-code-eliminate the unused `color` body of `PS_MaterialNull` in `1983_ps`, and `wnormal` in `1500_vs`).

---

## Transform 5: `playout` VS Input Packing & Decompression (`InputLayout`)

### Empirical Ground Truth (`1,692` VS in `root.spkg` + `.mfx` `InputLayout`s)
1. **D3D9 Vertex Element Co-Packing:**
   - Contiguous elements in each active stream (`RequestHead::layouts[0..4]`) are packed into 4-component hardware `D3DDECLTYPE` attributes (verified against `IANonSkinTBNCA` in `0029_vs`, `IAFilter` in `0394_vs`/`1477_vs`, `IACubeMapFilter` in `0823_vs`, `IASkinBridge2wt` in `1682_vs`, `IANonSkinB + IAInstancingColor` in `0259_vs`/`0491_vs`, `IASkinBridge2wtf + IATetraDeform2` in `0140_vs`):
     - `F32x2` + `F32x2` (`16B`) → `FLOAT4` (`IAFilter`: `Position` + `Texcoord0` in `v0`)
     - `F32x2` + `F32x2` (from `F32x3` split) → `FLOAT4` + `FLOAT1` (`IACubeMapFilter`: `Position.xy, View.xy` in `v0`, `View.z` in `v1`)
     - `S8Nx3` + `U8Nx1` (`4B`) → `UBYTE4N` (`IANonSkinTBNCA`: `Normal` + `Occlusion` in `v1`)
     - `U8NLx3` + `U8Nx1` (`4B`) → `UBYTE4N` (`IANonSkinTBNCA`: `VertexColor` + `VertexAlpha` in `v4`)
     - `F16x2` + `F16x2` (`8B`) → `FLOAT16_4` (`IANonSkinTBNCA`: `TexCoord0` + `TexCoord3` in `v3`; `IATetraDeform2`: `LdVtx0+1`, `LdVtx2+3`, `LdVtx4+5`)
     - `S16Nx3` + `S16Nx1` (`8B`) → `SHORT4N` (`IASkinBridge2wt`: `Position` + `Weight[0]` in `v0`)
     - `F32x12` (`INSTANCE_MATRIX`, `48B`) → 3 × `FLOAT4` (`IAInstancingColor` in `0259_vs`, `0491_vs`).
2. **Sequential Slot Semantics:**
   - Across **all `1,692` VS in `root.spkg`**, D3D9 vertex inputs use **only** the sequential semantic table:
     `[0] POSITION0`, `[1] NORMAL0`, `[2] TANGENT0`, `[3] BINORMAL0`, `[4] TEXCOORD0`, `[5] TEXCOORD1`, `[6] TEXCOORD2`, `[7] TEXCOORD3`, `[8] TEXCOORD4`, `[9] TEXCOORD5`.
   - Zero VS in `root.spkg` declare `BLENDWEIGHT`, `BLENDINDICES`, or `COLOR` as vertex inputs.
   - Multi-stream layouts (`0259_vs`, `0491_vs`, `0140_vs`) continue sequentially from Stream 0's packed slots into Stream 1's packed slots (`0140_vs` uses Stream 1 `IATetraDeform2` at slots `4..6` = `TEXCOORD0..2` after `fxc` DCEs unused Stream 0 slots `0..3`; `0029_vs` uses `TEXCOORD1` for slot 5 after `fxc` DCEs unused slot 4 `VertexColor/Alpha`).

### Per-`IEF_*` Decompression Rules (VS Prologue)
D3D9 lacks signed `BYTE4N`, signed `BYTE4`, and unsigned `USHORT2`/`USHORT4` decl types, so Capcom maps them to the nearest D3D9 `D3DDECLTYPE` and decompresses in the VS prologue:

| `IEF_*` Format (`format.rs`) | Hardware `D3DDECLTYPE` | VS Prologue Decompression | `root.spkg` Evidence (`1,692` VS) |
|---|---|---|---|
| `F32` (1), `F16` (2), `S16` (3), `S16N` (5), `U16N` (6), `U8` (8), `U8N` (10), `COLOR4N` (14) | Native (`FLOAT*`, `FLOAT16_*`, `SHORT*`, `SHORT*N`, `USHORT*N`, `UBYTE4`, `UBYTE4N`, `D3DCOLOR`) | `v` (identity) | `0054_vs`, `0176_vs` (`trunc` from `S16` is in `.mfx`), `0029_vs` (`Occlusion` `U8N` raw, `F16` raw), `1682_vs` (`Weight` `S16N` raw) |
| `S8N` (9), `SCMP3N` (11) | `UBYTE4N` (`[0, 1]`) | **`v * 2.0 - 1.0`** | **`973+` occurrences** (`0000_vs`, `0001_vs`, `0029_vs`, `0489_vs`, `1682_vs`) |
| `U16` (4) | `SHORT2` / `SHORT4` (`[-32768, 32767]`) | **`v + 32768.0`** | **`248+` occurrences** (`1682_vs` `U16x2` joints, `0043_vs` `U16x1` fields) |
| `S8` (7) | `UBYTE4` (`[0, 255]`) | **`v - 128.0`** | **`67` occurrences** (`0043_vs` `SprWidth`/`SprHeight`/`SprRatio`/`SprVolume`) |
| `U8NL` (13) | `UBYTE4N` (`[0, 1]`) | **`v / (1.001 - v)`** | **`403` occurrences** (`0003_vs` `VertexColor`, `0491_vs`) |
| `UCMP3N` (12) | `UBYTE4N` (`[0, 1]`) | `v` (PC stores 3× `U8N`) | — *(no `UCMP3N` transform observed)* |

---

## Transform 6: VS→PS Interpolator Semantic & Register Packer

### Gap in Current Lowering (`direct3d9.rs`, `vertex_wrap.rs`, `wrapper.rs`)
- `SemanticPool` keeps `COLOR0`/`COLOR1` on user structs (`VS_OUT_GUI.Color0`, `FILTER_OUT.color`, `MATERIAL_OUTPUT*.vcolor`), causing `extra dcl COLOR0` and `missing dcl TEXCOORD0/1` (`222`/`200` in `small`, `246`/`225` in `small --client`).
- `PS_RadialBlurFilter` emits `occlusion : TEXCOORD0` before `texcoord[8] : TEXCOORD1..8` instead of `TEXCOORD0..7`, `TEXCOORD8`.
- `vertex_wrap.rs` only packs when `slots > 11` and flattens all fields into scalars instead of packing whole vectors first.
- Neither VS nor PS emits Capcom's synthetic `o1.xy : COLOR0 = o0.zw` depth/clip interpolator.

### Empirical Rules (`1,692` VS, `1,412` PS in `root.spkg`)
1. **Synthetic `o1.xy : COLOR0` (`o0.zw`):**
   - `1,213 / 1,692` VS emit **`o1.xy : COLOR0 = o0.zw`** (`mask = 0x3`), and `826 / 1,412` PS read **`v0.xy : COLOR0`**.
   - **When emitted:** whenever the paired PS (or `FOutputEncodeDepth24` `0xa`) reads `.z` or `.w` of `SV_Position` (e.g. `1692_ps` depth/fog `v0.y`, `1723_ps`/`1919_ps`/`3035_ps` `log2(1 + clip.w)`, `1704_ps`/`1983_ps` `clip.z / clip.w`). Absent when PS only reads `.xy` (`VPOS`) or neither (`1721_ps`, `1751_ps`, `1844_ps`, `2136_ps`, `0489_vs`).
   - **Never** used for user `COLOR` struct members (all `1,213` VS `COLOR0` outputs have `.xy` mask `0x3`; `0` VS or PS in `root.spkg` use `COLOR1`).
2. **Dead-Output Pruning + Size-Descending First-Fit Bin Packing into `TEXCOORD0..8`:**
   - Prune VS output struct members not read by the paired PS (under the request's active function slots).
   - Partition remaining non-position interpolators into:
     - **Arrays** (e.g., `float4 texcoord[8]` in `RADIAL_BLUR_OUTPUT`): assigned contiguous full `float4` `TEXCOORDk` slots without co-packing scalars into tail lanes.
     - **Non-array fields**: sorted **strictly by component count descending (`4 → 3 → 2 → 1`)**, preserving member declaration order on ties, then **first-fit packed** into `float4 TEXCOORD0..8` registers (`3+1 → float4`, `2+2 → float4`, `2+1+1 → float4`).
   - PS inputs match the exact packed registers (`COLOR0` if present, then `TEXCOORD0..N`, then `VPOS`, then `VFACE`).

### Empirical Verification on Matched VS/PS Pairs
| Pair (`Technique:Pass`) | `.mfx` Output Members (Active) | `root.spkg` Exact Register Packing |
|---|---|---|
| `TGUI:1` (`0054_vs` + `1776_ps`) | `Color0 (4)`, `TexCoord0 (2)`, `TexCoord1 (2)` | `o0: POSITION0`, `o1: TEXCOORD0` (`Color0`), `o2: TEXCOORD1` (`.xy = TexCoord0, .zw = TexCoord1`) |
| `TFilter:0` (`1477_vs` + `2225_ps`) | `color (4)`, `texcoord (2)`, `texcoord1 (2)` | `o0: POSITION0`, `o1: TEXCOORD0` (`color`), `o2: TEXCOORD1` (`.xy = texcoord, .zw = texcoord1`) |
| `TRadialBlurFilter:0` (`0394_vs` + `2058_ps`) | `texcoord[8]` (`float4[8]`), `occlusion (1)` | `o0: POSITION0`, `o1..o8: TEXCOORD0..7` (`texcoord[0..7]`), `o9: TEXCOORD8` (`occlusion`) |
| `TMaterialNull:0` (`0489_vs` + `2136_ps`, `et=0x6`) | `wnormal (3)` | `o0: POSITION0`, `o1: TEXCOORD0` (`wnormal`) |
| `TMaterialNull:0` (`1500_vs` + `1983_ps`, `et=0xa`) | *(body dead under `Depth24`)* | `o0: POSITION0`, `o1.xy: COLOR0` (`o0.zw`) |
| `TDDMaterialStdEstScr:1` (`0029_vs` + `1721_ps`) | `wnormal (3)`, `wtangent (3)`, `wbinormal (3)`, `uv_primary (2)`, `uv_secondary (2)`, `uv_unique (2)`, `uv_extend (2)`, `occlusion (1)` | `o0: POSITION0`, `o1: TEXCOORD0` (`.xyz=wnormal, .w=occlusion`), `o2: TEXCOORD1` (`wtangent`), `o3: TEXCOORD2` (`wbinormal`), `o4: TEXCOORD3` (`uv_primary, uv_secondary`), `o5: TEXCOORD4` (`uv_unique, uv_extend`) |
| `0000_vs` + `1692_ps` | `vcolor (4)`, `wnormal (3)`, `wposition (3)`, `uv_primary (2)`, `uv_secondary (2)`, `occlusion (1)` + `svpos.zw` | `o0: POSITION0`, `o1.xy: COLOR0` (`o0.zw`), `o2: TEXCOORD0` (`vcolor`), `o3: TEXCOORD1` (`.xyz=wnormal, .w=occlusion`), `o4: TEXCOORD2` (`wposition`), `o5: TEXCOORD3` (`uv_primary, uv_secondary`) |
| `1844_ps` (`TDDMaterialStdEstScr:1`) | `vcolor (4)`, `wnormal (3)` | `v0: TEXCOORD0` (`vcolor`), `v1: TEXCOORD1` (`wnormal`) |

---

## Unverified Claims / Open Items for T011 Implementation
1. **`PC_DECODE_MODES` not seen in `small`/`tier1`/`small_client`:** Exact shader formulas for modes `0x1` (`30`), `0x8` (`32`/`35` linear RGBI), `0x9` (`33`/`36`), `0xa` (`15`), `0xf` (`37` `BCX_NH`), `0x14` (`41`), `0x18` (`47`) are not yet observed in decompiled PS bodies.
2. **`encode_targets` indices `{1, 2, 3, 7, 8, 11, 13}`:** The remaining 7 `FOutputEncode*` functions (`Zero`, `RCRGB`, `RRRGB`, `RRRGBI`, `Normal`, `SRGBRRRGBI`, `SRGBRRRGB`) exist in `DDOShaderPackage.mfx` (`objects 1089..1099`), but their exact `encode_targets` numeric index assignment was not hit in `small`/`tier1`/`small_client`.
3. **VS→PS pass-wide vs request-pair pruning:** `1477_vs` (`VS_Filter`) retains `color` + `texcoord1` even when paired with `2225_ps` (which only reads `texcoord`), whereas `0029_vs` drops `vcolor`/`wposition` for `1721_ps` — verify during T011 whether Capcom prunes per `(VS, PS)` pair (`PS` signature before FXC DCE) vs per pass.
