# Research Report: `B10` — Cited BCX Channel Layouts for `GRAYSCALE` (25), `NM2` (31), and `NH` (37)

## Verdict

All three remaining `inferred` BCX formats in `D:/ddon-client-explorer/crates/ddon-export/src/texture/format.rs` (`BCX_GRAYSCALE` `25`, `BCX_NM2` `31`, `BCX_NH` `37`) are now fully grounded in client binary code (`nDraw::Texture::init`, `nDraw::Texture::getGPUFormatType`, `nDraw::Texture::calcBufferSize`, `nDraw::Texture::calcBitCount`), `DDOShaderPackage.mfx`, and compiled Direct3D 9 pixel shaders in `root.spkg` and `launcher.spkg` (plus verified against all 81,927 loose `.tex` files in `D:/DDON_02030004/nativePC/rom`). **Zero formats remain inferred.**

Two concrete code fixes are needed in `TEXTURE-BCX-FIX-1`:
1. **Replace `Transform::NM2` centering from `127.5` (`-0.5`) to `127.0` (`-127.0 / 255.0`)**: every compiled normal-map shader in `root.spkg` uses exact IEEE-754 `0xbefefeff` (`-0.4980392158 = -127.0 / 255.0`), not `-0.5`.
2. **Replace `Fidelity::Inferred` with `Fidelity::Encoded` for `Grayscale` and `NormalXy`** in `crates/ddon-export/src/texture.rs`, and update the `format.rs` docstrings (which also currently repeat misaligned decode-mode flags `0x2000 / 0x9000 / 0x14000` from hand-reconstructed `nDrawTexture.cpp` instead of the real binary constants `0x4000 / 0x2000 / 0xF000` on PS4 and `0x5000 / 0x3000 / 0xF000` on PC).

---

## 1. Binary & Decode-Mode Evidence (`nDraw::Texture`)

Verified in private PS4 IDA copy `C:/ddon-dwarf-reconstructor-rust/target/ida/b10-bcx-1/DDOORBIS.elf.i64` (`metapc`, 64-bit, `min_ea = 0x0`) and PC decompiled dump `D:/research/DDON-binaries/IDA9.5/PC_DDON_03040008/2022_01_29_DDO_DUMP_FIX.exe.c` (`sub_16888A0`, l.3504245):

| Format | Code | PS4 `init` (`0x1161aa0`) | PC `init` (`sub_16888A0`) | PS4 `getGPUFormatType` (`0x1163760`) | Block Bytes (`calcBufferSize` / `calcBitCount`) | PC Storage |
|---|---:|---|---|---|---|---|
| `FORMAT_BCX_GRAYSCALE` | 25 | `0x4000` (`mCRC=4`) | `0x5000` (`mCRC=5`) | `dword_2607AC4 = 0x00204026`: `kSurfaceFormatBc4` UNorm, swizzle `(R, 0, 0, 1)` | 8 bytes / 4×4 (`4 bpp`) | `BC1_UNORM` (`DXGI 71`) |
| `FORMAT_BCX_NM2` | 31 | `0x2000` (`mCRC=2`) | `0x3000` (`mCRC=3`) | `dword_2607ADC = 0x0022C027`: `kSurfaceFormatBc5` UNorm, swizzle `(R, G, 0, 1)` | 16 bytes / 4×4 (`8 bpp`) | `BC3_UNORM` (`DXGI 77`) |
| `FORMAT_BCX_NH` | 37 | `0xF000` (`mCRC=0xf`), encode `0xB00000` | `0xF000` (`mCRC=0xf`), encode `0xB00000` | `dword_2607AF4 = 0x00FAC025`: `kSurfaceFormatBc3` UNorm, swizzle `(R, G, B, A)` | 16 bytes / 4×4 (`8 bpp`) | `BC3_UNORM` (`DXGI 77`) |

