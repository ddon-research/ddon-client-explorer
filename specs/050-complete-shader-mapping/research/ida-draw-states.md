# PC 2.3 (`02030004`) Draw-State & `sShader2::request` IDA Audit

**Target Database**: Private copy `D:/ddon-client-explorer/target/ida/pc-02030004-drawstates/02030004.expanded.pe.i64` (32-bit x86 PE, image base `0x400000`, input SHA-256 `d601e75f6132fa66055359f531ce0529a9043e56a7931567d8f5db0b539bde2a`), opened read-only via headless IDA 9.5 (`idapro`) with `run_auto_analysis=False` and closed with `save=False`.
**Cross-Checked Effect File**: `D:\DDON_02030004\nativePC\usershader\DDOShaderPackage.mfx` (`magic=MFX\0`, `0x4035.33`, `sver=1130614260`, `nobj=2905`).
**Cross-Checked Rust Code**: `crates/ddon-schema/src/shader_package/key.rs`, `crates/ddon-schema/src/shader_package/key/draw.rs`, `crates/ddon-client/src/shader_reach/draw_writes.rs`, `crates/ddon-client/src/shader_reach/collect.rs`.

> **Environment note**: `.agents/tools/ida/venv.sh` looks for a venv under `reverse-engineering-with-code-eval-and-ida-domain/*/skills/ida-domain-scripting/.venv`; this host's `idapro` venv is at `HexRaysSA/ida-mcp/20261207.0.1/.venv`. `private_copy.py` ran cleanly with that interpreter and `IDADIR="C:\Program Files\IDA Professional 9.5"`. No repository files outside `specs/050-complete-shader-mapping/research/` were modified.

---

## 1. Executive Summary & Top Missing State Dimensions

Every `sShader2::request` (`0x12e59a0`) call in PC 2.3 funnels through **3 direct call sites**: `sub_12AF6E0` (`0x12afaf9`), `sub_12B0270` (`0x12b0b33`, **118 call sites across 106 functions**), and `sub_12B3C50` (`0x12b4650`, 2 callers). Zero data refs exist to `0x12e59a0`. All non-material renderers (`TShadowCast`, `TShadowReceive`, `TWater`, `TGrass`, `TDeferredLighting`, `TSky`, `TPrimitive`, `TGUI`, filters) route through `sub_12B0270` or `cDraw`'s command flush (`sub_12B3C50` / `sub_12AF6E0`).

**Top missing state dimensions in `DrawState` (`key/draw.rs`) & `shader_reach` (`draw_writes.rs`)**, ranked by impact:

1. **`FLightMask` (`0x58c`) — 8 distinct functions missing** (`uBaseModel::setPrimState` `0x12bf980`): `FLightMaskEnable` (`0x593`), `FLightMaskShadowMultiRT0` (`0x791`), `FLightMaskShadowMultiRT1` (`0x792`), `FLightMaskShadowMultiRT01` (`0x793`), `FLightMaskRTTransparent0` (`0x6f1`), `FLightMaskRTTransparent1` (`0x6f2`), `FLightMaskRTSolid0` (`0x6ef`), `FLightMaskRTSolid1` (`0x6f0`). Currently completely unmodeled.
2. **`FMorph` (`0x61a`) — missing** (`uBaseModel::setPrimState` `0x12bf980`): set to `FMorphPosition` (`0x61b`, CRC `0x5cc2d61b`) whenever primitive `inputlayout` is `0x2f55c03d` (`IASkinOTB_4WT_4M`, index `0x3d`) **or** `0x4325a03e` (`IANonSkinTBN_4M`, index `0x3e`). Previously `0x4325a03e` was unknown and `FMorph` was never set.
3. **`FDeferredLightingSamplingLight` (`0x55e`) on pass 17 — wrong reset in `DrawState`** (`MaterialStd::setDeferredLightingState` `0x13ef560`): on `PASS_TRANSPARENT` (`17`), it is **not** reset to itself; it is selected by `scene[191]` (`+0x2fc`) between `FDeferredLightingSamplingLightDiscontinuityFiltering` (`0x55f`), `...Layer1` (`0x560`), and `...ComformanceFiltering` (`0x561`).
4. **`FLighting` Brute-Force overrides — missing** (`Material::setDrawState` `0x131a730`): when `*(byte*)(dword_1FB4C68 + 0x30d) != 0` and `FLighting` is still its own function (`0x2399055c`), `FLighting` is set to `FBruteForceApproximateLighting` (`0x898`) if `*(byte*)(dword_1FB4C68 + 0x30c) != 0`, else `FBruteForceLighting` (`0x896`).
5. **`FFrontFaceNormal` (`0x402`) = `FFrontFaceNormalTwoSidedLH` (`0x403`) — missing** (`sub_12B3C50`): set whenever rasterizer cull mode bits are 0 (two-sided) and `(draw+0x104 & 0x100) == 0`.
6. **`FAlphaTest` (`0x433`) = `FAlphaToCoverageROP` (`0x43c`) — missing** (`sub_12B3C50`): second alpha-to-coverage variant alongside `FAlphaToCoverage` (`0x43d`).
7. **`tLightMaskMap` (`0x377`) & `tDepthMap` (`0x33a`) — missing** (`uBaseModel::setCommonState` `0x12bd520`): bound from `scene + 0x224` and `scene + 0x27c` with `misc_flags | (id << 12)`.
8. **Freeze material subclass (`sub_8E22E0`) — missing**: overrides `FDDMaterialAlbedo` (`0xaf9`), `FDDMaterialBump` (`0xafc`), `FDDMaterialSpecular` (`0xaff`) to their `*Freeze` variants (`0xafa`, `0xafd`, `0xb00`), resets `FUVDetailNormalMap` (`0x580`), `FReflect` (`0x5ba`), `FSpecular` (`0x5c1`), `FDDMaterialFinalCombiner` (`0xb02`), and binds/clears `tDetailNormalMap` (`0x372`), `tEnvMap` (`0x37d`), and `tDDMaterial{Albedo,Normal,Specular,Env}MapEx` (`0x3f8..0x3fb`).
9. **`encode_targets` range**: both `sub_12AF6E0` and `sub_12B0270` compute `encode_targets = (*(rt + 0x20) >> 20) & 0xF` (4 bits, `0..=15`), defaulting to `13` (`0xD`) when no RT is bound — whereas `match_requests` in `draw_writes.rs` currently sweeps `0..64`.
10. **Non-material `DrawState` resets & `playout` indexing**: `shader_reach` does not yet index `match_requests` by `SHADER::playout`, and `tLightMaskMap`/`tDepthMap`/`FShaderAttributes`/`FWorldCoordinate` are unmodeled.

