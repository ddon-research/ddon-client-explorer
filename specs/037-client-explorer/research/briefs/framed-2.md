Slots: none.

# Brief: plan-FRAMED-2: the five framed classes FRAMED-1 left, read and written back byte for byte (037 B2024)

Role: implementer, plan-FRAMED-2. Backlog B2024 (037). Size M. Time box: 2.5 hours. At 2.25 hours, commit, write the handoff and end. Push nothing.

IDA: none.

Usage: "N of 290 classes read" is the explorer's measure. FRAMED-1 (B94, main 3bca15e) generated 16 framed tables onto TABLE-1's emitter and left five, which `framed::UNREAD` lists with their statements:

- rWaypoint (`.wpt`) and rWaypoint2 (`.wp2`): the generator refuses at `nDDOIO::readDataArray(r, mPointIdx, ROUTE_PARAM_NUM)` (and `…NUM2`);
- rAIPawnAutoMotionTbl (`.pam`), rJobTutorialQuestList (`.jtq`) and rTutorialQuestGroup (`.tqg`): their loads compare no magic or version, so the generator does not see them as framed.

TABLES-REST-1's agent (B98, merged deb7ea3) started it and left a WIP commit, **a313bee** on branch `framed-2` (parent 3ed5e21, before TABLES-REST-1's merge; both change `xtask/src/tbl2/**`). Its finding: `readDataArray` is a u32-counted list (not the fixed-count array the item assumed); `jtq` and `tqg` compare a u16 version; an unversioned load counts as framed only when every statement is read. Left by it: run `framed_shapes.rs`, merge main, regenerate, verify the 5 files' classes, check, conformance, and the unread ratchet 5 lower.

## Where you work

Your lane `D:/ddon-client-explorer-wt/stage-readers-1` (CLASS-ALPBLD-1 merged as 7934c0f; main is now 4e4170f): `git -C D:/ddon-client-explorer-wt/stage-readers-1 switch framed-2`, then merge main (4e4170f or later; main fails `cargo xtask lint` at `conformance/material_blend.rs:42` until RESOLVE-1's agent fixes it on a branch the coordinator merges, so merge main again when told; TABLES-REST-1 regenerated `tbl2/classes.rs`, so regenerate rather than hand-resolve generated files). Same `CARGO_TARGET_DIR` as before (`C:/ddon-dwarf-reconstructor-rust/target/explorer/stage-readers-1`). Scratch under your agent worktree's `target/scratch/framed-2/`.

## Do

1. **Measure first:** on main, count the files of each of the five classes over the client (`DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`) and the unread ratchet's value (47 on main 4e4170f, after STAGE-STREAM-1 lowered it from 52; its stage readers also add to `conformance/stage.rs` and `catalog.rs`).
2. Finish the WIP. The generator reads `readDataArray` as its u32-counted list, and `jtq`/`tqg`'s u16 version compare. An unversioned load is framed only when every statement is read: `pam`, if all its statements read. Each refusal the generator keeps names its statement.
3. Regenerate (`cargo xtask tbl2 --source <data>`, then `--check`), and rows (rstest) through the generated readers' public entry per class: a minimal file, a counted list of 0, 1 and many, a wrong version refused, and a truncated file refused.
4. Conformance in release over the client: each of the five classes' files read and written back byte for byte, the PS4 route as FRAMED-1's classes report it, and the unread ratchet lowered by the number now read (5 if all five).
5. **VERIFY-DTI-EXT-1's open test:** `every_loose_file_of_a_known_class_round_trips` passed its round-trip assertion with the DTI-named files, but its slow per-file PC→PS4→PC step was stopped before a green result. Your full release conformance run covers it: report its result and wall. If that step alone takes more than 30 minutes, file the speed-up as an item (`ddon-harness-orchestration backlog add --spec 037 --section 'Deferred' --text …`, with the measured wall).

## Files and overlap

`xtask/src/tbl2/**`, the generated `crates/ddon-client/src/tbl2/**`, `framed::UNREAD`, their tests, `crates/ddon-cli/tests/conformance/` (the framed family and the ratchet). Running beside you: RESOLVE-1 (B107: `model*`, new `deps.rs`, `ddon-client-fs` `resolve.rs`), EDIT-COLOR-APPLY-1 (B1931: `character_edit/colors.rs`, `model/{edit_colors,materials,colors}.rs`; it reads `tbl2/classes.rs` only), STAGE-STREAM-1 (B99, the stage readers). None of them change `xtask/src/tbl2/**`.

## Gates

The explorer's `cargo xtask check` with `DDON_CLIENT_DIR` set (it runs conformance in release). Commits signed.

## Done

Step 1's counts; the five classes read and written back (files per class), or each one left with its refusal named; the ratchet's new value; the loose-file test's result and wall; `cargo xtask check` green; the tip, merged with main or `merge-tree` clean against it; the handoff (first line `Report: …`).
