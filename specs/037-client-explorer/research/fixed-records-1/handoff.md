# Handoff: plan-FIXED-RECORDS-1 (037 B101, plan-P3)

State: done. All eight classes read and write back byte for byte; nothing is left of the brief.

## The lead number

Classes read and written back byte for byte, of 291.

| Where | Classes read | Unread classes | Unread files |
|---|---:|---:|---:|
| main at 2d65f6d, before | 260 | 31 | 3,110 |
| this branch alone (before merging STREAM-PAYLOAD-1) | 268 | 23 | 2,377 |
| main at 97f3abe, with STREAM-PAYLOAD-1's five (273 less this package's 8; not run) | 265 | 26 | 1,509 |
| the tip 1aa4dae, holding main 97f3abe | 273 | 18 | 776 |

This package moved the count by 8 (733 files), as the brief expected: main goes from 265 to 273 when the branch lands.

## Where the code is

- Lane `D:/ddon-client-explorer-wt/montage-1`, branch `fixed-records-1`, tip `1aa4dae5d876`, every commit signed, nothing pushed.
- The tip holds main `97f3abe`: `git merge-tree --write-tree main HEAD` gives `f0c3a4f750e3`, which is the tip's own tree (a clean merge that changes nothing).
- Over main the tip adds 8 modules, 7 test files, 8 schema files, 8 catalog lines, 16 lines of `lib.rs`, 4 conformance rows and one changed row of `tests/catalog.rs`.

## Per class

`verify` is the release CLI over `D:/DDON_02030004/nativePC/rom` at the tip; its whole output is `verify-1aa4dae.txt` beside this file.

| Class | Module | `verify` (files, read, round trip) | PS4 route | Rows |
|---|---|---|---|---:|
| rOccluder (`.occ`) | `occluder` | 46, 46, 46 | same | 17 |
| rSoundReverb (`.revr`) | `sound_reverb` | 354, 354, 354 | same | 18 |
| rVibration (`.vib`) | `vibration` | 165, 165, 165 | same | 20 |
| rEffect2D (`.e2d`) | `effect_2d` | 92, 92, 92 | same | 12, with the next |
| rEffectStrip (`.efs`) | `effect_strip` | 72, 72, 72 | same | in the 12 above |
| rFreeF32Tbl (`.f2p`) | `free_f32_tbl` | 2, 2, 2 | **refused** | 16 |
| rSoundEQ (`.equr`) | `sound_eq` | 1, 1, 1 | same | 12 |
| rLanguageResIDConverter (`.lrc`) | `language_res_id` | 1, 1, 1 | same | 23 |

Each has the rows the brief names: no record, one, many; a count or size past the file refused by name; an unknown version kept as bytes.

## The experiment: rOccluder's minutes

**19 minutes** from the start (21:58:04 UTC) to its `verify` line (22:17:19 UTC), far under the plan's 90. About 9 of the 19 were the release build of the CLI, which the lane did not have yet.

All eight classes had their `verify` lines 55 minutes after the start (22:52:43 UTC). The rest of the turn went to two merges of main, lint and the gates.

## PS4 routes, for the open ruling

- **Refused, one class: rFreeF32Tbl.** Its `stTag` holds a pointer (`f32* pVal`), four bytes in a PC file and eight in a PS4 file, and the file's offsets differ with it. The refusal is `free_f32_tbl::PS4_REFUSED`.
- **Same, seven classes.** Each load reads fixed-width values and no pointer, so the route is `Ps4Route::Same`, as `rStageList` and `rEffectList` have it. No PS4 file was read to confirm any of the seven; the claim rests on the load code alone.

## Gates, with their seconds

