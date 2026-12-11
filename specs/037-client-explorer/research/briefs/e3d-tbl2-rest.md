Slots: none.

# Brief: plan-E3D-TBL2-REST: E3A's 16 unread rTbl2 classes, and rSoundStreamRequest (037 B8, B14)

Role: implementer, plan-E3D-TBL2-REST. Time box: 3 hours. At 2.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

## Where you work

- **Only** in the explorer worktree `D:/ddon-client-explorer-wt/e3d-tbl2-rest` (branch `e3d-tbl2-rest`, from the explorer's `main` at 4dcff64). Never modify `C:/ddon-dwarf-reconstructor-rust` or the explorer's main checkout. Never push: the coordinator merges.
- The repository's `AGENTS.md` is the rule set; its gate is `cargo xtask check` (the reconstructor's `target/tools/bin` first on PATH if a tool is missing).
- No receipts, trains or corpus. Unit tests plus conformance tests on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`.
- E3C-CLASSES adds rMaterial, rModel, rLayout and others at the same time: stay in the rTbl2 generator (`xtask/src/tbl2*`, `crates/ddon-schema/src/tbl2*`) and the new `.stqr` module; expect a small merge in `catalog.rs`.

## The work

1. **The 16 rTbl2 classes E3A left** (1,510 loose files), each reason in `ddon_schema::tbl2::UNREAD`: conditionally loaded embedded tables or resources (prs 374, rsl 317, coll_node 0, jnt_order 243); MtDataReader reads inlined into buffer arithmetic (hmeparam 76, jmp 14); polymorphic `readMtArrayEx` (ptk 1, wta 1); a read through a setter (osp 376); a loop from 1 (crs 57); pointer or local targets (chant 23, rac 25, spo 1); a bit set read into a local (aps 1); paa (no `cPawnAIActInter::load` body in the sources); oll (`loadData` a stub). Extend the generator (`cargo xtask tbl2 --source <ddon-data-s2> [--check]`) by mechanism, largest first, so each statement form it learns is general; a class whose source cannot be read stays in `UNREAD` with its reason. The table is never hand-edited, and a regenerate that changes nothing stays a test.
2. **rSoundStreamRequest (`.stqr`)**, 1,323 files in `rom`: `D:/ddon-data-s2/recompilation/src/XFramework/rSoundStreamRequest.cpp` (`load` at line 143, `save` at 298). It looks like a sibling of E3B's `sound_request.rs` (pointer-width header offsets, elements, a source-path table, speaker sets) plus directional curves; reuse what it shares, with the PC and PS4 widths, `crate::float` on f32 fields.
3. **Conformance:** every loose file of each class round-trips byte for byte, PC → PS4 → PC where widths differ, and the export/import run covers them.

## Done

- The rTbl2 classes now read and their file counts; those left with reasons; rSoundStreamRequest's counts.
- `cargo xtask check` passes, with signed commits.
- Your final message: the counts, any crates added (version and licence), and what is left.
