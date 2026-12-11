Slots: none.

# Brief: plan-SCENERY-READ-1: rSky, rStarCatalog and rCnsTinyChain read byte for byte (3 classes, 175 files) (037 B100, B21)

Role: implementer, plan-SCENERY-READ-1. Backlog B100 (037). Size M. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: the stage 200 export (B81) needs its sky `stage/st0200/st0200/scr/sky/st_all_sky_F.sky` and stars `stage/st0200/st0200/scr/sky/ddstar.stc` read (both present, measured), and B21 wants every class with files read (unread ratchet 34 at explorer main 408745f, `crates/ddon-cli/tests/conformance/main.rs:81`). This refreshes the 2026-12-02 brief (`research/briefs/scenery-read-1.md`, written on 1b85930) onto 408745f. Its section 2, rDeformWeightMap (`.dwm`, 759 files, 70,176,488 bytes), stays a separate package, plan-SCENERY-READ-2, unchanged and off the stage 200 path.

Measured on explorer main 408745f:

- `sky`, `stc` and `ctc` appear only in `crates/ddon-client/src/dti_table.rs` (no reader; `rg -l -F '"sky"'` etc.); `fd -e sky -e stc D:/DDON_02030004/nativePC/rom`: 128 files (64 + 64), as the earlier census (`research/reader-briefs-refresh/b/b_headers.out.txt`).
- Since 1b85930 the readers landed through the same pattern this brief uses: STAGE-STREAM-1/-2 (4e4170f, c256fb7: 13 stage and map classes in the `stage` family), LAYOUT-GROUP-1 (7c164e7), FRAMED-1/-2, TABLES-REST-1, PC32-TABLES-1. Copy the shape of `crates/ddon-client/src/location.rs` or `stage_custom.rs` (STAGE-STREAM-1's), not 1b85930's.
- The ratchet constant `UNREAD_CLASSES` exists (VERIFY-UNREAD-1 merged): lower it by 3 in this package. `cargo xtask check` runs the client conformance in release when `DDON_CLIENT_DIR` names the client folder (CHECK-CLIENT-RELEASE-1, 3e3d933), and the slowest loose-file step runs in parallel (CONFORMANCE-SPEED-1, 188c7e5).

| Class | Ext | Files | Bytes | Magic | Version | load (save) |
|---|---|---:|---:|---|---:|---|
| rSky | sky | 64 | 16,896 | `SKY ` | 6 (u32 at +4) | `rSky.cpp:84` (133) |
| rStarCatalog | stc | 64 | 9,329,408 | `STAR` | 0 | `rSky.cpp:211` (229) |
| rCnsTinyChain | ctc | 47 | 37,172 | `CTC\0` | 22 | `rCnsTinyChain.cpp:41` (75) |

(Counts and headers: `research/reader-briefs-refresh/b/b_headers.out.txt`; the sky and stc file counts re-measured above.)

Facts: the loads and saves in `D:/ddon-data-s2/recompilation/src/XFramework/` (read only); the class pages under `D:/ddon-data-s2/docs/reference/resource-classes/` (`stage-and-map/rSky.md`, `stage-and-map/rStarCatalog.md`, `animation-and-motion/rCnsTinyChain.md`); the DWARF layouts in `C:/ddon-dwarf-reconstructor-rust/output_2026-12-02_024_merge974/` (`shared/rSky.h` holds rSky and rStarCatalog; `rCnsTinyChain/rCnsTinyChain.h`). A part with no source stays bytes and is named; a width is never guessed; a version is data.

## Where you work

A new explorer worktree from main 408745f or later: `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/scenery-read-1 -b scenery-read-1 main` (or a reader lane the coordinator names by reuse). `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/scenery-read-1`. Scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/scenery-read-1/`. The explorer's `AGENTS.md` is binding (the domain takes bytes and reads no file; a layout cites its source; comments state what the code is now; tests in `tests/`, rstest tables, through public entries; no Python; no `unwrap`; no `#[cfg(test)]` in `src/`; no committed game file). Never push; never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Gate: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo xtask check`.

## Do

1. **Measure first** (a conformance print): sky 64, stc 64, ctc 47, 0 read; the star table's record count histogram and the sky's scalar block sizes the loads read.
2. **rSky and rStarCatalog** (`ddon_client::sky`, one module for the one source file): the scalar blocks as typed records, the star table as counted records.
3. **rCnsTinyChain** (`ddon_client::tiny_chain`): from its load and save; it derives from `rConstraint` in DWARF: read what the load reads, nothing from the base layout that the load skips.
4. **Registry and PS4:** a `#[resource(...)]` line each, `catalog.rs`'s `resources!` lines, `lib.rs` module lines; DWARF widths per record (`merge974`), `Ps4Route::Same` when none differs.
5. **Conformance:** the sky classes in the `stage` family (`crates/ddon-cli/tests/conformance/stage.rs`), rCnsTinyChain in `model`; stage 200's two files named in the `stage` family's output; `UNREAD_CLASSES` 34 → 31.

## Tests (rstest tables through public entries)

`crates/ddon-client/tests/{sky,tiny_chain}.rs`: zero records, one, many; an unknown version refused by name; a truncated file refused by name; a star table whose count runs past the file refused.

## Files

New `crates/ddon-client/src/{sky,tiny_chain}.rs` (and `pc32/` crossings if DWARF shows a width change), new tests, registry lines in `lib.rs` and `catalog.rs`, family lines in `crates/ddon-cli/tests/conformance/{stage,model}.rs`, the ratchet in `conformance/main.rs`. **Overlap:** RESOLVE-1 (B107, running) adds `ddon-client/src/deps.rs` and a `lib.rs` line; EVENT-LIST-1 (B2009, running) may add registry or CLI lines: append-only one-liners the coordinator resolves at merge. No edit to `crates/ddon-cli/src/model*` or `xtask/src/tbl2/**`.

## Never

No guessed width, no name heuristic, no Python; no claim that every client file round-trips: say "N of 290 classes read" with the unread count beside it.

## Done

`.sky` 64 of 64, `.stc` 64 of 64, `.ctc` 47 of 47 byte for byte, crossed where the route says so; stage 200's `st_all_sky_F.sky` and `ddstar.stc` named in the `stage` family; `UNREAD_CLASSES` 31; `cargo xtask check` with `DDON_CLIENT_DIR` green, every earlier conformance count identical or higher; the handoff with the tip.
