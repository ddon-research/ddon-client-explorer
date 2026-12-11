# GUI-RENDER-3 handoff (037 B1997)

**Tip:** explorer branch `gui-render-3` (`D:/ddon-client-explorer-wt/model-vertex-1`, from main a28898e, tip 79adfc0; every commit signed). Gates: the lane's `cargo xtask check` and conformance `gui_render gui_deps` (ledger rows in `specs/037-client-explorer/research/scripts/gui-render-3/gates.jsonl`). The pictures: `specs/037-client-explorer/research/scripts/gui-render-3/pictures.sh <out dir> "--text=m_copyright=(C) CAPCOM CO., LTD. ALL RIGHTS RESERVED."`.

## 1. `cGUIObjColorAdjust`: drawn, from the ELF

- **Its properties** (`createProperty`): `ColorControl` (u32, low 4 bits), `ColorScale` (vector4), `AmbientColor` (MtColor), `Saturation` (f32). `setSaturation` (0x1B726C0) writes `mColorScale.w` (offset 0xBC), so `Saturation` and `ColorScale`'s w are one value, the later set wins. The constructor sets `ColorControl` 0, `AmbientColor` 0 and `ColorScale` (1, 1, 1, 1).
- **`beginDraw` (0x1081E60) and `endDraw` (0x1081F50)** wrap the object's children (`cGUIObjRoot::msgDraw`: `beginDraw`, `draw`, the children, then `endDraw`).
  - `ColorControl` 0: `nGUI::Draw::pushColorConstantBuffer` (0x11BE5E0) with `ColorScale` and the ambient's four bytes times 1/255 (the constant at 0x1F65EF0). Nested: the scale is the enclosing scale times its own, and the ambient is the enclosing ambient plus its own times the enclosing scale. The stack holds 16 levels. `endDraw` pops it (`popColorConstantBuffer`, 0x11BE890).
  - `ColorControl` 1: `setColorAttribute(true, ColorScale.w)` (0x11BEAF0) writes `(s, s, s, 0)` into buffer 724. `endDraw` turns it off, whatever encloses it.
  - Other values do nothing.
- **The shader** (`DDOShaderPackage.mfx`, read with `shader source`; its objects 2357 to 2360 are the PS4's state indices): `FGUICalcColor` applies `FGUICalcColorScalingOn`, `col * fGUIColorScale + fGUIAmbientColor`, then `FGUICalcColorAttributeOn`, `lerp(col, dot(col, (0.2989, 0.5866, 0.1145, 0)), fGUISaturationParam)`. `col` is the texel times the vertex colour (`PS_GUI_Texture`). `fGUISaturationParam` is a float4 (the d3d9 dialect's globals), so the alpha keeps its value.
- **The code:** `gui_scene::ColorAdjust` sits on each `Quad` (its `adjust`), and `ColorAdjust::apply` is the shader's formula. The raster applies it in `shade`.
- **Inferred:** an `AmbientColor` stored as a float vector is read as its bytes, each lane rounded and clamped. The vertex colours are read the same way.
- **What it changed on title_00:** its 8 adjusts are near no-ops: 5 have ambient (9, 0, 0, 0)/255 and 2 are identity. The one at Priority 20 has `ColorScale` (0.6, 0.6, 0.6, 0.8), and it dims the menu's `Game Start` plate, so the menu region's SSIM goes from 0.9481 to 0.9222 against the trial, which ignored it.

## The grey boxes were the PNG's alpha, not the colour adjust

`dragon00`'s and `deco02`'s dark backgrounds already had the reference's colour: (7, 0, 4) where the reference has (6, 0, 3). Their alpha was 194 to 219, though, because `BSBlendAlpha` blends the alpha too. A viewer composites that over its own grey, which shows the box. A display shows the swap chain's colour and not its alpha, so `gui_raster::render` now writes alpha 1 over an opaque `--background`. Over a background with any transparency it keeps the alpha, which is what the window's 2D tab uses (`00000000`). `rasterise` itself is unchanged. After the change the boxes are gone. `compare-png`'s SSIM and RMS do not count alpha, so they did not move; the differing-pixel counts did.

## 2. The copyright line's scale: settled from the ELF

`cGUIMessageAnalyzer::init` (0x107A000) pushes `FontSize` (an `MtSize`) as the tag size. `calcSize` (0x107C520) then uses `scale = FontSize.w / rGUIFont::mFontSize`, where `mFontSize` is the 16-bit field at 0xF0, bits 8 to 23, and `scaleH = FontSize.h / mFontSize`. For each glyph (`rGUIFont::CHAR`) it sets the offset to `scale * offset`, the cell to `scale * tw` by `scaleH * th`, the advance to `scale * w + LetterSpace`, and the y to `scaleH * descent[descentIndex]`. The line's last letter space is taken off. Monospace (`mMsgAttr` bit 1) takes another branch, which is not drawn here.