> **Docstring discrepancy note:** `crates/ddon-export/src/texture/format.rs:13-14` currently cites `0x2000` for `GRAYSCALE`, `0x9000` for `NM2`, and `0x14000` for `NH` from `D:/ddon-data-s2/recompilation/src/XFramework/nDrawTexture.cpp:519-547`, where switch arms were misaligned against the real binary (`0x1161aa0` / `sub_16888A0`). `crates/ddon-schema/src/shader_package/key.rs:213-249` (`PC_DECODE_MODES`, `PS4_DECODE_MODES`) already holds the true binary values.

---

## 2. Per-Format Shader & Client `.tex` Evidence

### Format 25: `FORMAT_BCX_GRAYSCALE`

- **Compiled PC pixel shaders (`launcher.spkg` & `root.spkg`):**
  - `launcher.spkg` `0024_ps_00003084.hlsl` (`PS_DevelopSimple`, lines 10–12):
    ```hlsl
    r1 = tex2D(SSDevelop__tBaseMap, v1);
    r0.xyz = (-abs(r0.xxx) >= 0 ? float3(1.0, 1.0, 1.0) : r1.yyy);
    r0.w = r1.y;
    ```
  - `launcher.spkg` `0016_ps_00001ebc.hlsl` (`SSWrapPoint__tBaseMap`, lines 8–9) and `root.spkg` `2601_ps_00628d04.hlsl` (`PS_GUI_Texture`, lines 10–11) / `1747_ps_0038ef6c.hlsl` (`PS_GUI_Blend`, lines 11, 14):
    ```hlsl
    r0 = tex2D(SSGUI__tGUIBaseMap, v1);
    r0 = r0.yyyy * v0;
    ```
  - Material/mask samplers in `root.spkg`: `SSSpecularMap__tSpecularMap` (`163+` shaders, e.g. `1696_ps_00369494.hlsl:276`: `r4.xyz * r12.yyy`), `SSSpecularMap__tPrimMaskMap` (`2923_ps_006f56ac.hlsl:44`: `r2.y * v4.w`), and `SSAlbedoMap__tAlbedoBurnMap` (`150` shaders, e.g. `3087_ps_0074e07c.hlsl:20`: `r0.yyyy`).
  - Every shader samples **`.y` (Green, BC1's 6-bit channel)** and ignores BC1 alpha (or in GUI/Develop shaders broadcasts `.yyyy`).
- **Real PC `.tex` census (`D:/DDON_02030004/nativePC/rom`):**
  - **11,233** of 81,927 loose `.tex` files (`10,096` `*_MM.tex`, `1,014` `*_AM.tex`, `91` `*_TM.tex`, `21` `*_NOMIP.tex`, `9` `*_mm.tex`, `2` `*_mM.tex`), all `version = 0x209d`, `type = 2` (2D), `flags = 0`.
  - In `armor/aa200000_00/obj/aa/aa200000/model/aa200000_MM.tex` (`256×256`, 8 mips) and `character_edit_select/effect/mod/cm/m_cm09_04/m_cm09_04_AM.tex` (`128×512`): `1,364/4,096` and `1,178/4,096` blocks have `c0 <= c1` (3-color BC1 mode), with **0** pixels using index `3` (`idx3_pixels_in_c0<=c1 = 0`), confirming BC1 alpha is uniformly opaque `255`.
- **Transform:** `[green, green, green, alpha]` (opaque greyscale in RGB from Green, keeping BC1's opaque `alpha = 255` so dark mask pixels remain visible in PNGs). Inverse (`untransform`): `[green, green, green, alpha]`.

### Format 31: `FORMAT_BCX_NM2`

- **Compiled PC pixel shaders (`root.spkg`):**
  - **489 / 489** `SSNormalMap__tNormalMap` calls, **106 / 106** `SSDetailNormalMap__tDetailNormalMap` calls, **185 / 185** `SSNormalMap__tDDMaterialNormalMapEx` calls, **28 / 28** `SSNormalMap__tNormalBlendMap` calls, **4 / 4** `SSNormalMap__tNormalBurnMap` calls, and **2 / 2** `SSNormalMap__tPrimNormalMap` calls (`2923_ps_006f56ac.hlsl`, `2957_ps_00709380.hlsl`) unpack BC3 via `.wy` (or `.yw` with swapped indices in 3 shaders) and reconstruct `z`:
    - Example (`3087_ps_0074e07c.hlsl:36-44`, identical pattern in `3089_ps_0074eae8.hlsl:92-100`, `1693_ps_003674f0.hlsl:57-64`):
      ```hlsl
      r0 = tex2D(SSNormalMap__tNormalMap, v4);
      r0.xy = r0.wy + float2(-0.49803922, -0.49803922);
      r0.xy = r0.xy + r0.xy;
      r0.z = r0.x * -r0.x + 1.0;
      r0.z = r0.y * -r0.y + r0.z;
      r0.w = rsqrt(r0.z);
      r0.z = -r0.z + 0.0001;
      r0.w = 1.0 / r0.w;
      r0.z = (r0.z >= 0 ? 0.01 : r0.w);
      ```
  - Exact IEEE-754 constant verified at `3087_ps_0074e07c.pso+0x2a8`: `0xbefefeff` = **`-0.4980392158` = `-127.0 / 255.0`** (`-0.5` is absent).
  - Exact channel layout: **`X = A` (`w`, 8-bit BC3 alpha block)**, **`Y = G` (`y`, 6-bit BC3 green)**; `R` and `B` are unused (`255`).
  - Exact unpack formula:
    - `nx = (A / 255.0 - 127.0 / 255.0) * 2.0 = (A - 127.0) / 127.5`
    - `ny = (G / 255.0 - 127.0 / 255.0) * 2.0 = (G - 127.0) / 127.5`
    - `z_sq = 1.0 - nx * nx - ny * ny`
    - `nz = if z_sq < 0.0001 { 0.01 } else { z_sq.sqrt() }` (or `z_sq.max(0.0).sqrt()` for PNG encoding: `byte(nz) = clamp(nz * 127.5 + 127.0)`).
- **Real PC `.tex` census (`D:/DDON_02030004/nativePC/rom`):**
  - **18,551** of 81,927 loose `.tex` files (`16,500` `*_NM.tex`, `1,995` `*_NM_HQ.tex`, `45` `*_nm.tex`, `11` `*_DM_HQ.tex`), all `version = 0x209d`, `type = 2`, `flags = 0`.
  - Sample `armor/aa200000_00/obj/aa/aa200000/model/aa200000_NM_HQ.tex` (`512×512`, 9 mips): `R = 255`, `B = 255`, `G` mean `127.1`, `A` mean `129.8`, `nx² + ny² <= 1` in `97.9%` of sampled pixels.
- **Transform:** `[alpha, green, byte_127(nz), 255]`, inverse `[255, green, 255, red]`. Notice centering at `127.0` maps neutral `(127, 127)` -> `(nx=0, ny=0, nz=1)` -> `[127, 127, 255, 255]`.

### Format 37: `FORMAT_BCX_NH`

- **Source & shader evidence (`nDraw::Texture` + `DDOShaderPackage.mfx`):**
  - `nDraw::Texture::getGPUFormatType` (`0x1163760`) maps format `37` to `kSurfaceFormatBc3` UNorm with identity swizzle `(R, G, B, A)` (no `.wy` swap, unlike `NM2`'s `BC5` / PC `BC3` swizzle).
  - `DDOShaderPackage.mfx` (`FBumpParallax` lines 7313–7321, `FBumpParallaxOcclusion` lines 7324–7372, `FPrimitiveParallaxDefault` lines 18699–18746, `FPrimitiveTessellate` lines 18824–18858):
    - `tNormalMap.SampleGrad(SSParallaxHeightMap, nuv, ...).xyz` reads the 3-component tangent-space normal `(R, G, B)` directly.
    - `tHeightMap.SampleGrad(SSParallaxHeightMap, nuv, ...).w` / `tPrimNormalMap.SampleGrad(..., cur.xy, ...).w` reads the height from `A` (`w`).
- **Real PC `.tex` census (`D:/DDON_02030004/nativePC/rom`):**
  - **557** of 81,927 loose `.tex` files, all copies of `t_cm10_00_PM.tex` (e.g. `effect_common/effect/tex/cm/t_cm10_00_PM.tex`, `256×256`, 8 mips, `version = 0x209d`, `type = 2`, `flags = 0`).
  - Sampled `t_cm10_00_PM.tex`: `R ∈ 0..255` (mean `139.0`), `G ∈ 4..255` (mean `141.0`), `B ∈ 156..255` (mean `239.8`), `A ∈ 0..255` (mean `72.4`), `|(R,G,B) as [-1,1]|` mean `1.023`.
- **Transform:** `Transform::None` (`[red, green, blue, alpha]`: RGB = tangent-space normal, A = height).

---

## 3. Implementation Brief for `TEXTURE-BCX-FIX-1`

1. **`crates/ddon-export/src/texture/format.rs`:**
   - Update module/enum/table docstrings (lines 13–30, 91–93) per `AGENTS.md` `Writing` rules (cite functions/headers/shaders only, no provenance/counts/dates):
     - Cite `nDraw::Texture::init` (`nDrawTexture.cpp`) decode modes (`0x5000`/`0x4000` `GRAYSCALE`, `0x3000`/`0x2000` `NM2`, `0xF000` `NH`), `nDraw::Texture::getGPUFormatType` (`nDrawTexture.cpp`), `DDOShaderPackage.mfx` (`FBumpParallax`, `FBumpParallaxOcclusion`, `FPrimitiveParallaxDefault`), and compiled pixel shaders (`0024_ps_00003084`, `2601_ps_00628d04`, `3087_ps_0074e07c`).
   - Update `unit` and `byte` (lines 739–747) to center on `127.0 / 255.0` (matching `0xbefefeff = -127.0 / 255.0` in `3087_ps_0074e07c.pso`):
     ```rust
     /// A byte as a signed unit value, centred on `127` (`-127.0 / 255.0`, shader constant
     /// `0xbefefeff`).
     fn unit(value: u8) -> f32 {
         (f32::from(value) - 127.0) / 127.5
     }

     /// A unit value in `[-1, 1]` back as a byte centred on `127`.
     fn byte(value: f32) -> u8 {
         clamp(value * 127.5 + 127.0)
     }
     ```
     (Check `along_z`: `(1.0 - along_x * along_x - along_y * along_y)`: `if z_sq < 0.0001 { 0.01 } else { z_sq.sqrt() }` or `.max(0.0).sqrt()` — both produce identical bytes for neutral/unit normals; `(127, 127)` maps to `[127, 127, 255, 255]`, and `bc3(200, RED | BLUE)` still maps to `[255, 0, 128, 255]`.)
2. **`crates/ddon-export/src/texture.rs`:**
   - At line 141 (`import`): change `Transform::Grayscale | Transform::NormalXy => Fidelity::Inferred,` to `Fidelity::Encoded` (or match `_ => Fidelity::Encoded` on all `Picture::Png` imports).
   - Check `Fidelity::Inferred`: since `Fidelity` is in `xtask/public-api/ddon-export.txt`, either remove the unused variant and regenerate `cargo xtask public-api` (per `AGENTS.md`, deliberate break), or check if any external caller needs it kept.
3. **Tests to update & run:**
   - `crates/ddon-cli/tests/it/textures.rs`:
     - Line 134 (`nm2_x_and_y_back_to_alpha_and_green`): remains `[255, 0, 128, 255]`; add a case for neutral `(A=127, G=127)` -> `[127, 127, 255, 255]`.
     - Lines 415–416 (`a_texture_comes_back_from_its_png_through_its_transform`): change expected `"inferred"` fidelity substring to `"encoded: lossy"`.
   - `crates/ddon-cli/tests/conformance/texture.rs`:
     - Verify `PNG_TOLERANCE` for `BCX_NM2` (`0.03`) with `cargo xtask conformance texture`.
   - Run `cargo xtask check` and `cargo xtask conformance texture` as the change gate.
