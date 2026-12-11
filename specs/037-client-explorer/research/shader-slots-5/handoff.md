# SHADER-SLOTS-5 handoff (037 B2373)

## Summary

- **Requests reached:** 10 of 7,860 before, **177 of 7,860 after** (`sa/DX9/root.spkg`). The lead count moved by +167.
  - `TDDMaterialStdEstScr` reaches **137** (it reached 0).
  - `TDDMaterialStdScrVtxAlpBld` reaches 27 (0 before), `TDDMaterialStdEstVfx` 6 (5), `TDDMaterialStdEstObj` 4 (2), `TMaterialNull` 3 (3).
  - The 177 are 147 of 6,738 shaders, 65 of 1,692 vertex programs and 30 of 1,412 pixel programs.
- **The rule (PC code, `DDO_v2.3.0_unpacked.exe`):** `uBaseModel::setCommonState` (`sub_12BD520`) sets `FDissolve=FDissolveTexture` on every draw (store 0x12bdce6). It also binds the global noise texture to `tNoise`, with `crc = getCRC | 0x45FBB000` (straight after that store; the texture is `[dword_1FB4C68+0x2C8]`). The library took this from the PS4 only under instancing, so no non-instanced draw had it.
  - **In the library:** `DrawState::dissolve` (`Dissolve::Own | Texture`) sets both slots. The noise texture's `getCRC` 0 is inferred: the texture's format is not read, and getCRC 0 is the value that reaches the requests. It is marked `// inferred:` beside the render targets' inference.
  - **Lane commit:** `46c6b90` on `shader-slots-5` (explorer main f813433).
- **`.mrl` state count: no reader finding.** The V34 reader's states are the ones the PC loader walks (below). The 21 distinct sets come from texture `crc`s, which depend only on the format.
- **The EstScr draw has no non-constant slot store of its own.** EstScr, EstScrVtxAlpBld and EstVfx share every draw entry with `DDMaterialStd` (below). The missing key element was in the model's common state, not in the material's draw.
- **Programs:** 40 written, 100 stage programs proven by the table, 0 compiled. These are the program writer's causes (SHADER-TREE: void-function semantics, `FViewProj` arity, `VFACE`). Byte-identical programs stay at 0.
- **`done = "B2373"`:** EstScr materials reach requests by a rule taken from the PC code.

## 1. The PC draw of `DDMrlStdEstScr`

The DTIs register `nDraw::DDMrlStdEstScr` at 0x1857210, and its constructor 0x8e2030 stores vtable 0x1a32f00. The vtables share their entry 0x13194f0 and line up as follows (indexes from 0x1a32ef8):

| Entry | EstObj | EstScr | EstScrVtxAlpBld | EstVfx | EstScrWater | DDMaterialStd |
|---|---|---|---|---|---|---|
| 14 `setDrawState` | `sub_8E22E0` | `sub_13EFE90` | `sub_13EFE90` | `sub_13EFE90` | `sub_8E3680` | `sub_13EFE90` |
| 15 `beginDraw` | `sub_13EEA90` | same | same | same | `sub_8E3580` | same |
| 16 | `sub_13EF460` | same | same | same | `sub_8E3590` | same |

- **`sub_13EFE90` (`DDMaterialStd::setDrawState`):** it calls `MaterialStd::setDrawState` (`sub_131A730`), then `setDeferredLightingState` (`sub_13EF560`).
  - It adds one pass on 12 and 13 when material bit 30, a scene flag and scene attribute 0x100000 are set.
  - With no pass and draw flag 0x4000, it selects technique pass 3 on 12 and 13 (`sub_131C1C0(a2, 3)`).
  - It makes no slot store of its own.
- **`sub_13EEA90` (`DDMaterialStd::beginDraw`):** it matches the library's `beginDraw`.
  - The tangent pass (`a3 == 1`) selects technique pass 0 and makes the library's ten tangent stores.
  - Otherwise it resets `FLighting` and selects pass 2 on scene pass 17, else pass 1.
  - `FDeferredLightingEncodeParameter` is `…Overlap` on 15, else `…HalfLambert` when material bit 31 and scene attribute 0x200000 are both set, else its own function.
- **Non-constant stores:** a scan for register stores into the state table finds four in `sub_13EF560` and one in `sub_131A730`, and none in `sub_13EFE90`, `sub_13EEA90` or `sub_13EF460`.
  - `sub_13EF560`: `tDSFBuffer` at 0x13ef934 (pass 17) and `tLightAccumulationTexture0/1` at 0x13ef9f2, 0x13efb54 and 0x13efd37. Each is a render target's `getCRC | id`, which the library already sets.
  - `sub_131A730`: `tAmbientMaskMap` at 0x131a8e2.
  - On solid passes, `sub_13EF560` checks `FBRDF`'s crc against `0x1A1C755A`/`0x7A33155B` (`FBRDF`/`FBRDFHalfLambert`), as the library does.