---

## 2. `uBaseModel::setPrimState` (`0x12bf980`) & `uBaseModel::setCommonState` (`0x12bd520`)

### 2.1 `uBaseModel::setPrimState` (`0x12bf980`, 490 lines)

State table layout in draw context `a2`: state `idx` lives at `a2 + 504 + 8 * idx` (`+0` = ptr, `+4` = `crc`); `a2 + 0x154` (`340`) holds `pass_type` in low 5 bits (`& 0x1F`); `a2 + 0x1d4` (`468`) is `scene*`. `this[4]` (`+0x10`) = model flags; `this[71]` (`+0x11c`) = model lightmask flags; `a3[0]` = prim flags; `a3[5]` = prim `inputlayout` handle.

| Slot (idx) | Object | Condition | Function / Value Written | Verified CRC (hex) | Maps To |
|---|---|---|---|---|---|
| `0x58c` (1420) | `FLightMask` | `scene == 0` OR `(this[4] & a3[0] & 0x104) == 0` | `FLightMaskEnable` (`0x593`) + `CBLightMask` (`0x227`) = `(0,0,0,0)` | `0x93455593` | Model/prim/scene flag |
| `0x58c` (1420) | `FLightMask` | `(scene[4] & 4) != 0`, `pass != 17` OR `(this[71] & 0x10) == 0` | `dword_1E6B2A0[0]` = `FLightMaskEnable` (`0x593`) + `CBLightMask` (`v48=1` if `pass==17`) | `0x93455593` | Scene/model/pass |
| `0x58c` (1420) | `FLightMask` | `(scene[4] & 4) != 0`, `pass == 17`, `(this[71] & 0x10) != 0`, `(this[4] & 4) != 0`, `(this[4] & 0x100) == 0` | `dword_1E6B2A0[1]` = `FLightMaskShadowMultiRT0` (`0x791`) | `0x80f91791` | Scene/model/pass |
| `0x58c` (1420) | `FLightMask` | `(scene[4] & 4) != 0`, `pass == 17`, `(this[71] & 0x10) != 0`, `(this[4] & 4) == 0` | `dword_1E6B2A0[2]` = `FLightMaskShadowMultiRT1` (`0x792`) | `0xf3f07792` | Scene/model/pass |
| `0x58c` (1420) | `FLightMask` | `(scene[4] & 4) != 0`, `pass == 17`, `(this[71] & 0x10) != 0`, `(this[4] & 0x104) == 0x104` | `dword_1E6B2A0[3]` = `FLightMaskShadowMultiRT01` (`0x793`) | `0x3eb29793` | Scene/model/pass |
| `0x58c` (1420) | `FLightMask` | `(scene[4] & 4) == 0`, `pass == 17`, `(this[4] & 4) != 0` | `FLightMaskRTTransparent0` (`0x6f1`) | `0x53e4e6f1` | Scene/model/pass |
| `0x58c` (1420) | `FLightMask` | `(scene[4] & 4) == 0`, `pass == 17`, `(this[4] & 4) == 0` | `FLightMaskRTTransparent1` (`0x6f2`) | `0x20ed86f2` | Scene/model/pass |
| `0x58c` (1420) | `FLightMask` | `(scene[4] & 4) == 0`, `pass != 17`, `(this[4] & 4) != 0` | `FLightMaskRTSolid0` (`0x6ef`) | `0x845366ef` | Scene/model/pass |
| `0x58c` (1420) | `FLightMask` | `(scene[4] & 4) == 0`, `pass != 17`, `(this[4] & 4) == 0` | `FLightMaskRTSolid1` (`0x6f0`) | `0xf75a06f0` | Scene/model/pass |
| `0x227` (551) | `CBLightMask` | Branch B (`scene[4] & 4`) | `(this[4]&4?1:0, this[4]&0x100?1:0, v48?1:0, 1.0)` | CB ptr | Constant buffer |
| `0x61a` (1562) | `FMorph` | `a3[5] == 0x2f55c03d` (`IASkinOTB_4WT_4M`) OR `a3[5] == 0x4325a03e` (`IANonSkinTBN_4M`) | `FMorphPosition` (`0x61b`) | `0x5cc2d61b` | Prim input layout |
| `0x61a` (1562) | `FMorph` | Any other `inputlayout` | `FMorph` (self-reset, `0x61a`) | `0x0000061a` | Prim input layout |
| `0x50a` / `0x512` | `FSkinning` / `FSkinningPF` | `weights = (a3[2] >> 3) & 0x1F`: `1`, `2`, `3\|4` or `inputlayout == 0x2f55c03d`, else `8` | `1W`: `0xf68ac50c`/`0xc2efc514`; `2W`: `0x50d`/`0x43461515`; `4W`: `0x21d7b50f`/`0x21770517`; `8W`: `0x8a480511`/`0x8ae8b519` | Matches `draw.rs` | Prim weight/layout |

