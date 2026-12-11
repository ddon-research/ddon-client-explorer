
Summary (five lines):
1. The draw code doesn't pick slot functions by name. It writes `cDraw::mContext.states[N]`, and N is the system `.mfx` object index. A function state's crc is `((jamcrc(slot) ^ jamcrc(fn)) & 0xfffff) << 12 | fn_index`. Unchanged slots reset to `crc = N`.
2. I scanned every constant crc store in CODE and checked each against that formula: 21,999 candidate stores, **655 verified**, 339 default resets. They cover 186 slots, each with its setter function and address.
3. The material-request slots mostly come from draw facts known offline: the draw pass, the material's flags word, the vertex layout, instancing, and a fixed preview scene. The light functions are never written as constants. They are runtime light choices that the deferred path does not use.
4. The slots with no constant write anywhere stay at their defaults. A computed-index write is not excluded for them.
5. The package below adds the rules as `DrawState` choices and reruns `harvest.sh`. The expected change is from 0 to at least 1 of 7,860 requests reached. I have not measured it, so it is a hypothesis.

# plan-SHADER-SLOTS-0: the draw-time slot rules (037 B2186)

## Method and evidence
- **IDA:** a private copy, `C:/ddon-dwarf-reconstructor-rust/target/ida/shader_slots_0/DDOORBIS.elf.i64`, read-only. `idc.get_idb_path()` matches the copy; metapc, 64-bit, image base 0.
- **cDraw layout, from IDA's types (DWARF-derived):**
  - `cDraw.mContext` is at +264 and `CONTEXT.states` (`nDraw::SHADER_STATE[4096]`) at +544.
  - A `SHADER_STATE` is 16 bytes, with `ivalue` at +0 and `crc` at +8, so state i's crc is at disp `816 + 16*i`.
  - `mDefaultStates` is at +32.
- **Names:** from the PC `DDOShaderPackage.mfx` object table (`shader-pick-2-prep/out/mfx/DDOShaderPackage.mfx.json`). SHADER-PICK-2-PREP showed that the indexes carry over to the PS4.
  - The crc formula held for every verified store, for example FLighting=FBump `0xDC240582`, `(0x23990 ^ 0xffbd0) = 0xdc240`.
  - So each pairing is proven by the hash, not only by the index.
- **Scan:** `scripts/ida_crc_stores.py` → `scripts/crc_stores_verified.out.txt` (`hits=21999 verified=655 default_resets=339 unverified=2022`). The unverified stores are other structs at the same displacements.
- **Decompiles:**
  - `scripts/decomp/*.ps4.c`, raw Hex-Rays output of the key functions.
  - `*.condensed.out.txt`, the same output through `scripts/condense.py`, which drops the state-cue bookkeeping and names each `states[N]` and crc constant.
- **`scripts/slot_users.out.txt`:** every instruction whose displacement is a chosen slot's `ivalue` or `crc`. Only its lines that name `states` are meaningful; the rest are other structs.

## The table
Offline facts: **M** = a material field (`nDraw::Material` flags word at +0x18, from the `.mrl`); **V** = the model's vertex layout or primitive; **P** = the draw pass, which the walk already enumerates; **S** = a fixed preview-scene default; **X** = not knowable offline.

