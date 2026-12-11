# GUI-RENDER-2 handoff (037 B1997, B89 part 2)

**Tip:** explorer branch `gui-render-2` at `ec0e677` (`D:/ddon-client-explorer-wt/model-vertex-1`, from main ec7f836; every commit signed). Gates: the lane's `cargo xtask check` and conformance `gui_render gui_deps` (ledger rows in `specs/037-client-explorer/research/scripts/gui-render-2/gates.jsonl`).

## What renders now

All through the one library entry, `ddon_export::gui_raster::render` (the window's 2D tab and `gui render` alike); the scene stays pure (`ddon_client::gui_scene::scene(screen, request, blends, fonts)`).

- **Key curves, from `nGUI::playProperty` (0x11BC560):** the current key is the last whose frame is at most the frame's whole part. `HERMITE` is a cubic Hermite whose tangents are half the differences of the keys around (linear for an integer). `EASEIN` weighs by `sin(t·π/2 + 3π/2) + 1` and `EASEOUT` by `sin(t·π/2)`. `HERMITE2` weighs by the key's `MtHermiteCurve` in the extend data (`MtHermiteCurve::getValue`: eight x then eight y, tangents scaled to the spans, clamped 0..1); an integer with `HERMITE2` is left unset, as the ELF's switch returns. `OFFSET`/`OFFSET_F` add the frames past the key. Integers interpolate and truncate. Nothing about keys is listed unread any more, except a mode past 8.
- **`cGUIObjTextureSet`, from `setExtendData` and `draw`:** extend data = `mDataNum`, the first vertex `mVertexBufferOffset` (a vertex index: measured, 8 quads then 46, 92…; 3 quads then 16), then the rectangles. `draw` submits a strip of `6n − 2` vertices from the screen's vertex section: each quad is 4 vertices (LT, RT, LB, RB) and 2 repeated between quads. A vertex's u,v are in texels (measured: 16..24 × 240..256 in gauge_exp), scaled by the record's `invSize` (inferred, as `mTextureRect` is); the vertex colour is 0 in the files, and the quad's colour is `mColor[0]`, the constant `draw` passes. A texture set with a mask draws its quads and lists the mask unread.
- **Text (`cGUIObjMessage`, `cGUIObjText`):** the string comes from `gui render --text <object>=<string>` (the object's name or node path), recorded in the report's `texts` as given. The font is the `FONT` record the object's `Font` names, read through the resolver's `GuiFont` edges and their `FontPage` pages. The layout rules are **inferred** (the message draw is not read) and listed once per object in `unread`: scale = `FontSize` / the font's `fontSize`; advance `w·scale + LetterSpace`; lines `(maxAscent + maxDescent)·scale + LineSpace` apart; a cell's top at `maxAscent − (th − descent)`; the block placed in `Size` by `Layout` = H | V<<4, each line on its own. A character the font lacks is counted in `unread`. A GMD message id is not taken (left).
- **Font filters:** `FontFilter0/1` ≠ −1 is listed unread. `rGUI::createFontFilter` reads each filter's properties through its class's `createParamProperty`, and those classes' layouts and draws are not in the reconstruction's sources.
- **Alpha masks 3 and 6:** `nGUI::MASK_TYPE` 3 is `MASK_TYPE_ALPHA` and 6 is `MASK_TYPE_ALPHA_ADD` (`nGUI.h`), not "reverse". The children's alpha is multiplied by the mask quad's alpha (3). Type 6 adds the mask's alpha to an enclosing alpha mask's, clamped at 1, and is type 3 at the top level. Both are **inferred**, because blend states 733–735 and `applyAlphaMask`'s state 2353 are not read; this is listed in `unread`. Stencil and alpha masks nest independently.
- **The YCCA question (B2274):** glyph coverage does not go through the YCoCg colour transform. Font pages are decoded with `Coverage::Alpha`, which is white with the stored luma (green) as alpha, so the pink seen in the 2D tab does not touch text. A page in another format (image fonts) is drawn in its own colours.

## The pictures (`xtask compare-png`, image-compare 0.5)

**title_00** (`ui/05_title/title_00` in `launcher/ui/l_uGUITitle.arc`, `DEFAULT` frame 0, `--hide bg00 --hide bg01`, `--text "m_copyright=(C) CAPCOM CO., LTD. ALL RIGHTS RESERVED."`, background black) against `title_00_split.png`:

| Region | Differing | SSIM | RMS |
|---|---|---|---|
| whole | 194175 | 0.9333 | 14.315 |
| dragon (430,66,420,360) | 150780 | 0.7408 | 25.997 |
| menu (500,430,280,60) | 12248 | 0.9481 | 9.058 |
| copyright (340,640,600,30) | 10260 | 0.3211 | 63.245 |
| version bar (950,640,250,32) | 6574 | 0.7552 | 0.942 |

1. **Dragon and the Game Start plate:** `dragon00` and `deco02` show their textures' dark backgrounds as grey boxes. Their parents are `cGUIObjColorAdjust` (8 objects, listed unread), which the trial applied as a tint and fade.
2. **Copyright line:** the string is drawn, but 409 px wide where the trial's is 582 px. Ours follows the stated scale rule (FontSize 22 / `ddo_font_vivi` fontSize 34). The trial's script states the same formula, so the 1.42× difference is **not explained**: the scale rule is inferred and open. Its `FontFilter0 3` border or shadow is listed unread.
3. **Version bar** (`msg_version`'s left, centre and right textures): we draw it, and the trial did not. Its string is skipped ("set at run time; none given").
4. Everything else is placed as in the trial: logo, `ONLINE`, the Japanese subtitle, the arrows, and `Game Start`.

**gauge_exp frame 60** with `--text m_lv=Lv.42 --text m_num01=12345 --text m_xp=XP` (background 282c38ff, the reference's) against `gauge_exp_f60_split_full.png`, which is the 1280×720 form of `gauge_exp_f60_split_zoom.png`:

| Region | Differing | SSIM | RMS |
|---|---|---|---|
| (900,620,340,80) | 3940 | 0.9583 | 22.925 |
| bar (900,650,340,22) | 2697 | 0.9486 | 23.304 |
| text (900,665,340,25) | 2338 | 0.8377 | 40.622 |

The bar's differences are those GUI-RENDER-1 explained (the interpolated vertex colours, the fractional `Size`). The text is drawn (12 glyphs) in `ddo_font_rodan_mini`. It differs from the trial in placement: the inferred layout applies `LetterSpace` −1/−2 and the descent placement, which the trial ignored.

## Conformance (named files)

- `the_title_draws_its_logo_menu_and_given_copyright_line`:
  - drawn kinds: polygon 1, text 35, texture 18;
  - hidden: `["bg01","bg00"]`;
  - unread: font filter 1, ColorAdjust 8, "none given" 1.
- `the_exp_gauge_draws_its_given_messages`: 12 text glyphs at frame 60.
- The gauge row from GUI-RENDER-1 now expects "text set at run time, none given": 3 where it expected "object cGUIObjMessage": 3.

## Still unread (listed in each report)

- `cGUIObjColorAdjust`;
- font filters;
- the text layout rules (inferred);
- AutoScale;
- a GMD message id as a text's string;
- the alpha-mask modulation (inferred);
- a texture set as a mask;
- SamplerState (drawn nearest);
- the constant blend factor;
- Reverse and Tiling;
- included screens;
- `cGUIObjScissorMask` and `cGUIInstScissorMask`;
- `cGUIObjTextureRef`;
- `ChildAnimationRoot`'s extend word: it was already read as the animation id (`rGUI::loadEnd`), so nothing new there.

## Left

- `cGUIObjColorAdjust`, which is the largest region left on the title.
- The message draw's layout, from the ELF, to settle the copyright scale.
- Font filters, which need the filter classes' layouts.
- GMD message ids.