**`dword_1E6B2A0[4]` raw table** (slot `FLightMask` id `0xea1ac`, XOR mask `0xEA1ACFFF`):
- `[0]` = `0x795f9593` (`FLightMaskEnable`, `0x593`) → CRC `0x93455593`
- `[1]` = `0x6ae3d791` (`FLightMaskShadowMultiRT0`, `0x791`) → CRC `0x80f91791`
- `[2]` = `0x19eab792` (`FLightMaskShadowMultiRT1`, `0x792`) → CRC `0xf3f07792`
- `[3]` = `0xd4a85793` (`FLightMaskShadowMultiRT01`, `0x793`) → CRC `0x3eb29793`

**Important subtlety**: In `setPrimState` line 408, the `weights >= 5` bridge check ONLY tests `a3[5] == 0x2f55c03d` (`IASkinOTB_4WT_4M`), **not** `0x4325a03e` (`IANonSkinTBN_4M`). Both trigger `FMorphPosition` (`0x61b`), matching `key/draw.rs` keeping `BRIDGE_LAYOUT = 0x2f55c03d`.

### 2.2 `uBaseModel::setCommonState` (`0x12bd520`, 948 lines)

| Slot (idx) | Object | Condition | Value / Link | CRC Pattern | Maps To |
|---|---|---|---|---|---|
| `0x50a` (1290) | `FSkinning` | `*(int*)(model+288) >= 0` vs `< 0` | `FSkinningNone` (`0x50b`) + `CBWorld` (`0x173`) vs self-reset (`0x50a`) | `0xd3d3750b` / `0x0000050a` | Already in `draw.rs` (`Placement`) |
| `0x61c` (1564) | `FWorldCoordinate` | Unconditional | Self-reset (`0x61c`) | `0x0000061c` | Fixed reset (missing in `draw.rs`) |
| `0x377` (887) | `tLightMaskMap` | `scene != 0` (`a2+0x1d4`) | `*(Texture**)(scene + 0x224)` (`+548`) | `tex->misc_flags \| 0xC496E000` (id `0xc496e`? Wait: MFX object id is `0x89773` -> note `0xC496E000` is the runtime handle id mask written by PC 2.3!) | Scene RT texture (missing) |
| `0x33a` (826) | `tDepthMap` | `scene != 0` (`a2+0x1d4`) | `*(Texture**)(scene + 0x27c)` (`+636`) | `tex->misc_flags \| 0x377B6000` | Scene RT texture (missing) |
| `0x5db` (1499) | `FDissolve` | Dissolve active (both branches) | `FDissolveTexture` (`0x5dd`) + `CBDissolve` (`0x23a`) | `0x950a65dd` | Already in `draw.rs` (`Dissolve`) |
| `0x386` (902) | `tNoise` | Global noise tex (`*(dword_1FB4C68 + 0x2c8)`) | Noise texture | `tex->misc_flags \| 0x45FBB000` | Already in `draw.rs` (`Dissolve`) |
| `0x625` (1573) | `FShaderAttributes` | Unconditional | Self-reset (`0x625`) | `0x00000625` | Fixed reset (missing in `draw.rs`) |
| `0x24c` (588) | `CBVertexDisplacementExplosionQuant` | `(model[284] & 0x400) != 0` | CB write only | — | No CRC change |

Calls also made on pass flags `(a2+346) & 0x813`: `sub_11E39E0` (dynamic light setup: CB `0x21a`, tex `0x37f`, fn `0x51b`) and `sub_11E53A0` (CBs `0x21d`, `0x21e`, tex `0x2c6`), plus `sub_12B38B0(*(model+368))`.