| Slot (index) | Function(s) it picks | Rule | Source (PS4 address) | Offline fact |
|---|---|---|---|---|
| FLighting (1372) | FLightingDeferredLighting / ...ApproximateSpecular / ...SeparateSpecular | Deferred path: only when not `mDeferredLightingForcedForwardRendering`, `pscene->mAttributes & 0x4000`, a solid pass (or pass 17 with scene attribute 0x2000 and material byte+31 bit 0x10), and FBRDF is FBRDF or FBRDFHalfLambert. The choice follows `pscene->mDeferredLightingLightType`: SEPARATE_SPECULAR → SeparateSpecular, APPROXIMATE_SPECULAR → ApproximateSpecular, MONOCHROME_SPECULAR → DeferredLighting. | `nDraw::MaterialStd::setDeferredLightingState` 0x116b650 (stores 0x116bc5a, 0x116beba, 0x116bf4a, 0x116bfce) | S: deferred on; the light type is a scene parameter, so enumerate the 3 choices |
| FLighting (1372) | FBruteForceLighting / FBruteForceApproximateLighting | Forward path: `sRender::mUseBruteForceLighting` and FLighting still at its default. Approximate when `mUseApproximateLighting`. | `nDraw::Material::setDrawState` 0x1168a30 (0x1168e80, 0x1168f16) | S: not the deferred route, so leave it out of the first pass |
| FLighting (1372), FColorModifier (1505) | FBump, FTangentModifier | Tangent pass (`beginDraw` pass 1) also resets FLightMask, FOcclusion, FSpecular-group slots 1392/1433/1473/1483/1493 (FDistortion) and FShininess (1479) to their defaults | `nDraw::MaterialStd::beginDraw` 0x116c100 (0x116c384, 0x116c5cd) | P |
| FDeferredLightingEncodeParameter (1784) | default / ...HalfLambert / ...Overlap | Pass 15 → Overlap; pass 17 → GBUFFER_TRANS, default; any other pass → default, or HalfLambert when material flags bit 63 and scene attribute 0x200000 | `beginDraw` 0x116c100 (0x116c78b, 0x116c9b6) | P + M (bit 63) |
| FBRDF (1370) | FBRDFHalfLambert | Material flags bit 63 and `mSceneAttribute & 0x200000` | `Material::setDrawState` 0x1168fc0 | M + S |
| FAmbientMask (1826) | FAmbientMaskEnable (with `tAmbientMaskMap` 923) | Pass `(p & ~1) == 12` and the scene has an ambient-mask render target (`mpRTView[10][0]`); otherwise default | `Material::setDrawState` 0x1168b6e | S (enumerate both) |
| FAlphaTest (1075) | FAlphaTestNever/Less/Equal/LessEqual/Greater/NotEqual/GreaterEqual; func 7 (ALWAYS) → default; FAlphaToCoverage / FAlphaToCoverageROP | `sstate` bit 20 = alpha test on; function = `(sstate>>3)&0xff` → `dword_1C1CC50[func] ^ 0x84F11000` (table read: 0 Never, 1 Less, 2 Equal, 3 LessEqual, 4 Greater, 5 NotEqual, 6 GreaterEqual, 7 → slot default). Bit 2 (alpha-to-coverage, from the blend state's desc bit 0) → AlphaToCoverage, or ROP when target 0 has `mMiscFlags & 0x20` and sstate bit 19. | `cDraw::setupDraw` 0xe518d0 (0xe51e4e, 0xe51f7c) | M: the `sstate` bits come from the material flags through `Material::setTechniqueState` 0x11691f0 (enable bit 8, function bits 9-12, ref bits 14+, per SHADER-PICK-2-PREP; not re-read here) |
| FFrontFaceNormal (1026) | default only | Reset in `setupDraw` | 0xe51c33 | fixed default |
| FFog (1265), FBlendFog (1243) | FFogUber, FBlendFogUber | Scene `mIsUberFog` → Uber; otherwise FFog, FFogVTF and FBlendFog stay at their defaults. Called from `Material::setDrawState` on the forward passes (flags `0x8813…`) and from `MaterialStd::setDrawState` on pass 12 with flag 0x4000…. | `sScene::setFogState` 0x1276b90 (0x1276f45, 0x1276fba) | S: enumerate {default, Uber}; other fog functions belong to special units only (uColorFog, uSkyFog, uLightScatteringFog) |
| FDynamicLight0-7 (1329-1336) | per light: FInfiniteLight[B/S/D], FPointLight[B/S/D/R/BR/SR/DR], FSpotLight[...], FCapsuleLight, FCuboidLight[B/S/D] | `sScene::setLightState` 0x1275980 calls each light's `uLight::setState` 0xf0cd50. That writes `qword_1C1C330[slot]` = `mLightFunction` (or `mApproxLightFunction`), chosen in each light class's `moveAfter` (uInfiniteLight 0xf0eb00, uPointLight 0xf104e0, uSpotLight 0xf133c0, uCapsuleLight 0xf11910, uCuboidLight 0xf15460). Slots from light_num to 7 reset to default (tables `dword 0x1C1D760` = FDynamicLight0-7, `0x1C1D7C0` = FDynamicLightDL0-7). | as listed | X (scene lights). Preview: 0 lights → all default. The deferred FLighting functions presumably reach no FDynamicLight slot (not verified) |
| FSkinning (1290), FSkinningPF (1298) | 1Weight/2Weight/4WeightBranch/8WeightBranch, None | From the primitive's weight count (SHADER-PICK-2-PREP) | `uBaseModel::setPrimState` 0xe6acb0 | V |
| FMorph (1562) | FMorphPosition | Vertex layouts 0x2f55c03d / 0x4325a03e | `setPrimState` 0xe6b291 | V |
| FLightMask (1420) | Enable, RTSolid0/1, RTTransparent0/1 | Primitive light-mask bits | `setPrimState` | V (primitive flags) |
| FInstancing (1547), FInstancingMultiply (1545), FDefaultTransparency (1508), FDissolve (1499) | FInstancingEnable, FInstancingMultiplyEnable, FUseGlobalTransparency, FDissolveTexture | Instanced draws only (cInstancingCulling); FDissolveTexture also in `uBaseModel::draw` and `setCommonState` while fading | `cInstancingCulling::begin` 0x101a11f, `drawInstance` 0x101ac01 / 0x101af7b / 0x101b0b9 | M/V: instanced resource or not; otherwise default |
| FWorldCoordinate (1564) | NoNormal, Swing, Symmetry, FromTexture, LatticeDeform | Special model classes only (uScrModel, cSwingModel, cPrim, uModel VTF, uSimSoftBody) | see `crc_stores_verified.out.txt` | default for an ordinary model |
| FColorModifier (1505) | FPrimiteveColorModifier | cPrim only | 0x1327de7 | default |
| FFinalCombiner (1506) | Water/Mirage/SkyCloud combiners | Those units only | — | default |
| FViewProj (1028) | FUVProj, FParaboloidProjection | MaterialSSS, uDPEnvMap only | — | default |
| FShadowReceiveFaceAttn* (1708, 1907-1910) | Cut, Increase | Shadow receive setup | `uBaseModel::setupShadow` 0xe69fb6… | X / default |

## What I found no write for
No verified constant crc store, and no direct-displacement access, was found for:
- FWorldMatrix (1561) and FDepthTest (1502): no constant store and no direct access at all;
- FDeferredLightingEncodeNormal (1320): only read or reset in `cDraw::beginScene`;
- FDeferredLightingEncodeParameterMRT (1787);
- FAppClip (2750) and FAppOutline (2771);
- createDDMaterialContext (2819) and createMaterialContextExEst (1512);
- FOcclusion, FShininess and FDistortion: only reset to their defaults in `beginDraw`.

Treat these as default, but a computed-index write (as in `uLight::setState`) is not excluded. createDDMaterialContext is the likeliest exception: `nDraw::DDMrlStdEstObj::setDrawState` 0x5b5960 and `DDMrlStdEstScrWater::setDrawState` 0x5b72c0 were not read.

## Not knowable offline
- The scene's light set (FDynamicLight0-7 functions and count).
- `mDeferredLightingLightType`, `mIsUberFog`, the ambient-mask target, `mSceneAttribute 0x200000`, and `mDeferredLightingTransparentType`. These are scene and stage parameters. For a static pairing, enumerate their few values: at most 3 × 2 × 2 × 2.
- Forward or brute-force rendering (`sRender` flags).

## Ready-to-brief package (explorer, 037): SHADER-SLOTS-1
Add these `DrawState` choices to `shader_package::key`, beside skinning, encoding and colour space:
1. `lighting`: {DeferredSeparateSpecular, DeferredApproximateSpecular, DeferredMonochrome (→FLightingDeferredLighting)} on solid passes. FLighting=FBump with FColorModifier=FTangentModifier on technique pass 0 (tangent), plus that pass's resets.
2. `encode_parameter` from the pass: 15 → Overlap, 17 → default, other → default or HalfLambert by material flags bit 63 × scene HalfLambert {off, on}. HalfLambert also sets FBRDF=FBRDFHalfLambert.
3. `alpha_test` from the material flags word: bit 8 and bits 9-12 through the 0x1C1CC50 table, with ALWAYS → default. Alpha-to-coverage {off, on} only where the blend state asks.
4. `fog`: {default, Uber} for FFog and FBlendFog together.
5. `ambient_mask`: {default, Enable} on passes 12/13.
6. `instancing`: {off, on}. On sets FInstancing, FInstancingMultiply, FDefaultTransparency=FUseGlobalTransparency and FDissolve=FDissolveTexture.
7. `dynamic_lights` = 0, so FDynamicLight0-7 stay at default. Keep every other slot named above at its default.

Then rerun SHADER-TREE-3b's `harvest.sh <out>` in materials mode. The choices multiply to at most 3 × 2 × 9 × 2 × 2 × 2 per material set, a searchable product.
- **Lead number:** the requests reached go from 0 to at least 1 of 7,860. A first hit confirms both the slot rules and the texture-state rule. This is my expectation, not a measurement.
- **The byte-identical count (10 of 3,104)** moves only once requests pair.
- **Gate:** `harvest.sh` (its seconds as SHADER-TREE-3b measured them) plus the lane's `cargo xtask check`.
- **If it stays 0:** read the two `DDMrl*::setDrawState` functions (createDDMaterialContext), then re-read `setTechniqueState` 0x11691f0 for the flag bits.

## Not verified
- The material-flags-to-`sstate` bit mapping for the alpha test; I took it from SHADER-PICK-2-PREP.
- That the deferred FLighting functions reach no FDynamicLight slot in the walk.
- A computed-index write for the slots in the "no write" list.
- The default value of `mDeferredLightingLightType` in DDON's scene params.
- The DD-specific `setDrawState` functions (0x5b5960, 0x5b72c0) were not read.
- The `.mfx` names are the PC 2.3 package's, applied to the PS4 indexes, as in SHADER-PICK-2-PREP; every pairing above is confirmed by the crc hash.

## Files
All under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/shader-slots-0/scripts/`:
- `ida_crc_stores.py` → `crc_stores_verified.out.txt`;
- `condense.py`;
- `slot_users.out.txt`;
- `decomp/*.ps4.c` and `decomp/*.condensed.out.txt`. These cover:
  - `MaterialStd::beginDraw`, `MaterialStd::setDrawState`, `MaterialStd::setDeferredLightingState`;
  - `Material::setDrawState`, `Material::setTechniqueState`;
  - `cDraw::setupDraw`, `cDraw::beginScene`;
  - `sScene::setFogState`, `sScene::setLightState`, `sScene::setAmbientState`, `sScene::pickDynamicLightFromScene`;
  - `uLight::setState` and the `moveAfter` functions of the point, spot and capsule light classes;
  - `cInstancingCulling::begin` and `drawInstance`;
  - `uBaseModel::setCommonState`.
