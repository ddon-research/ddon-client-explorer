# Research Report: `B2274` — Why `BCX_YCCA` / `BCX_YCCA_SRGB` (`0x16000`) Textures Render Pink and Magenta

## Root Cause Summary

`ddon-export` (`crates/ddon-export/src/texture/format.rs`), and therefore `ddon-gui`'s 2D tab (`crates/ddon-gui/src/picture.rs`, `view2d.rs`) and `ddon-cli texture --to png`, decodes `nDraw::FORMAT_BCX_YCCA` (42) and `nDraw::FORMAT_BCX_YCCA_SRGB` (43) with an **inferred** `Transform::YCoCg` that swaps the `Y` (luma) and `A` (alpha) channels and applies a YCoCg matrix centred on `128` instead of the game's actual ITU-R BT.601 YCbCr transform centred on `123` (`123.0 / 255.0 = 0.482353`, the 5-bit BC3 neutral chroma `15 / 31`).

Because `G` (`rgba[1]`) holds **Alpha** and `A` (`rgba[3]`) holds **Y (luma)** in the game's BC3 blocks, feeding `G` (alpha ≈ 250 on opaque UI sprites) as `luma` and `A` (luma) into YCoCg produces saturated pink/magenta (`R ≈ 255, G ≈ 212, B ≈ 255`) with luma written into the output alpha channel.

---

## Primary Evidence

### 1. PS4 Binary & Reconstructed Headers (`DDOORBIS.elf` + `D:\ddon-data-s2\recompilation\src`)

Verified in private IDA copy `C:/ddon-dwarf-reconstructor-rust/target/ida/b2274-ycca-1/DDOORBIS.elf.i64` (`metapc`, 64-bit, `min_ea = 0x0`):

- **`nDraw::Texture::init` (`0x1161aa0`, `nDrawTexture.cpp:544-547`)**:
  - `FORMAT_BCX_YCCA` (42) and `FORMAT_BCX_YCCA_SRGB` (43) both set `mMiscFlags |= 0x16000u` (`getDecodeMode()` = `mMiscFlags & 0x3F000u`, `nDrawTexture.cpp:697-699`).
  - `0x1161cac`–`0x1161cb6`: `bextr ecx, r10d, 0x80C` extracts `(mMiscFlags >> 12) & 0xFF` (`0x16 = 22`) and stores it in `this->mCRC`.
- **`nDraw::Texture::getGPUFormatType` (`0x1163760`)**:
  - Formats `23` (`BC3_UNORM`, `0x2607abc`), `24` (`BC3_UNORM_SRGB`, `0x2607ac0`), `42` (`BCX_YCCA`, `0x2607b08`), and `43` (`BCX_YCCA_SRGB`, `0x2607b0c`) all map to the identical `sce::Gnm::DataFormat` entry (`loc_FAC024+1` = `kDataFormatBc3` UNorm).
- **`nGUI::Draw::setTexture` (`0x1b72aa0`) & `nGUI::Draw::setFontTexture` (`0x1b721c0`)**:
  - Both bind the texture pointer into `cDraw` state slot `961` (`tGUIBaseMap`) and write `mpTexture->mCRC | 0x5BE8C000` (i.e. `SO_HANDLE` `0x5BE8C016` for decode mode `0x16`) into the shader state CRC (`states[961].crc`).
  - `sShader2::createShaderObjectKey` (`0x127f490`) records `hdata = states[v19].crc` (`0x5BE8C016`) in `SHADER_KEY` for `OT_TEXTURE` objects, selecting the precompiled shader variant for that decode mode from the `rShaderPackage` (`.spkg`).
- **`MtMatrix::RGB2YCbCr` & `MtMatrix::YCbCr2RGB` (`MT/MtMath.h:1129-1130`, `MT/MtMath.cpp:195-197`)**:
  - Decoded IEEE-754 `f32` matrix entries in `MtMath.cpp`:
    - `RGB2YCbCr`:
      - Row 0 (`Y`):  `( 0.29891,  0.58661,  0.11448, 0.0)`
      - Row 1 (`Cb`): `(-0.16874, -0.33126,  0.50000, 0.0)`
      - Row 2 (`Cr`): `( 0.50000, -0.41869, -0.08131, 0.0)`
    - `YCbCr2RGB`:
      - Row 0 (`Y`):  `( 1.00000,  1.00000,  1.00000, 0.0)`
      - Row 1 (`Cb`): `( 0.00000, -0.34414,  1.77200, 0.0)`
      - Row 2 (`Cr`): `( 1.40200, -0.71414,  0.00000, 0.0)`

