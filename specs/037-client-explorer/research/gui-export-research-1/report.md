
Summary:
1. **Fonts to open formats and back (B68) work today in a script.** All 88 loose `.gfd` files (23 distinct) read and write back byte-identical. Each distinct font exports to AngelCode BMFont (text and XML) plus PNG pages and comes back byte-identical (23 of 23). A third-party reader, `load-bmfont` 1.4.2 (MIT), parsed all 46 files, and its layout drew Japanese and Latin text correctly.
2. **The one gap in the fonts is `rBrowserFont` (`.bft`).** Its 2 MiB block is in a layout I could not decode: it is not 1-bpp or 4-bpp glyph cells, not a plain image, and not TTF or OTF. Today it can only be exported as a raw blob, which round-trips by construction.
3. **The explorer reads none of rGUI, rGUIFont or rBrowserFont.** It does read the textures (`verify`: 20 of 20 and 2 of 2 round-trip) and the messages (175 `.gmd` exported).
4. **A trial reader parses 484 of 484 `.gui` files** (PC 32-bit layout). A trial renderer drew a convincing title screen and an EXP gauge at three fill states. That took two readings I could not prove: the draw order by `Priority` (opposite for instances and objects) and masking (a polygon with `Mask` 1 clips its children).
5. **The cut is seven CLI packages.** The first two (the rGUI reader and the font readers) already have their acceptance numbers measured here.

---

# GUI-EXPORT-RESEARCH-1: rebuilding a GUI window and a GUI element from their files, and fonts to open formats and back (037 B66, B68)

Researcher, 2026-12-02, about 40 minutes of a 75-minute box. No git state was changed and no code in either repository was touched. Inputs were read-only (`D:/DDON_02030004/nativePC/rom`, `D:/ddon-data-s2/recompilation`, docs).
- Scripts are in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/gui-export-research-1/`.
- Outputs are in `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/gui-export/`.
- The explorer binary is `C:/ddon-dwarf-reconstructor-rust/target/explorer/main-release/release/ddon-client-explorer.exe`.

## 1. The data model: two choices and their trees

**Element: the EXP gauge, `rom/ui/uGUIGaugeExp/ui/01_hud/gauge_exp.gui`** (15,952 bytes). I chose it because it is small and its archive pulls dependencies from two other archives. It also shows the three hard parts at once: a state driven by an animation frame, a mask, and runtime text.

**Window: the title screen, `rom/launcher/ui/l_uGUITitle/ui/05_title/title_00.gui`** (56,624 bytes). I chose it because the screen is whole and well known. Its archive is self-contained, so the picture can be judged by eye. It also has every common object class: texture, polygon, message, texture set, color adjust and null.

Counts come from `gui.py` (header and resolved tables). ✔ means the explorer reads it today, ✘ means it does not.

```
title_00.gui  rGUI ✘   view 1280x720
├─ 9 animations ✘ (fix_logo, logoback, logo_ef00, msg_copyright, bg, cursor, menu00, msg_alert, msg_version)
│   ├─ 72 objects: Texture, Polygon, Message, TextureSet, ColorAdjust, Null, Root
│   ├─ sequences per animation (fix_logo: DEFAULT, FADE_IN, FADE_OUT, short_*; menu00: DEFAULT, FOCUS, decide)
│   └─ 1,535 init params, 118 animated params, 410 keys; 460 vertices; 1 font filter
├─ 14 instances ✘ (tree through child/next; Alignment, Pos, Scl, Priority, AnimationId)
├─ flow ✘: 10 flows, 8 flow processes, 1 variable
├─ 8 TEXTURE records → rTexture ✔ (verify 20/20 in the archive), all in the own archive:
│   word_ID_jpn (localized word sheet), menu01_ID, title0..3_HQ_ID, hud00_ID, reference01_ID
├─ 2 FONT → rGUIFont ✘: ddo_font_jpn_win (9 pages ✔ as rTexture), ddo_font_vivi (2 pages ✔)
├─ 0 MESSAGE (rGUIMessage ✔ elsewhere): the copyright and version texts are set at run time
└─ 0 GUIRESOURCE (included screens)