> **Unverified**: Exact `tLightMaskMap` / `tDepthMap` texture `format`/`usage`/`getCRC` values at runtime (the PC 2.3 DB shows `*(tex + 12) | 0x...` without an inline format constant; render-target formats normally have decode mode `0`, and `tLightMaskMap` may differ from `0` only if allocated with a decode-mode format). Also `tCubeMap` was not directly written in `uBaseModel::setCommonState` (`0x12bd520`). Note `0xC496E000` / `0x377B6000` mismatch against `DDOShaderPackage.mfx`'s `object_id` (`tLightMaskMap` = `0x89773`, `tDepthMap` = `0x737c4`? No, check `DDOShaderPackage.mfx`: `tLightMaskMap` hash=`0x897731ba`, `tDepthMap` hash=`0x737c4483`) — PC 2.3's `0x12bd520` stores the runtime `slot_id << 12` baked into the binary (consistent with `tNoise` = `0x45FBB000` matching `key/draw.rs` line 107). **T003 should check whether `tLightMaskMap`/`tDepthMap` CRC high bits in `DDOShaderPackage.mfx` are `object_id(name) << 12` (which `States` uses via `handle(name)`) or differ in the `.mfx` file.**

---

## 3. Deferred Lighting, `Material::setDrawState` & `sub_11E4F70`

### 3.1 `nDraw::MaterialStd::setDeferredLightingState` (`0x13ef560`, 426 lines)

**Early-out guards**:
- `*(byte*)(dword_1FB5180 + 293) != 0` → return unchanged.
- `scene == 0` (`a2 + 468`) or `(scene[4] & 0x4000) == 0` → return unchanged.
- `pass = *(a2 + 340) & 0x1F`: must be `12`, `13`, `15`, **or** (`pass == 17 && (scene[4] & 0x2000) != 0 && (*(this+6) & 0x10000000) != 0`).
- `(*(byte*)(a2 + 346) & 0x11) == 0` → return unchanged.
- `FBRDF` (`a2 + 11468`) must be `FBRDF` (`0x1a1c755a`) or `FBRDFHalfLambert` (`0x7a33155b`).

**Pass 17 (`PASS_TRANSPARENT`) writes** (missing/different from `key/draw.rs`):
- Slot `0x55e` (`FDeferredLightingSamplingLight`), switched on `scene[191]` (`+0x2fc`):
  - `0` → `FDeferredLightingSamplingLightDiscontinuityFiltering` (`0x55f`, CRC `0x1e32055f`)
  - `1` → `FDeferredLightingSamplingLightDiscontinuityFilteringLayer1` (`0x560`, CRC `0x22920560`)
  - else → `FDeferredLightingSamplingLightComformanceFiltering` (`0x561`, CRC `0x9ffed561`)
- CB `0x21c` (`CBDeferredLightingDiscontinuitySensitiveFiltering`): indexed by `(this[5] >> 23) & 3` into `dword_1E72908`:
  - `[0] = [1.0, 0.0, -0.4, 0.4]`
  - `[1] = [0.0, 1.0, 0.4, -0.4]`
  - `[2] = [1.0, 1.0, -0.4, -0.4]`
- `tDSFBuffer` (`0x36b`) ← `sub_E4F180(8, 1)`, CRC `misc_flags | 0xF0061000`.
- `tLightAccumulationTexture0` (`0x368`) ← `sub_E4F180(9, 0)` (note RT group `9`, not `7`), CRC `misc_flags | 0x225B6000`.
- `tLightAccumulationTexture1` (`0x369`) ← `sub_E4F180(9, 1)` when `scene[189] == 2` (`SeparateSpecular`), CRC `misc_flags | 0x51520000`.

**Passes 12 / 13 / 15 writes**:
- Slot `0x55e` (`FDeferredLightingSamplingLight`) ← self-reset (`1374` = `0x55e`).
- `tLightAccumulationTexture0` (`0x368`) ← `sub_E4F180(7, 0)`, CRC `misc_flags | 0x225B6000`.
- `tLightAccumulationTexture1` (`0x369`) ← `sub_E4F180(7, 1)` when `scene[189] == 2`, CRC `misc_flags | 0x51520000`.

**All deferred passes (`12`, `13`, `15`, `17`) — slot `0x55c` (`FLighting`), switched on `scene[189]` (`+0x2f4`)**:
- `0` → `FLightingDeferredLighting` (`0x562`, CRC `0x3dcf8562`)
- `1` → `FLightingDeferredLightingApproximateSpecular` (`0x563`, CRC `0xfa80b563`)
- `2` → `FLightingDeferredLightingSeparateSpecular` (`0x564`, CRC `0x6820d564`)

### 3.2 `DDMaterialStd::setDrawState` (`0x13efe90`, 44 lines)

1. Calls `Material::setDrawState` (`sub_131A730(a2, a3)`).
2. If nonzero: calls `setDeferredLightingState` (`0x13ef560`); if `(this[6] & 0x40000000) != 0 && (pass == 12 || pass == 13) && *(byte*)(dword_1FB5180+324) != 0 && (scene[4] & 0x100000) != 0`, returns `result + 1` (adds an extra pass).
3. Else if `(*(word*)(a2 + 346) & 0x4000) != 0` and `pass == 12 || pass == 13`:
   - Calls `sub_11E4F70(a2, 0)`
   - Calls `sub_131C1C0(a2, 3)` (sets technique pass index `a2+345 = 3`, fallback technique `a2+464 = 0x10fdc79a` = `TMaterialDummy`, blend/alpha flags)
   - Returns `1`.

### 3.3 `Material::setDrawState` (`0x131a730`, 274 lines)

