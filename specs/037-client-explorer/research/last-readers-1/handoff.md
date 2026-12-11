# Handoff: plan-LAST-READERS-1 (037 B97, then B2073; plan-P1 and plan-P5)

State: cut short by the coordinator's wrap-up (the user's weekly usage at 96%). plan-P1's six classes are done and gated. Of plan-P5, three classes are written and never compiled (a side branch), and three are not started.

## The lead number

Classes read and written back byte for byte, of 291.

| Where | Classes read | Unread classes | Unread files |
|---|---:|---:|---:|
| main at 388a6f2, before | 273 | 18 | 776 |
| the tip 75692ae, holding main 48ed3f3 (`verify`, run) | 279 | 12 | 737 |
| main at f818285, with TYPED-STREAM-1's six (its merge message) | 279 | 12 | not run |
| main f818285 with this branch (not run: the merge conflicts, see below) | 285 | 6 | 6 |

This package moved the count by 6 (39 files). The brief expected up to 12.

## Where the code is

- Lane `D:/ddon-client-explorer-wt/montage-1`, branch `last-readers-1`, tip `75692ae1a0a3`, three commits over main 48ed3f3 (the six classes, the merge of main, clippy's two findings), each signed, nothing pushed.
- The tip holds main **48ed3f3**: `git merge-tree --write-tree 48ed3f3 HEAD` gives `860bf8b4eb3a`, the tip's own tree.
- **It does not hold main f818285** (TYPED-STREAM-1 landed while the gate ran): `git merge-tree --write-tree main HEAD` exits 1 with conflicts in `crates/ddon-client/src/catalog.rs` and `crates/ddon-client/src/lib.rs`. Both sides add registration lines at the same places; the resolution keeps both sides' lines. I did not merge, since the wrap-up said to merge only if clean. `check` and `verify` have to run again on that merge.
- Side branch `last-readers-1-wip`, tip `58ba2c397ff8`, one commit over 00f2070: the three written classes of plan-P5 (below). It does not build its test file.

## Per class

`verify` is the release CLI over `D:/DDON_02030004/nativePC/rom`; its whole output at the merged tree ab63028 is `verify-tip.txt` beside this file. The tip 75692ae differs from ab63028 by a removed lint attribute and one test line.

| Class | Module | `verify` (files, read, round trip) | PS4 route |
|---|---|---|---|
| rPlantTree (`.plt`) | `plant_tree` | 34, 34, 34 | refused |
| rEmoteGroup (`.peg`) | `emote_group` | 1, 1, 1 | refused |
| rNPCEmoMyRoom (`.nem`) | `npc_emo_my_room` | 1, 1, 1 | refused |
| rNPCMotMyRoom (`.nmm`) | `npc_mot_my_room` | 1, 1, 1 | refused |
| rNPCMotionSet (`.nms`) | `npc_motion_set` | 1, 1, 1 | refused |
| rPartnerPawnTalk (`.ppt`) | `partner_pawn_talk` | 1, 1, 1 | refused |

Rows: 47 in three test files (`plant_tree` 16, `my_room` 14 over four classes, `npc_motion_set` 17): no record, a record without items, one, many; a record count and a list count past the file; another size; a flag that is neither 0 nor 1; a trailing byte; an unknown version kept as bytes; the PS4 layout refused by name; field table rows. Two conformance rows over named files (`stage`: one `.plt`; `tables`: the five other files).

All six had their `verify` lines 33 minutes after the start (23:36 to 00:09 UTC).

## Hand modules, not the generator

All six share one shape, so the brief's "four or more" held. I still wrote hand modules: the generator matches fixed C++ statement forms, and these loads need three it does not have (placement `new` with a cursor, a read compared in place such as `r.readU8() == 1`, and a size word between the count and the loop). The hand route took 33 minutes for six.

## What the readers hold

- Each save writes its magic, its version, a record count and `nSizeBinary`, then each record with its list behind a count. rNPCMotionSet does that eight times, once per type.
- **`nSizeBinary` is computed by the writer and checked by the reader.** It is the block the load constructs the records in: the records rounded up to 16, then each list rounded up to 16, with the record sizes of the 32-bit client. Those sizes are not stated in a source: I derived them from each header's members with four-byte pointers (Tree 16 and Point 64; InfoBinary and its item 12 and 8, 20 and 12, 16 and 24, 20 and 20, 12 and 8). `size_probe.py` beside this file checks the computed value against the stored one: it agrees in all 39 files, and for each of rNPCMotionSet's eight types.
- One shared helper, `core::derived::placed_size` with `placed_refusal`, holds the rounding.

## PS4 routes, for the open ruling

**All six are refused by name.** No pointer is in the file, but `nSizeBinary` counts records as the building client holds them in memory, so a PS4 file holds another number. The sources' DTI sizes state the 64-bit record sizes (32 and 64, 24 and 16, 32 and 16, 24 and 32, 32 and 24, 24 and 16), so a direct PS4 route is those constants by layout. No PS4 file was read. That route moves the lead number by 0.

## Gates, with their seconds

| Gate | Result | Seconds |
|---|---|---:|
| `cargo xtask check`, `DDON_CLIENT_DIR` unset, on the tip 75692ae | exit 0 | 215.5 wall (coverage 153.8) |
| the same on ab63028, the run before | failed at lint (two clippy findings, fixed in 75692ae) | 305 |
| `cargo xtask conformance stage tables`, `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`, on 00f2070's tree | 17 passed, 1 milestone row left out | 285.0 with a cold debug build, 100 of them the rows |
| `verify` from the release CLI at ab63028 | exit 0, 279 of 291 | 133 (90 on 00f2070's tree) |
| own rows, `cargo test --locked -p ddon-client --test plant_tree --test my_room --test npc_motion_set` | 47 passed | under 1 once built |

The release build of `ddon-cli` took 558 s. Coverage at the tip: workspace 87.9%, ddon-client 90.5%.

**Not run again after the merge of main 48ed3f3:** the conformance rows. They passed on the six classes' commit; I did not check what main's two merges there (LEDGER-1, MOD-CHECK-1) change for them.

## Left, each with the count it moves

**Written, never compiled: +3 (rSoundBossBgm, rAbilityList, rMagicCommandList), on `last-readers-1-wip`.** Three modules and `tests/counted_lists.rs`. To finish: the module and catalog lines, `cargo xtask schemas`, a conformance row each, three lines out of `unread.txt`, then the tests and `verify`. What the files show:
- rSoundBossBgm (`.sbb`, 2,764 bytes): 12 bytes, then 172 records of 16. Fixed-width values only, so PS4 `Same`.
- rMagicCommandList (`.mgcc`, 1,900 bytes): no magic and no version; 27 lists of three counted float lists. PS4 `Same`.
- rAbilityList (`.abl`, 37,220 bytes): 461 abilities, 598 parameters, 3,523 level values. **`BufferNeedSize` is kept as a field, not computed.** The sizes derived as for the six (24, 32, 12) give 72,476 and the file holds 98,728 (`abl_probe.py`). One file gives one equation for three sizes, so I did not fit them. With the size kept, the layout is fixed-width and PS4 is `Same`.

**Not started: +1 each.**
- rWeatherInfoTbl (`.wta`, 6,312 bytes; `rWeatherInfo.cpp`, `rWeatherScript.cpp`): an rTbl2 table. `loadData` reads `mID`, `mToFrame`, `mWaterLRate`, a counted word list, then two `cWeatherScriptCmds`, each three `readMtArrayEx` lists. `readMtArrayEx` (`nDDOIO.h`) reads a count, then per element a `u32` DTI id and that class's `load`. Five command classes have a `load` there.
- rPriorityThink (`.ptk`, 26,603 bytes; `rPriorityThink.cpp`, 3,504 lines): an rTbl2 table whose `loadData` ends in one `readMtArrayEx` of `cPrioThkCmd`; 49 command classes have a `load`. 139 lines of that file are marked as stubs or approximations, so each `load` needs a look before it is used. This is the one class of the package I expect past the one-hour stop rule by hand.
- Both need the same new thing: a list whose element's class is chosen by a DTI id. Teaching the generator that one read serves both.
- rPawnAIAction (`.paa`, 79,044 bytes): **no report made.** I read no ELF code. All I have is the generator's reason (no `cPawnAIActInter::load` body) and the file's first words: 0x44, 0x7406c43e, 0, 0x162. The second word is also rPriorityThink's second word. Its layout stays the user's decision D3.

## Things the coordinator should know

- **A flag byte other than 0 or 1 is refused**, as the crate's `Bool` does everywhere: the game reads such a byte as a flag and writes back 0 or 1. Every client file passes.
- **`unread.txt`** now has twelve lines: the six classes are out, with the thirteen stale lines of classes main read already. The merge of main 48ed3f3 conflicted there and I resolved it to those twelve.
- **`tests/placed/mod.rs`** is new: the round trip for a class whose PS4 layout is refused, which `tests/support` cannot do.
- **Disk:** D had 77 GB free at the start and 71 GB at the end.
- The reconstructor's `develop` moved during the turn (a hook said so); this package ran no reconstructor gate, so I merged nothing there.
