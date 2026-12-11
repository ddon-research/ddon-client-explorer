Slots: none.

# Brief: plan-GUI-2D-1: the 2D tab, textures and font pages (037 B2156)

Role: implementer, plan-GUI-2D-1. Backlog B2156 (037). Size M. Time box: 2 hours 30. At 2 hours 15, commit and end with a handoff.

IDA: none.

**Draft (GUI-PREP-1, 2026-12-04).** Before sending it, the coordinator checks every item name below against the merged cut and GUI-0's handoff.

## Why

- **The user, 2026-12-04:** the GUI renders files straight from `.arc` entries in memory, with nothing unpacked.
- **The plan:** GUI-PATHWAY-1's package 5 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-pathway-1/report.md`, "The two modes, mapped to entry points"):
  - textures through `ddon_client::texture`, decoded by the texture module that LIB-SPLIT-1 moves into ddon-export;
  - font pages through the font module that LIB-SPLIT-1 moves;
  - `.gui` screens only after B89.

**The count:** none of 037's counts move.

## Waits on

- **GUI-0**, merged: the shell, the tabs and the app state.
- **LIB-SPLIT-1**, through GUI-0: ddon-export's `texture` and `font` features. They must decode to RGBA in memory, each mip level, array layer and cube face separately, and not to PNG bytes alone (GUI-PREP-1 gaps.tsv, row 9).
- **`.gui` screens** wait for B89 GUI-RENDER-1, which is deferred. Until it lands, the 2D tab shows nothing for a `.gui` file beyond what the Text, Fields and Hex tabs already show.

## Crates

- **The crate row is unchanged from GUI-0's.** Turn on ddon-export's `texture` and `font` features in `ddon-gui`'s manifest. No new heavy dependency: egui's `TextureHandle` takes RGBA.
- **No new external row:** `image` and `image_dds` stay in ddon-export (`externals.tsv`).

## Do

1. **Textures** (`rTexture`, `.tex`):
   - The texture is decoded on the worker thread from the one entry already read, through ddon-export, then uploaded as an egui texture.
   - Selectors: mip level, array layer and cube face.
   - Channel toggles for R, G, B and A, and an alpha checkerboard.
   - Zoom by integer steps and fit, and pan.
   - A pixel readout under the cursor: position and RGBA.
   - The header's facts shown beside the image: format, size, levels, layers, type, and a cube map's SH factors.
   - A format the decoder refuses (the PS4 GRAYSCALE and NM2 cases, for example) shows the library's refusal by name.
   - A channel transform that ddon-export infers rather than cites is labelled as inferred. The texture module's `Fidelity::Inferred` wording is the model.
2. **Font pages** (rGUIFont):
   - Each page is shown as an image, through ddon-export's font feature.
   - The glyph rectangles from the font's own table are drawn over it, and hovering a glyph shows its code and metrics.
   - Coverage pages are shown as the font module exports them.
   - Each page's texture is found through `ResourceIndex` when the page is opened, not before.
3. **Memory:**
   - Uploaded textures are kept in a bounded cache, least recently used, with a byte budget.
   - Dropping a texture frees its GPU texture.
   - Opening another file never reads more than that file's entry and the pages it shows.
4. **Save:** a "Save as PNG" command goes through ddon-export's folder sink to a path chosen with rfd. It writes the bytes `texture --to png` writes.

## Tests

Use rstest tables in `crates/ddon-gui/tests/`, over TEST-KIT-1's synthetic client.

- **Decoding**, one row per class:
  - an uncompressed format and a BC format;
  - one level and many;
  - an array layer past the first;
  - a cube face;
  - a refused format.

  The decoded RGBA is checked by colour classes, such as "the top-left block is red", not by a stored image.
- **The selectors:** each one at its minimum and maximum, and one past the maximum, which is refused.
- **Font pages:** one page and many, and a glyph's rectangle under the cursor.
- **Lazy reads,** checked with the counting source:
  - Opening a texture reads its entry once.
  - Opening a font reads its entry, plus one entry per page as each page is shown.
- **kittest,** by accessible label: select a texture, change the level, toggle alpha, and read the pixel readout.
- **The real client:** one row over `DDON_CLIENT_DIR`, reporting `unavailable` without it, that decodes one named BC texture and one named font from their archives.

## Where you work

- An idle explorer lane the coordinator names, on a branch `gui-2d-1` from main after GUI-0's merge. Build on D, in the lane's own `target/`.
- The handoff and what it cites go under `specs/037-client-explorer/research/gui-2d-1/` on your agent worktree's branch.
- The explorer's AGENTS.md binds you.

## Gates

| Gate | Seconds |
|---|---|
| `cargo test --locked -p ddon-gui` (built) | under 10 |
| `cargo xtask conformance <the texture and font families>` (today `font_export` and the texture rows; a family over named files runs in under a second with a built binary, explorer AGENTS.md "Commands") | measure it |
| `cargo xtask check` | GUI-0's measured time |

Commits are signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`.

## Done

- The 2D tab shows textures and font pages from entries in memory, with the rows above.
- The tip holds main.
- The handoff is at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-2d-1/handoff.md`, with each gate's seconds and the decode time of the named BC texture.
