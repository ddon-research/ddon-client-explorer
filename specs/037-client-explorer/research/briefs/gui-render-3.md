Slots: none.

# Brief: plan-GUI-RENDER-3: a `.gui` screen's colour adjusts, the message layout's scale, and GMD message ids (037 B1997)

Role: implementer, plan-GUI-RENDER-3. Backlog B1997 (037). Time box: 2.5 hours. At 2.25 hours, commit and end with a handoff and receipt.

IDA: none.

## Why

GUI-RENDER-2 (explorer main a28898e) draws text, texture sets, key curves and alpha masks. title_00 scores SSIM 0.9333 and gauge_exp 0.9583. Read its handoff whole: `specs/037-client-explorer/research/gui-render-2/handoff.md`. Its "Left" list is this package, in this order:

1. **`cGUIObjColorAdjust`** (8 objects on title_00, now listed unread): the largest region left. `dragon00` and `deco02` show their textures' dark backgrounds as grey boxes. Read its properties and draw from the ELF (its `setExtendData`/`draw`, or how `nGUI` applies it to its children). Never guess it from the picture.
2. **The copyright line's scale:** we draw it 409 px wide, the reference 582 px, though both follow FontSize 22 / `ddo_font_vivi` fontSize 34. Take the message draw's layout from the ELF to settle the 1.42×.
3. **GMD message ids as a text's string:** when a `cGUIObjMessage` names a message id, read the string from the screen's GMD, as the explorer already reads GMD files. `--text` still overrides.

Font filters stay unread. They need the filter classes' layouts, which the reconstruction's sources lack.

## Today's layout

- **Where you work:** the D: lane worktree `D:/ddon-client-explorer-wt/model-vertex-1`, with `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -C gui-render-3 main` (main is a28898e or later).
  - Set `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/gui-render-3` and `CARGO_LLVM_COV_TARGET_DIR=C:/t/gr3`.
  - At the end, run `cargo clean` with both set.
- **Your receipt:** on branch `037-gui-render-3` from develop in your own worktree, with the handoff under `specs/037-client-explorer/research/gui-render-3/`.
- **Gates:** focused explorer tests, the lane's `cargo xtask check`, and release conformance (`gui_render`, `gui_deps`) on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (read-only). Don't rerun a gate on an unchanged tree.
- **Memory:** `CARGO_BUILD_JOBS=8`. Seven other agents are building.
- **Never:** write into the client folders; commit a game picture; push.

## Done

- **The receipt and handoff** give:
  - title_00's and gauge_exp's SSIM, before and after;
  - each item's rule and its ELF source (function and address), with an inferred rule marked as inferred;
  - what is still unread.
- Set `done = "B1997"` only if items 1 to 3 are drawn; otherwise `done = ""`.
