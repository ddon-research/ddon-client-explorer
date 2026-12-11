
I captured all eight shots, one or more per tab, from the real PC 2.3 client in a release build of explorer main 746da6b. Each is under 250 KB.
- **How:** a scratch copy of the workspace swaps in its own `main.rs` (`scripts/showcase_main.rs`). It follows a plan file: filter the tree, select the record, bring the tab to the front, wait, then save the frame with egui's own screenshot command. The PNGs hold the window's client area only.
- **Not shown (the code has no feature for these):** a `.gui` screen drawn in 2D, because the 2D tab draws only rTexture and rGUIFont and screens are left to B89. The gauge_exp `--loaded ui/gui_cmn.arc` canary, because the window takes no arguments.
- **One thing I did not check:** the title logo (BCX_YCCA_SRGB) is drawn pink and magenta. It may be the texture's real colour or a gap in the YCCA conversion.
- **Cleanup:** every window exited on its own (exit 0) and none is left running. The showcase dir was 1.1 GiB in all: target 1.1 GiB (`cargo clean`: 2,835 files, 1.0 GiB), the copy 13 MiB, the index cache 26 MiB, the record list 25 MiB. The whole dir is deleted.

## Method
- **Build:** I copied `D:/ddon-client-explorer` without `.git` and `target` to `C:/ddon-dwarf-reconstructor-rust/target/explorer/showcase/ws`. The build was `cargo build --release -p ddon-gui --bin ddon-client-explorer-gui` with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/showcase/target` and `CARGO_BUILD_JOBS=8`. Nothing in the explorer repository changed.
- **Changes to the copy** (`scripts/patch_copy.py`):
  - an `Explorer::show_pane(title)` method;
  - `image.workspace = true` on ddon-gui;
  - a 1500×900 window;
  - `main.rs` replaced by `scripts/showcase_main.rs`. It uses wgpu on DX12, the audio device and the `DDON_CLIENT_DIR` start as before, and saves the PNGs with image's best compression, scaled or cropped to fit 250 KB.
- **Run** (`scripts/run.sh`):
  - `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`, read-only. `LOCALAPPDATA` points to the showcase dir, so the 27.7 MB index cache never reached the user's app data.
  - The first pass listed 336,835 tree records. The status bar showed 319,556 records in 16,923 archives.
  - The final run: `scripts/plan.tsv` gave 8 of 8 saved, exit 0 (`scripts/run.log`). Then `scripts/plan-font.tsv` re-shot 06 cropped (`scripts/run-font.log`).
- **A failed first attempt:** I pointed `DDON_CLIENT_DIR` at `D:/DDON_02030004`, the client never opened, and the run sat at the driver's 600 s timeout. The fix was the `nativePC/rom` path.

## Shots
All under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-showcase-1/`:
- `01-2d-texture-title.png` (199,276 B): **2D**, `ui/05_title/title0_HQ_ID.tex` (l_uGUITitle.arc). The BCX_YCCA_SRGB 1024×256 title logo on the alpha checkerboard, the tree filtered to `ui/05_title/*` with the record selected, and the channel, filtering and zoom controls.
- `02-3d-model-pl000000_00.png` (214,765 B): **3D**, `obj/pl/pl000000/model/pl000000_00.mod`. The textured player body in T-pose: 19 primitives, 5,613 triangles, 18 materials, 7 images, with Frame all, Wireframe and Normal shading.
- `03-sound-bank-em_shl_mgc.png` (226,495 B): **Sound**, `sound/se/shl/em_share/magic/em_shl_mgc.sbkr`. 3 MS_ADPCM waves (4.70, 1.61 and 2.94 s), the first one's waveform, and Play, Pause and Stop.
- `04-dependencies-title_00.png` (206,939 B): **Dependencies**, `ui/05_title/title_00.gui`. 11 resolved and 0 missing: 8 GuiTexture rows and 2 GuiFont rows, each `[Resolved]`.
- `05-fields-title_00.png` (183,775 B): **Fields**, title_00.gui. rGUI's PC header field table (record, field, kind, offset, width).
- `06-2d-gui-font.png` (217,639 B, cropped to the 2D pane's top): **2D**, `ui/00_font/ddo_font_jpn_win.gfd`. 9 pages and 7,326 glyphs; page 0 with its glyph boxes in magenta.
- `07-text-gauge_exp.png` (174,313 B): **Text**, `ui/01_hud/gauge_exp.gui`. The rGUI V21f13 JSON text (view_size 1280×720, the start of the animations section).
- `08-hex-pl000000_00.png` (196,463 B, cropped): **Hex**, pl000000_00.mod. 145,800 stored and 284,796 decoded bytes in Human.arc, page 1 of 70.

01 is scaled to 72% to fit 250 KB. 02 to 05 and 07 are at full 1499×900.

## Files
- `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-showcase-1/shots.md`
- In `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-showcase-1/scripts/`: `showcase_main.rs`, `patch_copy.py`, `run.sh`, `plan.tsv`, `plan-font.tsv`, `run.log`, `run-font.log`

I changed no git state; the coordinator commits.
