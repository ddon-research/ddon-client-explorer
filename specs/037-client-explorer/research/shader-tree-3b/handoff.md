# SHADER-TREE-3b handoff (037 B2186)

## Step 1: the lane is mergeable

- **Lane:** `C:/ddon-client-explorer-wt/shader-tree-1`, branch `shader-tree-3`.
- **Merge:** explorer main 746da6b was merged in (7e3ea76).
- **Coverage fix:** ad15916, signed. It adds one outcome test of `shader programs` through `ddon_cli::run`. The effect has two techniques. The test checks that `programs.tsv` lists each pass stage, a stage two passes share is written once, and each function that does not read is refused with its file and entry.
- **Check:** `cargo xtask check` with `CARGO_BUILD_JOBS=8` exits 0. Coverage is ddon-cli **80.2%** (5,062 of 6,308 lines), workspace 87.4%, coverage step 612 s (`check-lines.log`).
- **Merged:** the coordinator merged it, so explorer main is b7b2e0b.
- **Cleanup:** `cargo clean` in the lane removed 70.6 GiB.

## Step 2: the materials harvest

`st3b_materials.rs` ran from the lane's `crates/ddon-cli/examples/`, then was removed. `harvest.sh <out> [mode]` runs it, then compiles with SHADER-TREE-3's `compile.py` and `proven.py`. It reads the client only.

- **Textures:** 81,927 `.tex` files under `rom`, all read. Each format comes from the header word at 0xc; every 250th file was also read whole through `ddon_client::texture::Texture` and matched. No file has version 0xa09d (linear).
  - The formats are 24 (24,841), 20 (23,223), 31 (18,551), 25 (11,233), 19 (2,890), 37 (557), 40 (327), 43 (261), 14 (29), 22 (8), 10 (6) and 39 (1).
- **Materials:** 14,122 `.mrl` files, all read as version 34.
  - They hold 50,270 materials, and `EffectNames` names every class.
  - That gives **96 distinct (technique, states) sets**, or 75 without the texture states.
- **Texture states:** 134,451 in all.
  - 128,774 found their texture in the material's own archive folder, and 0 found it only in another folder.
  - 5,116 name a missing texture, 561 the shader default, and 0 a lookup table.
- **The state rule** follows `rMaterial::load`/`loadEnd`. A function state goes through `States::set_function`. A texture state's crc is `handle & 0xFFFFF000 | texture_crc(format, DEFAULT)`.
- **The walk:** each set goes through every pass of its class's technique, under the draw's 30 slot choices, then the 75 input sets × `encode_targets` 0..63.

### Requests reached

The baseline is the brief's "270" re-measured. SHADER-TREE-3's `st3_pair.rs` prints `found 270 ids 8`: 270 counts (pass, choice, head) hits, and they come down to **8 distinct table requests of 7,860**. They are the system techniques at their default states.

| Run (`harvest.sh` mode) | Distinct stage suffixes | Requests reached of 7,860 |
|---|---|---|
| `baseline`: every technique, default states | 1,055 | 8 |
| materials: function and texture states | 3,185 | **0** |
| `no-textures`: function states only | 2,625 | 0 |
| `tdef`: other texture slots default to their id bits | 3,185 | 0 |
| `alldef`: textures, samplers and buffers default to their id bits | 3,185 | 0 |
| `tdef-withindex`: id bits with the index | 3,185 | 0 |
| `anytech`: every material set under every technique | 37,561 | 8 (the baseline's) |

**The materials' states reach none of the 7,860 requests.** The cause is visible in the `slots` mode, which lists each function slot a material technique's walk passes through:

- **Materials set only some slots.** They set the `FUV*Map` slots, `FAlbedo`, `FBump`, `FTransparency`, `FSpecular`, `FReflect` and `FAmbient`.
- **About 40 slots in every material request stay at their defaults** because the draw sets them, and the probe has no rule for them:
  - `FDynamicLight0` to `FDynamicLight7`, `FLighting`, `FLightMask`, `FFog`, `FBlendFog`;
  - `FAlphaTest`, `FDepthTest`, `FDissolve`, `FDistortion`, `FOcclusion`, `FMorph`;
  - `FInstancingMultiply`, `FWorldMatrix`, `FWorldCoordinate`, `FViewProj`;
  - `FDeferredLightingEncodeNormal`, `FDeferredLightingEncodeParameterMRT`;
  - `FFinalCombiner`, `FFinalCombinerNoFog`, `FColorModifier`, `FAppClip`, `FAppOutline`;
  - `FShininess`, `FFrontFaceNormal`, `FDefaultTransparency`, `FAmbientMask`, `FBRDF`;
  - `createMaterialContextExEst` and `createDDMaterialContext`.
- **Too many combinations to search.** Each slot has several functions, so even 8 lights × a few choices each give far more combinations than a search can cover. The texture-state rule cannot be confirmed or refuted until those slots are known.

### Byte-identical programs

- **Before:** 10 of 3,104 (tree route 7, union with the decompiler route 10).
- **After:** **10 of 3,104**, unchanged. With no request reached, the materials pair no new program. The `anytech` run pairs the same 15 stage programs as before: 2 byte-identical (2646, 2872), 6 differ and 7 do not compile.

## Next step

Recover from DDO.exe (IDA, the PC 2.3 database) which draw-time code sets each of those slots, and from what. The places to look:

- `cDraw` and `nDraw::MaterialStd::beginDraw`;
- the light setup (`FDynamicLight*`, `FLighting`);
- fog, the alpha test, instancing (`FInstancingMultiply`, `FWorldMatrix`) and `FMorph`.

Write each rule as a `DrawState` choice in `shader_package::key`, beside the skinning, encoding and colour-space choices it already holds. Then rerun `harvest.sh` on the materials. A first hit confirms the slot rules and the texture-state rule together. This moves the count only once requests pair, and it needs an IDA role variant.

## Files

All under `specs/037-client-explorer/research/shader-tree-3b/`:

- `st3b_materials.rs`, the probe, with modes `baseline`, `no-textures`, `tdef`, `alldef`, `tdef-withindex`, `anytech` and `slots`;
- `harvest.sh`;
- `check-lines.log`, the lane check's step and coverage lines.