gauge_exp.gui  rGUI ✘
├─ 2 animations ✘: msg_fix_gauge (15 objects; sequences DEFAULT, pp, xp, xp_full, exp_full, 99 frames each), bak (9 objects)
│   ├─ the fill: f_exp, DEFAULT keys PosX -487 → -244 linear over frames 0..99 (the gauge value is a frame)
│   ├─ mask: a polygon with Mask 1 whose child is f_exp
│   ├─ bak_exp: a cGUIObjChildAnimationRoot; first u32 of its extend data = 4 = animation "bak"
│   ├─ glow and edge: cGUIObjTextureSet (quads in the extend data, not decoded)
│   └─ 5 message objects (m_lv, m_num01, m_xp, …): text set at run time
├─ 3 instances; PL_gauge00 Alignment 9 (RB), Pos (-96, -39)
├─ flow 3, variables 2, vertices 26; 597 init params, 13 params, 23 keys
├─ TEXTURE hud00_ID → only in ui/gui_cmn or launcher/ui/l_uGUITitle (not its own archive)
├─ TEXTURE window_ID → only in ui/gui_cmn
├─ FONT number03, rodan_mini → own archive
└─ FONT vivi (2 archives elsewhere), jpn_win (4 elsewhere)
```

The rom has 6,840 loose `.gmd` files.

What the explorer reads today:
- **`rTexture`:** read; `verify` round-trips 2 of 2 in `uGUIGaugeExp` and 20 of 20 in `l_uGUITitle`.
- **`rGUIMessage`:** read; `export` wrote 175 documents from `ui/gui_cmn/ui/00_message`.
- **Not read:** `rGUI`, `rGUIFont` and `rBrowserFont` ("no class the schema reads has `.gui`/`.gfd`/`.bft` files").

The animations, states and flow are all inside rGUI, so none of them is read either.

Census over all 484 `.gui` files (`gui.py --census`; output in `gui-census.txt` and `gui-props.json`):
- **Parsing:** 484 of 484 files parse.
- **Objects:** cGUIObjTexture 7,565, cGUIObjPolygon 4,375, cGUIObjMessage 3,032, cGUIObjNull 2,671, cGUIObjRoot 2,556, cGUIObjTextureSet 948, cGUIObjColorAdjust 438, cGUIObjChildAnimationRoot 264, cGUIObjTextureRef 42, cGUIObjScissorMask 19, cGUIObjText 6, and 1 object of unknown DTI `0x367e3297`.
- **Instances:** cGUIInstAnimation 5,058, cGUIInstNull 2,607, cGUIInstScissorMask 17.
- **Text:** cGUIObjMessage has no text property in its init params; its text is set by code.
- **Class names:** the DTI id is `JamCRC(name) & 0x7fffffff`. This was checked on rGUIFont `0x2d462600`, rBrowserFont `0x42c59a8c` and rGUI `0x22948394`, and the names come from the reconstruction's headers.

## 2. Trial reconstruction (PNGs)

Pipeline:
- `gui.py` reads the `.gui` into a JSON tree. PC layout: header 0xa0 plus 33 four-byte slots; record sizes from `crates/reconstructor-harness/src/pc32/gui.rs` `ORDER`; pools resolved as `rGUI::setData` does (`rGUI.cpp` 474-540).
- `explorer texture --to png` converts the texture pages.
- `render.py` draws the screen (pure Python, no Pillow on this machine).

PNGs, under `target/explorer-samples/gui-export/render/`:
- **`title_00_split.png`: the window.** Logo, dragon crest, "Game Start" menu with its arrows, and copyright line. It looks right.
  - The copyright string is a placeholder I typed, drawn with the file's own `ddo_font_vivi` at `FontSize` 22.
  - Missing: the version text (runtime), the hidden `msg_alert`, the `TextureSet` sprites, fades and the cursor glow.
- **`title_00_fronthigh.png`:** the same screen with every higher `Priority` drawn in front. It is all black, because the 5000×5000 black `bg` polygon (instance priority 60) covers everything. This rules that reading out for instances.
- **`gauge_exp_states_sheet.png`: the element at frames 0, 60 and 99.**
  - The right column ("objects front") is a correct-looking gauge: a gold frame from `hud00` y 240-256 and a blue gradient fill (`VertexColorUp`/`Down`) clipped to the mask's 242×4 area, empty, at 60% and full.
  - The left column ("higher back" for objects too) hides the fill under `base_color`.
  - `gauge_exp_f60_split_zoom.png` is the chosen reading zoomed in. "Lv.42", "12345" and "XP" are placeholder strings in `ddo_font_rodan_mini`.
- Each PNG has a `.report.json` beside it listing every object drawn or skipped, with the reason.

**From the file, and consistent in the pictures:**
- Positions, sizes and texture rectangles: `mTextureRect` l,t,r,b in page pixels, where r < l mirrors (the gauge's `bar_r`).
- `VertexColor` 0-255, the texture ids, and the font ids and sizes.
- `Visible`, the object and instance trees through `child`/`next` (indices into the object and instance tables), and the instance root (the one instance that no other names).
- Child positions are relative to their parent. Evidence: at frame 99 the gauge fill's rectangle equals its parent mask's rectangle (x -245..-1 against -243..-1, y -20..-16).
- **`ControlPoint` is `H | V<<2`**, with H and V in {0 left/top, 1 centre, 2 right/bottom}. Measured: 17,975 of 17,975 values over 484 files fall in {0,1,2,4,5,6,8,9,10}, never 3 or 7.
- **Text `Layout` is `H | V<<4`**: values {0,1,2,16,17,18,32,33,34} in 3,038 of 3,038.
- **`INIT_BOOL`/`INIT_INT` values are inline.** These types are outside `setData`'s switch, so the union's `valueOffset` is the value itself. Reading them through the pool gave nonsense like "ControlPoint 10" everywhere.

**Guessed** (each is a flag or a comment in `render.py`):
- **Anchoring and reference resolution.** Screen origin at the centre, y down, 1280×720 (`viewSize` is 1280×720 in 481 of 484 files and 1297×720 in 3). Instance `Alignment` 1..9 (nGUI::ALIGNMENT LT..RB) pins the instance to that point of the screen. `ResolutionAdjust` and the reference-scale properties are ignored; the picture is drawn at the reference resolution only.
- **Draw order.** Painter's order by subtree, with siblings sorted by `Priority`. Instances: higher = drawn first (behind), which the title proves visually. Objects: higher = drawn in front, which the gauge proves visually (`--objects-front`).
  - The files do not store siblings sorted: object chains are 812 descending, 412 ascending, 2,078 all equal and 680 neither; instance chains are 218 descending, 300 ascending, 378 all equal and 410 neither (`gui_sibling_order.py`).
  - The sort body is not in the reconstruction (`cGUIObject::setPriority` is a stub). So the split reading needs the ELF.
- **Blend modes.** `BlendState` 1 (BlendAlpha, 12,086 objects) is drawn as straight alpha. 5 (AddAlpha, 831, every `glow_*`) is drawn as additive with alpha. The other 14 uses (0, 3, 10, 15, 18) are drawn as alpha.
- **Mask.** A polygon with `Mask` 1 (MASK_TYPE_ON) clips its children to its rectangle (`--mask-clip`). The other mask types (2-6, about 260 uses) are not handled.
- **Font rendering.** Glyph coverage is taken from the page's luma (see §3a). There are no font filters (`FontFilter0` border/shadow), no ruby, no wrapping, and `LetterSpace`/`LineSpace` are ignored.
- **States.** The state is a sequence plus a frame (`--sequence`, `--frame`): the init params, then the sequence's init params, then each param at that frame. LINEAR keys are interpolated; CONSTANT and TRIGGER hold. HERMITE and the ease modes are taken as linear (their curves are in the extend data, not decoded).
- **Not drawn:** rotation, sampler states, `Tiling`, `cGUIObjTextureSet` (948 objects; their quads are in the extend data), scissor masks and `TextureRef`. Neither is the flow graph that switches states (FOCUS, decide).

## 3. The way back

Today:
- **rTexture:** round-trips through `verify` (22 of 22 in the two archives).
- **rGUIMessage:** read and exported (a round trip was not measured here).
- **rGUI, rGUIFont, rBrowserFont:** no reader in the explorer.

What an rGUI writer needs (`gui_layout_check.py`, 484 files):
- **`HEADER::size` equals the file length** in 484 of 484 files.
- **The layout is a memory image.** The sections come in `ORDER`, each at the next multiple of 16, and the last ends the file (the harness measured this, 484 of 484). Every gap between sections, and after the 0x124-byte header, is zero in 484 of 484.
  - One raw count reports "non-zero after slot 24 in 484". That comes from `cameraSetting`, whose slot is 0 because no file has one, so it is my script's artifact.
- **A byte-identical rewrite of an unchanged file:** re-emit every section in `ORDER` with zero padding, and keep the string pool and the 8-, 32- and 128-bit value pools and the extend data as byte blocks in their original order.
- **An edit that changes counts** has to rebuild the index ranges: `initParamIndex`, `objSequenceIndex`, `paramIndex` and `frameOffset` are contiguous runs. It also has to rebuild the pool offsets, append to the string pool (or rebuild it), and keep the `Need` counters that `loadEnd` computes in agreement.
- **Moving or recolouring an object, or changing a texture rectangle,** touches only pool values. Because pool entries are shared (several init params point at the same 0.0 or 1.0), an edit must give the param a new pool entry rather than write over the shared one.
- **Edited sprites** go back through the atlas page, as a texture import that needs a PNG-to-BC3 or BCX_YCCA encoder (see §3a). Cut sprites are only a view; the objects reference rectangles in atlases.

### 3a. Fonts to open formats and back (B68)

**Inventory** (`gfd.py census`, `gfd-census.txt`/`.json`):
- **rGUIFont:** 88 loose `.gfd` files (the same 88 as archive entries in `02030004.csv`), 23 distinct contents.
  - 21 are image fonts (`FONT_IMAGE_BASED`, 10 to 125 characters: digits, Latin, button glyphs).
  - 2 are the Japanese merge-texture fonts (`FONT_MARGE_TEXTURE`, type 2): `ddo_font_jpn` (27 copies; 7,325 characters, 5 pages, 3 descents) and `ddo_font_jpn_win` (8 copies; 7,326 characters, 9 pages of 1024², 3 descents).
  - No file is dynamic (`mAttr` bit 0 is 0 in 88 of 88).
- **rBrowserFont:** 2 `.bft` files, `launcher/ui/l_uGUITitle/etc/browser/fontjpn00.bft` and `fontjpn01.bft`.

**rGUIFont structure** (`rGUIFont::load`/`save`, `rGUIFont.cpp` 35-145):
- `GFD\0`, version 0x10c06, then `attr`, `suffix`, `fontType`, `fontSize`, `textureNum`, `charNum`, `descentNum` (u32 each), then `maxAscent` and `maxDescent` (f32).
- Then `descentNum` f32 descents, a u32 length, and the texture path with its NUL. For example `ui\00_font\ddo_font_vivi`; the pages are `<path>_%02d<suffix>.tex`, such as `_00_ID_HQ`.
- Then `charNum` 16-byte CHAR records: `code`; `textureIndex:8 u:12 v:12`; `offset:8 tw:12 th:12`; `w:12 descentIndex:4 isValid:1 requestLayout:1 invisible:1 pad:13`.
- **Code points are Unicode** (maximum U+FFE5; Japanese renders correctly from them). They are sorted in 88 of 88 files and unique.
- **Metrics:** `offset` is the x offset (non-zero for 16 and 18 characters of the jpn fonts); `w` is the advance; the descent comes per glyph through `descentIndex`.
- **There is no kerning table**, and `isValid` is 0 in every record.
- `requestLayout` is 0 everywhere; `invisible` is set for spaces (52 in the jpn fonts).
- Pages: all 271 are present beside their fonts. Their format is `BCX_YCCA_SRGB`.
- **Measured on the `ddo_font_vivi` page 00 PNG:** alpha min 0.906, mean 0.999998, so the coverage is in the luma (Y). This differs from the explorer's own comment on the YCCA transform ("alpha in alpha … font sheets").

**rBrowserFont structure:**
- The version `0x20140000`, then `mFontSize` = 2,097,152, then that many opaque bytes. The game's own save writes nothing.
- 121 distinct byte values; the most common are 0x00 (839,663), 0xF0 (310,037), 0xFF (230,454) and 0x0F (116,133).
- No reading I tried decodes to glyphs (`bft_probe.py`, `bft_view.py`, `bft_cells.py`): 16×16 1-bpp cells by UCS-2, 8/16/24/32-pixel cells at 1 and 4 bpp, and plain images 256 to 4096 pixels wide.
- It is not TTF or OTF (no sfnt header).
- Its consumer is the launcher's embedded browser. Finding who reads `mpFontData` in the ELF is the next step; until then the export is a raw blob.

**Chosen formats:**
- **For rGUIFont: AngelCode BMFont, text `.fnt` as the main form and XML beside it, with PNG pages.** It is what bitmap-font tools and engines take: Hiero, BMFont itself, Godot, libGDX, Unity's BMFont importers, and three-bmfont-text. Binary BMFont adds nothing.
- **TTF/OTF: none.** No `.gfd` holds outlines or names a system font.
- **For rBrowserFont: a raw `.bin` with a document** until its layout is known.
- **What the trial wrote:** pages as stored, plus a second set of pages with white glyphs and coverage in alpha, the BMFont convention (`run_fonts.sh`, through ImageMagick).
- **What the trial kept in a `<name>.ddon.json` sidecar,** the fields BMFont has no place for: version, attr, suffix, font type and size, the exact float `max_ascent`/`max_descent`, the descent table, texture path and count, and each character's `descentIndex`/`isValid`/`requestLayout`/`invisible`/`padding`.
- **Mapping:**
  - `id`=code, `x,y`=u,v, `width,height`=tw,th, `xoffset`=offset, `xadvance`=w, `page`=textureIndex.
  - `yoffset` = round(maxAscent − (th − descent[descentIndex])). That is inferred; all glyph cells are full line height, so it is 0 for the vivi font.
  - `base` = round(maxAscent); `lineHeight` = round(maxAscent + maxDescent).

**Export and tool check:**
- **`ddo_font_vivi`** (81 characters, 2 pages): read by `load-bmfont` 1.4.2 (MIT, Jam3; the reader of the three-bmfont-text tools), laid out by `layout-bmfont-text` 1.3.4 (MIT), and drawn from the pages with `pngjs` 7.0.0 (MIT). The packages were installed locally under `target/explorer-samples/gui-export/node-bmfont/`.
  - Result: `bmfont/ddo_font_vivi_alpha_sample.png` ("Dragon's Dogma Online 2.3: PRESS START").
- **`ddo_font_jpn_win`** (7,326 characters, 9 pages): `bmfont/ddo_font_jpn_win_alpha_sample.png` ("ドラゴンズドグマ オンライン 覚者 Arisen 123"), correct.
- **The pages as stored** (alpha about 1) draw each glyph cell as a dark box: `ddo_font_vivi_sample.png`. That is why the export moves coverage into alpha.
- **All 23 distinct fonts:** `load-bmfont` read 46 of 46 files (text and XML), and the re-import from `.fnt` plus the sidecar is byte-identical in 23 of 23 (`run_all_fonts.sh`, output `bmfont-all.txt`). Reading then writing straight back: 88 of 88 identical.

**What a byte-identical re-import must keep:**
- Every sidecar field above. In particular the exact f32 ascent and descent, since BMFont's `base` and `lineHeight` are integers.
- The character order (sorted by code).
- Each page: keep the original `.tex` when the PNG's pixels equal the original page's decode (record a hash at export). BC3/YCoCg re-encoding is lossy, so that is the only identical route.

**What an edit can change, within the format's limits:**
- **New glyphs:** a new code inserted in sorted order. Limits: u and v at most 4095, tw and th at most 4095, `offset` 0..255 (a negative BMFont `xoffset` cannot be written: clamp and warn), and `w` at most 4095.
- **A new page:** `textureNum`+1, at most 255; a new `_NN<suffix>.tex` encoded to the page format; and the archive rebuilt with `pack`.
- **Changed metrics:** advance, offset, and rectangle. A glyph's `yoffset` maps onto at most 16 descent values (4-bit index); a new value is appended to the table, and a 17th is refused.
- **Kerning:** BMFont kerning pairs have nowhere to go. Warn and drop them.
- **A changed page** needs a PNG to BCX_YCCA (BC3 with Y in green, coverage to luma) encoder. The explorer has `image_dds` 0.7 with decode features only; its encode feature would be the route.
- **Mixed page sizes:** `ddo_font_vivi`'s pages are 512×256 and 128×128, but BMFont has one `scaleW`/`scaleH`. A reader that normalises UVs by them would mis-sample page 1. Pad pages to the largest size on export and record the original size in the sidecar.

## 4. The cut (CLI packages, in dependency order)

1. **FONT-READ-1: readers for rGUIFont and rBrowserFont (B68, B21).** The field layout is above; rBrowserFont is header plus blob.
   - First step: rGUIFont in ddon-schema with its CHAR bit fields.
   - Acceptance: `verify` shows rGUIFont 88 of 88 and rBrowserFont 2 of 2 round-tripped; this research's script already reaches 88 of 88.
2. **GUI-READ-1: rGUI reader and writer** (PC 32-bit and PS4 64-bit slots; the record table can come from the harness's `pc32/gui.rs` `ORDER`).
   - First step: header plus sections, checking `size` equals the length and that the gaps are zero (484 of 484 measured).
   - Then: records, pools and resolved init params, including the inline `INIT_*` values.
   - Acceptance: `verify` shows rGUI 484 of 484 round-tripped, and `export` gives a JSON or YAML document for title_00 and gauge_exp.
3. **TEXTURE-ENCODE-1: PNG to rTexture** for BC3_UNORM_SRGB, BCX_YCCA_SRGB and B8G8R8A8 (image_dds encode).
   - First step: encode, then decode, then compare within a tolerance on the 271 font pages and the GUI atlases.
   - Acceptance: an unchanged PNG keeps the original `.tex` bytes, and an edited page loads in `texture`.
4. **FONT-EXPORT-1: `font export` and `font import`**: BMFont text and XML, pages with coverage in alpha (padded), the sidecar, and the hash rule for pages.
   - Acceptance: 88 of 88 unchanged imports byte-identical; `load-bmfont` (or another BMFont reader) reads all 23; an added-glyph fixture writes a valid `.gfd`; the refusals (a negative xoffset, a 17th descent, kerning) are reported.
5. **GUI-RESOLVE-1: dependency resolver (B62).** It resolves TEXTURE, FONT, MESSAGE and GUIRESOURCE paths across archives (gauge_exp needs `ui/gui_cmn`) and warns when something is missing.
   - First step: count, over 484 files, the references resolved in the own archive, resolved elsewhere, and missing.
6. **GUI-EXPORT-1: `gui export` and `gui import`.**
   - The editable form is the explorer's JSON/YAML document. It is lossless and holds every record, with strings, ids and texture paths resolved inline; sprites cut from the atlases go out as PNGs for viewing only.
   - Also a preview PNG per chosen sequence and frame, and an optional SVG preview (image elements per object) for reading, not for import. SVG and HTML cannot carry anchors, pools and animation keys back.
   - Import writes the document back to a byte-identical `.gui`.
   - Acceptance: 484 of 484 through the document; an edit fixture (move one object, recolour one object) writes a file the reader re-reads.
7. **GUI-RENDER-1: the picture renderer.** This research's `render.py` is the reference trial. It needs, in order:
   - first the ELF facts: the priority sort and its direction, the mask types, the BlendState-to-blend mapping, and `ResolutionAdjust`;
   - then the TextureSet extend data, Hermite and ease curves, font filters, and text from GMD by `--text` or message id.
   - Acceptance: reviewed golden pictures of title_00 and gauge_exp at the named states, with each unread feature listed in the output.

**Shared with B21 (unread classes):** rGUI, rGUIFont and rBrowserFont are three of B21's unread classes, so packages 1 and 2 are B21 items. The 32/64-bit slot-and-pool reader in package 2 is the pattern of the other pc32 memory-image classes, and rGUIMessage, already read, is the message side of the same screens.

## 5. What I am least sure of

- **The draw order.** Instance priority puts a higher value behind; object priority puts a higher value in front. This rests only on two pictures; the sort code is a stub in the reconstruction.
- **Mask semantics.** "A polygon with Mask 1 clips its children to its rectangle" fits one gauge. Mask types 2-6 are unread.
- **Anchoring.** `Alignment` pins to a point of the screen with origin at the centre, and `ResolutionAdjust` is ignored. Both work for these two screens only.
- **`yoffset` from the descents, and coverage being luma** in the YCCA font pages. The coverage claim is measured on one page and seen on the jpn pages.
- **What rBrowserFont's block is.**
- **The meaning of the ChildAnimationRoot extend-data word** (seen once: 4, the `bak` animation).

## Claims not verified

- That the edited `.gui` or `.gfd` files load in the client: no client run was made.
- That BMFont readers other than `load-bmfont` (Hiero, Godot, libGDX) accept the export. They were not run; only `load-bmfont` was.
- The round trip of `.gmd` through `import`: not run here.

## Files

Scripts, in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/gui-export-research-1/`:
- `gfd.py`: the font reader, writer, BMFont exporter and re-import.
- `run_fonts.sh` and `run_all_fonts.sh`.
- `bmfont_render.js`.
- `gui.py`: the rGUI reader, plus `--census`.
- `gui_summary.py`, `gui_values.py`, `gui_sibling_order.py`, `gui_layout_check.py`, `gui_rawparams.py`.
- `render.py`.
- `bft_probe.py`, `bft_view.py`, `bft_cells.py`.
- `pngio.py`.

Outputs, in `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/gui-export/`:
- Censuses and counts: `gfd-census.txt`/`.json`, `gui-census.txt`, `gui-props.json`, `gui-values.txt`, `gui-sibling-order.txt`, `gui-layout-check.txt`, `bmfont-all.txt`.
- `verify-uGUIGaugeExp.txt`, `verify-l_uGUITitle.txt`.
- Parsed trees: `title_00.gui.json`, `gauge_exp.gui.json`.
- Font exports: `bmfont/` (the vivi and jpn_win exports, the `-alpha` page sets, the samples), `bmfont-all/`.
- Pictures: `render/` (the PNGs above and their reports).
- Converted textures: `title-png/`, `gauge-png/`.
- `bft-probe/`.
