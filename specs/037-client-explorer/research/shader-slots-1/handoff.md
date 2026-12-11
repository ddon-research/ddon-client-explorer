# SHADER-SLOTS-1 handoff (037 B2186)

## Summary

- **Lane commit:** e6e4117 on `shader-slots-1` (from explorer main b7b2e0b), in `C:/ddon-client-explorer-wt/shader-tree-1`. Signed.
- **Requests reached:** 0 of 7,860 before, **0 of 7,860 after**, in all three harvest runs.
- **Byte-identical programs:** 10 of 3,104 before and after. No request was reached, so no program was paired.
- **Lane check:** `cargo xtask check` passed schemas, lint, doc (with public-api) and deny. The first run hit my 40-minute bound in a cold coverage build. The rerun passed whole: lint 137.5 s, doc 628.6 s, coverage 630.0 s. Coverage is ddon-schema 90.8%, ddon-client 84.5%, ddon-cli 80.2% and workspace 87.4%. `cargo clean` then removed 51.2 GiB.
- **What is missing:** the request words differ by something the seven rules do not cover. See "What is missing" below.

## The choices added

`shader_package::key::DrawState` now holds the report's seven rules. The draw part of `key.rs` moved to `key/draw.rs`, and `key` re-exports it. Each rule cites its PS4 address in a comment.

| Field | Values | Rule |
|---|---|---|
| `lighting: Lighting` | `Forward`, `Deferred(SeparateSpecular / ApproximateSpecular / Monochrome)`, `Tangent` | The deferred functions apply on scene passes 12, 13 and 15, only where the material's `FBRDF` slot holds `FBRDF` or `FBRDFHalfLambert` (`setDeferredLightingState` 0x116b650). The rule also sets `FDeferredLightingSamplingLight` to its own function and binds `tLightAccumulationTexture0`, plus `1` for separate specular. `Tangent` sets `FLighting=FBump` and `FColorModifier=FTangentModifier`, and resets 8 slots to their own functions (`beginDraw` 0x116c100). |
| `lambert: Lambert::Half` (existing) | | Now also sets `FBRDF=FBRDFHalfLambert` (0x1168fc0). The encode parameter is unchanged. |
| `alpha_test: AlphaTest` | `Off`, `Compare(func)`, `Coverage` | The 0x1C1CC50 table maps func 0-6 to Never, Less, Equal, LessEqual, Greater, NotEqual and GreaterEqual. Func 7 (ALWAYS) or any value past the table gives the slot's own function. `Coverage` gives `FAlphaToCoverage` (`setupDraw` 0xe518d0). |
| `fog: Fog` | `Default`, `Uber` | `Uber` sets `FFogUber` and `FBlendFogUber`. `Default` resets `FFog`, `FFogVTF` and `FBlendFog` (`setFogState` 0x1276b90). |
| `ambient_mask: AmbientMask` | `Off`, `On` | `On` applies on passes 12 and 13: it sets `FAmbientMaskEnable` and binds `tAmbientMaskMap` (0x1168b6e). |
| `instancing: Instancing` | `Off`, `On` | `On` sets `FInstancingEnable`, `FInstancingMultiplyEnable`, `FUseGlobalTransparency` and `FDissolveTexture` (`cInstancingCulling` 0x101a11f, 0x101ac01, 0x101af7b, 0x101b0b9). |
| (always) | | No dynamic light: `FDynamicLight0-7` and `FDynamicLightDL0-7` are set to their own functions (`setLightState` 0x1275980). |

**The inference:** a bound render target's texture state is its slot's id bits with `getCRC` 0, because no render-target format has a decode mode. It is marked `// inferred:` in `apply`.

**Tests:** in `crates/ddon-client/tests/shader_pick.rs`, through the public `DrawState::apply`. One test, `a_draw_s_choices_set_the_crcs_the_game_writes`, has 27 rows, one per variant and boundary. A second test covers the tangent resets and the dynamic-light resets.
- Each crc is the literal the PS4 code stores, where the decompile shows it: FLighting (×3), FAmbientMask, FFog, FBlendFog, FBRDF, A2C, and the ids of the three texture slots. The rest follow the verified formula.
- `shader_pick`: 72 passed. Clippy on `ddon-schema` and `ddon-client` (all targets, `-D warnings`) is clean.

**Not settled:** the report gives pass 17's encode parameter as GBUFFER_TRANS, default. The existing tested rule, from SHADER-PICK-2, gives HalfLambert there. I kept the existing rule, since `beginDraw` 0x116c100 is not in the decompiles.

## Requests reached

