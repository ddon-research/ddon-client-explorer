Slots: none.

# Brief: plan-GUI-RENDER-2: a `.gui` screen's text, TextureSet, curves and alpha masks, and the title window (037 B1997)

Role: implementer, plan-GUI-RENDER-2. Backlog B1997 (037). Time box: 3.5 hours. At 3.25 hours, commit and end with a handoff and receipt.

IDA: none.

## What to do

The package is the second section of `specs/037-client-explorer/research/briefs/gui-render-1.md`, "The second package (split): plan-GUI-RENDER-2". Read that section whole: text, TextureSet, curves, alpha masks 3/6, the title_00 canary and its picture check. The rules come from GUI-ELF-EVIDENCE-1's "Corrected rules".

## Today's layout (the coordinator, 2026-12-05)

- **Base:** GUI-RENDER-1 is merged (explorer main 77c9c08; its handoff `specs/037-client-explorer/research/gui-render-1/handoff.md`, read it whole). `gui_raster::render` draws the tree, textures, polygons, vertex colours, masks and the nDraw blend states, as a PNG plus `<out>.report.json` and in the window's 2D tab with a frame slider. gauge_exp scores SSIM 0.92; the main difference is the text, not drawn yet. Extend the same library entry so that the window and `gui render` stay one path.
- **Where you work:** the D: lane worktree `D:/ddon-client-explorer-wt/model-vertex-1`, with `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -C gui-render-2 main` and `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/gui-render-2`. Coverage's `llvm-cov export` overran Windows' 32,767-character command line on a long target path (os error 206): set `CARGO_LLVM_COV_TARGET_DIR` to a short path such as `C:/t/gr2`. Run `cargo clean` with both at the end.
- **Text glyphs:** the font pages are BCX_YCCA_SRGB. 037 B2274 notes that the 2D tab draws that format pink, so its YCCA conversion may be wrong. Take glyph coverage from the luma channel as the research says, and record whether the colour issue touches it.
- **Your receipt:** on branch `037-gui-render-2` from develop in your own worktree, with the handoff under `specs/037-client-explorer/research/gui-render-2/`.
- **Gates:** focused explorer tests, the lane's `cargo xtask check`, and release conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (read-only). Don't rerun a gate on an unchanged tree.
- **Never:** write into the client folders; commit a game picture; push.
