# GUI-RENDER-1 handoff (037 B89, part 1)

**Tip:** explorer branch `gui-render-1` at `98d820e` (`D:/ddon-client-explorer-wt/model-vertex-1`, from main 746da6b; every commit is signed `G`). The target was cleaned (`cargo clean`, 84.6 GiB).

## State: cut short at the coordinator's stop

- **Explorer `xtask check` passed** on `98d820e` (ledger row 015).
  - Rows 009–014 failed, each on a different commit, each fixed in the next commit:
    - 009: clippy `many_single_char_names` in `xtask/src/compare_png.rs:83`;
    - 010: `unwrap_in_result` in `crates/ddon-cli/tests/gui_render.rs:31`;
    - 011: rustdoc `private_intra_doc_links` in `crates/ddon-export/src/gui_raster.rs:7`;
    - 012: cargo-deny refused BSD-2-Clause (`arrayref` through tiny-skia) and rayon through image-compare;
    - 013: `llvm-cov export` failed with os error 206 (see below);
    - 014: ddon-cli coverage was 79.96% (now 80.4%).
- **Rows 005 and 007 (`gui-window-picture`)** failed with "Found two or more nodes matching `Frame`": the egui Slider gives a Slider node and a SpinButton node with the same label. The test now matches on the picture's summary. Row 008 passed: 29 of 29.
- **Coverage on Windows needs a short instrumented-build path.**
  - With `CARGO_TARGET_DIR=…/target/explorer/gui-render-1`, the export line is 33,524 characters for 198 objects. That is past Windows' 32,767-character limit, so the export fails with os error 206.
  - Row 015 ran with `CARGO_LLVM_COV_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/gr1`.
  - The train's target path may hit the same limit. This is filed as a proposal in `receipt.toml`.
- **Conformance:**
  - `gui_render` passed (225 s, ledger row 006).
  - `gui_deps` was **not rerun** after `gui.rs` was split into `ScreenArgs`, `Located` and `locate`. It is left for the train or the next agent: `cargo xtask conformance gui_deps`.

## What renders

- **`gui render <path> [--archive …] --sequence --frame --size --hide --background --out`** writes a PNG and `<out>.report.json`.
  - The library entry is `ddon_client::gui_scene::scene`, which turns a screen and a request into steps and a report.
  - `ddon_export::gui_raster::{rasterise, render}` (feature `gui`, tiny-skia 0.12) draws them.
- **The window's 2D tab** shows an `rGUI` at each frame of its DEFAULT sequence, with a Frame slider, through the same `gui_raster::render`.
- **Rules implemented, all from GUI-ELF-EVIDENCE-1:**
  - stable ascending Priority sort, depth first;
  - origin, rotation and scale, with the ReferencePosition, Rotation and Scale bits;
  - Alignment 1–9;
  - the ResolutionAdjust table and its FOLLOW entry;
  - ControlPoint;
  - per-corner vertex colours, applied in set order;
  - LINEAR, CONSTANT and TRIGGER keys;
  - stencil masks On, Reverse, OnAdd and ReverseAdd;
  - ChildAnimationRoot plays its extend data's sequence;
  - the texture rectangle's UVs;
  - BlendDesc read per mode from `DDOShaderPackage.mfx`.

## gauge_exp against the references

The region is 340×80 at (900, 620). The tool is `xtask compare-png --region`, image-compare 0.5.

| Frame | Region | Pixels differing | SSIM | RMS (of 255) |
|---|---|---|---|---|
| 0 | whole | 4072 | 0.9219 | 30.081 |
| 60 | whole | 3926 | 0.9237 | 29.837 |
| 99 | whole | 4072 | 0.9250 | 29.672 |
| 0 | bar (30,35,270,15) | 2616 | 0.4121 | 26.415 |
| 60 | bar | 2470 | 0.7768 | 24.483 |
| 99 | bar | 2616 | 0.8832 | 23.094 |
| all | text (0,52,340,28) | 1232 | 0.8453 | 42.324 |

Each differing region, explained:
1. **The text in rows 48–59** (level, XP) is missing because `cGUIObjMessage` is not drawn. It is listed as unread, 3 objects, and left for GUI-RENDER-2.
2. **`base_color` rows 41–44:** we interpolate mColor from VertexColorUp to Down, as the ELF's per-corner colours do. The trial drew Up flat.
3. **The `f_exp` gradient differs by 1–4 levels:** the Size height is interpolated (4.39 at frame 60), where the trial used an integer height.
4. **Alpha below 255 on semi-transparent texels:** BSBlendAlpha's alpha equation is the colour's, per its desc.
5. **Positions match the trial exactly:**
   - `base_color` at (940, 660);
   - the bars at x 935, 943 and 1181;
   - `f_exp`'s right edge at 843.27.

## Conformance numbers

- **Drawn at frame 60:** 6 (bak_exp/base_color, bar_l, bar_c, bar_r, mask, mask/f_exp). Skipped: 12.
- **Unread:**
  - "SamplerState (drawn nearest)": 4;
  - "object cGUIObjMessage": 3.
- **The fill's right edge on row 663:**
  - frame 0: none;
  - frame 60: 1086;
  - frame 99: 1182.

## Blend view verdict

**Read.** All 20 named modes read field by field as `ObjectBody::Blend`; the test table checks each mode on two pixels. Mode 19 has no matching state name: it is drawn as BSBlendAlpha and reported as substituted. No factor comes from a name.

## Unread features (listed in each report)

- text objects (`cGUIObjMessage`);
- TextureSet and other unhandled object or instance classes;
- HERMITE, EASE* and HERMITE2 curves, drawn linear;
- OFFSET keys, held;
- SamplerState, drawn nearest;
- constant blend factor;
- Reverse and Tiling;
- included screens;
- alpha masks (types 3 and 6);
- the alpha-test threshold (> 0) is `inferred`;
- loose `.gui` input is not supported (archive entries only).

## Left (GUI-RENDER-2)

- text;
- TextureSet;
- curves;
- alpha masks;
- included screens;
- the `gui_deps` conformance rerun;
- the coverage path length (proposal).
