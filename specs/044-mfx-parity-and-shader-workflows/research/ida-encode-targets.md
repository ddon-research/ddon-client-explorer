# IDA & Shader-Artifact Audit: `FOutputEncode*` (`0..13`) and DX9 HLSL Emission Rules (`T001` / `B2964`)

## Executive Summary

1. **All 14 `FOutputEncode*` indices (`0..13`) are resolved at runtime in `sub_12E4D50` (`0x12e4d50..0x12e50c6`)** by matching `.mfx` `FUNCTION` object names case-insensitively into `this + 0x83058` (`DWORD[14]`, zeroed to `0x40` bytes in `sub_12E1700` at `0x12e17a4`).
2. **All 14 `FOutputEncode*` implementations live directly in `DDOShaderPackage.mfx` (objects `1088..1101`)** alongside `encodeSRGB` (`1086`). Seven indices (`{1, 2, 3, 7, 8, 11, 13}`) are missing from `crates/ddon-schema/src/shader/source/bridge_encode.rs`, and `encode_targets` is actually a **4-bit-per-RT nibble mask** (`(encode_targets >> (4 * rt)) & 0xf` in `sub_12B33B0` and `sub_12E25E0` at `0x12e2840..0x12e2869`), not a single flat `u32` mode for `COLOR0` alone.
3. **The PC client (`02030004.expanded.pe.i64`) contains no runtime `.mfx` -> HLSL emitter**: `D3DXCompileShader` (`0x17ad062`) has only one caller (`sub_E7A420` at `0xe7a452`) for two hardcoded debug/UI shaders (`0x1b5a0b8`, `0x1b5a2a0`). Runtime shader loading hashes `FOutputEncode*`, `CBHDRFactor`, `CBScreen`, `CBROPTest`, and stage callees (`sub_12E25E0` -> `sub_12E1D20`), loads precompiled `.spkg` / `sc\*` DXBC (`sub_12E59A0`), and parses `D3DXGetShaderConstantTable` + `D3DXGetShaderOutputSemantics` (`sub_12E3200`).
4. **Compiled DX9 bytecode (`root.spkg`, `fxc 9.29.952.3111`) directly confirms the four HLSL emission rules** for `T002`–`T003`: scalar half-pixel math (`mad; mad`), `float2 fScreenHalfPixelOffset;` declared in preamble before body/callee 1-reg constants, `__<tex>__invsize` emitted inline with `Owner::ConstantBuffer` (not after all cbuffers), and `float __vface_arg : VFACE` lowered as `(__vface_arg < 0.0)` (`cmp dst, vFace, -n, n`).

---

## 1. Objective 1: Complete `FOutputEncode*` Table (`0..13`)

### 1.1 IDA Evidence (`02030004.expanded.pe.i64`)

In `sub_12E4D50` (`0x12e4eae..0x12e4f75`), `sShader2` scans `DDOShaderPackage.mfx` objects with `kind == 2` (`FUNCTION`, `(*(_DWORD *)(obj + 8) & 0x3F) == 2`) and populates `this + 0x83058` (`this + 134166` `DWORD`s):

```asm
; 0x12e4eae..0x12e4f16 (sub_12E4D50)
0x12e4eae: mov [esp+4Ch+String2], offset aFoutputencoden   ; [0]  "FOutputEncodeNone"
0x12e4eb6: mov [esp+4Ch+var_34],  offset aFoutputencoder   ; [1]  "FOutputEncodeRCRGB"
0x12e4ebe: mov [esp+4Ch+var_30],  offset aFoutputencoder_0 ; [2]  "FOutputEncodeRRRGBI"
0x12e4ec6: mov [esp+4Ch+var_2C],  offset aFoutputencoder_1 ; [3]  "FOutputEncodeRRRGB"
0x12e4ece: mov [esp+4Ch+var_28],  offset aFoutputencoder_2 ; [4]  "FOutputEncodeRGBI"
0x12e4ed6: mov [esp+4Ch+var_24],  offset aFoutputencodes   ; [5]  "FOutputEncodeSRGB"
0x12e4ede: mov [esp+4Ch+var_20],  offset aFoutputencodes_0 ; [6]  "FOutputEncodeSRGBRCRGB"
0x12e4ee6: mov [esp+4Ch+var_1C],  offset aFoutputencodes_1 ; [7]  "FOutputEncodeSRGBRRRGBI"
0x12e4eee: mov [esp+4Ch+var_18],  offset aFoutputencodes_2 ; [8]  "FOutputEncodeSRGBRRRGB"
0x12e4ef6: mov [esp+4Ch+var_14],  offset aFoutputencodes_3 ; [9]  "FOutputEncodeSRGBRGBI"
0x12e4efe: mov [esp+4Ch+var_10],  offset aFoutputencoded   ; [10] "FOutputEncodeDepth24"
0x12e4f06: mov [esp+4Ch+var_C],   offset aFoutputencoden_0 ; [11] "FOutputEncodeNormal"
0x12e4f0e: mov [esp+4Ch+var_8],   offset aFoutputencodev   ; [12] "FOutputEncodeVariance"
0x12e4f16: mov [esp+4Ch+var_4],   offset aFoutputencodez   ; [13] "FOutputEncodeZero"
```

