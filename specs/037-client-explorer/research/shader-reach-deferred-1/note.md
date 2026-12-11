# SHADER-REACH-DEFERRED-1 (037 B2462): stopped notes

Stopped on 2026-12-06 because the shader-request work was postponed. No rule landed. This file
is a hand-back note for the coordinator. It is not for main: AGENTS.md keeps research notes out of
the repository.

## Measured (SHADER-SLOTS-5's probe `ss5_materials.rs`, run as a scratch example)

| Run | Rule added | Requests reached of 7,860 |
|---|---|---|
| base (`""`, branch base 0a52a56) | none | **177** (EstScr 137, ScrVtxAlpBld 27, EstVfx 6, EstObj 4, Null 3), the same as SHADER-SLOTS-5 |
| `lmap=0/80` | `FLightMask=FLightMaskEnable` and `tLightMaskMap = 0xC496E000 \| G` for G 0 and 0x80, on every draw except tangent | **178** (+1: `d8cec4d1c0ed9555`, TDDMaterialStdEstVfx, technique pass 0, scene pass 12; none lost). This run does not say which G reached it |
| `dsf` (written, not run) | deferred lighting on pass 17 as below | not measured |

## Read (PC 02030004 `DDO_v2.3.0_unpacked.exe`, read-only idalib copy, deleted)

A draw's state *i* is at `draw + 504 + 8*i`: the value, then the `crc`.

- **`uBaseModel::setPrimState` (0x12bf980):** `FLightMask` is state 0x58C (1420, slot id 0xEA1AC).
  - With no scene, or `model & prim & 0x104` clear, it stores crc 0x93455593 (`FLightMaskEnable`, 1427).
  - Otherwise it uses the table at 0x1E6B2A0 (`0x795f9593, 0x6ae3d791, 0x19eab792, 0xd4a85793`), indexed by v16. v16 is 0 except on pass 17, so every non-transparent draw also gets 0x93455593.
  - Both paths fill `CBLightMask` (state 0x227).
- **`uBaseModel::setCommonState` (0x12bd520):** `tLightMaskMap` (state 0x377) is the scene's `+0x224` texture's `+12` word `| 0xC496E000`.
  - A render target named "LightMask" is created with format 0x27 and stored at `+0x29C` (`mpLightMask`, 0x15e961b to 0x15e962b). Format 39 has no PC decode mode, so its getCRC would be 0.
  - I did not prove the link between `+0x29C` and the scene's `+0x224`.
- **`nDraw::MaterialStd::setDeferredLightingState` (0x13ef560):**
  - It lights pass 17 too, when scene flag 0x4000 and 0x2000 are set, the material has `0x10000000` (`this+6`) and `FBRDF` is `FBRDF`/`FBRDFHalfLambert`. The library lights only 12, 13 and 15.
  - On pass 17:
    - `FDeferredLightingSamplingLight` (0x55E) is set by the scene's `[191]`: 0 gives 0x1e32055f (`…DiscontinuityFiltering`), 1 gives 0x22920560 (`…DiscontinuityFilteringLayer1`), 2 gives 0x9ffed561 (`…ComformanceFiltering`);
    - `tDSFBuffer` (0x36B) is render target (8,1) `| 0xF0061000`;
    - `tLightAccumulationTexture0` (0x368) is render target (9,0) `| 0x225B6000`.
  - On the solid passes: the sampling light keeps its own function (1374), and the accumulation comes from render target (7,0).
  - On both: `FLighting` (0x55C) is set by the scene's `[189]`: 0 gives 0x3dcf8562, 1 gives 0xfa80b563, 2 gives 0x6820d564 and binds `tLightAccumulationTexture1` (0x369, `| 0x51520000`).
- **`DDMaterialStd::setDrawState` (0x13efe90):** with no pass and draw flag 0x4000 on 12 and 13, it calls `sub_11E4F70(draw, 0)` and selects technique pass 3. The probe already walks every technique pass, so only `sub_11E4F70`'s states could add anything (not read).

## Left

- Run `dsf`. 293 shaders bind `tDSFBuffer`, and no library rule sets it.
- Find which G reached `d8cec4d1c0ed9555`.
- Read `sub_11E4F70`.
- The reach count has no committed command: proposal SHADER-REACH-CMD-1.
