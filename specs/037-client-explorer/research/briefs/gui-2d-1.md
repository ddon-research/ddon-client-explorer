Slots: none.

# Brief: plan-GUI-2D-1: the resource mode's 2D tab: textures and font pages (037 B2156)

Role: implementer, plan-GUI-2D-1. Backlog B2156 (037). Size M. Time box: 2 hours 30. At 2 hours 15, commit and end with a handoff (`cut short: …`).

IDA: none.

## Why

The GUI pathway (`specs/037-client-explorer/research/gui-pathway-1/report.md`, "Packages, in order") puts GUI-2D-1 fifth, after GUI-0. GUI-0 (explorer 86d4a7b) and GUI-0b (bcdf270) have merged. A selected texture or font now shows only its Text, Fields, Hex and Dependencies tabs. This package adds a 2D tab that shows the image: the texture's mips and faces, and the font's pages with their glyph boxes. `.gui` screens wait for B89 GUI-RENDER-1 and are not part of this package.

**The count:** none. It is shown when a texture and a font page draw in the window from the client.

## Do

1. **A 2D tab**, offered for the classes the library decodes to an image: rTexture (every format the export decodes, with mip and face pickers), and the font's pages with an overlay of the glyph boxes. Decode through the library's ports (`ddon-export` or `ddon-client`, whichever already decodes them for the CLI), never through `ddon-cli`.
2. **Upload once per selection** as an egui texture. Zoom and pan, nearest or linear filtering, an alpha checkerboard, and channel toggles (R, G, B, A).
3. **A format the library refuses** shows the refusal's reason in the tab, never a blank image.
4. **Tests:** state rows over synthetic decoded images (a 2x2 RGBA, a mip chain, a cube's faces, a font page with two glyphs), and kittest rows driving the tab by its accessible label. A conformance row in the `window` family opens one named texture and one font from the client.

## Rules

- **The explorer lane:** `D:/ddon-client-explorer-wt/model-vertex-1`. Run `git switch -C gui-2d-1 main` there (main is bcdf270). Push nothing.
- **Files:** `crates/ddon-gui/**`, plus a port in the library crate that already decodes the image if the GUI needs one. Name each such hook in the receipt.
- Follow the explorer's `AGENTS.md`. Commit no game bytes. Never write to the client folder.
- **Memory:** `CARGO_BUILD_JOBS=12`. Run `cargo clean` in the lane at the end.

## Gates

| Gate | Seconds |
|---|---|
| `cargo test -p ddon-gui` | under 5 warm |
| `cargo xtask conformance window` on the client | about 260 cold |
| `cargo xtask check` in the lane | about 700 to 1,600 |

## Done

- **The handoff and receipt** go under `specs/037-client-explorer/research/gui-2d-1/`, committed on your reconstructor worktree's branch. They give:
  - the classes the tab shows;
  - the formats refused, with their reasons;
  - the tests;
  - `done = "B2156"` when textures and fonts show, with `.gui` screens named as left for B89.