In `sub_12E25E0` (`0x12e2833..0x12e2920`), shader key generation traverses:
1. Each non-zero 4-bit nibble of `encode_targets` (`*(a2 + 36)`):
   ```asm
   0x12e2840: mov ecx, ebx
   0x12e2842: and ecx, 0Fh
   0x12e2845: jz  short loc_12E2864
   0x12e284b: mov ecx, [ebp+ecx*4+83058h]
   0x12e2852: mov eax, [ebp+24h]
   0x12e2855: push dword ptr [eax+ecx*4]
   0x12e285a: push esi
   0x12e285b: call sub_12E1D20
   0x12e2864: shr ebx, 4
   0x12e2867: test ebx, ebx
   0x12e2869: jnz short loc_12E2840
   ```
2. Three global constant buffers (`kind == 0`), always hashed via `sub_12E1D20` at `0x12e2897..0x12e2920`:
   - `CBHDRFactor` (`0x1e6beac`)
   - `CBScreen` (`0x1e6beb8`)
   - `CBROPTest` (`0x1e6bec4`)

In `nDraw`, `encode_targets` (`*(this + 0x160)`) is built from each bound render target's flags:
- Single RT (`sub_12B2E40`, `0x12b2ec2` / `sub_12AF6E0`, `0x12afae4` / `sub_12B0270`): `rt != 0 ? ((*(rt + 32) >> 20) & 0xF) : 13` (`FOutputEncodeZero` when `RT0` is `NULL`).
- MRT (`sub_12B33B0`): `for rt_idx in 0..num_rts { mask |= ((*(rt[rt_idx] + 32) >> 20) & 0xF) << (4 * rt_idx); }`.

### 1.2 Exact `.mfx` Definitions (`D:\DDON_02030004\nativePC\usershader\DDOShaderPackage.mfx`)

Inspected via `ddon-client-explorer.exe shader source DDOShaderPackage.mfx --dialect {tree,d3d9}` (`1815` functions written, `0` refused). Helper `encodeSRGB` (`object 1086`):

```hlsl
float4 encodeSRGB(float4 v)
{
    v.xyz = sqrt(v.xyz);
    return v;
}
```