Key rules (two new brute-force lighting rules not in `key/draw.rs`):
- `v3 == 12 || v3 == 13` with ambient target `v6 != 0`: `FAmbientMask` (`0x722`) = `FAmbientMaskEnable` (`0x723`, CRC `0x49d9b723`) + `tAmbientMaskMap` (`0x39b`, CRC `misc_flags | 0xA820000`). Else reset `0x722` and zero `0x39b`. (Already modeled.)
- If `(*(word*)(a2 + 346) & 0x8813) != 0`:
  - Calls `sub_11E4F70(a2, (int)this[5] < 0)` and `sub_131C1C0(a2, 0)`.
  - **NEW — Brute-force lighting override**: if `*(byte*)(dword_1FB4C68 + 0x30d) != 0` and `FLighting` (`0x55c`) currently holds `FLighting` (`0x2399055c`):
    - if `*(byte*)(dword_1FB4C68 + 0x30c) != 0` → `FLighting = FBruteForceApproximateLighting` (`0x898`, CRC `0x59c25898`)
    - else → `FLighting = FBruteForceLighting` (`0x896`, CRC `0x91801896`)
  - Half-Lambert: `(int)this[6] < 0 && (dword_1FB5180[268] & 0x200000) != 0` → `FBRDF` (`0x55a`) = `FBRDFHalfLambert` (`0x55b`, CRC `0x602f655b`). (Already modeled.)
- Pass routing: `v3` in `{12, 13}` with alpha `< 1.0` switches between `13` and `17` based on `*(float*)(CBFog+8) == 0.0`.
- Non-G-buffer branches: `0x20` → `sub_131C710`; `0x1000` → `sub_131AF30`; `0x208` → `sub_131B4A0` (`TShadowCast`); `0x104` → `sub_131B6E0` (`TShadowReceive`).

### 3.4 `sub_11E4F70` (18 callers, fog state setter)

When `*((byte*)this + 2955) != 0` (Uber fog enabled):
- `CBFog` (`0x213`): updated if `a3 == 0` (from `dword_1FB4C64` or default).
- `FFog` (`0x4f1`) ← `FFogUber` (`0x4ef`, CRC `0x587a24ef`).
- `FBlendFog` (`0x4db`) ← `FBlendFogUber` (`0x4f0`, CRC `0xaefc84f0`).

When `*((byte*)this + 2955) == 0` (default fog):
- `FFog` (`0x4f1`) ← `FFog` (`1265`).
- `FFogVTF` (`0x4f9`) ← `FFogVTF` (`1273`).
- `FBlendFog` (`0x4db`) ← `FBlendFog` (`1243`).

Matches `Fog::{Default, Uber}` in `key/draw.rs` exactly.

---

## 4. Other `sShader2::request` Callers & Non-Material Renderers

### 4.1 Direct `sShader2::request` (`0x12e59a0`) Callers

| Function | Call Site | `encode_targets` (`arg_4`) | `alt_technique` (`arg_5`) | Extra State Writes |
|---|---|---|---|---|
| `sub_12AF6E0` | `0x12afaf9` | `(*(rt+0x20) >> 20) & 0xF`, else `13` | `*(this+464)` unless `this+76 & 0x100` | `FAlphaTest` (`0x433`): `dword_1E803AC[cmp]` or `FAlphaToCoverage` (`0x43d`, CRC `0xcd3ad43d`) |
| `sub_12B0270` | `0x12b0b33` | `(*(rt+0x20) >> 20) & 0xF`, else `13` | `*(this+464)` unless `this+76 & 0x100` | `FAlphaTest` (`0x433`): `FAlphaToCoverage` (`0x43d`) / `dword_1E803AC[cmp]` / reset (`1075`); saves & restores per-draw override array `v80` around call; `pass = 0` when `*(byte*)(this+345) == 0xFF` |
| `sub_12B3C50` | `0x12b4650` | `*(this+352)` | `*(this+464)` unless `this+76 & 0x100` | **`FFrontFaceNormal` (`0x402`)** = `FFrontFaceNormalTwoSidedLH` (`0x403`, CRC `0xf4391403`) if rasterizer cull bits `(*(rt_desc+16) & 0x38) == 0 && (this[260] & 0x100) == 0`, else self-reset (`1026`). **`FAlphaTest` (`0x433`)** = **`FAlphaToCoverageROP` (`0x43c`, CRC `0xce03a43c`)** if blend A2C bit `0x20` & `(this[324] & 4) != 0` & `v86 != 0`, else `FAlphaToCoverage` (`0x43d`, CRC `0xcd3ad43d`), else `ALPHA_TESTS[cmp]`, else self-reset (`1075`). |

### 4.2 `dword_1E803AC[8]` (`FAlphaTest` Table, XOR mask `0x84F11FFF`)

| Index | `nDraw::COMPARISON_FUNC` | Table Entry | Function | Verified CRC |
|---|---|---|---|---|
| 0 | `NEVER` | `0xafebf435` | `FAlphaTestNever` (`0x435`) | `0x2b1ae435` |
| 1 | `LESS` | `0x093ab438` | `FAlphaTestLess` (`0x438`) | `0x8dcba438` |
| 2 | `EQUAL` | `0x4495843a` | `FAlphaTestEqual` (`0x43a`) | `0xc064943a` |
| 3 | `LESS_EQUAL` | `0x10d43439` | `FAlphaTestLessEqual` (`0x439`) | `0x94252439` |
| 4 | `GREATER` | `0xd0c33436` | `FAlphaTestGreater` (`0x436`) | `0x54322436` |
| 5 | `NOT_EQUAL` | `0x6dd6643b` | `FAlphaTestNotEqual` (`0x43b`) | `0xe927743b` |
| 6 | `GREATER_EQUAL` | `0x0e273437` | `FAlphaTestGreaterEqual` (`0x437`) | `0x8ad62437` |
| 7 | `ALWAYS` | `0x84f11433` | `FAlphaTest` (`0x433`) | `0x00000433` |

