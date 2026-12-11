
Summary:
1. I checked all four packages against explorer main 1b85930. None of what they need is there: no client index, no `deps.rs` or `resolve.rs` (B107 and B59 are only queued), no blend-state decode (`.mfx` state objects are kept as bytes), and no PNG encoder on main (B45's branch `texture-import-1` 4c6119b is not merged and still uses `ddon_schema`).
2. GUI-RESOLVE-1 has a problem its item does not name. `hud00_ID` has two loose copies that differ: `launcher/ui/l_uGUITitle` (hash d618010d…) and `ui/gui_cmn` (9d577e58…). TEXTURE-RESOLVE-1's sorted-path fallback would hand gauge_exp the launcher's copy. The loader takes an already-loaded resource first (`rGUI.cpp` 720-800, MODE_NOLOAD then MODE_BLOCKING), so the draft adds `--loaded <arc>` and asks you to rule on it (G1).
3. GUI-EXPORT-1's "484 of 484 byte-identical" premise is already met by GUI-READ-1: its rGUI class goes through the generic `export`/`import`. What GUI-EXPORT-1 really adds is the editable document (values inline) and its compile back. Edits that change counts are split out as GUI-EXPORT-2.
4. Two packages are over 3.5 hours, so I split them. GUI-RENDER-1 covers the scene, masks, `BLEND_DESC` blends and the gauge_exp canary; GUI-RENDER-2 covers text, TextureSet, curves, alpha masks and the title_00 canary. FONT-EXPORT-1 covers rGUIFont to BMFont; FONT-EXPORT-2 covers rBrowserFont. The splits are second sections inside the same draft files.
5. Order: GUI-READ-1, then GUI-RESOLVE-1 (also after FONT-READ-1 and RESOLVE-1), then GUI-RENDER-1, then GUI-EXPORT-1 and GUI-RENDER-2, then GUI-EXPORT-2. FONT-READ-1 and TEXTURE-IMPORT-1 come before FONT-EXPORT-1, then FONT-EXPORT-2. The font line runs beside the GUI line.

---

# GUI-LINE-PREP: the GUI and font line's later packages briefed (037 B66, B68, B88, B89)

Researcher, read-only, 2026-12-02, about 40 minutes of a 45-minute box. No git state was changed in either repository. Nothing was built. Nothing was written outside `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-line-prep/`.

## Files

- Drafts, in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-line-prep/`:
  - `brief-draft-gui-resolve-1.md`
  - `brief-draft-gui-render-1.md` (with GUI-RENDER-2 as its second section)
  - `brief-draft-gui-export-1.md` (with GUI-EXPORT-2)
  - `brief-draft-font-export-1.md` (with FONT-EXPORT-2)
- Measurement:
  - `scripts/holders.sh`: the loose holders of each reference, with SHA-256 prefixes. Uses `fd` and `sha256sum`; opens no archive.
  - Its output: `scripts/holders.out.txt`.

## 1. Premise checks against explorer main 1b85930 (`D:/ddon-client-explorer`, source only)

What main has:
- `ddon-client-fs`: only `archives.rs` and `lib.rs` (`archive_paths`, `entry_path`, `verify_archives`). No index, no `resolve.rs`.
- `ddon-cli`: commands `client`, `layouts`, `extract`, `pack`, `replace`, `mod`, `texture`, `export`, `import`, `check`, `model`, `motion`, `sound`, `shader`, `fields` and `verify`. There is no `gui` or `font` command.
- `model export` still finds textures through `--tex-root` (`model.rs` l. 1-13, 411).
- `ddon_client::shader` keeps every state object (blends included) as the bytes after `nDraw::OBJECT` (module doc of `shader.rs`).
- Dependencies: `image` 0.25 (png only), `image_dds` 0.7 (decode only), `rstest`, `rayon`. There is no rasteriser, BMFont crate, image comparison or text-encoding crate.
- Branch `texture-import-1` (fa1972c, 4c6119b): texpresso 2.0 and `texture --from dds|png --like`, 896 lines in 10 files. It is not merged into main and still names `ddon_schema`.

### GUI-RESOLVE-1 (B88)

**What it gets.**
- From GUI-READ-1: the TEXTURE, FONT, MESSAGE, GUIRESOURCE and GENERALRESOURCE records with their paths.
- From FONT-READ-1: the page paths `<path>_%02d<suffix>.tex`.
- From RESOLVE-1 (B107): the `Status` and `--strict` machinery.

**What exists.** "B62's resolver" is RESOLVE-1 (B107), which comes after TEXTURE-RESOLVE-1 (B59). Neither is on main. GUI-RESOLVE-1 waits for both and never builds a second resolver.

**What it must add.**
- The GUI edges (`GuiTexture`, `GuiFont`, `FontPage`, `GuiMessage`, `GuiResource`, `GuiGeneral`).
- The loader's path variants, as the source has them:
  - `rGUI.cpp` 720-800: TEXTURE and FONT try the language-substituted, then platform-substituted, path as already-loaded (MODE_NOLOAD), then load the raw path (MODE_BLOCKING). MESSAGE gets the language step only. GUIRESOURCE and GENERALRESOURCE take the raw path.
  - `sGUI.cpp` 106-130 and 218-243: the 3-character token replacement.
  - TEXTURE `rtype` 1 means rRenderTargetTexture (`nGUI.h` TEXTURE::RTYPE).
- GENERALRESOURCE (with its `dtiId`), which B88's item omits.
- A rule for which holder wins (decision G1).

**Measured** (`holders.out.txt`, loose copies only):

| File | Holders | Contents |
|---|---|---|
| `hud00_ID.tex` | 2 | differ: `launcher/ui/l_uGUITitle` d618010d…, `ui/gui_cmn` 9d577e58… |
| `window_ID.tex` | 1 | `ui/gui_cmn` |
| `ddo_font_vivi.gfd` | 2 | equal |
| `ddo_font_jpn_win.gfd` | 8 | equal |
| `ddo_font_rodan_mini.gfd` | 2 | equal (`uGUIClock`, `uGUIGaugeExp`) |
| `title_00.gui` | 2 | differ: launcher 4ae004ff…, game `ui/uGUITitle` 21be7524… |

The research's gauge reference render used gui_cmn's pages (`target/explorer-samples/gui-export/gauge-png/gui_cmn/`).

### GUI-RENDER-1 (B89)

**What it gets.** GUI-READ-1's model, GUI-RESOLVE-1's texture bytes, and `texture --to png`'s conversion (on main).

**What it must add.**
- The scene and the rasteriser.
- The blend factors. The ELF names the state objects but not their factors (GUI-ELF-EVIDENCE-1 §3). Measured: `D:/DDON_02030004/nativePC/usershader/DDOShaderPackage.mfx`, the only `.mfx` under nativePC (`fd -e mfx`: 1), holds BSDefault, BSBlendAlpha, BSAdd, BSAddAlpha, BSAddColor, BSMul, BSRevSubColor and BSGUIColorBlendAlphaAdd, once each (`rg -a -o … | sort | uniq -c`). `nDraw::BLEND_DESC` is in `XFramework/nDrawBlendState.h` (`atc_enable:1 blend_enable:8 blend_src:8 blend_dest:8 blend_op:7`, `blend_asrc:8 blend_adest:8 blend_aop:7`, `wmask[8]`).
- So a typed `BLEND_DESC` view over the kept `OT_BLEND` bytes is the draft's step 1, with a stop rule in case those bytes are not that record. Taking factors from the state objects' names would be a name heuristic.

**Size.** The item's scope (text, TextureSet, curves, font filters, two canaries) is more than 3.5 hours, so it is split into RENDER-1 and RENDER-2.

### GUI-EXPORT-1 (B66)

**What exists.** GUI-READ-1's Done already includes generic `export`/`import` for the registered class, byte for byte, 484 of 484. That raw document keeps the pools as byte blocks, so no value can be edited in it.

**What it must add.**
- The editable document, with typed values and pool references.
- The compile back:
  - an edited value gets its own pool entry, appended (pool entries are shared);
  - the sections after it move, the gaps stay zero, and the header slots and `size` follow.
- Sprites and the preview.

**Split.** Count-changing edits (the index runs and `loadEnd`'s `Need` counters) go to GUI-EXPORT-2 and are refused by name in -1.

### FONT-EXPORT-1 (B68)

**What it gets.**
- From FONT-READ-1: the typed rGUIFont and the `.bft` view.
- From TEXTURE-IMPORT-1 (B45): the page encoders. B45's handoff still leaves the unchanged-page hash rule and `--coverage alpha` for YCCA pages, and both are needed here.

**What exists.** PNG out exists. Main's YCoCg comment says alpha holds the coverage, but the research measured luma (alpha min 0.906).

**What it must add.** The BMFont mapping, the sidecar, page padding, the hash rule and the refusals (research §3a).

**Split.** rBrowserFont becomes FONT-EXPORT-2, about 2 hours: cp932 through `encoding_rs`, exact by the byte swap.

## 2. Canaries (all under `D:/DDON_02030004/nativePC/rom`, read only)

- **GUI-RESOLVE-1:**
  - `ui/uGUIGaugeExp/ui/01_hud/gauge_exp.gui` (`ui/uGUIGaugeExp.arc`) with `--loaded ui/gui_cmn.arc`. References: TEXTURE `ui\01_hud\hud00_ID` and `ui\00_common\window_ID`; FONT number03, rodan_mini, vivi and jpn_win (from the research's `gauge_exp.gui.json`).
  - `launcher/ui/l_uGUITitle/ui/05_title/title_00.gui`: 8 TEXTURE and 2 FONT records, all in its own archive.
- **GUI-RENDER-1:**
  - gauge_exp, `msg_fix_gauge` DEFAULT, frames 0, 60 and 99, at 1280x720.
  - References: `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/gui-export/render/gauge_exp_f{0,60,99}_mask_fronthigh.png`. `--front-high` in `render.py` is "higher in front" for both instances and objects, which is the reading the ELF confirmed.
- **GUI-RENDER-2:**
  - title_00 (the launcher's file) with `--hide bg00 --hide bg01`; the launcher hiding them at run time is unproven (GUI-ELF-EVIDENCE-1 §1). Reference: `render/title_00_split.png`.
  - gauge_exp at frame 60 with placeholder text. Reference: `render/gauge_exp_f60_split_zoom.png`.
- **GUI-EXPORT-1:**
  - 484 of 484 through the editable document.
  - The edit fixture on gauge_exp: `f_exp` PosX +10, `base_color` recoloured.
  - title_00 sprites.
- **FONT-EXPORT-1:**
  - Fonts: `ui/uGUIGaugeExp/ui/00_font/ddo_font_rodan_mini.gfd`, `launcher/ui/l_uGUITitle/ui/00_font/ddo_font_vivi.gfd` (mixed page sizes) and `ddo_font_jpn_win.gfd` (9 pages).
  - Third-party picture check against `target/explorer-samples/gui-export/bmfont/ddo_font_{vivi,jpn_win}_alpha_sample.png`.
- **FONT-EXPORT-2:** `launcher/ui/l_uGUITitle/etc/browser/fontjpn00.bft` and `fontjpn01.bft`, 8,057 glyphs.

**Picture checks.** A reference render cannot be committed, since it is a game picture. So each comparison runs once in the receipt through an explorer xtask `compare-png` (image-compare, dev tooling). The conformance tests assert numbers instead: the draw report, and the gauge fill's right edge at each frame.

## 3. Order

1. GUI-READ-1 (B87), FONT-READ-1 (B86), TEXTURE-RESOLVE-1 (B59) then RESOLVE-1 (B107), and TEXTURE-IMPORT-1 (B45).
2. GUI-RESOLVE-1, after B87, B86 and B107.
3. GUI-RENDER-1, after GUI-RESOLVE-1.
4. GUI-EXPORT-1, after GUI-RESOLVE-1; its `--preview` after GUI-RENDER-1, or the preview is named as left. GUI-RENDER-2 runs at the same time, after GUI-RENDER-1 and B86.
5. GUI-EXPORT-2, after GUI-EXPORT-1.
6. FONT-EXPORT-1, after B86 and B45; then FONT-EXPORT-2. This line is independent of the GUI line.

## 4. Decisions for the coordinator

- **G1, which holder:** own archive, then `--loaded` in the order given, then RESOLVE-1's fixed order, with a warning whenever holders differ. No rule by path prefix such as `launcher/`.
- **G2, the language default:** an argument, defaulting to the token as written (no replacement).
- **The splits:** GUI-RENDER-2, GUI-EXPORT-2 and FONT-EXPORT-2 need backlog items.

## 5. Crates proposed

From crates.io's API on 2026-12-02 (`curl …/api/v1/crates/<name>`):

| Crate | Version | Licence |
|---|---|---|
| tiny-skia | 0.12.0 | BSD-3-Clause |
| image-compare | 0.5.0 | MIT |
| bmfont_rs | 0.4.0 | MIT OR Apache-2.0 |
| encoding_rs | 0.8.44 | (Apache-2.0 OR MIT) AND BSD-3-Clause |

## Claims not verified

- That `DDOShaderPackage.mfx`'s `OT_BLEND` objects hold exactly `nDraw::BLEND_DESC` after `nDraw::OBJECT`. The draft has a stop rule for this.
- That tiny-skia's blend modes cover the `BLEND_DESC` factor pairs the GUI uses.
- That `bmfont_rs` 0.4.0 writes both the text and XML forms.
- That `encoding_rs`'s Shift_JIS matches cp932 on all 8,057 `.bft` codes.
- Holder counts inside the archives. I compared loose copies only; the per-archive census is GUI-RESOLVE-1's step 1.
- The PC client's `LANGUAGE_SETTING0` value and `getLanguageShortName`'s table.
- That the reference renders differ from a correct render only where the trial's anchoring and its rectangle clip differ.