| Index | `.mfx` Function | Obj | Constants / Helpers | Exact `.mfx` HLSL Body (`tree` / `d3d9`) | `bridge_encode.rs` Status |
|---:|---|---:|---|---|---|
| `0` | `FOutputEncodeNone` | `1088` | None | `return color;` (skipped by `sub_12E25E0` when nibble `0`) | Returns `None` (OK for RT0; see MRT note) |
| `1` | `FOutputEncodeRCRGB` | `1091` | `CBHDRFactor__packed0.x` (`fHDRCompressEncode`, cbuf `375` off `0`) | `color.xyz *= fHDRCompressEncode; return color;` | **MISSING** |
| `2` | `FOutputEncodeRRRGBI` | `1094` | `CBHDRFactor__packed0.z` (`fHDRRelativeEncode`, cbuf `375` off `2`) | `color.xyz *= fHDRRelativeEncode; float y = max(1.0 / max(max(max(color.x, color.y), color.z), 1.0), 0.01); color.xyz *= y; return float4(color.x, color.y, color.z, y);` | **MISSING** |
| `3` | `FOutputEncodeRRRGB` | `1092` | `CBHDRFactor__packed0.z` (`fHDRRelativeEncode`, cbuf `375` off `2`) | `color.xyz *= fHDRRelativeEncode; return color;` | **MISSING** |
| `4` | `FOutputEncodeRGBI` | `1093` | None | `float y = max(1.0 / max(max(max(color.x, color.y), color.z), 1.0), 0.01); color.xyz *= y; return float4(color.x, color.y, color.z, y);` | Present (`__ddon_encode_04`) — matches |
| `5` | `FOutputEncodeSRGB` | `1100` | `encodeSRGB` (`sqrt`) | `return encodeSRGB(color);` (`color.xyz = sqrt(color.xyz); return color;`) | Present (`__ddon_encode_05`) — matches |
| `6` | `FOutputEncodeSRGBRCRGB` | `1097` | `CBHDRFactor__packed0.x` (`fHDRCompressEncode`), `encodeSRGB` | `color.xyz *= fHDRCompressEncode; return encodeSRGB(color);` | Present (`__ddon_encode_06`) — matches |
| `7` | `FOutputEncodeSRGBRRRGBI` | `1098` | `CBHDRFactor__packed0.z` (`fHDRRelativeEncode`), `encodeSRGB` | `color.xyz *= fHDRRelativeEncode; float y = max(1.0 / max(max(max(color.x, color.y), color.z), 1.0), 0.01); color.xyz *= y; return encodeSRGB(float4(color.x, color.y, color.z, y));` | **MISSING** |
| `8` | `FOutputEncodeSRGBRRRGB` | `1099` | `CBHDRFactor__packed0.z` (`fHDRRelativeEncode`), `encodeSRGB` | `color.xyz *= fHDRRelativeEncode; return encodeSRGB(color);` | **MISSING** |
| `9` | `FOutputEncodeSRGBRGBI` | `1101` | `encodeSRGB` | `float y = max(1.0 / max(max(max(color.x, color.y), color.z), 1.0), 0.01); color.xyz *= y; return encodeSRGB(float4(color.x, color.y, color.z, y));` | Present (`__ddon_encode_09`) — matches |
| `10` | `FOutputEncodeDepth24` | `1090` | `CBROPTest__packed0.y` (`fStencilRef`, cbuf `376` off `1`) | `const float3 bitShift = float3(1.0, 255.0, 65025.0); const float3 bitMask = float3(1.0 / 255.0, 1.0 / 255.0, 0.0); float3 enc = frac(bitShift * depth); enc.xyz -= enc.yzz * bitMask; return float4(enc.xyz, fStencilRef);` (where `depth = svpos_zw.x / svpos_zw.y`) | Present (`__ddon_encode_0a`) — math matches |
| `11` | `FOutputEncodeNormal` | `1095` | None | `color.xyz = normalize(color.xyz) * 0.5 + 128.0 / 255.0; return color;` | **MISSING** |
| `12` | `FOutputEncodeVariance` | `1096` | None | `return float4(color.xy, 0.0, 1.0);` | Present (`__ddon_encode_0c`) — matches |
| `13` | `FOutputEncodeZero` | `1089` | None | `return float4(0.0, 0.0, 0.0, 0.0);` (`return 0;` in `.mfx`) | **MISSING** |

### 1.3 Cross-Check Against `crates/ddon-schema/src/shader/source/bridge_encode.rs` & `bridge.rs`

1. **Missing 7 indices (`1, 2, 3, 7, 8, 11, 13`)**: `bridge_encode.rs:15-84` only matches `0x4, 0x5, 0x6, 0x9, 0xa, 0xc`.
2. **MRT nibble dispatch missing**: `emit_encode_helper` takes a whole `encode_targets: u32` and returns `Option<&'static str>`, and `bridge.rs:589-650` (`emit_ps_wrapper_body`) only wraps `COLOR0` (`find_out_color0_param`, `find_color0_member`). For MRT outputs (`DIFERRED_LIGHTING_MRT`, `RSM_OUTPUT`, `SYSTEM_MRT3`, `SYSTEM_MRT4`, `MRTOutput3T`), nibble `rt` (`(encode_targets >> (4 * rt)) & 0xf`) selects the encoder for `COLOR{rt}`. Likewise `needs_color0` (`bridge.rs:232, 416, 594, 612, 637`) checks `encode_targets == 0xa` instead of checking whether any nibble equals `0xa`.
3. **Dead PS return for `0xd` (`FOutputEncodeZero`)**: Just like `0xa`, `FOutputEncodeZero` ignores `color` and returns `float4(0.0, 0.0, 0.0, 0.0)`. `emit_ps_wrapper_body` for `0xd` (scalar/void/struct) should still emit `__ddon_encode_0d(color)` (or `float4 __dummy = __c; return __ddon_encode_0d(__c);`) if any side effects (`clip`) must survive, or let `fxc` DCE the color computation identically to `FOutputEncodeZero`.

