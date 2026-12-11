
Summary (five lines):
1. I refreshed all six drafts in half b against explorer main 1b85930. They are now `brief-*.md` under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/reader-briefs-refresh/b/`.
2. All 32 classes in the half are still unread on main. The file counts per class match the census exactly (735, 934, 731, 860, 1 and 336 files). I measured every class's magic and version on the PC rom: each class has one header shape.
3. Four drafts ran 5 to 6 hours, so each is now split into a -1 and a -2 package of 3 hours. The -1 packages take stage 200's own files (st0200.lcd, its sky and stc, its revr and efs, three grs and eight occ).
4. ENEMY-MONTAGE-1 now carries ENEMY-EVIDENCE-1's rule directly. I dropped the step that waited on G2 and the step that tested two readings.
5. ITEMLIST-1 and ENEMY-MONTAGE-1 both move to the montage-1 worktree after EDIT-DATA-1 (now running there). Which of the two goes first is your call.

## Method (measured, read-only)

- **`b_unread.sh` → `b_unread.out.txt`:** for each class, checks for a line in `catalog.rs`, `tbl2/classes.rs` or `xfs/classes.rs` on main, its line in `dti_table.rs`, its loose files under `D:/DDON_02030004/nativePC/rom`, and its class definition in the bundle `output_2026-12-02_024_merge974`.
  - 32 of 32 classes have no registry line; all 32 have a dti line.
  - All 32 are defined in the merge974 bundle, either `shared/<class>.h` or `<class>/<class>.h`. The census's "no full layout" for fmd, msd, ctc, lrc and msl is out of date.
- **`b_headers.py` → `b_headers.out.txt`:** walks the PC rom and reads the first 16 bytes of each of the 3,597 files. It prints files, bytes and header words per class, and finds the canary files.
- **Code paths:** read with `git show main:` for `core.rs` (its re-exports), `core/resource.rs` (`Ps4Route` is Same, Direct, ViaPc or Refused), `catalog.rs` (`resources!`), conformance `main.rs` (`families!`), `stage_adjoin.rs`, `montage/parts.rs`, `pc32/montage.rs` and the tbl2 schemas.
- **Load and save lines:** from `rg` over `D:/ddon-data-s2/recompilation/src`.
- **Class pages:** all 31 non-dme pages exist under `D:/ddon-data-s2/docs/reference/resource-classes/`, plus the dme page.

## Per package: what changed from the draft

**Changes common to all six drafts**
- The bundle path `output_2026-12-01_024_merge900` is replaced by `output_2026-12-02_024_merge974`, and each brief names the header file that defines its classes.
- "Main f121e24 or later" becomes 1b85930.
- The `#[resource(...)]` example now follows `stage_adjoin.rs`. The helper list matches `core.rs`'s re-exports, which add SignedWord, Ps4Zeros, RelBounds, count, Place and Placed.
- `Ps4Route` now lists all four variants, including `Direct`.
- The gate says to leave `DDON_CLIENT_DIR` unset for `cargo xtask check` until B119 lands.
- Each Done now lowers the unread ratchet that VERIFY-UNREAD-1 (B93, running in `verify-unread-1`) puts in `conformance/main.rs`, or gives the count in the handoff if B93 has not merged yet.
- Each brief names the conformance family it adds to: `stage`, `model`, `sound` and `effect` already exist; `item` and `enemy` are new.

**STAGE-STREAM-1 (B99): 6 hours, now -1 and -2**
- STAGE-STREAM-1 (5 classes, 352 files): lcd, the stage-custom family sharing `cStageCustomParts` (sca, scp, scpx), and esp. It names stage 200's `stage/st0200/st0200/scr/st0200/etc/st0200.lcd`.
- STAGE-STREAM-2 (8 classes, 383 files): gmp, fmd, msd, msl (with the shared map spot records), scc, sja, faa and fal. It runs after -1 because both add `stage` lines.
- The table now has a magic and version per class, all matching the draft. New facts: the magics of faa (`FAA\0`) and fal (`FAl\0`).
- Five classes have a load and no save (scc, lcd, msd, sja, msl), and fmd has no save in the sources either. The writer mirrors the load's reads, and the brief says so.
- Added "Never edit STAGE-READERS-1's files".

**SCENERY-READ-1 (B100): 5 hours, now -1 and -2**
- SCENERY-READ-1: sky, stc and ctc (175 files), with stage 200's `scr/sky/st_all_sky_F.sky` and `ddstar.stc`.
- SCENERY-READ-2: dwm alone (759 files, 70,176,488 bytes).
- rSky's version, which the draft left unmeasured, is 6 in 64 of 64 files.

**FX-SOUND-1 (B101): 6 hours, now -1 and -2**
- FX-SOUND-1: revr, vib, e2d and efs (683 files), with stage 200's `sound/set/rv/snd_reverb_list.revr` and `effect/efs/st/r_st0100_01.efs`. The event archives hold 33 vib entries and 1 e2d.
- FX-SOUND-2: smxr, shi, equr, sbb and lrc (48 files).
- Header details:
  - revr has a u16 version of 1, and its u32 at +4 is 0x004b0001 in every file.
  - equr's u32 at +4 is 0x00090001.
  - lrc has no magic: its version 1 is the u32 at +0.