The harvest is `harvest.sh <out> [mode]`, with the probe `ss1_materials.rs`; both are here. The probe is SHADER-TREE-3b's `st3b_materials.rs`, with its 30 choices replaced by the product of `DrawState` choices for each material:
- weights {0,1,2,4,8};
- Lambert (Half only where the material's bit is set);
- colour ×2, lighting ×5, fog ×2, ambient mask ×2, instancing ×2;
- the material's own alpha test, plus Coverage where the test is on;
- scene passes {12, 15, 17, the material's draw_pass}.

Each draw's writes are found once, by applying it over sentinel states, and are then laid over each material's states. Every technique pass is walked, against 75 heads × `encode_targets` 0..63.

| Run (mode) | Draw states per material | Distinct stage suffixes | Requests reached of 7,860 |
|---|---|---|---|
| SHADER-TREE-3b materials (before) | 30 | 3,185 | 0 |
| `materials` (the seven rules) | 1,200 to 6,400 | 100,310 | **0** |
| `estobj` (plus `DDMrlStdEstObj::setDrawState`'s resets, below) | 1,200 to 6,400 | 76,630 | 0 |
| `estobj-brute-anyalpha` (plus brute-force forward lighting ×2 and every alpha function) | 3,360 to 33,600 | 243,350 | 0 |

Every run read 14,122 `.mrl` files, 50,270 materials and 106 distinct (technique, states, info) sets. The cut logs are `materials.log`, `estobj.log` and `brute.log`.

## What is missing (the fallback, step 3)

**The decompiles are not in the tree.** `research/shader-slots-0/scripts/decomp/` holds no `DDMrlStdEstObj::setDrawState` or `DDMrlStdEstScrWater::setDrawState`; the report says neither was read. I read both in IDA 9.3's `DDOORBIS.elf.c` export (`D:/research/DDON-binaries/IDA9.3/PS4_DDON_02020005_2016_12_21/`, lines 3305444 and 3306513). That export only corroborates, so treat what follows as a lead.

- **`DDMrlStdEstObj::setDrawState` 0x5b5960** returns early to `MaterialStd::setDrawState` on the shadow passes (`ctx & 0xC000000000000`).
  - Otherwise it first resets `FUVDetailNormalMap` (1408), `FSpecular` (1473) and `FReflect` (1466) to their own functions, and clears `tDetailNormalMap` (882) and `tEnvMap` (893) to 0.
  - With `mIsNoFreeze`, it then resets `FDDMaterialAlbedo`, `FDDMaterialBump`, `FDDMaterialSpecular` and `FDDMaterialFinalCombiner` (2809, 2812, 2815, 2818), and clears `tDDMaterial*MapEx` (1016-1019).
  - Without it, `mShaderMode` binds the Ex textures, or else it sets the `*Freeze` functions (2810, 2813, 2816).
  - The `estobj` run applies the reset path to `TDDMaterialStdEstObj` materials. It still reaches 0.
- **`DDMrlStdEstScrWater::setDrawState` 0x5b72c0** only forces the scene pass to `PASS_WATER`. It sets no slot.
- **`createDDMaterialContext` (2819) and `createMaterialContextExEst` (1512):** neither function writes them. They stay at their defaults.
- **`setTechniqueState` 0x11691f0:** re-read. The runtime flags word holds the alpha-test enable at bit 8, the function at bits 9-12 (4 bits) and the reference at bits 14+. The file's `alphatest`/`alphatest_func` (3 bits) feed those bits through `loadEnd`, which is not re-read. The `anyalpha` mode tries all 8 functions regardless, and still reaches 0.

**The seven rules don't account for the gap.** Two places remain, and which one holds it decides the next step:
1. **The PC DX9 client's draw path differs from the PS4's.** The rules come from the PS4 ELF, but the table is `nativePC/sa/DX9/root.spkg`. The 8 baseline hits are system techniques only. The PC 2.3 DDO.exe database (`IDA9.5/PC_DDON_02030004_2017_03_16`) holds the same functions. Its `MaterialStd::setDeferredLightingState` and `beginDraw` would show whether DX9 lights deferred at all, and which passes it requests.
2. **The texture-state rule is wrong.** SHADER-TREE-3b's no-textures mode still leaves every texture slot at 0, so it does not test this rule. A test needs one material request whose stage words are known.

## Next step

Read `nDraw::MaterialStd::beginDraw`, `setDeferredLightingState` and `cDraw::setupDraw` in the PC 2.3 database. This needs an IDA role variant. Then put the PC rules where they differ into `DrawState`, behind a layout parameter, beside `PC_DECODE_MODES`. Rerun `harvest.sh <out> estobj` after that.

Before that, a cheaper discriminator: pair one system technique that takes a material slot, for example `TMaterialStd` with all default states, against the table. The `baseline` mode's 8 hits do not include any material technique. That check tells the draw-path hypothesis (1) from the texture-state hypothesis (2).
