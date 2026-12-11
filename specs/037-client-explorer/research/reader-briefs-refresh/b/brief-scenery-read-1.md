Slots: none.

# Brief: plan-SCENERY-READ-1: rSky, rStarCatalog and rCnsTinyChain, then rDeformWeightMap, read byte for byte (4 classes, 934 files), in two packages (037 B100, B21)

Role: implementer, plan-SCENERY-READ-1 (section 1) or plan-SCENERY-READ-2 (section 2). Time box: 3 hours each. At 2.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

Usage: the user, 2026-12-02, wants every season 2 client file read (B21: 93 classes unread) and the stage 200 export (B81), whose sky is `stage/st0200/st0200/scr/sky/st_all_sky_F.sky` and `ddstar.stc` (B100's Done). rDeformWeightMap is the largest unread class by bytes in this set (70 MB) and 189 of its entries sit in the event archives (EVENT-RESEARCH-1's extension table, `research/event-research-1/report.md`). On explorer main 1b85930 none of the four has a reader (measured: `research/reader-briefs-refresh/b/b_unread.out.txt`).

## Where you work

A new explorer worktree from main (1b85930 or later): `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/scenery-read-1 -b scenery-read-1 main` (section 2: from the same worktree's root after section 1 merges, `git switch -c scenery-read-2 main`). `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/scenery-read-1` in every cargo and xtask call (never a target/ on D). Scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/scenery-read-1/`. Work only in your worktree, with absolute paths; never push; never write into `D:/DDON_02030004` or `D:/ddon-data-s2`.

The explorer's `AGENTS.md` is binding: the domain takes bytes and reads no file; a layout cites its source by header or function (`rSky::load`); comments state what the code is now; tests in `tests/`, rstest tables, through public entries; no Python; no `unwrap`; no `#[cfg(test)]` in `src/`; no committed game file. Gate: `cargo xtask check` (with `DDON_CLIENT_DIR` unset until CHECK-CLIENT-RELEASE-1, B119, lands), then conformance: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo test --release --locked -p ddon-cli --test conformance -- --nocapture 2>&1 | rg '^conformance:'`.

How a class is added (main 1b85930): a `#[resource(class = "...", ext = "...", magic = ..., ps4 = Ps4Route::..., season2 = V..)]` version enum over binrw records with `#[derive(FieldTable)]` (as `stage_adjoin.rs` writes it; the helpers in `ddon_client::core`: `Magic`, `Version16`, `Version32`, `Word`, `Zeros`, `Bits`, `bit_field`, `count`, `RelOffset`, `Rest`, `Align`), one line in `crates/ddon-client/src/catalog.rs`'s `resources!` table, a module line in `lib.rs`, its `Ps4Route`, its conformance family lines (`stage` for the sky classes, `model` for rDeformWeightMap and rCnsTinyChain; both families exist in `crates/ddon-cli/tests/conformance/main.rs`'s `families!`).

Facts: the loads and saves in `D:/ddon-data-s2/recompilation/src/XFramework/` (read only), the class pages (`stage-and-map/rSky.md`, `stage-and-map/rStarCatalog.md`, `animation-and-motion/rCnsTinyChain.md`, `model-and-mesh/rDeformWeightMap.md` under `D:/ddon-data-s2/docs/reference/resource-classes/`), and the DWARF layouts in `C:/ddon-dwarf-reconstructor-rust/output_2026-12-02_024_merge974/` (`shared/rSky.h` holds rSky and rStarCatalog, `shared/rDeformWeightMap.h`, `rCnsTinyChain/rCnsTinyChain.h`). A part with no source stays bytes and is named; a width is never guessed. A version is data: the season 2 word is a variant, plus `Unknown`.

Registry lines are append-only one-liners other reader packages also add; the coordinator resolves them at merge. **The unread ratchet:** once VERIFY-UNREAD-1 (B93, running) has merged its constant in `crates/ddon-cli/tests/conformance/main.rs`, rebase and lower it by your class count; if not, give the count in the handoff.

## The classes (measured: `research/reader-briefs-refresh/b/b_headers.out.txt`; one magic and version per class)

| Class | Ext | Files | Bytes | Magic | Version | load (save) |
|---|---|---:|---:|---|---:|---|
| rSky | sky | 64 | 16,896 | `SKY ` | 6 (u32 at +4, measured: the draft had it unmeasured) | `rSky.cpp:84` (133) |
| rStarCatalog | stc | 64 | 9,329,408 | `STAR` | 0 | `rSky.cpp:211` (229) |
| rCnsTinyChain | ctc | 47 | 37,172 | `CTC\0` | 22 | `rCnsTinyChain.cpp:41` (75) |
| rDeformWeightMap | dwm | 759 | 70,176,488 | `DWM\0` | 53 | `rDeformWeightMap.cpp:151` (save 30) |

# Section 1: plan-SCENERY-READ-1: the sky and the tiny chain (3 classes, 175 files)

## Do

1. **Measure first** (a conformance print): sky 64, stc 64, ctc 47, 0 read today.
2. **rSky and rStarCatalog** (`ddon_client::sky`, one module for the one source file): the scalar blocks as typed records, the star table as counted records.
3. **rCnsTinyChain** (`ddon_client::tiny_chain`): from its load and save; it derives from `rConstraint` in DWARF: read what the load reads, nothing from the base class's layout that the load skips.
4. **PS4:** DWARF widths per record (`merge974`); `Same` when none differs.
5. **Tests** (`crates/ddon-client/tests/{sky,tiny_chain}.rs`): rstest tables: zero records, one, many; an unknown version; a truncated file refused by name.

## Done

- `.sky` 64 of 64, `.stc` 64 of 64, `.ctc` 47 of 47 byte for byte, crossed where the route says so; stage 200's `stage/st0200/st0200/scr/sky/st_all_sky_F.sky` and `ddstar.stc` named in the `stage` family.
- The ratchet lowered by 3; `cargo xtask check` green; conformance before and after (every earlier count identical or higher); the handoff with the tip.

# Section 2: plan-SCENERY-READ-2: rDeformWeightMap (1 class, 759 files)

## Do

1. **Measure first:** dwm 759 files, 70,176,488 bytes; the LOD count and weight-array length histograms the load reads.
2. **The reader** (`ddon_client::deform_weight`): from `rDeformWeightMap::load` (line 151) and `save` (line 30); the LOD and weight arrays as counted records, the scalar header typed.
3. PS4 and tests as section 1 (zero LODs, one, many).

## Done

- `.dwm` 759 of 759 byte for byte, crossed where the route says so; the ratchet lowered by 1; `cargo xtask check` green; conformance before and after; the handoff.

## Files (both sections)

New `crates/ddon-client/src/{sky,tiny_chain,deform_weight}.rs`, their `pc32/` crossings if any, new tests under `crates/ddon-client/tests/`, registry lines in `lib.rs` and `catalog.rs`, family lines in `crates/ddon-cli/tests/conformance/{stage,model}.rs`, the ratchet constant in `conformance/main.rs`.

## Never

- No change outside your worktree; no push; no write into `D:/DDON_02030004` or `D:/ddon-data-s2`.
- No edit to `crates/ddon-cli/src/model*` (the core lane's) or `xtask/src/tbl2/**`.
- No guessed width, no name heuristic, no Python.
- No claim that every client file round-trips: say how many classes with files are still unread beside the count.

Hand back the tip; the coordinator reviews and merges.