---

## 2. Objective 2: DX9 HLSL Emission Order & Bridge Rules

### 2.1 Binary vs Compiled-Bytecode Findings

In `02030004.expanded.pe.i64`:
- Raw byte scan across all segments found **zero occurrences** of `fScreenHalfPixelOffset`, `VFACE`, `__invsize`, `fHDRCompressEncode`, `fStencilRef`, or `65025` (only `"invsize"` at `0x1e6be90` -> `sub_12E3200` at `0x12e397a` for `CTAB` parsing).
- `mTraceHLSLCode` (`0x1e6bfa0`), `mTracePreHLSLCode` (`0x1e6bfb0`), `mTracePreAssemblyCode` (`0x1e6bfc4`) are unused reflection fields in `sub_12E3B50` (`0x12e3cef..0x12e3dae`).
- Therefore, Capcom's HLSL source emitter ran offline to produce `D:\DDON_02030004\nativePC\sa\DX9\root\sc\DX9\root.spkg` (`fxc 9.29.952.3111`), which we disassembled via `D3DDisassemble` (`d3dcompiler_47.dll`) to verify all four emission rules directly.

### 2.2 Confirmed Rules

1. **VS `fScreenHalfPixelOffset` declaration & scalar half-pixel math**:
   - **CTAB (`@0x98864`, `@0x99fd8`)**: declared as `float2 fScreenHalfPixelOffset;` and allocated as the **first 1-register constant** after multi-register matrices (`c1..c4 fViewProj`, `c5 fScreenHalfPixelOffset`, `c6 CBSkinning__packed0`, `c7 __tMatrixMap__invsize`).
   - **Disassembly (`@0x98864`, `@0x99fd8`)**:
     ```asm
     mad o0.x, c10.x, -r0.w, r0.x
     mad o0.y, c10.y,  r0.w, r0.y
     mov o0.zw, r0
     mov o1.xy, r0.zwzw
     ```
     This is emitted by scalar statements (two `mad`s instead of `mul; mul; add`):
     ```hlsl
     __out.__pos.x -= fScreenHalfPixelOffset.x * __out.__pos.w;
     __out.__pos.y += fScreenHalfPixelOffset.y * __out.__pos.w;
     ```
     Note: in `root.spkg` `@0x9e2e0`, `CBROPTest__packed0` (`c10`) appears before `fScreenHalfPixelOffset` (`c11`), showing that preamble/CBROPTest globals can precede `fScreenHalfPixelOffset` when present, while `fScreenHalfPixelOffset` precedes callee/body 1-reg constants (`c12 CBSkinning__packed0`, `c13 __tMatrixMap__invsize`, `c14 CBLatticeDeform__packed3`).

2. **`__<tex>__invsize` declaration relative to globals/textures**:
   - **CTAB (`@0x99fd8`, `@0x9b49c`, `@0x9e2e0`)**:
     - `@0x99fd8`: `c5 fScreenHalfPixelOffset`, `c6 CBSkinning__packed0`, `c7 __tMatrixMap__invsize`, `s0 SSPoint__tMatrixMap`.
     - `@0x9b49c`: `c7 fScreenHalfPixelOffset`, `c8 CBSkinning__packed0`, `c9 __tMatrixMap__invsize`, `c10 CBShadowLight__packed1`, `c11 CBShadowCast__packed0`.
     - `@0x9e2e0`: `c11 fScreenHalfPixelOffset`, `c12 CBSkinning__packed0`, `c13 __tMatrixMap__invsize`, `c14 CBLatticeDeform__packed3`.
   - **`__<tex>__invsize` is a `float4` constant declared inline with constant-buffer globals (`Owner::ConstantBuffer`), NOT sorted after all cbuffers under `Owner::Texture`**. In `direct3d9.rs:598-601`, `inverse_size()` currently calls `self.declare(Owner::Texture, texture.index, 1, ...)`, which forces `in_declaration_order` to push `__<tex>__invsize` behind every cbuffer.

