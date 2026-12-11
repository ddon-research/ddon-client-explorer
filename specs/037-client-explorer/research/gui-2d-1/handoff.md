# GUI-2D-1 handoff (037 B2156, plan-GUI-2D-1)

Explorer branch `gui-2d-1` in `D:/ddon-client-explorer-wt/model-vertex-1`, from main bcdf270: one commit, 86ac62e. Nothing pushed. Moves none of 037's counts. On the client, a texture and a font page both draw in the 2D tab (the conformance row below).

## The 2D tab

**Classes shown:**
- **rTexture:** every format `ddon_export::texture::Pixels` decodes, through `Pixels::images(level)`, a level at a time on a worker. Pickers for the mip level and for the array layer or cube face (`+X`, `-X`, `+Y`, `-Y`, `+Z`, `-Z`). The summary line gives the format, size, levels and layers or faces.
- **rGUIFont:** its pages through `ddon_export::font::pages`, with each glyph's box drawn over its page (toggle **Glyph boxes**). Each page is found by the path the font names (`Font::page_paths`), via `ArchiveIndex::resolve` with the font's own archive first, and read once.

The tab is offered for every record. Any other class gets the line `No 2D view of <class>: it shows rTexture and rGUIFont`. `.gui` screens are left for B89 GUI-RENDER-1.

**Viewing:**
- The wheel zooms (1/16 to 64) and a drag pans; **Fit** and **1:1** set the zoom.
- Filtering is **Nearest** or **Linear**, with an alpha checkerboard under the image.
- The **R**, **G**, **B** and **A** toggles take a channel out: a colour channel goes to 0, and alpha shows as opaque.
- The image is uploaded as an egui texture once. It is uploaded again only when the level, layer, channels or filtering change; zoom and pan redraw the same texture. `Explorer::uploads()` counts the uploads.
- The canvas is named `Image` (Role::Image), so every input widget of the tab has a name.

**Formats and files refused, each shown as `Refused: <reason>` in the tab, never as a blank image:**
- **A format code the library has no row for** (`MtFormat::of_header`, e.g. 99): the library's `ConvertError` text.
- **A subresource whose size does not match its format** (`ConvertError::Size`), and **a texture with a zero dimension** (`ConvertError::Empty`): the library's text.
- **A texture version with no layout** (`Texture::Unknown`, e.g. 0x20ee): `version 0x20ee has no layout here and is kept as bytes`. An unknown rGUIFont version gets the same line.
- **A font page the client does not hold:** `the page <path> is not in the client`.
- **A font that names no page** (a dynamic font, or `mTextureNum` 0): `the font names no texture page: a dynamic font lays its characters out at run time`.
- **A font page that does not decode, or a page count off the font's:** `FontError`'s text.
- **rBrowserFont (`.bft`) is not shown.** Its pages come through `font::browser`'s export, which takes the font's numbered files together. It is left for a later package with the other viewers.

## Code

| File | What |
|---|---|
| `src/picture.rs` (new, lib) | `Picture` (Texture(`Layered` with a level decoder) / Font(pages)), `Rgba`, `GlyphBox`, `Page`, `View` (level, layer, zoom, pan, filtering, channels, glyph boxes; `zoom_by`, `fit`), `Channels::apply`, `Filtering`, `of(selected, records)` |
| `src/view2d.rs` (new) | The tab drawn: pickers and toggles, the canvas with the checkerboard and glyph boxes, `Upload` (the texture cached by what it shows) |
| `src/state.rs` | `picture`, `images`, `view`; `want_picture` (read and decode level 0 on a worker), `show_level`; `Message::Picture`, `Message::Level` |
| `src/ui.rs` | `Pane::Picture` (`2D`) after Text; `Explorer::uploads()` |
| `Cargo.toml` (ddon-gui) | ddon-export's `font` feature (which brings `texture`) |
| `README.md` (ddon-gui) | the 2D tab |

No library crate changed. The decoding is ddon-export's (`Pixels`, `font::pages`), which the CLI uses too.

## Tests

`crates/ddon-gui/tests/window/picture.rs`, 26 rows, on a synthetic client (`pic/a.arc`: a 2x2 R8G8B8A8, an 8x4 BC1 two-level chain, a 4x4 BC1 cube, format 99, version 0x20ee, a YCCA font page with its font, a material; `pic/b.arc`: a font whose page no archive holds, and a font with no page):
- **State rows:**
  - the 2x2 RGBA's exact pixels;
  - the mip chain's two levels, their sizes and colours, with no level past the chain;
  - the cube's six faces and their names;
  - the font page with its two glyph boxes;
  - 4 refusal cases (format, kept version, absent page, no page);
  - a class with no picture.
- **Pure rows:**
  - `Channels::apply`, 5 cases on the 2x2;
  - `View::zoom_by` within bounds, 3 cases;
  - `View::fit`, 3 cases.
- **kittest rows:**
  - the tab uploads once, and again only on R and Linear (not on Fit or 1:1), and every input widget has a name;
  - 4 cases of what the tab shows: a cube's Layer picker, a font's Glyph boxes, a refusal's text, a class with no image;
  - the Level picker driven, with the upload that follows.

## Gates

| Gate | Result |
|---|---|
| `cargo test --locked -p ddon-gui` | 88 window rows pass (62 before), 0.6 s warm alone (2.3 s with the lane busy) |
| `cargo xtask conformance window` (`DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`, cold debug build) | exit 0 in 328 s; the window row 63.4 s. 2D: `ui/00_common/Item/icon_aa200000_0_ID.tex` BC3_UNORM_SRGB 64×64 in 1 ms; `ui/00_font/button_hud_win.gfd`, 1 page, 25 glyphs, 128×64, in 12 ms |
| `cargo xtask check` (on 86ac62e) | exit 0 in 1,469 s: lint 258, doc 848, deny 3, coverage 358; ddon-gui 83.0%, workspace 87.8% |
| `git merge-tree --write-tree main HEAD` | clean (main bcdf270 has not moved) |

The lane is cleaned (`cargo clean`, 62.2 GiB).