- **Inherited from `uBaseModel::setCommonState` (`sub_12BD520`), which no material overrides:**
  - `FSkinning` by the model's sign bit (the library has this);
  - `FWorldCoordinate` reset;
  - `tLightMaskMap` from the scene's texture `+0x224` (`| 0xC496E000`);
  - `tCubeMap` from the scene's `+0x27C` (`| 0x377B6000`);
  - **`FDissolve=FDissolveTexture` and `tNoise` (the rule taken);**
  - `FShaderAttributes` reset.

**The package side** (`near.txt`, `ss5_near.rs`): 3,279 of the 6,738 shaders bind `tLightAccumulationTexture0`. The common deferred resource sets all hold `CBDissolve`, `SSDisolveMap` and `tNoise`. No shader binds `tLightAccumulationTexture1` or `tAmbientMaskMap`.

## 2. The `.mrl` state count

- **The PC loader** is `rMaterial::loadEnd`, `sub_13B7FA0` (vtable 0x1e714b8, entry 11; `load` is `sub_13B7E10`, which checks magic `MRL\0`, version 34 and the shader version).
  - It takes the state count from `MATERIAL_INFO+0x18 & 0xFFF`, at 12 bytes per state.
  - It switches on the state's low 4 bits:
    - 0 and 4 (function, procedural): `crc = index | (id ^ fn id)`;
    - 1 (constant buffer): its offset into the block, `crc` 0;
    - 2 (sampler): the sampler object's default value and `crc` from the shader system's table (`+60`/`+64`);
    - 3 (texture): the texture's `getCRC | id`, or the slot's default with index 0.
- **One EstScr material:** `rom/EM/EM030100/obj/em/em030100/model/em030100_00.mrl`, material 2, has 33 states (`states-one-estscr.txt`): 26 function, 4 texture, 4 sampler and 2 constant-buffer states. That is the count `MATERIAL_INFO+0x18 & 0xFFF` gives, and the V34 reader returns all 33.
- **Across EstScr's 29,002 materials** (`states-estscr.txt`): 21 to 42 states each, and no `Procedural` state. Of the two kinds the probe skips:
  - samplers: their `crc` is the sampler object's default in the shader system's table. I did not measure it, and the probe keeps it at 0;
  - procedural: none exist.
- **No reader finding.** The 21 distinct sets are real: a texture state's `crc` depends only on the texture's format. 5,116 texture states (of 134,451) still name a file the client lacks, as before.

## 3. Requests reached

`harvest.sh lib ""` runs SHADER-SLOTS-3's probe (`ss5_materials.rs`) with the library's `Dissolve` enumerated, and then the compile/match. Its output is `reached-dissolve.txt`.

| Run | Rule | Reached | EstScr |
|---|---|---|---|
| `reached-base.txt` | the library before (SHADER-SLOTS-4's) | 10 | 0 |
| `reached-scrworld.txt` | + `FWorldCoordinate=FWorldCoordinateNoNormal`, as `uScrBaseModel::setCommonState` (`sub_DF9B00`, 0xdf9b82) and `uScrModel`'s (0xdf9c22) set it | 10 | 0 |
| `reached-dissolve.txt` | + `Dissolve` (the library now) | **177** | **137** |
| `reached-lightmask.txt` | dissolve + `FLightMask=FLightMaskEnable`, as `uBaseModel::setPrimState` (`sub_12BF980`) sets it on its no-scene or no-light-mask path | 177 | 137 |

- **Not taken: the scroll models' `FWorldCoordinate`.** It doubles the stage suffixes and reaches nothing new without dissolve; I did not test it with dissolve.
- **Not taken: `setPrimState`'s light mask.** It adds no request with dissolve. Its other stores match the library's `FSkinning`/`FSkinningPF`, and it also sets `FMorph=FMorphPosition` on the layouts 0x2F55C03D and 0x4325A03E.

## Next

1. **The program writer:** the 177 requests' 40 programs compile 0 (SHADER-TREE's causes, plus `VFACE`).
2. **The rest of the 7,860:** 3,279 shaders bind `tLightAccumulationTexture0`, so deferred-lit draws make up about half the package. The deferred lights' draws (`Lighting::Deferred`) still reach only through the rules above.
   - A next search could combine dissolve with `setPrimState`'s light mask and the scene's `tLightMaskMap`.
   - The 0x4000 two-pass path of `sub_13EFE90` (technique pass 3) also needs a measure.
   - Count moved: the lead count, if the search finds a rule.

## Files here

- `harvest.sh`, `ss5_materials.rs`: the probe and the compile/match. `ss5_states.rs`: the states of one technique's materials. `ss5_near.rs`: which shaders bind which resources.
- `pc_draw_state.py`: the IDA reads, which are the vtables, the named stores and the constant-store scan.
- The outputs, cut to their result lines: `reached-*.txt`, `states-*.txt` and `near.txt`.