3. **Global declaration ordering rule (VS and PS)**:
   - **IDA (`sub_12E25E0` / `sub_12E1D20`)**: for cache-key hashing, `sub_12E25E0` traverses `FOutputEncode*` -> `CBHDRFactor`, `CBScreen`, `CBROPTest` -> stage functions via `sub_12E1D20` (post-order: callees before caller).
   - **Measured in `root.spkg`**:
     - In VS (`@0x99fd8`, `@0x9b49c`, `@0x9e2e0`), `fxc` places multi-register constants first (in declaration order), followed by 1-reg constants where `fScreenHalfPixelOffset` is emitted before body/callee 1-reg globals, and `__tMatrixMap__invsize` immediately follows `CBSkinning__packed0` (pre-order / inline with its reader).
     - In PS (`@0x3ffd54`), 1-reg constants are ordered `CBHDRFactor__packed0` (`c11`, obj `375`), `CBScreen__packed1` (`c12`, obj `368`), `CBROPTest__packed0` (`c13`, obj `376`), `fGlobalTransparency` (`c14`, obj `376`), `CBMaterial__packed0` (`c15`, obj `526`), `CBLightMask__packed0` (`c16`, obj `551`), `CBAmbient__packed1..9` (`c17..c18`, obj `538`), `Globals__packed0` (`c19`, obj `366`), `CBFog__packed0..4` (`c20..c23`, obj `531`), `CBDissolve__packed0` (`c24`, obj `570`). Note that `fAlbedoBlendColor` also interleaves between `Globals__packed0` (`c24`) and `Globals__packed9` (`c26`) in `@0x400d20` and `@0x401cf8`.
     - As documented in `specs/044-mfx-parity-and-shader-workflows/research/open-gaps-forensics.md`, `direct3d9.rs:512-524` currently uses `(global.owner, first_read_rank, global.offset)` with post-order `visit` (`program.rs:231, 338-360`), which causes `132/134` `small` PS divergences and `2/6` `small` VS divergences; changing `direct3d9.rs` (`T002`) to object-ID order `(global.owner, global.object, global.offset)` (for `.mfx` objects, while keeping `__<tex>__invsize` under `Owner::ConstantBuffer` and `fScreenHalfPixelOffset` preamble-first) is already measured to close those divergences, and should be benchmarked on `--proven --tier {small,tier1}` in `T004`.

4. **`VFACE` declaration type and sign comparison**:
   - **DDOShaderPackage.mfx (`object 1847` `PS_MaterialStd`, `object 1026` `FFrontFaceNormal`)**:
     ```hlsl
     float4 PS_MaterialStd(MATERIAL_OUTPUT I, bool isfrontface : SV_IsFrontFace = true) : SV_TARGET
     // -> FFrontFaceNormal(I.wnormal, isfrontface): if (!isfrontface) normal *= -1;
     ```
   - **Compiled PS in `root.spkg` (`@0x3ff1a4`, `@0x3ffd54`)**:
     ```asm
     dcl vFace
     ...
     cmp r2.xyz, vFace, -v2, v2
     ```
     In DX9 `ps_3_0`, `cmp dst, src0, src1, src2` selects `src1` when `src0 >= 0.0` and `src2` when `src0 < 0.0`. Thus `-v2` (`!isfrontface`) is selected when `vFace >= 0.0`, and `+v2` (`isfrontface`) when `vFace < 0.0`.
   - **Exact HLSL lowering**:
     ```hlsl
     // parameter:
     float __vface_isfrontface : VFACE
     // preamble:
     bool isfrontface = (__vface_isfrontface < 0.0);
     ```
     (Currently `bridge.rs:464` emits `bool isfrontface : VFACE = true`, which gives `cmp 1, -1` with inverted polarity.)

---

## 3. Concrete Rust Implementation Guidance (`T002` & `T003`)

### For `T002` (`crates/ddon-schema/src/shader/source/`):
1. **`direct3d9.rs:598-601` (`Names::inverse_size`)**: Change `Owner::Texture` to `Owner::ConstantBuffer` (or introduce `Owner::ConstantBuffer` for `__<tex>__invsize` so it stays in the cbuffer/constant bucket rather than trailing after all cbuffers; keep `combined_sampler` as `Owner::Texture`). Note that if `in_declaration_order` sorts by `(global.owner, global.object, global.offset)`, `texture.index` (`854`) vs cbuffer indices (`534`) must be handled carefully so `__tMatrixMap__invsize` (`854`) stays adjacent to `CBSkinning__packed0` (`534`) in VS (`@0x99fd8`, `@0x9b49c`, `@0x9e2e0`) — i.e., verify VS `tier1` (`9/15`) against `root.spkg` in `T004`!
2. **`bridge.rs:75-132, 245` (`ensure_half_pixel_global`)**: Give synthetic/preamble `fScreenHalfPixelOffset` priority at the front of 1-reg globals (e.g., `object: 0` or preamble-first before `in_declaration_order` / object-ID ordering) so it lands right after `c0` (and multi-reg matrices) as `float2 fScreenHalfPixelOffset;` (`@0x98864`, `@0x99fd8`).
3. **`bridge.rs:310, 326, 389` (scalar half-pixel tail)**: Replace vector `pos.xy += pos.w * float2(-{hp_x}, {hp_y});` with:
   ```hlsl
   __out.__pos.x -= {hp_x} * __out.__pos.w;
   __out.__pos.y += {hp_y} * __out.__pos.w;
   ```
   (And similarly `__pos.x -= ...; __pos.y += ...;` in `emit_nonstruct_vs_wrapper`.)