### 2. Compiled PC Shaders (`sa/DX9/launcher.arc` & `sa/DX9/root.arc`)

Extracted and decompiled with `ddon-client-explorer.exe` from `D:\DDON_02030004\nativePC\sa\DX9\launcher.arc` (`launcher.spkg`, 36 programs: 12 VS, 24 PS) and `root.arc` (`root.spkg`, 3104 programs: 1692 VS, 1412 PS):

In `launcher.spkg` (`0030_ps_00003cd0.hlsl`, lines 9–29) and every YCCA shader in `root.spkg` (e.g. `1735_ps_003853b0.hlsl`, `3084_ps_0074c478.hlsl`):

```hlsl
r0 = tex2D(SSGUI__tGUIBaseMap, v1);
r1 = r0.xzxz + float4(-0.482353, -0.482353, -0.482353, -0.482353);
r0.xz = saturate(r1.xw * float2(1.402, 1.772) + r0.ww);
r2.x = pow(r0.x, 2.2);
r0.x = r1.y * -0.34414 + r0.w;
r0.x = saturate(r1.z * -0.71414 + r0.x);
r2.y = pow(r0.x, 2.2);
r2.z = pow(r0.z, 2.2);
r2.w = r0.y;
```

Exact IEEE-754 `f32` constants verified in `0030_ps_00003cd0.pso`:
- Offset `0xd8`: `0xf9f6f6be` = `-0.482353002` (`-0.482353002 * 255 = -123.000015`, i.e. `-123.0 / 255.0`; `15 / 31 * 255 = 123` in 5-bit BC3 colour endpoints)
- Offset `0xdc`: `0xbc74b33f` = `1.40199995` (identical bytes to `MtMatrix::YCbCr2RGB[2][0]`)
- Offset `0xe0`: `0xe5d0e23f` = `1.77199996` (identical bytes to `MtMatrix::YCbCr2RGB[1][2]`)
- Plus `-0.34414` and `-0.71414` (identical to `MtMatrix::YCbCr2RGB`).

This proves the exact BC3 (`DXT5`) channel layout and decode math:
- **`r0.x` (R, 5-bit BC3)** = **`Cr`**, centred at `123` (`123.0 / 255.0 = 0.482353`)
- **`r0.y` (G, 6-bit BC3)** = **`Alpha`** (`r2.w = r0.y`)
- **`r0.z` (B, 5-bit BC3)** = **`Cb`**, centred at `123` (`123.0 / 255.0 = 0.482353`)
- **`r0.w` (A, 8-bit BC3 alpha block)** = **`Y` (luma)**

