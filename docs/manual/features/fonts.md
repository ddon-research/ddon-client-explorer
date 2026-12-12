# Fonts

The explorer reads, previews, exports and rebuilds both in-game GUI fonts (`rGUIFont`, `.gfd`) and the launcher browser font (`rBrowserFont`, `.bft`). You can inspect every glyph box and type live sample text in `ddon-client-explorer-gui`, or export either font family to AngelCode BMFont descriptors with PNG pages and compile edited descriptors and pages back into the client's binary formats.

## At a glance

| Item | Details |
| --- | --- |
| Classes and extensions | [`rGUIFont`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/gui-and-text/rGUIFont/) (`.gfd` + `.tex` pages), [`rBrowserFont`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/gui-and-text/rBrowserFont/) (`.bft`) |
| Supported versions and layouts | `.gfd` version `0x10c06` (`GFD\0`), `.bft` version `0x20140000`; identical binary bytes in `pc` and `ps4` [layouts](../../reference/glossary.md#layout) |
| Interchange format | AngelCode BMFont text (`.fnt`) and XML (`.xml.fnt`) descriptors + PNG pages + `<name>.ddon.json` [sidecar](../../reference/glossary.md#sidecar) |
| GUI mode | **2D** canvas (page, channel and filter controls, **Glyph boxes**, click-to-inspect **Selected glyph**, live **Sample text** preview, **Export BMFont + PNG Pages…**, and **Import BMFont…** into **Changes**) ([The window](../reference/window.md#the-panes)) |
| CLI mode | `font export`, `font import`, plus `mod build` and `mod check` ([Commands](../reference/commands.md#2d-gui-and-audio)) |

Sample documents, each written by `export --to json --enrich` from one file of the client's build 02030004 and kept in the client data repository: [`rGUIFont`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/browser_font_win/ui/00_font/ddo_font_jpn_win.gfd.json), [`rBrowserFont`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/launcher/ui/l_uGUITitle/etc/browser/fontjpn00.bft.json).

## Parsing, resolution and round-trip rules

How are GUI fonts and browser fonts converted to BMFont descriptors and rebuilt with byte-identical page preservation? Arrows show the data flow between font descriptors, texture pages, and the `.ddon.json` sidecar.

```mermaid
flowchart LR
  GFD[".gfd + .tex pages"]:::data -->|"font export"| BMF["BMFont .fnt / .xml.fnt + PNGs + .ddon.json"]:::external
  BFT["fontjpn00.bft + fontjpn01.bft"]:::data -->|"font export"| BMF
  BMF -->|"font import --sidecar"| CHK{"Page PNG unchanged?"}:::framework
  CHK -->|"Yes (.gfd)"| KEEP["Keep original .tex bytes"]:::data
  CHK -->|"No (.gfd)"| ENC["Re-encode .tex page"]:::data
  BMF -->|"font import (.bft)"| REB["Rebuild 4-bit coverage .bft"]:::data
```

### GUI fonts (`rGUIFont`)

A `.gfd` file carries `mAttr`, `mSuffix`, `mFontType`, `mFontSize`, `mTextureNum`, `mMaxAscent`, `mMaxDescent`, the `mpDescent` array (at most 16 entries indexed by each glyph's 4-bit `descentIndex`), `mpTexturePath`, 16-byte `CHAR` glyph records, and—when `ATTR_DYNAMIC` (`mAttr` bit `0`) is set—dynamic texture parameters and `SRC_CHAR` records.

- **Page texture resolution:** Non-dynamic fonts load `mTextureNum` external `.tex` pages built from `mpTexturePath`, the page index, and `mSuffix` (`""`, `"_ID"`, `"_HQ"`, `"_ID_HQ"`, `"_IDL"`, `"_IDL_HQ"`, `"_AM_NOMIP"` or `"_DUMMY3"`). With `--client`, `font export` resolves the `.gfd` and its `.tex` pages directly from the client's archives; on local files, it reads the `.tex` pages from the `.gfd`'s directory.
- **Colour and alpha coverage pages:** Texture pages may use `BCX_YCCA` / `BCX_YCCA_SRGB` or standard RGBA/block formats. `font export` decodes mip `0` of each page (padding smaller pages to the largest page dimensions so BMFont shares one page size) and stores each page's original extent and pixel SHA-256 hash in `<name>.ddon.json`. When you re-import an edited BMFont, unchanged PNG pages keep their original `.tex` bytes verbatim, while edited or newly added pages encode into the page texture format. If you convert standalone `BCX_YCCA` font page textures directly with `texture`, pass `--coverage alpha` to read and write white glyphs with stored alpha coverage.

### Launcher browser fonts (`rBrowserFont`)

A browser font consists of two files, `fontjpn00.bft` and `fontjpn01.bft`, each holding a `1024 × 1024` 16-bit coverage buffer (`mpFontData`). Every 16-bit texel packs four 4-bit coverage pages (`0..=15`) at bits `4p..=4p+3`, each page arranged as a `32 × 32` grid of `32 × 32` texel cells holding a `30 × 30` glyph inset by 1 texel. Slots walk 9 Shift-JIS code ranges (`1,024` slots per page, `4,096` slots per file). `font export` writes 4 white-with-alpha PNG pages per file scaled in multiples of `17` (`255 / 15`) and records unmapped or duplicate Shift-JIS slots in `<name>.ddon.json` so [round trips](../../reference/glossary.md#round-trip) remain exact.

For binary field details, see [rGUIFont](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/gui-and-text/rGUIFont/) and [rBrowserFont](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/gui-and-text/rBrowserFont/) on the client data site.

## GUI mode

![2D pane displaying ddo_font_jpn.gfd on page 0 with Glyph boxes enabled and live Sample text preview](../../images/features/fonts.png)

*The **2D** pane displaying `ui/00_font/ddo_font_jpn.gfd` (`5 pages, 7325 glyphs`), with **Layer** set to `page 0: ddo_font_jpn_00_ID_HQ.tex`, **Nearest** / **Linear** filtering, **R** / **G** / **B** / **A** toggles, **Glyph boxes** highlighting every glyph cell on the atlas, **1:1** / **Fit** (`100%`) zoom controls, **Export BMFont + PNG Pages…**, **Import BMFont…**, and the live **Sample text** preview rendering `Sample 0123 ABC`. Click the image to zoom and pan in the lightbox (double-click to reset).*

### Opening and locating fonts

In `ddon-client-explorer-gui`, locate an `rGUIFont` (`.gfd`) or `rBrowserFont` (`.bft`) entry in the **Tree** (or filter **Class** to `rGUIFont` or `rBrowserFont`). Selecting the entry opens the font inspector inside the **2D** pane.

### 2D controls, glyph inspection and Sample text preview

- **Canvas and page controls:** Switch font texture pages with **Layer**, choose **Nearest** or **Linear** filtering, filter **R** / **G** / **B** / **A** channels, and zoom with **1:1**, **Fit**, drag-pan and the scroll wheel.
- **Glyph boxes:** Toggle **Glyph boxes** to overlay every glyph's bounding rectangle on the active page.
- **Selected glyph:** Hover any glyph box for a tooltip, or click it to display **Selected glyph:** with its character, Unicode code point (`U+XXXX`), page coordinates (`x`, `y`) and dimensions (`width × height`).
- **Live Sample text preview:** Type any string into **Sample text** to render a live preview strip compositing glyphs straight from the font's pages and metrics.

### Interactive export, import and Changes

Click **Export BMFont + PNG Pages…** from the **2D** toolbar to write `<name>.fnt`, `<name>.xml.fnt`, `<name>.ddon.json`, and page PNGs. Click **Import BMFont…** to load an edited `.fnt` or `.xml.fnt` alongside its sidecar and stage the rebuilt `.gfd` (or `.bft`) into the in-memory edit buffer (`* ` in the **Tree**). Open **Changes** to review diffs, validate, undo/redo, and write output via **Save Mod…**, **Build Modded Archives…**, or **Replace in Archive…**.

## CLI mode

### Exporting to BMFont (`font export`)

Export a local or archived `.gfd` font to `<name>.fnt`, `<name>.xml.fnt`, `<name>.ddon.json`, and page PNGs:

```powershell
ddon-client-explorer font export ui/00_common/font/font00.gfd --client -o work\font
```

Export one or both `.bft` files of the launcher browser font:

```powershell
ddon-client-explorer font export work\files\rom\fontjpn00.bft work\files\rom\fontjpn01.bft -o work\bft
```

| Flag | Purpose |
| --- | --- |
| `--file 0\|1` | Name a single `.bft` input's slot half (`0` or `1`) when the file is not named `fontjpn00` or `fontjpn01` |
| `--pages` | Export `.bft` coverage page PNGs only, omitting `.fnt`, `.xml.fnt` and `.ddon.json` |
| `--layout pc\|ps4` | Specify input or output layout (`.gfd` and `.bft` share identical bytes across layouts) |
| `--client [<folder>]` / `--archive <arc>` | Read `.gfd` (and its `.tex` pages) or `.bft` entries straight from the client's archives (`DDON_CLIENT_DIR` when `--client` is bare) |
| `-o, --out <dir>` | Output directory for descriptors, sidecar and PNG pages |

### Importing back (`font import`)

Rebuild a `.gfd` font and its `.tex` pages from either `<name>.fnt` or `<name>.xml.fnt`:

```powershell
ddon-client-explorer font import work\font\font00.fnt --sidecar work\font\font00.ddon.json --pages work\orig_tex -o work\new\font00.gfd
```

- `--pages <dir>` points to the original `.tex` pages used to preserve unchanged pages byte for byte (by default, the directory of `-o`).
- `font import` prints `warning` lines if any character's `xoffset` is negative (clamped to `0`), if kerning pairs are dropped (the binary format stores none), or when a `yoffset` appends a new entry to `mpDescent`.
- `font import` reports whether each page was kept unchanged or re-encoded.

Rebuild `.bft` files by passing `-o` as an output directory:

```powershell
ddon-client-explorer font import work\bft\fontjpn.fnt --sidecar work\bft\fontjpn.ddon.json -o work\new
```

### Packaging and checking a mod (`mod build` and `mod check`)

Add an edited `.fnt` (with `--sidecar <name>.ddon.json`) directly to a [mod](../../reference/glossary.md#mod) [manifest](../../reference/glossary.md#manifest) via `mod add`, then build and verify it with `mod build` and `mod check`.

## Limits and further reading

- **Descent table capacity:** `rGUIFont`'s 4-bit `descentIndex` holds at most `16` distinct descent values (`0..=15`); an import that requires a 17th distinct `yoffset`-derived descent is refused.
- **Page texture encoder limits:** Changing a `.gfd` PNG page whose underlying `.tex` uses `BC5_SNORM`, `BC7_UNORM` or `BC7_UNORM_SRGB` is refused because those formats have no PNG encoder; unedited pages in those formats still round-trip untouched.
- **Browser font cell and alpha rules:** In `.bft` imports, glyphs must remain at their Shift-JIS slot's fixed cell coordinates (`x`, `y`, `page`), and every pixel's alpha must be a 4-bit coverage multiple of `17` (`0`, `17`, `34`, …, `255`).
- **Further reading:** Follow [Export and import a font](../how-to/export-a-font.md) for a guided BMFont edit, [Commands](../reference/commands.md#2d-gui-and-audio) for CLI syntax, and [The window](../reference/window.md#the-panes) for **2D** pane controls.
