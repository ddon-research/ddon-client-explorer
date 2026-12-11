
Summary:
1. All 10 skin materials of `pl000000_00` (ids 3 and 4, Leo's body) use `FAlbedo = FEditSimpleAlbedoMapAlphaMap` and `FUVAlbedoBlendMap = FUVPrimary`. The blend map is read at the primary UV, not at the view normal. The id-4 materials (6) take `pl000000_bodymask_BM` and the id-3 materials (4) take `pl000000_facemask_BM`.
2. Six pixel programs in `root.spkg` declare `fBAlbedoBlendRate2`, and all six compute the same albedo: `A = a² · lerp(1, a², r) · lerp(1, a², (1−a.a)·r2) · lerp(1, b²·C.rgb, b.a·C.w)`, then `sqrt` on output. None of the five skin candidates reads `fAlbedoColor`.
3. **The skin can be baked.** The albedo is a per-texel function of tAlbedoMap, tAlbedoBlendMap (same UV) and constants. It multiplies the lighting as a plain diffuse albedo, with no view, light or vertex input. The makeup (id 10, `mk120000`, `FAlbedoMapBlendMaxAlpha`) can be baked too: `lerp(a²·fAlbedoColor, b²·C.rgb, b.a·C.w)`, alpha `max(a.a, b.a) × vertex alpha × fTransparency`. Which program the makeup runs is picked by shape and is not proven.
4. Leo (skin[1]): `C = (1.09558, 1.047619, 0.986682, 1)` and `fBAlbedoBlendRate = −0.021647`. Where the mask is white and opaque, the output is multiplied by (1.0467, 1.0235, 0.9933), a warm tint. Measured over the maps: R +5.5%, G +3.3%, B +0.3% (body and face alike). The negative rate brightens dark texels by up to +1.08% on the output and leaves white unchanged.
5. A gap in the explorer: for skin, `materials.rs` exports tAlbedoMap raw. `not_applied` flags only the `FUVViewNormal` case, so the skin blend map, which darkens even at rest where the mask is grey, is neither applied nor listed as not applied.

# plan-SKIN-BLEND-EVIDENCE-1: how the skin and makeup shaders use the edit colours (037 B1931)

Read-only. Explorer release `C:/ddon-dwarf-reconstructor-rust/target/explorer/main-release/release/ddon-client-explorer.exe` (explorer main 4b2c5c0). Inputs:
- the PC client `D:/DDON_02030004/nativePC`;
- Leo's body `.mrl`, SHA-256 `063c2321…c302f`, the same as `rom/Human/obj/pl/pl000000/model/pl000000_00.mrl`.

The brief's path `nativePC/rom/usershader/` does not exist. The effect file is `nativePC/usershader/DDOShaderPackage.mfx` and the program package is `nativePC/sa/DX9/root/sc/DX9/root.spkg`. No fxc was on PATH, so `shader hlsl` decompiled the programs but did not compile them back. The HLSL is the explorer's decompile, not proven equal to the original source.

## 1. Programs and functions per material

**The materials.** `material_dump.py` (from shader-apply-research-1) over `pl000000_00.mrl` writes `out/material_dump.pl000000_00.out.txt`. All 19 materials are `nDraw::DDMrlStdEstObj` (TDDMaterialStdEstObj).

| Materials | Count | FAlbedo | FUVAlbedoMap / FUVAlbedoBlendMap | tAlbedoBlendMap |
|---|---|---|---|---|
| id 4: body, arm, hand, foot, leg, waist | 6 | FEditSimpleAlbedoMapAlphaMap | FUVPrimary / FUVPrimary | pl000000_bodymask_BM |
| id 3: head00, ear00, face00, neck00 | 4 | FEditSimpleAlbedoMapAlphaMap | FUVPrimary / FUVPrimary | pl000000_facemask_BM |

- **Constants.** `CBBurnCommon` holds 1 1 1 0 0 0.2 0 0 0 … in all 10. The member offsets come from the `.mfx`, `edit-color-evidence-1/scripts/out/cbuffers.txt`:
  - `fBBlendMapColor` @0..2
  - `fBAlphaClipThreshold` @3
  - `fBBlendAlphaThreshold` @4
  - `fBBlendAlphaBand` @5
  - `fBSpecularBlendRate` @6
  - `fBAlbedoBlendRate` @7
  - `fBAlbedoBlendRate2` @8

  So at rest `fBAlbedoBlendRate = 0` and `fBAlbedoBlendRate2 = 0`. `$Globals` @4..7 is `fAlbedoBlendColor`, which is (1, 1, 1, 1) at rest.
- **Other choices:** FBump = FBumpDetailNormalMap, FSpecular = FSpecularMap, FAmbient = FAmbientSH. FReflect has no env map and there is no burn map.

**The program.** `calcShaderID` (B55) is still unread, so the program is picked by sampler set. shader-apply-research-1's `ps_samplers.face.out.txt` lists 17 programs that sample the face's slots. Five of them have no tEnvMap or tAlbedoBurnMap: 2185, 2189, 1714, 2092 and 2448. I decompiled each one alone (`shader hlsl --program N --out out/hlsl root.spkg`).

Their albedo code is the same text, line for line; only the register numbers differ. So the choice among them does not change the albedo.

**The census.** `edit_albedo_census.py` ran over all 3,104 programs (`shader hlsl --out out/hlsl-all`, 2.4 s), writing `out/edit_albedo_census.out.txt`:
- 1,412 pixel programs;
- 6 of them declare `fBAlbedoBlendRate2`: 1714, 1730, 2092, 2185, 2189 and 2448;
- the six fall into 3 text shapes that differ only in how the constant 1.0 is loaded, and all compute the formula below.

`fBAlbedoBlendRate2` is FEditSimpleAlbedoMapAlphaMap's own constant, so whichever program the game binds, the skin's albedo is this formula. That identification is inferred from the constant; the function's statement tree in the `.mfx` is kept as raw bytes, which the explorer does not decode.

## 2. The formula

From `out/hlsl/2185_ps_004f51cc.hlsl` l.144-159; the other four candidates are the same. The inputs:
- `a` is the tAlbedoMap texel and `b` the tAlbedoBlendMap texel, both at the same UV (`r7.zw = v5`, TEXCOORD4, the primary UV).
- `C = $Globals.fAlbedoBlendColor`, `r = CBBurnCommon.fBAlbedoBlendRate` (`CBBurnCommon__packed1.w`), `r2 = fBAlbedoBlendRate2`.
- The game works in gamma 2.0.

```
A  = a.rgb²
A *= 1 + r  * (a.rgb² - 1)                 // lerp(1, a², r)               l.148-151
A *= 1 + (1 - a.a) * r2 * (a.rgb² - 1)     // lerp(1, a², (1-a.a)·r2)      l.152-155  (albedo alpha = wrinkle/muscle mask)
A *= 1 + b.a * C.w * (b.rgb² * C.rgb - 1)  // lerp(1, b²·C.rgb, b.a·C.w)   l.156-159
A  = lerp(A, ex.rgb², ex.a * fDDMaterialFactor.x)   // material controller tDDMaterialAlbedoMapEx, 0 at rest
```

- `A` then multiplies the diffuse lighting (`r7 = r6·r2 + specular`, l.271). It is a plain albedo, and `fAlbedoColor` is not read.
- **What the edit sets.** `calcMaterial` sets `C` ← the skin row's xyzw and `r` ← `0.5·(1 − mean(rgb))`. On id 3 it sets `r2` ← lerp(mWrinkleAlbedoBlendRate, mWrinkle); on id 4, ← lerp(mMuscleAlbedoBlendRate, mMuscle) (edit-color-evidence-1 §2).

## 3. Bakeable

**Skin (ids 3 and 4): yes.** The albedo is a per-texel function of two textures sampled at one UV and of constants only. It has no view, light, normal or vertex term.

The bake in the explorer's terms sits beside `colors.rs::color_mask`. Per albedo texel, it reads the mask texel at the same place in its map, as `colors.rs` already does:

```
for ch in 0..3:
    a2 = unit(albedo[ch])²
    v  = a2 * (1 + rate*(a2-1)) * (1 + (1-unit(albedo[3]))*rate2*(a2-1))
    b2 = unit(blend[ch])²
    v *= 1 + unit(blend[3]) * C[3] * (b2*C[ch] - 1)
    out[ch] = sqrt(max(v,0))
```

The baked texel keeps the albedo's alpha. Its condition is `FAlbedo == "FEditSimpleAlbedoMapAlphaMap"`; its constants are:
- `$Globals.fAlbedoBlendColor`;
- `CBBurnCommon.fBAlbedoBlendRate` and `.fBAlbedoBlendRate2`;
- each overridden first by the edit rows, per edit-color-evidence-1 §5.

The skin palette could be one `KHR_materials_variants` variant per row, as the colour sets are, or just Leo's row.

**Even at rest** (C = 1, r = r2 = 0) the third factor is `lerp(1, b², b.a)`. The masks are not all white:
- bodymask: 15,702 of 16,384 texels are white; 40 texels are (123, 125, 123), with alpha 255;
- so the rest look darkens those regions as well.

Today `materials.rs` sets tAlbedoMap as the base colour (l.94), and `not_applied` (l.198) flags only `FUVViewNormal`. So this blend is silently dropped. The fix is either to bake it, or at least to list it in `not_applied`.

**Makeup (id 10): yes, as an overlay texture.** `mk120000.mrl` is the makeup model `character_edit_common/obj/mk/mk120000/model/`; its `MATERIAL_INFO.id` is 10, in `out/mk/mk120000.mrl.json`. Its choices:
- FAlbedo = FAlbedoMapBlendMaxAlpha, FUVAlbedoBlendMap = FUVPrimary, FTransparency = FTransparencyAlpha;
- tAlbedoMap and tAlbedoBlendMap are both `mk120000_000_BM` in the file; at run time they become the makeup and scar textures.

The `--blend` census (`out/blend_albedo_census.out.txt`) finds the max-alpha shape in programs 1835, 2007, 2593, 2831 and 1879. Program 1835 (l.158-174) computes:

```
A     = a.rgb² * fAlbedoColor
A     = lerp(A, b.rgb² * C.rgb, b.a * C.w)
alpha = max(a.a, b.a) * v1.w * fTransparency
```

- `a` is the makeup texture with `fAlbedoColor` ← the makeup row; `b` is the scar texture with `C` ← the skin row.
- The albedo is per texel, so a baked RGBA texture on the makeup mesh carries it. The `v1.w` factor is a vertex alpha (TEXCOORD0.w).
- These programs were picked because their albedo code has a max on the alpha and their samplers match. They were not confirmed through `calcShaderID`.

## 4. Leo's numbers

`out/skin_tint.out.txt`, from `skin_tint.py`: the masks are read at mip 0, the albedo maps at mip 2 (body 256², face 128²).

- **Constants.** skin[1] gives `C = (1.09558, 1.047619, 0.986682, 1.0)` and `fBAlbedoBlendRate = 0.5·(1 − 1.043294) = −0.021647`.
- **What the rate does.** `lerp(1, a², r)` with r < 0 extrapolates away from a², so the factor is `1 + 0.0216·(1 − a²)`:
  - by texel value on the output: a = 0 → ×1.0108, a = 0.5 → ×1.0081, a = 1 → ×1.0000;
  - it slightly lifts the dark texels and lowers contrast;
  - a dark skin row (mean < 1) gives r > 0, which darkens and adds contrast;
  - the effect's `SasUiMin` is 0, but `calcMaterial` writes the negative value anyway.
- **The blend term.** At a white, opaque mask texel the output is multiplied by `sqrt(C.rgb)` = (1.0467, 1.0235, 0.9933): warmer, a little red.
- **Mean output, Leo against rest:**
  - body: (0.4501, 0.3518, 0.3012) against (0.4267, 0.3406, 0.3003), ratio (1.055, 1.033, 1.003);
  - face: ratio (1.054, 1.033, 1.003).
- **What I left out:**
  - Leo's mWrinkle and mMuscle were not read, so `r2` was taken as 0 (the `.mrl` value). The albedo alpha's minimum is 110 on the body and 24 on the face, so `r2` matters where those values are low.
  - Leo's makeup index is 0. Whether a makeup model draws for him, and which makeup and scar textures it would take, are unread.

## Not verified
- The program the game binds (`calcShaderID`, B55). For skin this is mitigated: all 6 programs that read `fBAlbedoBlendRate2` compute the same albedo. For makeup it is not mitigated.
- That FEditSimpleAlbedoMapAlphaMap is the only function that reads `fBAlbedoBlendRate2`. That is inferred from the constant; the `.mfx` statement tree was not decoded.
- No fxc round trip: the decompiled HLSL was not compiled back and compared.
- The skin programs' output alpha chain (2185 l.286-307) was not traced. The bake keeps the albedo alpha, which in the shader only masks `r2`.
- PNG reading uses the `texture --to png` values as stored (BC3_UNORM_SRGB). It assumes the shader samples raw values, consistent with the a² gamma-2.0 rule of shader-apply-research-1.
- Leo's mWrinkle and mMuscle values, his makeup and scar textures, and how `mpEquip->mMakeup` is chosen.

## Files
All under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/skin-blend-evidence-1/scripts/`:
- `regenerate.sh` rebuilds every output below.
- `skin_tint.py` writes `out/skin_tint.out.txt`.
- `edit_albedo_census.py` writes `out/edit_albedo_census.out.txt`, and with `--blend` writes `out/blend_albedo_census.out.txt`.
- The material dumps: `out/material_dump.pl000000_00.out.txt` and `out/material_dump.mk120000.out.txt`.
- The makeup material: `out/mk/mk120000.mrl.json`.
- The palettes: `out/pal/` (npc makeup and scar `.edt_tex_pal`).
- The five skin candidates: `out/hlsl/{2185,2189,1714,2092,2448}_ps_*.hlsl`.
- The textures: `out/tex/` (mip-2 PNGs) and `out/tex0/` (the masks at mip 0).

Deleted as regenerable and over 1 MB: `out/mfx` (3.8 MB), `out/hlsl-all` (15 MB) and the mip-0 albedo PNGs. Nothing was written outside the brief's folder, and no git state changed.

One background `fd` over `nativePC/rom` ran past 120 s; I stopped it with TaskStop and it has no output.