And the sRGB colour transform (before the shader's `pow(2.2)` linearization for vertex-colour multiply and `sqrt` gamma encode) is ITU-R BT.601 full-range YCbCr:
- `R = clamp(Y + 1.402 * (Cr - 123))`
- `G = clamp(Y - 0.34414 * (Cb - 123) - 0.71414 * (Cr - 123))`
- `B = clamp(Y + 1.772 * (Cb - 123))`
- `A = G_stored`

Note: `DDOShaderPackage.mfx` (`functions.hlsl` lines 2971–3006 and 4873–4882) also uses the exact same BT.601 `RGB2YCbCr` (`0.2989/0.299`, `0.5866/0.587`, `0.1145/0.114`, `-0.16874`, `-0.33126`, `0.5`, `-0.41869`, `-0.08131`) and `YCbCr2RGB` (`1.402`, `-0.34414`, `-0.71414`, `1.772`) coefficients, and `1735_ps_003853b0.hlsl` line 24 uses `float3(0.2989, 0.5866, 0.1145)`.

Every YCbCr shader found in `launcher.spkg` and `root.spkg` (`Non-GUI YCbCr shaders: 0`, `No-pow YCbCr shaders: 0`) uses this exact layout and channel mapping.

---

## Empirical Verification on Real Client Textures (`D:\DDON_02030004\nativePC\rom`)

1. **`ui/uGUITitle/ui/05_title/title0_HQ_ID.tex`** (`256×128`, format `43` `BCX_YCCA_SRGB`):
   - Raw BC3 channels (sampled 2048 pixels): `R: 115..148` (mean `122.8`), `G: 0..255` (mean `15.4`), `B: 68..131` (mean `121.7`), `A: 0..187` (mean `29.6`).
   - Current `Transform::YCoCg` on opaque pixels (716 sampled): `[(255, 212, 255, 177), (255, 212, 255, 174), ...]` — **bright pink/magenta**, with luma in alpha.
   - True shader YCbCr (`Y = A`, `A = G`, `Cr = R - 123`, `Cb = B - 123`): `[(199, 177, 119, 250), (196, 174, 116, 250), ..., (128, 106, 48, 250)]` — **warm gold/bronze** with alpha `250`.

2. **Real font sheets** (all format `43` `BCX_YCCA_SRGB`):
   - `browser_font_win/ui/00_font/ddo_font_jpn_win_00_ID_HQ.tex` (`1024×1024`):
     - `R(Cr) = 123` (constant), `B(Cb) = 123` (constant), `A(Y) ∈ {0, 255}`, `G(A) ∈ 0..255` (ASCII render of `G` shows crisp anti-aliased glyph shapes while `A` is solid `255`).
   - `ui/uGUIShopTryon/ui/00_font/ddo_font_jpn_00_ID_HQ.tex` (`1024×1024`):
     - `R(Cr) = 123`, `B(Cb) = 123`, `G(A) ∈ 0..255` (153 distinct values), `A(Y) = 255` everywhere `G > 0`.
   - `ui/uGUIGaugeEnemyBoss/ui/00_font/ddo_font_vivi02_00_ID_HQ.tex` (`128×128`):
     - `R(Cr) = 123`, `B(Cb) = 123`, `G(A) ∈ 0..255` (120 distinct values), `A(Y) ∈ 70..230` (109 distinct luma levels — shaded glyphs).
   - `launcher/ui/l_gui_cmn/ui/00_font/button_ps3_00_ID_HQ.tex` (`256×256`):
     - `R(Cr) ∈ 90..156`, `B(Cb) ∈ 57..139`, `G(A) ∈ 0..255`, `A(Y) ∈ 15..213` — **full-colour PS3 button icons**.

### Why `Coverage::Alpha` Worked Only by Accident on Monochrome Fonts

`ddon-export` previously inferred that font pages stored glyph coverage in luma (`G`) with opaque `A = 255`, and added `Coverage::Alpha` (`[255, 255, 255, rgba[1]]`, `format.rs:566`) to turn white font pages transparent. Because `rgba[1]` (`G`) is actually **alpha** and `rgba[3]` (`A`) is `255` (`Y = white`) on `ddo_font_jpn_*`, `Coverage::Alpha` accidentally displayed `ddo_font_jpn_*` correctly — while throwing away the luma shading of `ddo_font_vivi02_*` and all colour of `button_ps3_*` when `font/pages.rs:51-57` (`coverage_of`) and `gui_raster/screen.rs:183` forced `Coverage::Alpha` on `BCX_YCCA` font pages.

With the true YCbCr decode, **`Coverage::Colour` already decodes `ddo_font_jpn_*` to `[255, 255, 255, G]` on glyphs (and `[0, 0, 0, 0]` / `[255, 255, 255, 0]` where `G = 0`)** AND preserves `ddo_font_vivi02_*` shading and `button_ps3_*` colours.

---

## Exact Fix Recipe

1. **`crates/ddon-export/src/texture/format.rs`**:
   - Replace `Transform::YCoCg` with `Transform::YCbCr` (note: `Transform` is in `xtask/public-api/ddon-export.txt:947`; check whether to rename `YCoCg` -> `YCbCr` and regenerate `cargo xtask public-api`, or keep a variant alias if backwards compatibility is desired — per `AGENTS.md`, `cargo xtask public-api` updates snapshots for deliberate breaks).
   - Update `FORMATS` rows `42` (`BCX_YCCA`) and `43` (`BCX_YCCA_SRGB`) to use `Transform::YCbCr`.
   - Update `transform(Transform::YCbCr, [red, green, blue, alpha])`:
     ```rust
     let y = f32::from(alpha);
     let cr = f32::from(red) - 123.0;
     let cb = f32::from(blue) - 123.0;
     [
         clamp(y + 1.402 * cr),
         clamp(y - 0.34414 * cb - 0.71414 * cr),
         clamp(y + 1.772 * cb),
         green,
     ]
     ```
   - Update `untransform(Transform::YCbCr, [red, green, blue, alpha])` (using `MtMatrix::RGB2YCbCr` from `MtMath.cpp:195` / `FSystemCacheCopy*` in `DDOShaderPackage.mfx`, centred on `123.0`):
     ```rust
     let (r, g, b) = (f32::from(red), f32::from(green), f32::from(blue));
     let y = 0.29891 * r + 0.58661 * g + 0.11448 * b;
     let cb = -0.16874 * r - 0.33126 * g + 0.5 * b + 123.0;
     let cr = 0.5 * r - 0.41869 * g - 0.08131 * b + 123.0;
     [clamp(cr), alpha, clamp(cb), clamp(y)]
     ```
   - Update `Coverage` / `view` / `unview` docstrings and behaviour:
     - In `unview(..., Coverage::Alpha, rgba)`: use `[123, rgba[3], 123, u8::MAX]` (neutral 5-bit chroma `123`, `Y = 255` in `A`, coverage in `G`) instead of `128`. (`view(..., Coverage::Alpha, rgba)` already reads `rgba[1]`, the real alpha channel `G`.)
     - Note on docstrings (per `AGENTS.md` `Writing` rules): cite `nDrawTexture.cpp` (`nDraw::Texture::init`, decode mode `0x16000`), `MtMath.cpp` (`MtMatrix::RGB2YCbCr`, `MtMatrix::YCbCr2RGB`), and the GUI pixel shader (`0030_ps_00003cd0`), never project/tool/package names.

2. **`crates/ddon-export/src/font/pages.rs` & `crates/ddon-export/src/gui_raster/screen.rs`**:
   - In `gui_raster/screen.rs:183`, decode font pages with `Coverage::Colour` (instead of `Coverage::Alpha`) so colour icon fonts (`button_ps3_*`) and shaded fonts (`ddo_font_vivi02_*`) render with their actual colours and shading while monochrome fonts (`ddo_font_jpn_*`) still decode as white with alpha in `G`.
   - In `font/pages.rs:51-57` (`coverage_of`), decide whether font export should also switch to `Coverage::Colour` (note `bmfont.rs:75` `pages.white` and `crates/ddon-cli/tests/conformance/texture.rs` `every_font_page_comes_back_from_its_coverage_in_alpha` currently assume `Coverage::Alpha` for `ycca_pages`; verify `FONT_PAGE_COLOUR_TOLERANCE` / `PNG_TOLERANCE` if updated).

3. **Tests & Snapshots to Update**:
   - `crates/ddon-cli/tests/it/textures.rs:136` (`ycca_y_in_green`) and `541-547` (`ycca_page`)
   - `crates/ddon-cli/tests/it/fonts.rs:55-60` (`ycca_block`)
   - `crates/ddon-export/tests/it/font.rs:13-38` (`page`)
   - `crates/ddon-gui/tests/window/picture.rs:81-86` (`page`) and any `BCX_YCCA_SRGB` pixel expectations in `ddon-gui`
   - `crates/ddon-cli/tests/conformance/texture.rs` (`PNG_TOLERANCE` for `BCX_YCCA_SRGB` and `FONT_PAGE_COLOUR_TOLERANCE` — re-measure with conformance tests once fixed!)
   - `xtask/public-api/ddon-export.txt` (if `Transform::YCoCg` is renamed to `Transform::YCbCr`)

---

## Unverified / Out-of-Box Notes

- Did not modify any Rust files or run `cargo test` / `cargo xtask conformance` (read-only research scope).
- `BCX_YCCA` (format `42`, non-sRGB) was not separately sampled in `rom` because all sampled GUI textures and font pages used format `43` (`BCX_YCCA_SRGB`); however, `nDraw::Texture::init` (`0x1161aa0`) and `nDraw::Texture::getGPUFormatType` (`0x1163760`) treat `42` and `43` identically for decode mode (`0x16000` -> `mCRC = 0x16`) and GPU block format (`kDataFormatBc3`).