Matches `ALPHA_TESTS` in `crates/ddon-schema/src/shader_package/key/draw.rs` exactly.

### 4.3 `sub_8E22E0` (Freeze / Extended `DDMaterial*` `setDrawState` Override)

Vtable entry at `0x1a32ec8`, adjacent to `DDMaterialStd` methods (`0x13eea90`, `0x13ef460`). Zero direct code refs.
- If `(*(byte*)(a2 + 346) & 0xC) != 0`, delegates directly to `DDMaterialStd::setDrawState` (`0x13efe90`).
- Otherwise resets `FUVDetailNormalMap` (`0x580`), `FSpecular` (`0x5c1`), `FReflect` (`0x5ba`), `FDDMaterialFinalCombiner` (`0xb02`), zeroes `tDetailNormalMap` (`0x372`) and `tEnvMap` (`0x37d`), toggles `tDDMaterialAlbedoMapEx` (`0x3f8`), `tDDMaterialNormalMapEx` (`0x3f9`), `tDDMaterialSpecularMapEx` (`0x3fa`), `tDDMaterialEnvMapEx` (`0x3fb`), and sets:
  - `FDDMaterialAlbedo` (`0xaf9`) ← `FDDMaterialAlbedoFreeze` (`0xafa`, CRC `0xad678afa`)
  - `FDDMaterialBump` (`0xafc`) ← `FDDMaterialBumpFreeze` (`0xafd`, CRC `0x951e5afd`)
  - `FDDMaterialSpecular` (`0xaff`) ← `FDDMaterialSpecularFreeze` (`0xb00`, CRC `0x9b21cb00`)

### 4.4 Non-Material Technique Handle Locations (Exact-Index Hits in `.text`)

Non-material renderers share `sub_12B0270` / `sub_12B3C50` (not separate `sShader2::request` callers). Key technique handles located in `.text`:

| Technique | MFX Index | Handle | Representative Functions |
|---|---|---|---|
| `TShadowCast` | `0xb30` | `0x17e15b30` | `0x131b4a0`, `0x1593140` |
| `TShadowReceive` | `0xb22` | `0x66f2ab22` | `0x131b6e0` |
| `TDeferredLighting` | `0xb24` | `0x87a4ab24` | `0x16fd2d0` |
| `TWater` | `0xb3c` | `0x2d87eb3c` | `0x149fdc0` (calls `sub_12B0270`, `sub_11E4F70`, passes 0/16) |
| `TGrass` | `0xb41` | `0xc5357b41` | `0x14ea5c0` (calls `sub_12B0270`, `sub_11E4F70`, pass 13) |
| `TPrimitive` / `TPrimitive2D` | `0xb3a` / `0xb3b` | `0xdea6db3a` / `0xd2659b3b` | `0x1429790` |
| `TSky` | `0xb4a` | `0xe530bb4a` | `0x0e44c10`, `0x14449d0` |
| `TGUI` | `0xb3d` | `0xd7376b3d` | `0x04c07d0`, `0x1325240` (calls `sub_12B0270`) |
| `TAntialiasing` | `0xb15` | `0x47bf2b15` | `0x12ab690`, `0x140b930` |
| `TBloomFilter` | `0xb34` | `0x236fcb34` | `0x12517d0`, `0x1252020` |
| `TFilter` | `0xb18` | `0x316adb18` | `0x12421a0` |
| `TTangentFilter` | `0xb39` | `0x664dbb39` | `0x124fab0` |
| `TImagePlaneFilter` | `0xb35` | `0x135f0b35` | `0x124a5b0` |
| `TLogAverage` | `0xb36` | `0xf29d7b36` | `0x1250350` |
| `TCubeMapFilter` | `0xb37` | `0x54624b37` | `0x146c280`, `0x146c7d0` |
| `TRadialBlurFilter` | `0xb31` | `0x85247b31` | `0x125cd00` |
| `TTVNoiseFilter` | `0xb32` | `0xf34e7b32` | `0x124ef60` |
| `TVarianceFilter` | `0xb33` | `0x94385b33` | `0x1483a10`, `0x1484870` |
| `TAmbientShadow` | `0xb4b` | `0x543d7b4b` | `0x14ff6d0` |
| `TReflectiveShadowMap` | `0xb25` | `0x085f0b25` | `0x1505c70` |
| `TDualParaboloid` | `0xb23` | `0x3d37bb23` | `0x1469cf0` |
| `TLightShaft` | `0xb40` | `0x66677b40` | `0x14711d0` |
| `TMirror` | `0xb4e` | `0x052fab4e` | `0x1474020` |
| `TMirage` | `0xb45` | `0xa401cb45` | `0x14fb390`, `0x14fce20` |
| `TSoftBody` | `0xb47` | `0xee2dab47` | `0x12ccbb0`, `0x12d0f00` |
| `TGPUParticle` / `TInfParticle` | `0xb3f` / `0xb4f` | `0x5f420b3f` / `0x591bab4f` | `0x143c2c0`, `0x143d300`, `0x143a970` |
| `TModelFog` | `0xb2a` | `0xd9f30b2a` | `0x14307e0`, `0x1430e40` |
| `TTextureBlend` | `0xb3e` | `0x78108b3e` | `0x14ae940` |
| `TDDMaterialWaterDepth` | `0xb54` | `0x9f3e5b54` | `0x0e4e9c0` |
| `TBrowserFont` | `0xb58` | `0x9e494b58` | `0x09bd2d0` |

