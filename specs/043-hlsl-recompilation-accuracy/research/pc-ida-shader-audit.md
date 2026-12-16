# PC 2.3 (`02030004`) Expanded IDA 9.5 Shader & Draw-State Audit

Audited `D:\research\DDON-binaries\IDA9.5\PC_DDON_2.3_recovery_2026-12-15\02030004\expanded\` (strictly read-only; headless `idalib` run against a temporary private copy `D:\ddon-client-explorer\target\ida\pc-02030004-hlsl\02030004.expanded.pe.i64` opened with `run_auto_analysis=False`, closed with `save=False`, and deleted afterwards) for Spec `043` (`specs/043-hlsl-recompilation-accuracy/`).

## Executive Verdicts

1. **Verdict (a) — `sShader2::convertToHLSL` and runtime HLSL writers are CONFIRMED STRIPPED from retail PC 2.3 (`02030004.expanded.pe`):**
   - Zero occurrences of `convertToHLSL`, `writeVertexShader`, `writePixelShader`, `writeFetchDecode`, `writePacked`, `writeSwitchStatement`, `fScreenHalfPixelOffset`, `__invsize`, `vs_3_0`, or `ps_3_0` exist in the 30,904,320-byte PE image (ASCII or UTF-16LE).
   - Although `d3dx9_43.dll` imports **`D3DXCompileShader`** (`0x17ad062` / IAT `0x1fe4128`), `idalib` xref tracing proves it has **only 1 caller** (`sub_E7A420` at `0xe7a452`), called solely by `sub_E7A7F0` (itself called once at `0x418639` inside `sub_418570`) to compile two hardcoded 2D screen-space quad helper strings (`0x1b5a0b8` `"vs_2_0"` and `0x1b5a2a0` `"ps_2_0"`). `sShader2` never calls `D3DXCompileShader`.
   - The `tex2Dlod` string hit (`0x1e80930`) sits inside the static `nDraw::OP_INFO` table (`0x1e80d54..0x1e80d8c`, zero code xrefs). The `__packed` string hit (`0x1e6bf44`) is referenced only by `sub_12E4460` (`0x12e4504`), called by `sub_12E3200` (`D3DXGetShaderConstantTable` + `D3DXGetShaderOutputSemantics`) to bind precompiled SM3 constant-table entries (`CB*__packedN`) from `.spkg` / `sc\%s\%s\%08x%08x` microcode.
   - `sShader2` DTI registration (`sub_12E3B50`, vtable slot `+20` at `0x1e6bdec`) still registers debug property names `"mTraceHLSLCode"`, `"mTracePreHLSLCode"`, and `"mTracePreAssemblyCode"` (`+536828..+536830`), but no HLSL emitter exists behind them.

2. **Verdict (b) — The `2,140` newly recovered functions added `0` `sShader2` functions and cleared `0` `JUMPOUT`s in `sShader2` / draw-state dispatchers; key Wave 3 targets are already cleanly decompiled:**
   - Across `02030004.audit.csv` (`2,940` rows: `2,140` `baseline=absent` newly recovered starts, `24` `shared-tail`, `2` `target-recovered`), **0** newly recovered starts fall inside `sShader2` (`0x12E1700..0x12E6505`), **0** call or are called by `sShader2`, and **0** of the `26` cleared `JUMPOUT`s (`shared-tail` / `target-recovered`) fall inside the shader/draw-state windows (`0x8CE000..0x8F0000`, `0xE40000..0xE70000`, `0x12A0000..0x1300000`, `0x13E0000..0x1400000`, `0x1600000..0x1620000`).
   - All core `sShader2` and draw-state functions (`sub_12E1700`, `sub_12E1ED0`, `sub_12E22C0`, `sub_12E2330`, `sub_12E25E0`, `sub_12E3200`, `sub_12E3B50`, `sub_12E3F10`, `sub_12E40D0`, `sub_12E4460`, `sub_12E4860`, `sub_12E48F0`, `sub_12E4D50`, `sub_12E5940`, `sub_12E59A0`, `sub_12E5E40`, `sub_12E5EF0`, `sub_12AF6E0`, `sub_12B0270`, `sub_12B3C50`, `sub_12BD520`, `sub_8E22E0`, `sub_13EFE90`, `sub_13EF560`, `sub_131C1C0`) already decompile cleanly (`ok=True`, `jumpouts=0`).
   - **High-value Wave 3 discoveries already visible in the existing clean `sShader2` / deferred decompilations:**
     1. **`sShader2` `ReferenceFunction` fallback (`mUseReferenceShader` at `this+0x83100` / `+536832`):** `sub_12E4D50` (`sShader2::initObjectTable`) populates `(target_slot, orig_ptr, ref_crc)` overrides at `this+0x83098..` for every function with a `"ReferenceFunction"` attribute, plus caches the 14 `FOutputEncode*` indices at `this+134166`. When `sShader2::request` (`sub_12E59A0`) misses `sub_12E48F0`, it swaps those slots via `sub_12E5940`, re-runs `calcShaderID`, retries lookup, and restores via `sub_12E5E40`.
     2. **`sub_13EFE90` / `sub_13EF560` / `sub_131C1C0` deferred & `0x4000` pass-3 rules:** `sub_13EFE90` (`0x13efe90`) dispatches both `sub_13EF560` (deferred pass `12/13/15/17` binding `tLightAccumulationTexture0` at `0x368 | 0x225b6000`, `tLightAccumulationTexture1` at `0x369 | 0x51520000`, `0x36b | 0xf0061000`, `FLighting` `0x55e`, and `FDeferredLighting*` `0x55c`) and the `(*(_WORD *)(a2 + 346) & 0x4000) != 0` pass-3 fallback (`sub_131C1C0(a2, 3)` on passes `12/13`).

---

## 1. Sidecar & PE Inspection (`02030004\expanded\`)

Measurement script: [`audit_sidecars_and_pe.py`](scripts/pc-ida-shader-audit/audit_sidecars_and_pe.py) -> [`pe_audit.json`](scripts/pc-ida-shader-audit/pe_audit.json).

### 1.1 Sidecar Totals (`02030004.expanded.pe.report.json`, `.audit.csv`, `.expanded.pe.json`, `pseudocode/`)

| Artifact | Measured Totals |
|---|---|
| `02030004.expanded.pe.report.json` | `functions: 127,870`, `imports: 734`, `candidates: 91,212`, `recognized_candidates: 91,198`, `oep: 0x17c00ab`, `sha256: d601e75f6132fa66055359f531ce0529a9043e56a7931567d8f5db0b539bde2a`, `function_checks: 256` |
| `02030004.audit.csv` | `2,940` data rows: `baseline` = `{absent: 2,140, jumpout: 743, unavailable: 41, no-jumpout: 16}`; `change` = `{pointer: 1,636, '': 774, immediate: 422, call: 54, auto: 26, shared-tail: 24, branch: 2, target-recovered: 2}`; `full_scan` = `{no-jumpout: 2,171, jumpout: 718, unavailable: 51}` |
| `02030004.review.csv` | `979` rows (`jumpout` / `ok` / `unavailable` targeted screen) |
| `02030004.verified.csv` | `144` rows (`920` reconstructed spans) |
| `02030004.expanded.pe.json` | `entries: 91,212`, `functions: 144`, `masked_gaps: 17,603` |
| `pseudocode/*.c` | `152` exported `.c` files (`WinMain.c` + `151` recovered/verified routines); **0** hits for shader/D3D9/draw-state keywords (`shader`, `sShader`, `D3DX`, `CreateVertexShader`, `LightMask`, `DSFBuffer`, `Morph`, `FrontFace`, `HalfPixel`, `12e2330`, `12e59a0`, `12bd520`, `13efe90`) |

### 1.2 PE Structure & Imports (`02030004.expanded.pe`)

- **File size:** `30,904,320` bytes (`PE32`, `machine=0x14c`, `ImageBase=0x400000`, `OEP=0x17c00ab`, `SizeOfImage=0x2179000`).
- **Sections:** `.text` (`0x401000..0x1937000`), `.rdataw` (`0x1937000..0x1938000`), `.rdata` (`0x1938000..0x1ebf000`), `.data` (`0x1ebf000..0x1fc0000`), `.rsrc` (`0x1fc0000..0x1fe2000`), `.imports` (`0x1fe2000..0x1fe5000`), `.reloc` (`0x1fe5000..0x2178000`), `.imp2` (`0x2178000..0x2179000`).
- **Graphics / Shader Imports (`23` DLLs, `366` import table entries in PE; `734` total IDA import symbols):**
  - **`d3dx9_43.dll` (7 imports):**
    - `D3DXSaveTextureToFileA` (`IAT 0x1fe4066` / IDA `0x17ad086`)
    - `D3DXCreateTextureFromFileInMemoryEx` (`IAT 0x1fe4080` / IDA `0x17ad080`)
    - `D3DXGetImageInfoFromFileInMemory` (`IAT 0x1fe40a6` / IDA `0x17ad07a`)
    - `D3DXGetShaderConstantTable` (`IAT 0x1fe40ca` / IDA `0x17ad074`)
    - `D3DXGetShaderOutputSemantics` (`IAT 0x1fe40e8` / IDA `0x17ad06e`)
    - `D3DXSaveTextureToFileInMemory` (`IAT 0x1fe4108` / IDA `0x17ad068`)
    - `D3DXCompileShader` (`IAT 0x1fe4128` / IDA `0x17ad062`)
  - **`d3d9.dll` (3 imports):** `D3DPERF_GetStatus`, `D3DPERF_SetOptions`, `Direct3DCreate9` (`IAT 0x1fe4044` / IDA `0x17ad08c`).
  - **Absent:** `d3dcompiler*.dll`, `D3DCompile*`, `D3DXAssembleShader*`, `D3DXCreateEffect*`, `D3DXFindShaderComment` (`0` imports).

### 1.3 Shader / HLSL / Bridge String Scan (`02030004.expanded.pe`, ASCII + UTF-16LE)

| Query String | Hits | Exact PE VA / Context |
|---|---|---|
| `convertToHLSL`, `writeVertexShader`, `writePixelShader`, `writeFetchDecode`, `writePacked`, `writeSwitchStatement`, `fScreenHalfPixelOffset`, `__invsize`, `vs_3_0`, `ps_3_0` | **0** | Stripped |
| `tLightMaskMap`, `FLightMaskEnable`, `tDSFBuffer`, `FMorphPosition`, `FFrontFaceNormalTwoSidedLH`, `tLightAccumulationTexture0`, `FMorph`, `FLightMask`, `FFrontFace`, `FAlphaTest`, `FDissolve`, `FSkinning`, `tAmbientMaskMap`, `tNoise`, `.mfx` | **0** | Shader/slot names are hashed / loaded from `.mfx` (`DDOShaderPackage`), not embedded in the PE |
| `__packed` | **1** | `0x1e6bf44` (`.rdata`), xref `0x12e4504` (`sub_12E4460`, CTAB symbol resolver) |
| `tex2Dlod` | **1** | `0x1e80930` (`.rdata`), inside static `nDraw::OP_INFO` table (`0x1e80d54..0x1e80d8c`, 0 code xrefs) |
| `sShader2` | **1** | `0x1e6be10` (`.rdata`), xref `0x190dfe0` (`sub_190DFD0`, DTI registration) |
| `sc\%s\%s\%08x%08x`, `sc\%s\%s`, `%s\sc\%s` | **3** | `0x1e6be98`, `0x1e6be80`, `0x1e6be3b` (`.rdata`), xrefs in `sub_12E59A0`, `sub_12E4960`, `sub_12E5110`, `sub_12E56E0` |
| `usershader\DDOShaderPackage` | **1** | `0x1a9b4ff` (`.rdata`, substring `DDOShaderPackage`) |
| `rShader2` / `rShaderPackage` / `spkg` | **1** each | `0x1e749c4`, `0x1e80630`, `0x1e80628` (`.rdata`) |
| `uPointCubeMapLight` | **1** | `0x1e71295` (`.rdata`, matches `tCubeMap` substring case-insensitively only as class name) |
| `nDraw::*` | **25** | `nDraw::DDMrlStdEstObj` (`0x1a3302c`), `nDraw::MaterialStd` (`0x1e728f4`), `nDraw::MaterialStdEst` (`0x1e6d714`), `nDraw::Material` (`0x1e6d5b0`), `nDraw::Scene` (`0x1e7f1b0`), etc. |

---

## 2. Headless `idalib` Audit: Imports, `sShader2`, & Newly Recovered Functions

Measurement scripts: [`ida_shader_audit.py`](scripts/pc-ida-shader-audit/ida_shader_audit.py), [`ida_shader_deep.py`](scripts/pc-ida-shader-audit/ida_shader_deep.py), [`ida_shader_check3.py`](scripts/pc-ida-shader-audit/ida_shader_check3.py) -> [`ida_audit_summary.json`](scripts/pc-ida-shader-audit/ida_audit_summary.json), [`ida_deep.json`](scripts/pc-ida-shader-audit/ida_deep.json), [`ida_check3.json`](scripts/pc-ida-shader-audit/ida_check3.json).

### 2.1 Why `D3DXCompileShader` and `tex2Dlod` Are Not `convertToHLSL`

- **`D3DXCompileShader` (`0x17ad062`) -> `sub_E7A420` (`0xe7a420..0xe7a488`) -> `sub_E7A7F0` (`0xe7a7f0..0xe7a90e`) -> `sub_418570` (`0x418639`):**
  `sub_E7A7F0` compiles only two static literal HLSL strings in `.rdata`:
  - `0x1b5a0b8` (`"vs_2_0"`): `Out.ScrPos.x = In.ObjPos.x - 0.5f; Out.ScrPos.y = In.ObjPos.y - 0.5f; ... mul(Out.ScrPos, g_mtx)`
  - `0x1b5a2a0` (`"ps_2_0"`): `return tex2D(detail, In.TexCoord) * In.Color;`
  This is a fixed 2D textured quad helper, unrelated to `sShader2` or `.mfx`/`.spkg`.
- **`D3DXGetShaderConstantTable` (`0x17ad074`) & `D3DXGetShaderOutputSemantics` (`0x17ad06e`) -> `sub_12E3200` (`0x12e3200..0x12e3b06`):**
  Parses precompiled SM3 `CTAB` parameters (`__size`, `__invsize`, and `sub_12E4460` for `CB*__packedN` packed constants) and vertex output semantics (`D3DXGetShaderOutputSemantics`) when loading compiled bytecode (`sub_12E3F10`).
- **`tex2Dlod` (`0x1e80930`):**
  Pointer at `0x1e80d6c` inside the static `nDraw::OP_INFO` table (`0x4e tex2D`, `0x4f tex2Dbias`, `0x50 tex2Dgrad`, `0x51 tex2Dlod`, `0x52 tex2Dproj`, `0x53 tex3D`, `0x54 tex3Dbias`, `0x55 tex3Dgrad`), with 0 code xrefs.

### 2.2 `sShader2` Class Inventory (`0x12E1700..0x12E6505`, Vtable `0x1e6bdd8`)

All `sShader2` routines already existed in the pre-recovery baseline and decompile cleanly with `0` `JUMPOUT`s:

| VA Range | Role / Evidence | Decompile Status |
|---|---|---|
| `0x12e1700..0x12e18f2` | `sShader2` ctor (`off_1E6BDE0`), loads `"system\shader\ShaderPackage"`, initializes `this+0x83100 = 1` (`mUseReferenceShader`) | `ok`, `0` jumpouts |
| `0x12e1900..0x12e1b4d` | `sShader2` dtor | `ok`, `0` jumpouts |
| `0x12e1ed0..0x12e21d8` | `sShader2::addShaderCRC` (max depth 64) | `ok`, `221` lines, `0` jumpouts |
| `0x12e22c0..0x12e232e` | `calcShaderID` FNV-1 low-half helper (`0x14DA14DA` salt) | `ok`, `19` lines, `0` jumpouts |
| `0x12e2330..0x12e2502` | `sShader2::calcShaderID` (`[0],[3],[4],[2],[1],[5]`, CRC-32 `dword_1E5F710` high half, FNV-1 low half) | `ok`, `80` lines, `0` jumpouts |
| `0x12e25e0..0x12e2bcc` | Shader dependency key / hash builder (`CBHDRFactor`, `CBScreen`, `CBROPTest`, 14 `FOutputEncode*` slots, platform IDs `0..12`) | `ok`, `0` jumpouts |
| `0x12e2e50..0x12e307f` | `[SHADERKEY]` string formatter | `ok`, `0` jumpouts |
| `0x12e3200..0x12e3b06` | `D3DXGetShaderConstantTable` / `D3DXGetShaderOutputSemantics` binder | `ok`, `489` lines, `0` jumpouts |
| `0x12e3b50..0x12e3f0d` | `sShader2` DTI property registrar (`ClearShader`, `mpShader`, `mShaderNum`, `mCacheNum`, `mDynamicShaderLoading`, `mTraceHLSLCode`, `mTracePreHLSLCode`, `mTracePreAssemblyCode`, `mUseReferenceShader` at `+0x83100`) | `ok`, `0` jumpouts |
| `0x12e3f10..0x12e40ce` | Compiled microcode + constant-table instantiator | `ok`, `0` jumpouts |
| `0x12e40d0..0x12e4283` | Cache-miss fallback descriptor builder (`sub_12E2510`, `sub_12E4290`) | `ok`, `75` lines, `0` jumpouts |
| `0x12e4460..0x12e4688` | Constant-table `__packed` symbol resolver | `ok`, `0` jumpouts |
| `0x12e4860..0x12e48e1` | Conflict/blacklist check (`sub_1614170`) when `+57 == 0` | `ok`, `0` jumpouts |
| `0x12e48f0..0x12e4953` | Compiled shader cache lookup by `(low, high)` | `ok`, `24` lines, `0` jumpouts |
| `0x12e4d50..0x12e50c6` | `sShader2::initObjectTable`: zeroes `this+60` (`0x8000` bytes = 4,096 × 8-byte `(obj, crc)` pairs), caches 14 `FOutputEncode*` indices (`this+134166`), extracts `"ReferenceFunction"` overrides (`this+0x83098..`) | `ok`, `0` jumpouts |
| `0x12e5450..0x12e56d9` | Shader package conflict scanner across 6 loaded packages (`this+134209..134214`) | `ok`, `0` jumpouts |
| `0x12e5940..0x12e5993` / `0x12e5e40..0x12e5e85` | Apply / restore `ReferenceFunction` state overrides (`this+0x83098`) | `ok`, `0` jumpouts |
| `0x12e59a0..0x12e5e31` | `sShader2::request`: `calcShaderID` -> `sub_12E48F0` -> optional `mUseReferenceShader` (`+0x83100`) retry -> `sc\%s\%s\%08x%08x` load (`sub_12E3F10`) -> fallback `sub_12E40D0` | `ok`, `184` lines, `0` jumpouts |
| `0x12e5ef0..0x12e6060` | Shader key verifier (`v7 = this + 60` default states table; checks 4 layouts + overrides, calls `calcShaderID`) | `ok`, `75` lines, `0` jumpouts |

### 2.3 Audit of the `2,140` Newly Recovered Functions & Broken Entries in Shader Windows

All `2,140` `baseline=absent` entries in `02030004.audit.csv` are recognized functions in `02030004.expanded.pe.i64`. Checking across the five shader/draw-state VA windows:

| Window | Newly Recovered (`baseline=absent`) | Cleared `JUMPOUT`s (`shared-tail` / `target-recovered`) | Remaining `jumpout` / `unavailable` | Assessment |
|---|---:|---:|---:|---|
| `nDraw::Material*` (`0x8CE000..0x8F0000`) | `4` (`0x8ce2a0`, `0x8cf6e0`, `0x8e4de0`, `0x8ef680`) | `0` | `12` `jumpout` | `0x8ce2a0`/`0x8cf6e0` = critical-section 64-bit counter add/sub; `0x8e4de0` = buffer copy helper; `0x8ef680` = RTTI ID `195` check. All `12` `jumpout`s target outside `.text` (`0x20665D1..0x3DFD0F4`) or 2-byte stub `0x8D2060`. |
| `cDraw` (`0xE40000..0xE70000`) | `57` (ref/entry) | `0` | `15` `jumpout` | All `15` `jumpout`s jump to obfuscated/external addresses (`0x2067536..0x3DD85FC`). |
| Render / `uBaseModel` / `sShader2` (`0x12A0000..0x1300000`) | `19` (`0` inside `0x12E1700..0x12E6505`) | `0` | `1` `unavailable` (`0x12d4e20`) | `0x12a7250` = pointer reset; `0x12c15a0` = draw cache flush; `0x12eb660` & `0x12f0930` = physics/AABB callbacks (`sub_12ED500`), not `sShader2`; `0x442310` (ref `0x12e8387`) = ConcRT `SchedulerBase::GetIScheduler`. `0x12d4e20` (vtable `0x194c3ec`/`0x1e6b5dc`, `call analysis failed`) is a draw object method calling `sub_12C87F0` (indirect vtable+`0x60` call), not `sShader2`. |
| Deferred (`0x13E0000..0x1400000`) | `2` (`0x13ed7f0`, `0x13ed810`) | `0` | `2` `jumpout` | `0x13ed7f0`/`0x13ed810` = sort comparators (`*(a+8) < *(b+8)`) called by `0x13ee100`/`0x13ee830`; the `2` `jumpout`s (`0x13e8360`, `0x13edaf0`) target `0x2320A40`/`0x23A3B3B`. |
| Verify (`0x1600000..0x1620000`) | `5` (`0x1605ad0`, `0x16073f0`, `0x1608320`, `0x1611010`, `0x161d8b0`) | `0` | `0` | None call or are called by `0x1614160` (`spkg`) or `0x1614920` (`sub_12E5EF0` caller). |

*(Also checked `0x127a9e0` in `0x1270000..0x12A0000`: 1 pre-existing `jumpout` targeting `0x3A704DD`.)*

---

## 3. Recommended Wave 3 Inspection Targets (All Already Cleanly Decompilable)

1. **`sub_13EFE90` (`0x13efe90`), `sub_13EF560` (`0x13ef560`), `sub_131C1C0` (`0x131c1c0`):**
   Complete PC rules for deferred passes `12/13/15/17` (`tLightAccumulationTexture0` `0x368 | 0x225b6000`, `tLightAccumulationTexture1` `0x369 | 0x51520000`, `0x36b | 0xf0061000`, `FLighting` `0x55e`, `FDeferredLighting*` `0x55c`) and the `0x4000` pass-3 fallback (`sub_131C1C0(a2, 3)`).
2. **`sub_12E4D50` (`0x12e4d50`) + `sub_12E5940` (`0x12e5940`) + `sub_12E59A0` (`0x12e59a0`):**
   `ReferenceFunction` fallback (`mUseReferenceShader` at `this+0x83100`) — relevant when matching `.mfx` techniques whose primary `calcShaderID` falls back to a `ReferenceFunction` in `root.spkg`.
3. **`sub_12AF6E0` (`0x12af6e0`), `sub_12B0270` (`0x12b0270`), `sub_12B3C50` (`0x12b3c50`), `sub_12BD520` (`0x12bd520`), `sub_8E22E0` (`0x8e22e0`):**
   Existing clean callers of `sShader2::request` and `nDraw::Material*` draw-state setters for any remaining unmapped slot stores (`tLightMaskMap`, `FLightMaskEnable`, `tDSFBuffer`, `FMorphPosition`, `FFrontFaceNormalTwoSidedLH`, `tCubeMap`) if needed beyond `shader_reach` / `shader_enum`.

## Cleanup Verification

- Deleted `D:\ddon-client-explorer\target\ida\pc-02030004-hlsl\` (`Test-Path` returned `False`).
- `D:\research\DDON-binaries\...` was never opened for writing or modified.
