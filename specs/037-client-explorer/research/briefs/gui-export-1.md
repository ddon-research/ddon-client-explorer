Slots: none.

# Brief: plan-GUI-EXPORT-1: `gui export` and `gui import`, an editable screen and back (037 B66)

Role: implementer, plan-GUI-EXPORT-1. Time box: 3.5 hours. At 3.25 hours, commit and end with a handoff.

IDA: none.

Usage: the user (2026-12-02) asked for a GUI element and a whole window reconstructed, exported and imported back. GUI-EXPORT-RESEARCH-1 §3 and §4 package 6 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-export-research-1/report.md`) set the rules; `gui.py` is a reference only.

## Premise check (2026-12-02)

GUI-READ-1 registers rGUI as a class, so the explorer's generic `export`/`import` already carry every `.gui` through its raw document byte for byte (its Done: 484 of 484 and the whole-folder check). That document keeps the pools as byte blocks, so a value is not editable in it. This package adds what the raw document lacks: the **editable** document (each param's value inline, typed, resolved names and paths), its compile back to the raw model, and the views (sprites, preview).

## Order

After GUI-READ-1 (B87) and GUI-RESOLVE-1 (B88, for the atlases the sprites are cut from); its `--preview` after GUI-RENDER-1 (B89 part 1): if GUI-RENDER-1 has not merged, ship without `--preview` and name it in the handoff. Count-changing edits are GUI-EXPORT-2 (below).

## Where you work

A new explorer worktree from main: `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/gui-export-1 -b gui-export-1 main`. `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/gui-export-1`; scratch under `C:/ddon-dwarf-reconstructor-rust/target/scratch/gui-export-1/`. The explorer's `AGENTS.md` is binding; gate `cargo xtask check` and release conformance. Never push; never write into the client folders.

## The rule

- Unchanged: `gui import` of an unedited document gives the original bytes (the pools as they were, in their order).
- A value edit gives the param **its own** pool entry, appended (pool entries are shared: several init params point at one 0.0 or 1.0), never a write over the shared entry; the pool grows, so the sections after it move to their next multiple of 16, the header slots and `HEADER::size` follow, the gaps stay zero (research §3).
- A string edit appends to the string pool; the old string stays.
- A count change (an object, key, sequence or record added or removed) is refused by name in this package: it needs the contiguous runs (`initParamIndex`, `objSequenceIndex`, `paramIndex`, `frameOffset`) and `loadEnd`'s `Need` counters rebuilt (GUI-EXPORT-2).

## Do

1. **The editable document** (`crates/ddon-cli/src/gui/document.rs`, JSON and YAML through the explorer's document code): animations with their objects as trees (through `child`/`next`), each object's init params by property name with typed values (`INIT_BOOL`/`INIT_INT` inline, pool values read), each param reference kept (`pool`, `offset`) so the compile can tell an unchanged value; sequences with their keys; instances as a tree; resource records with paths and, from GUI-RESOLVE-1, where each resolved; `ControlPoint` and text `Layout` as their H/V names.
2. **The compile** (`gui import <doc> --out <.gui>`): diff each value against its pool entry; unchanged → the raw model untouched; changed → the rule above; the result through GUI-READ-1's writer, then re-read.
3. **Views** (`gui export <.gui | entry> --out <dir> [--sprites] [--preview --sequence S --frame N]`): sprites cut from the atlases as PNG for viewing only (named `<texture>_<object>.png`, a sidecar note that import ignores them); the preview through GUI-RENDER-1.
4. **Tests** (rstest tables over synthetic GUIs): unchanged round trip per record kind; a value edit per param type (float, colour, int inline, bool inline, string); an edit to a value shared by two params (the other keeps its value); an edit that grows a pool past a 16-byte boundary (the later sections move, zero gaps); each count-changing edit refused by name; a document of an unknown version refused.

## Canary

- 484 of 484 PC `.gui` through the editable document and back byte-identical (conformance).
- The edit fixture on `ui/uGUIGaugeExp/ui/01_hud/gauge_exp.gui`: move `PL_gauge00`'s object `f_exp` (PosX +10) and recolour `base_color` (VertexColor); the written file re-reads, its two values changed and every other value equal (a value-by-value diff in the test); with GUI-RENDER-1 merged, the preview of the edited file at frame 60 shows the moved fill (the receipt's picture check against `target/explorer-samples/gui-export/render/gauge_exp_f60_mask_fronthigh.png` names the one region that moved).
- title_00 (`launcher/ui/l_uGUITitle/ui/05_title/title_00.gui`) exported with `--sprites`: the 8 atlases' cut sprites listed.

## Files

New `crates/ddon-cli/src/gui/document.rs`, `crates/ddon-cli/src/gui/compile.rs`, the `export`/`import` subcommand lines, new `crates/ddon-cli/tests/gui_export.rs`, `crates/ddon-cli/tests/conformance/gui_export.rs` and its `families!` line, the README's rows. Any writer change GUI-READ-1's model needs (a pool append) in `crates/ddon-client/src/gui/` with its own case rows.

## Never

No change outside your worktree; no push; no write into the client folders. No overwrite of a shared pool entry; no SVG or HTML as an import form (they cannot carry anchors, pools and keys). No Python; no committed game file; no `unwrap`; no `#[cfg(test)]` in `src/`. No model call.

## Done

484 of 484 through the editable document byte-identical; the edit fixture re-reads with exactly its two changes; each refusal has its row; check and conformance green; a handoff with the tip.

---

# The second package (split): plan-GUI-EXPORT-2: edits that change counts (037 B66)

Time box: 3 hours, after GUI-EXPORT-1. Adds and removes objects, keys, sequences and resource records: rebuilds the contiguous runs, the pool offsets, the string pool and `loadEnd`'s `Need` counters (from `rGUI::loadEnd` in the reconstruction sources, cited). Canary: a key added to `f_exp`'s DEFAULT sequence and an object added to `bak`, each re-read and drawn by GUI-RENDER-1; the `Need` counters equal to `loadEnd`'s recomputation over all 484 files.