4. **`program.rs:231, 338-360`**: Align global/call collection order (pre-order / object-ID order) and verify against `open-gaps-forensics.md` `T004` metrics.

### For `T003` (`bridge_encode.rs` & `bridge.rs`):
1. **Expand `bridge_encode.rs` to all 14 `FOutputEncode*` indices (`0..=13`)**:
   - Refactor `emit_encode_helper` to take a single 4-bit `mode: u8` (`(encode_targets >> (4 * rt)) & 0xf`) and emit/reuse `__ddon_encode_{mode:02x}` once per distinct non-zero mode used across `rt = 0..8` (only emit `__ddon_encode_{mode:02x}` once if multiple RTs share the same mode!).
   - Helper implementations:
     - `0`: `None` (identity)
     - `1` (`FOutputEncodeRCRGB`): `resolve_cbuffer_scalar(effect, "fHDRCompressEncode", globals)` -> `color.xyz *= {hdr}; return color;`
     - `2` (`FOutputEncodeRRRGBI`): `resolve_cbuffer_scalar(effect, "fHDRRelativeEncode", globals)` -> `color.xyz *= {rel}; float y = max(1.0 / max(max(max(color.x, color.y), color.z), 1.0), 0.01); color.xyz *= y; return float4(color.x, color.y, color.z, y);`
     - `3` (`FOutputEncodeRRRGB`): `resolve_cbuffer_scalar(effect, "fHDRRelativeEncode", globals)` -> `color.xyz *= {rel}; return color;`
     - `4` (`FOutputEncodeRGBI`): existing `__ddon_encode_04` (note: both `color.xyz *= y; return float4(color.xyz, y);` and `float4(color.x, color.y, color.z, y)` compile identically).
     - `5` (`FOutputEncodeSRGB`): existing `__ddon_encode_05`.
     - `6` (`FOutputEncodeSRGBRCRGB`): existing `__ddon_encode_06`.
     - `7` (`FOutputEncodeSRGBRRRGBI`): `color.xyz *= {rel}; float y = max(1.0 / max(max(max(color.x, color.y), color.z), 1.0), 0.01); color.xyz = sqrt(color.xyz * y); return float4(color.xyz, y);`
     - `8` (`FOutputEncodeSRGBRRRGB`): `color.xyz *= {rel}; color.xyz = sqrt(color.xyz); return color;`
     - `9` (`FOutputEncodeSRGBRGBI`): existing `__ddon_encode_09`.
     - `10` (`FOutputEncodeDepth24`): existing `__ddon_encode_0a` (takes `float2 svpos_zw`, divides `svpos_zw.x / svpos_zw.y`).
     - `11` (`FOutputEncodeNormal`): `color.xyz = normalize(color.xyz) * 0.5 + (128.0 / 255.0); return color;`
     - `12` (`FOutputEncodeVariance`): existing `__ddon_encode_0c`.
     - `13` (`FOutputEncodeZero`): `return float4(0.0, 0.0, 0.0, 0.0);`
2. **Support MRT nibbles in `bridge.rs` (`emit_ps_wrapper_body` & `needs_color0`)**:
   - Check `has_depth24(encode_targets)` across all 4-bit nibbles (`(0..8).any(|rt| (encode_targets >> (4 * rt)) & 0xf == 0xa)`).
   - For struct / `out`-param PS returns, wrap every `COLOR{rt}` (`SV_Target{rt}`, `rt = 0..=3`) whose nibble `((encode_targets >> (4 * rt)) & 0xf)` is non-zero.
3. **Fix `VFACE` in `bridge.rs:463-464`**:
   - Emit `float __vface_{arg_name} : VFACE` in `vface_params` (without `= true` on the `float` parameter), and emit `    bool {arg_name} = (__vface_{arg_name} < 0.0);` in `preamble`.