This is the rule the renderer already used, so the 409 px width is the ELF's. The reference's 582 px comes from the trial renderer that drew `title_00_split.png`, not from the game. The scene's docs and the report now say that the along-line rules are `calcSize`'s. The vertical placement (`calcPosition`) is still inferred, and the report lists it as `text layout (inferred: lines and their placement, calcPosition not read)`.

## 3. GMD messages as a text's string

- **The ELF route:** `cGUIObjMessage::setMessageIndexName` (0x108B530) finds the screen's `MESSAGE` record by `mMessageId` (`rGUI::getMessageFromId`). It then finds the key named `MessageIndex` in that rGUIMessage (`getIndex_0` → `searchINDEXFromHashTable`, 0x1218160, by the name's hashes) and shows `getMessage(index)`.
  - The scene does this from the object's `MessageId` and `MessageIndex` (a string-pool offset), or from `Request::messages` (`MessageRef { id, key }`). The screen's `MESSAGE` packages come in `Assets::messages`, which `gui_raster::textures` reads through the resolver's `GuiMessage` edges.
- **On the PC data this route never fires.** None of the 484 screens names a message file (gui_deps conformance), and none sets `MessageId` or `MessageIndex` (no `.gui` holds either name). Code sets every message from packages it loads itself. For that, `gui render --message <object>=<package path>:<key>` reads any rGUIMessage through the resolver, with the language token replaced by `--language`, and shows the key's message. `--text` wins over it.
  - Measured: `--loaded ui/uGUITitle.arc --message 'm_copyright=ui\00_message\ui\title_menu_win:title_copyright'` draws `#CAPCOM CO., LTD. 2015 ALL RIGHTS RESERVED.` (37 glyphs). The conformance test `the_title_draws_its_logo_menu_and_copyright_message` checks it.
- `gui_scene::message_of(package, key)` is the one lookup, used by the scene and the CLI.
- The analyzer's tags (`<COL ...>` and the rest) are not parsed. A string with `<` is listed in the report as `message tags (cGUIMessageAnalyzer::analyzeTag), drawn as characters`.

## Public API changes (explorer)

- `gui_scene::scene`'s fourth argument is `&Assets` (`fonts`, `messages`) in place of `&BTreeMap<u32, FontFace>`.
- `Request` gains `messages: BTreeMap<String, MessageRef>`, and `Quad` gains `adjust: ColorAdjust`.
- New items: `ColorAdjust`, `MessageRef`, `Assets` and `message_of`. `gui_raster::Sources` holds `assets` in place of `fonts`, and gains `message_problems`.
- The callers outside these crates, `ddon-gui` `screen2d.rs` and the CLI, are updated.

## The pictures (`xtask compare-png`, image-compare 0.5), before → after

| Picture / region | Differing | SSIM | RMS |
|---|---|---|---|
| title_00 whole | 194175 → 184177 | 0.9333 → 0.9328 | 14.315 → 14.361 |
| dragon (430,66,420,360) | 150780 → 146934 | 0.7408 → 0.7408 | 25.997 → 25.997 |
| menu (500,430,280,60) | 12248 → 11089 | 0.9481 → 0.9222 | 9.058 → 12.445 |
| copyright (340,640,600,30) | 10260 → 10259 | 0.3211 → 0.3211 | 63.245 → 63.245 |
| version bar (950,640,250,32) | 6574 → 1662 | 0.7552 → 0.7552 | 0.942 → 0.942 |
| gauge_exp f60 (900,620,340,80) | 3940 → 3423 | 0.9583 → 0.9583 | 22.925 → 22.925 |
| gauge bar (900,650,340,22) | 2697 → 2180 | 0.9486 → 0.9486 | 23.304 → 23.304 |
| gauge text (900,665,340,25) | 2338 → 2079 | 0.8377 → 0.8377 | 40.622 → 40.622 |

- The differing counts fall because of the opaque alpha.
- The menu's SSIM falls because the ELF's 0.6 colour scale now dims the plate, which the trial did not do.
- The dragon region's remaining difference is sampling, not a box: we sample the nearest texel (SamplerState is unread) and the trial filtered.
- The copyright region's 0.32 comes from the trial's 1.42× scale (§2).

## Still unread (listed in each report)

- Font filters: they need the filter classes' layouts.
- The text's vertical placement (`calcPosition`), monospace, AutoScale and the message tags.
- The alpha-mask modulation (inferred).
- A texture set as a mask.
- SamplerState (drawn nearest).
- The constant blend factor.
- Reverse and Tiling.
- Included screens.
- `cGUIObjScissorMask` and `cGUIInstScissorMask`.
- `cGUIObjTextureRef`.
- A colour adjust nested past 16 levels: the push is skipped and listed, and the ELF's unbalanced pop is not modelled.
