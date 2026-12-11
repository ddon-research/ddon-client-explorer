Slots: none.

# Brief: plan-MOTION-RELAYOUT-2: an edited `D_MOTION` sharer gets its own block; the unread ratchet holds at 0 (037 B2076, B21)

Role: implementer, plan-MOTION-RELAYOUT-2. Backlog B2076 and B21 (037). Size M. Time box: 2 hours 30. At 2 hours 15, commit and end with a handoff.

IDA: none.

## Why

**The count:** the mod route, cells at "works", of 24. It is 12 on explorer main 5cf66f1, or 14 if ENEMY-EXPORT-1 lands first. **B2076 moves the enemy's import cell (step 4) to works: +1.**
- **The motion's state:** the goblin's motion list `em010100_co` has 57 motions, and 6 of them are `D_MOTION` sharers, motions whose tracks share a block with another motion. An edit to a sharer is refused by name today, at `refuse_shared` in `crates/ddon-client/src/motion_list/relayout.rs`.
- **What REGIONS-MOTION-1 gives you:** rMotionList's motions are now fields, with every offset a block number and a shared block modelled once. So giving an edited sharer its own copy of the block is a field operation, not byte surgery.

**B21's ratchet** keeps the classes-read count from falling below 295 of 295.
- `crates/ddon-cli/tests/conformance/unread.txt` still lists 6 classes that TYPED-STREAM-1 read: rCharParamEnemy, rGUIIconInfo, rNpcLedgerList, rSoundHitInfo, rStaminaDecTbl and rkThinkData.
- `the_classes_with_files_and_no_reader_only_fall` (conformance `main.rs`, about lines 95-129) only prints a listed class that has a reader, so the list can never tighten.

## Do

1. **B2076:** an edited motion that shares a block gets its own copy of the shared block on import; the unedited sharers keep theirs.
   - The writer lays the new block out by the rule REGIONS-MOTION-1 measured (16-byte alignment for `MOTION_INFO` and `MOTION_PARAM_EX`, 4 for the rest).
   - **Rows** (`tests/motion_list.rs`, rstest):
     - one sharer of `em010100_co` edited and imported, and the other 5 byte for byte;
     - an unedited import, byte for byte;
     - an edit to a block no motion owns, refused by name.
   - **The real loop:** export `em010100_co` to glTF, edit one sharer's key in the document (a scripted edit), import it, and check the file with `mod check`. Say the distance it prints.
2. **B21:**
   - empty `unread.txt`;
   - make the test fail when a listed class has a reader, and when a class with files has none;
   - plant it once: list one class that has a reader, see the row fail, then restore.
3. **The framed level:** `verify.rs` keeps a framed level and a region-bytes column that no class reaches now. Either delete them, or say in the handoff why they stay. If they stay, the reason must be a check a future class needs, not a guess.

## Where you work

- **The lane:** the explorer is its own repository. Your lane is `D:/ddon-client-explorer-wt/font-read-1`. Start with `git -C D:/ddon-client-explorer-wt/font-read-1 switch -c motion-relayout-2 main` (main is 5cf66f1 or later).
- **Build:** keep your lane's warm D target. D had about 37 GB free at the last reading: stop and say so under 30 GB.
- **Scratch and handoff files:** scratch goes under your agent worktree's `target/scratch/motion-relayout-2/`. Anything the handoff cites is committed under `specs/037-client-explorer/research/motion-relayout-2/` on your agent worktree's branch.
- **The explorer's `AGENTS.md` binds you**, its Commands and Tests sections as on main:
  - the domain takes bytes and reads no file;
  - comments state what the code is now, with no reference to the reconstructor, task ids or provenance;
  - tests go in `tests/`, as rstest tables, through public entries;
  - no Python, no `unwrap`, no `#[cfg(test)]` in `src/`, and no committed game file.
- **Other lanes:** keep out of these lanes' files.
  - ENEMY-EXPORT-1 (model-vertex-1): the NPC assembler and the `.dme` edges;
  - ENRICH-1 and ENRICH-2 (montage-1): export's enrichment and the schemas' `enriched` property;
  - MODEL-IMPORT-FOLLOWUPS-1 (stage-readers-1): model import.

  Merge main before you hand back.

## Gates

| Gate | Seconds |
|---|---|
| Your rows | under a minute |
| `cargo xtask conformance motion pose`, with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` | about 30 |
| The xtask's `check` | about 600 to 750 |

- Never run the unfiltered `conformance`.
- Commits are signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand.

## Done

- the edited sharer imported, the other sharers unchanged, and `mod check`'s distance;
- the ratchet at 0, with its plant;
- the framed level removed or justified;
- the mod route's line before and after;
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/motion-relayout-2/handoff.md`, with each gate's seconds.