| Gate | Result | Seconds |
|---|---|---:|
| `cargo xtask check`, `DDON_CLIENT_DIR` unset, on the tip's tree | exit 0 | 459 wall (lint 66.1, deny 9.9, coverage 281.3), with a release build running beside it |
| `cargo xtask conformance stage sound effect tables`, `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC` | 19 rows passed, 5 milestone rows left out | 129 with a cold debug build, 14 of them the rows |
| `verify` from the release CLI at 1aa4dae | exit 0, 273 classes read | 140 (57 to 121 on the earlier runs) |
| own rows, `cargo test --locked -p ddon-client --test occluder --test sound_reverb --test vibration --test effect_strip --test free_f32_tbl --test sound_eq --test language_res_id` | 118 passed | under 1 once built |

The release build of `ddon-cli` costs 525 s after any change to `ddon-client`; it was the largest wait of the turn (four builds).

Coverage at the tip: workspace 87.6%, ddon-client 90.4%.

The conformance run was on 09937a9; the tip differs from it by one doc comment in `effect_2d.rs`.

## What the readers hold

- **rOccluder, rSoundReverb, rSoundEQ, rLanguageResIDConverter:** a header record and counted fixed records, each member a field. The writer computes the count.
- **rVibration:** the parameter buffer is modelled: the indices, then each pad's and each camera's parameter. The writer computes the count, the types, the offsets and the size. The layout (every pad's parameter first, then every camera's, in index order) holds in all 165 files; `vibration_layout_probe.py` beside this file is the check. The reader refuses a type other than 0 and 1; no file has one.
- **rEffect2D, rEffectStrip:** the header by fields, the parameter buffer as bytes, as `rEffectList` has it. The loads copy the buffer whole, and the accessors that walk it are stubs in the sources, so no source states its inner layout.
- **rFreeF32Tbl:** each tag keeps its offset as the file holds it, and the floats follow as one list; `Type` is kept as a number, since no load body says what it counts.

## Things the coordinator should know

- **Bytes no field holds are refused unless zero**, as the explorer's convention has it: rOccluder's header `dummy` (which `save` leaves unset) and each `MtVector3`'s fourth word; the padding of the reverb and EQ headers; `OneSize` must be the parameter struct's size. Every client file passes. A file with garbage in rOccluder's `dummy`, which the game would load, would be refused here.
- **`unread.txt` is unchanged**, as the coordinator's message said; it still names the eight classes, which the row reports as stale lines.
- **The families' `versioned` and `same_crossed` lists are not extended.** Only milestone rows read them, and I could not run those.
- **`tests/catalog.rs`:** main's row for an extension with no reader named `vib`; it now names `cpe` (rCharParamEnemy), which the next package that reads rCharParamEnemy has to move again.
- **The per-class commits before the merges do not each pass `schemas --check`;** the tip does. The six later classes had one release build and one `verify` between them, then a commit each (rEffect2D and rEffectStrip share a test file and a commit).
- **A slip, repaired:** during the second merge a scratch script of mine emptied the conflicted `catalog.rs`. I recreated it with `git checkout --merge` and resolved it again; the tip's `catalog.rs` differs from main's by my eight lines only.
- **Disk:** D had 136 GB free at the start and 77 GB at the end. This lane's `target/` is 31 GB (18 GB of it coverage's instrumented build).

## Left

Nothing of this package: none of its eight classes is left, so no class is set aside for a fresh agent.

The 18 classes still unread at the tip belong to other packages, and I learned nothing about them beyond `verify`'s file counts: rkThinkData 381, rCharParamEnemy 318, rPlantTree 34, rSoundHitInfo 17, rStaminaDecTbl 11, rGUIIconInfo 3, and one file each for rAbilityList, rEmoteGroup, rMagicCommandList, rNPCEmoMyRoom, rNPCMotMyRoom, rNPCMotionSet, rNpcLedgerList, rPartnerPawnTalk, rPawnAIAction, rPriorityThink, rSoundBossBgm and rWeatherInfoTbl (776 files).

Decoding the parameter buffers of rEffect2D and rEffectStrip by fields, or a PS4 layout for rFreeF32Tbl, moves the lead number by 0.
