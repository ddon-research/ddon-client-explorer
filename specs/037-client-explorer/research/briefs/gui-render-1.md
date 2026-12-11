Slots: none.

# Brief: plan-GUI-RENDER-1: a `.gui` drawn to a PNG at a sequence and frame, by the ELF's rules (037 B89, part 1 of 2)

Role: implementer, plan-GUI-RENDER-1. Time box: 3.5 hours. At 3.25 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

Usage: the user (2026-12-02) asked for a GUI element and a whole window reconstructed. B89 is split in two by size: this package draws the tree, the textures, polygons, vertex colours, masks and blends, and takes gauge_exp as its canary; GUI-RENDER-2 (the second section below) adds text, TextureSet quads, curves, alpha masks and the title window. The rules are GUI-ELF-EVIDENCE-1's "Corrected rules" (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-elf-evidence-1/report.md`); the trial renderer `research/scripts/gui-export-research-1/render.py` is a reference only, never ported line by line, and its two wrong guesses (instances higher-behind, origin at the centre) are not copied.

## Order

After GUI-READ-1 (B87, the records and resolved init params), GUI-RESOLVE-1 (B88, `gui_tree`: each texture's bytes) and TEXTURE-1's PNG conversion (on main: `texture --to png`). Before GUI-EXPORT-1's preview and GUI-RENDER-2. Fonts (B86) are not needed here.

## Where you work

A new explorer worktree from main: `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/gui-render-1 -b gui-render-1 main`. `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/gui-render-1`; scratch under `C:/ddon-dwarf-reconstructor-rust/target/scratch/gui-render-1/`. The explorer's `AGENTS.md` is binding; gate `cargo xtask check` and release conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`. Never push; never write into the client folders.

## The rule

1. **Order:** each sibling list (instances and objects alike) sorted by `Priority` ascending, stable (the file's order among equals); depth-first, a parent before its children; later in front (`cGUIInstance::msgDraw`, `cGUIObjRoot::msgPlay`/`msgDraw`).
2. **Coordinates:** top-left origin, y down; the view rectangle (0, 0, `viewSize`) or `--size`; an instance with ReferencePosition and `Alignment` a ≠ 0 takes the a-point of the rectangle (the 3x3 table, §4); ReferenceRotation and ReferenceScale as §4; `ResolutionAdjust` the 11-entry scale table with FOLLOW inheriting the parent's mode. At `--size` = `viewSize` every factor is 1; a case row checks another size.
3. **State:** the init params, then the sequence's, then each param at `--frame`: LINEAR interpolated, CONSTANT and TRIGGER held; HERMITE and the ease modes are **listed as unread** in the report and drawn at their linear value (GUI-RENDER-2 decodes them).
4. **Masks:** types 1/4 draw children inside the mask polygon's alpha-tested pixels, 2/5 outside; nested 1/2 intersect, nested 4/5 add to the enclosing mask; at top level 4 is 1 and 5 is 2; the mask polygon is invisible. Types 3/6 (alpha-map masks) are listed as unread here.
5. **Blend:** `BlendState` (the word's high nibble; mask the low) names a state object (§3's table). Its factors are read, not inferred from the name: step 1 below. A mode whose state object is not read, or mode 19, is drawn as BSBlendAlpha and listed in the report.

## Do

1. **The blend states (evidence first):** `DDOShaderPackage.mfx` holds one `OT_BLEND` object each named `BSDefault`, `BSBlendAlpha`, `BSAdd`, `BSAddAlpha`, `BSAddColor`, `BSMul`, `BSRevSubColor` and `BSGUIColorBlendAlphaAdd` (measured: `rg -a -o` over `D:/DDON_02030004/nativePC/usershader/DDOShaderPackage.mfx`, one each). `ddon_client::shader` keeps a state object as bytes; add a typed view over an `OT_BLEND` object's bytes as `nDraw::BLEND_DESC` (`XFramework/nDrawBlendState.h`: `atc_enable:1 blend_enable:8 blend_src:8 blend_dest:8 blend_op:7`, `blend_asrc:8 blend_adest:8 blend_aop:7`, `wmask[8]`) with the `nDraw` blend and op enums from the headers. First check that the object's bytes after `nDraw::OBJECT` are that record (size and the BSBlendAlpha factors); if they are not, stop the view, draw modes 1 and 5 only and say so in the handoff.
2. **The scene** (`crates/ddon-client/src/gui/scene.rs`, pure): from GUI-READ-1's model and a state (sequence, frame), the ordered draw list: each item its world matrix, quad or polygon vertices with colours, texture id and rectangle (`r < l` mirrors), blend, mask operations; plus the report (drawn, skipped with its reason, unread features).
3. **The rasteriser** (`crates/ddon-cli/src/gui/render.rs`): `tiny-skia` 0.12.0 (BSD-3-Clause; crates.io 2026-12-02) for the textured and coloured triangles, its clip `Mask` for the stencil masks, its blend modes for the read `BLEND_DESC` pairs, or a pixel loop where a factor pair has no tiny-skia mode (name it). Textures through `texture --to png`'s conversion, from GUI-RESOLVE-1's bytes.
4. **`gui render <.gui | archive entry> --sequence <name> --frame <n> [--size WxH] [--hide <instance>]… [--loaded <arc>]… --out <.png>`**, with `<out>.report.json` beside it. `--hide` sets an instance invisible as a run-time state, recorded in the report as given by the caller.
5. **Tests** (rstest, synthetic GUIs through the public entry): sibling order (ascending, equal keeps the file's order, nested lists); each `Alignment` 0-9; each `ResolutionAdjust` 0-10 at a non-reference size; ReferencePosition off; each mask type 1, 2, 4, 5 at top level and nested; 3 and 6 reported unread; each key mode at frame 0, mid, last; a mirrored rectangle; each read blend mode on two known pixels; an unknown blend mode and mode 19 reported.

## Canary and picture check

- `ui/uGUIGaugeExp/ui/01_hud/gauge_exp.gui`, animation `msg_fix_gauge`, sequence `DEFAULT`, frames 0, 60 and 99, `--loaded ui/gui_cmn.arc`, at 1280x720.
- Reference renders (GUI-EXPORT-RESEARCH-1, the reading the ELF confirmed: both kinds higher in front): `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/gui-export/render/gauge_exp_f{0,60,99}_mask_fronthigh.png`. The comparison is an explorer xtask (`cargo xtask compare-png <a> <b> [--region]`, `image-compare` 0.5.0, MIT), dev tooling out of the product crates; the receipt gives RMS and SSIM per frame and explains each differing region (the trial anchored at the centre and clipped by rectangle).
- In conformance (named file): the report's drawn list per frame, and the fill's right edge at frames 0, 60, 99 read from the PNG (x of the last filled column within the mask's 242-pixel span), as numbers, never a committed picture.

## Files

New `crates/ddon-client/src/gui/scene.rs`, a `BLEND_DESC` view in `crates/ddon-client/src/shader/` (its own file), new `crates/ddon-cli/src/gui/render.rs`, the `render` subcommand line, new `crates/ddon-cli/tests/gui_render.rs`, new `crates/ddon-cli/tests/conformance/gui_render.rs` and its `families!` line, the xtask `compare-png`, the README's row. tiny-skia and image-compare in `Cargo.toml` with a comment (version, licence, why).

## Never

No change outside your worktree; no push; no write into `D:/DDON_02030004` or `D:/ddon-data-s2`. No blend factor from a state object's name; no per-kind priority reversal; no committed game picture. No Python; no `unwrap`; no `#[cfg(test)]` in `src/`. No model call.

## Done

- gauge_exp at frames 0, 60, 99: the receipt's comparison against the three references with each differing region explained, and the conformance numbers; every unread feature (TextureSet, text, curves, alpha masks, unread blends) listed in the report.
- The blend view's verdict (read, or why not).
- `cargo xtask check` green, conformance green, a handoff with the tip.

---

# The second package (split): plan-GUI-RENDER-2: text, TextureSet, curves, alpha masks and a whole window (037 B89, part 2 of 2)

Role: implementer. Time box: 3.5 hours. **Order:** after GUI-RENDER-1 and FONT-READ-1 (B86). Same worktree rules (`gui-render-2`).

Do:
1. **Text:** glyphs from rGUIFont pages (coverage from the YCCA page's luma, research §3a), `FontSize`, text `Layout` = H | V<<4, `LetterSpace`, `LineSpace`; the string from `--text <object>=<string>` or a GMD message id (rGUIMessage is read on main) — cGUIObjMessage's text is set by code (research §1), so a string the caller gives is recorded as given. Font filters (`FontFilter0` border and shadow) where `rGUI`'s font filter record defines them; otherwise listed unread.
2. **TextureSet:** the quads in the extend data of cGUIObjTextureSet (948 objects), from `cGUIObjTextureSet`'s load and draw in the reconstruction sources; ChildAnimationRoot's extend word (seen once: 4, the `bak` animation) only with a source.
3. **Curves:** HERMITE and the ease modes from their extend data and the key evaluation code.
4. **Alpha masks 3/6:** the children modulated by the mask's alpha map (the modulation from `applyAlphaMask`'s state, or listed as inferred).

Canary and picture check: `launcher/ui/l_uGUITitle/ui/05_title/title_00.gui` (in `launcher/ui/l_uGUITitle.arc`; not the game's `ui/uGUITitle/...` file, which differs) at 1280x720, sequence `DEFAULT`, with `--hide bg00 --hide bg01` (by the ELF's order their black 5000x5000 polygons cover the screen; the launcher hides them at run time, unproven: GUI-ELF-EVIDENCE-1 §1), the copyright text given by `--text`. Reference: `target/explorer-samples/gui-export/render/title_00_split.png` (drawn with the refuted instance order and the bg hidden by it), compared with `cargo xtask compare-png`, each differing region explained; gauge_exp at frame 60 with its five message objects given as the research's placeholders ("Lv.42", "12345", "XP") against `gauge_exp_f60_split_zoom.png`.

Done: both pictures compared and explained in the receipt; the report lists every feature still unread; check and conformance green.

## Update (the coordinator, 2026-12-05): today's layout

- **Where you work:** the D: lane worktree `D:/ddon-client-explorer-wt/model-vertex-1` (clean, at main 746da6b): `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -C gui-render-1 main`, with `CARGO_TARGET_DIR` as above (on C:). Do not add a new worktree on D: (it is nearly full). Run `cargo clean` with that target at the end.
- **GUI-RESOLVE-1 (746da6b) did not add `gui_tree`:** take a screen's textures through `ddon_client::resolve::Resolver::tree` with `own`, `loaded` and `language` (its handoff, `specs/037-client-explorer/research/gui-resolve-1/handoff.md`). gauge_exp with `--loaded ui/gui_cmn.arc` resolves 20 of 20.
- **The window:** GUI-2D-1 (bf69b0b) gave the 2D tab rTexture and rGUIFont and the line `No 2D view of <class>` for the rest. Besides the PNG, show a `.gui` screen in the 2D tab at a sequence and frame (a slider), through the same library entry, so the window draws what `gui render` writes. The user has seen the window's screenshots (GUI-SHOWCASE-1, `research/gui-showcase-1/shots.md`) and asked for the GUI.
- **Branch for your receipt:** `037-gui-render-1` from develop in your own worktree; handoff under `specs/037-client-explorer/research/gui-render-1/`.