> **Unverified**: `TAdhesion`, `TGSDOFFilter`, and `TTattoo` had 0 exact-index handle hits in `.text` (likely loaded by name/index or via a constant table). `launcher.spkg` was not present under `D:\DDON_02030004\nativePC\usershader\` (it lives inside an archive and is covered by T007). No `launcher.spkg` string literal appeared in the binary's string scan.

---

## 5. `sShader2::request` & `sShader2::calcShaderID` Hook ABI (for Wave 4 Runtime Capture)

**Critical correction from prologue disassembly**: Hex-Rays omits `ECX` on `calcShaderID` because it only forwards `this` to `addShaderCRC`. **Both functions are 32-bit x86 `__thiscall` (`ECX = sShader2* this`).**

### `sShader2::calcShaderID` (`0x12e2330`, `retn 0x14`, no frame pointer)

Prologue: `sub esp, 400h; push ebx; push ebp; mov ebp, ecx; mov ecx, [esp+408h+arg_8]; ...`

| Location | Type | Meaning |
|---|---|---|
| `ECX` | `sShader2*` | `this` (`this+0x24` = object pointer table, indexed by `handle & 0xFFF`) |
| `[esp+0x04]` | `const uint32_t*` | `pass_stages[6]` (stage order hashed: `[0], [3], [4], [2], [1], [5]`) |
| `[esp+0x08]` | `const ShaderState*` | Array of 8-byte `{void* ptr; uint32_t crc;}` state entries |
| `[esp+0x0C]` | `const uint32_t*` | `input_layouts[4]` (nonzero entries hashed as `(h & 0xFFFFF000) \| slot`) |
| `[esp+0x10]` | `uint32_t` | `encode_targets` |
| `[esp+0x14]` | `uint32_t*` | `out_crc32_high` (nullable; JAMCRC high 32 bits) |
| `EAX` (ret) | `uint32_t` | FNV-1 low 32 bits (`basis=0x811C9DC5`, word XOR `0x14DA14DA`) |

### `sShader2::request` (`0x12e59a0`, `retn 0x18`, no frame pointer)

Prologue: `sub esp, 94h; mov edx, [esp+94h+arg_0]; push ebx; mov ebx, ecx; ...`

| Location | Type | Meaning |
|---|---|---|
| `ECX` | `sShader2*` | `this` (`+0x24` objects, `+0x39` loose-cache mode flag, `+0x83100` override-list active flag, `+0x83098` override count) |
| `[esp+0x04]` | `uint32_t` | `technique_handle` (`& 0xFFF` indexes `this+0x24`) |
| `[esp+0x08]` | `uint32_t` | `pass_index` (40-byte stride, stage handles at `tech + 0x1C + 40 * pass`) |
| `[esp+0x0C]` | `const ShaderState*` | Active state array (8-byte stride, `crc` at `+4`) |
| `[esp+0x10]` | `const uint32_t*` | `input_layouts[4]` |
| `[esp+0x14]` | `uint32_t` | `encode_targets` |
| `[esp+0x18]` | `uint32_t` | `alt_technique_handle` (fallback technique, e.g. `TMaterialDummy`, or `0`) |
| `EAX` (ret) | `ShaderObject*` | Resolved shader object, or `NULL` on miss / async compile |

**Runtime capture note**: Hooking `sShader2::request` (`0x12e59a0`) directly captures `(technique_handle, pass_index, input_layouts[4], encode_targets, alt_technique_handle, states_crc[])` and the exact loose cache name `sc\%s\%s\%08x%08x` (`crc32_high`, `fnv1_low`). Remember to also record when `*(byte*)(this + 0x83100) != 0`, since `sub_12E5940`/`sub_12E5E40` temporarily patch state entries and issue a second `calcShaderID` call.

---

## 6. Concrete `DrawState` + `shader_reach` Checklist for T003

- [ ] **Add `LightMask` enum to `DrawState`** (`crates/ddon-schema/src/shader_package/key/draw.rs`):
  - `Enable` (`FLightMaskEnable`, `0x593`)
  - `ShadowMultiRt0` (`FLightMaskShadowMultiRT0`, `0x791`)
  - `ShadowMultiRt1` (`FLightMaskShadowMultiRT1`, `0x792`)
  - `ShadowMultiRt01` (`FLightMaskShadowMultiRT01`, `0x793`)
  - `RtTransparent0` (`FLightMaskRTTransparent0`, `0x6f1`)
  - `RtTransparent1` (`FLightMaskRTTransparent1`, `0x6f2`)
  - `RtSolid0` (`FLightMaskRTSolid0`, `0x6ef`)
  - `RtSolid1` (`FLightMaskRTSolid1`, `0x6f0`)
- [ ] **Add `Morph` rule** in `DrawState::choices()`: set `FMorph = FMorphPosition` when `inputlayout == BRIDGE_LAYOUT (0x2f55c03d)` **or** `inputlayout == NONSKIN_MORPH_LAYOUT (0x4325a03e)` (else reset `FMorph`).
- [ ] **Add `DeferredSampling` enum** (or extend `DeferredLight` / pass-17 branch) in `DrawState::deferred_choices()`: on `PASS_TRANSPARENT` (`17`), emit `FDeferredLightingSamplingLight` = `DiscontinuityFiltering` (`0x55f`) / `DiscontinuityFilteringLayer1` (`0x560`) / `ComformanceFiltering` (`0x561`) instead of unconditional reset.
- [ ] **Add `Lighting::BruteForce` & `Lighting::BruteForceApproximate`** (`FBruteForceLighting` `0x896`, `FBruteForceApproximateLighting` `0x898`) in `DrawState` when `FLighting` is still default and `dword_1FB4C68+0x30d != 0`.
- [ ] **Add `TwoSided` (`FrontFaceNormal`) enum**: `Default` (`FFrontFaceNormal`) vs `TwoSidedLh` (`FFrontFaceNormalTwoSidedLH`, `0x403`).
- [ ] **Add `AlphaTest::CoverageRop`** (`FAlphaToCoverageROP`, `0x43c`) alongside `AlphaTest::Coverage` (`0x43d`).
- [ ] **Wire `tLightMaskMap` (`0x377`) & `tDepthMap` (`0x33a`)** target slots (and verify exact `slot_id` high bits vs `object_id(name) << 12` against `DDOShaderPackage.mfx` + `root.spkg`).
- [ ] **Wire `sub_8E22E0` Freeze overrides** (`FDDMaterial{Albedo,Bump,Specular}Freeze`) as an optional material-draw variant or `shader_solve` candidate.
- [ ] **Index `match_requests` by `SHADER::playout`** in `crates/ddon-client/src/shader_reach/draw_writes.rs` and narrow `encode_targets` sweep to `0..16` (4-bit field in `sub_12AF6E0` / `sub_12B0270`).
- [ ] **Include `FWorldCoordinate` (`0x61c`) & `FShaderAttributes` (`0x625`)** explicit self-resets (safe no-op if already default, ensures parity if a material overrides them).
- [ ] **Add unit tests** in `crates/ddon-schema/tests/it/` and `crates/ddon-client/tests/it/` covering every new `DrawState` variant, both morph layouts (`0x2f55c03d`, `0x4325a03e`), pass-17 deferred sampling modes, and `playout`-indexed matching.

### Unverified Items (For T003 / Wave 3 Follow-Up)
- Runtime `tLightMaskMap` (`scene+0x224`) & `tDepthMap` (`scene+0x27c`) texture `format`/`usage`/`getCRC` values (decode mode may be `0`, matching render targets, or non-zero).
- Exact reason PC 2.3's `setCommonState` bakes `0xC496E000`/`0x377B6000` into `tLightMaskMap`/`tDepthMap` stores (matches how `tNoise` bakes `0x45FBB000`).
- `TAdhesion`, `TGSDOFFilter`, and `TTattoo` technique dispatch sites (no exact-index handle constants in `.text`).
- `launcher.spkg` vs `DDOShaderPackage.mfx` compatibility (inside archive; covered by T007).
- `nDraw::Texture::init` `PC_DECODE_MODES` diff against `02030004` (covered by T006).

---

## 7. Wave 1 (`T003`) Verified Measurements

- **Baked texture slot handle verification** (`object_id(name) << 12` matches PC 2.3 stores verbatim):
  - `tLightMaskMap`: `id = 0x882c496e`, `(id << 12) & 0xFFFF_F000 = 0xc496e000`
  - `tDepthMap`: `id = 0x6da377b6`, `(id << 12) & 0xFFFF_F000 = 0x377b6000`
  - `tNoise`: `id = 0x24c45fbb`, `(id << 12) & 0xFFFF_F000 = 0x45fbb000`
- **Live `--release` `shader_reach` milestone** (`D:\DDON_02030004\nativePC`, `RAYON_NUM_THREADS=2`, `RUST_TEST_THREADS=1`):
  - Before (`037`/`044` baseline): `177 of 7859` requests across `5` techniques.
  - After (`T003` with `FLightMask`/`tLightMaskMap`/`tDepthMap`/`FMorph`/`FFrontFaceNormalTwoSidedLH`/`FAlphaToCoverageROP`/`FBruteForce*`/`DeferredSampling` + `PlayoutMatcher` `ENCODE_TARGETS_COUNT = 64`): **`178 of 7859` requests across `5` techniques** (+1 request, confirming the hard wall of forward `rMaterial` reach and motivating Wave 2's per-shader inverse constraint solver `shader_solve`).
  - **Runtime observation:** `shader_reach_reports_the_pc_clients_reached_requests` took `718.41 s` in release under `RAYON_NUM_THREADS=2` because `extras.rs` evaluated variants across every `base_distinct` suffix; Wave 2 should target fast per-shader inversion directly.