- revr, equr and lrc have a load and no save.

**SCENERY-IMAGE-1 (B103): 6 hours, now -1 and -2**
- SCENERY-IMAGE-1: grs and occ (475 files), with stage 200's three `.grs` and eight `.occ`.
- SCENERY-IMAGE-2: grw and swm (385 files).
- New fact: `rGrass::HEADER` is `u32 magic; u16 version; u16 dummy`, and `dummy` is 0xCDCD in all 429 files. The brief keeps it as a named field.
- The versions (4048, 3396, 3805, 3411) match the draft.
- The shapes to copy are `pc32/montage.rs` and `collision.rs`.

**ITEMLIST-1 (B106): 2.5 hours, kept**
- Worktree: the draft's `npc-readers-1` is out of date. It is now `montage-1` after EDIT-DATA-1, with the montage-1 target.
- Checked against the bundle: load 0x68ca10 at `merge974/shared/rItemList.cpp:88` and save 0x68ce50 at `:183`.
- Each pool's load and save line from the sources is now in the brief.
- `base/etc/itemlist.ipa` measured: 1,257,310 bytes, `ipa\0`, version 58.
- The `.ned` data check is marked "once EDIT-DATA-1 has merged".
- The gate drops the draft's `--workspace` conformance form.

**ENEMY-MONTAGE-1 (B74): 3 hours, kept**
- The rewrite takes ENEMY-EVIDENCE-1 Part 2 as the rule. Removed: the G2 wait, the step that measured both readings, and "group = byte + 1".
- Added: the type-0 skip, the refusal of a type of 32 or more, `no % montage_max` with the fallback to `mindex[0]`, and the colour step.
- `MontageBits` is now specified from `cBitCtrl::doBitCommand(index, commandSet)` (0x33520; report lines 84-86: `mBitData` at @0x8, `mCommandType` at @0x10). The draft's `getBitData` does not exist in this build.
- Worktree: `enemy-1` becomes `montage-1` after EDIT-DATA-1, following EDIT-DATA-1's ruling.
- "What exists" is updated to main:
  - `Part { no, part_type, group, flg }`, `PartBits(BTreeMap<u16, bool>)`, and `Montage::{parts, montage, hide, visible}`.
  - The erosion and btb classes are read through tbl2 schemas. There are 7 such schemas, including ScaleChange and ShakeConvert.
- Done adds a check that `.dmt`'s visible parts are unchanged after the per-part test moves into a shared function.
- Canaries checked on disk: em010160.dme and em010161.dme, and both montageBit.btb files.

## Overlaps and order

- **Registry lines:** every package appends to `lib.rs`, `catalog.rs`, `conformance/main.rs` and the ratchet constant. Each -2 runs after its -1, since both add the same family's lines.
- **montage-1 queue:** EDIT-DATA-1 (running), then ITEMLIST-1 and ENEMY-MONTAGE-1 in an order you choose. Leo first argues for ITEMLIST-1, while EDIT-DATA-1's ruling names ENEMY-MONTAGE-1. The two share only registry lines.
- **ENEMY-MONTAGE-1** alone edits `montage/parts.rs`, to move the per-part test down, and `pc32/montage.rs`.
- **STAGE-STREAM** must not touch STAGE-READERS-1's `stage_info`, `om_param`, `stage_list` or `scheduler/` files.

## Least sure, and what I did not measure

- **The splits** are my judgment of size, made by grouping stage 200's files and shared record types. I did not count load lines per class.
- **revr's 0x4b half-word and equr's 0x09 byte:** I report them but did not read their headers' meaning.
- **ITEMLIST-1's sample values** (n0005's item ids, ab210000's ColorNo 20 and ModelParts 2) are carried from the draft. Its README exists, but I did not re-measure the values.
- **Taken from the enemy-render research, not re-measured:** ENEMY-MONTAGE-1's parts lists (montage 0 and montage 10) and em010161's bit data of 1024.

## Side notes

- STAGE-READERS-1 (B79, running) has a step 3 that proposes a `ResourceId(u64)` type. main's `catalog.rs` already defines an enum `ResourceId` (the `resources!` table), so that name would clash.
- `b_unread.sh` wrote its scratch files to Git Bash's `/tmp` (`b_catalog.rs`, `b_tbl2.rs`, `b_xfs.rs`, `b_dti.rs`, `b_rom_files.txt`), which is outside the allowed folder. I meant to keep them inside it.
- No git state changed in either repository; nothing was built; nothing was written under `D:/DDON_02030004` or `D:/ddon-data-s2`.

## Files

In `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/reader-briefs-refresh/b/`:
- brief-stage-stream-1.md
- brief-scenery-read-1.md
- brief-fx-sound-1.md
- brief-scenery-image-1.md
- brief-itemlist-1.md
- brief-enemy-montage-1.md
- b_unread.sh
- b_unread.out.txt
- b_headers.py
- b_headers.out.txt

The earlier slice c report (round 036-6) is unchanged; its TSVs are in `C:/ddon-dwarf-reconstructor-rust/specs/036-packet-io/research/scripts/backlog-revalidate-036-6/`.
