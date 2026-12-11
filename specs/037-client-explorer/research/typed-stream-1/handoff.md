# plan-TYPED-STREAM-1 (037 B102, plan-P2): handoff

State: done. All six classes read and write back byte for byte; nothing is left in this package. Ended on the coordinator's wrap-up (00:14Z), with the gate run once on the merged tip.

## The lead number

Classes read and written back byte for byte, of 291: **265 before, 271 after** on this package's own base (`verify` at ec3e6d0's tree: `classes read: 271 with files; classes with files and no reader: 20 (778 files)`). Main gained FIXED-RECORDS-1's eight classes meanwhile, so the merged tip reads **279 of 291**: `lead: classes read 279 of 291; classes writing back 279; files carried 0; classes framed 8`, and `classes with files and no reader: 12 (45 files); extensions with no class: 4 (74 files)`. This package moved the count by 6 and took 731 files off the unread list.

## Per class

`verify` is `target/release/ddon-client-explorer.exe verify D:/DDON_02030004/nativePC/rom` at the tip 3a710b5 (exit 0). Each class passed its first `verify`.

| Class | `verify` (files, read, round trip) | PS4 route | Rows (`crates/ddon-client/tests/`) | Conformance row | Commit |
|---|---|---|---|---|---|
| rkThinkData (`.pen`) | 381, 381, 381 | `Refused` by name | `think_data.rs`, 21 | `enemy.rs` | a392407 |
| rCharParamEnemy (`.cpe`) | 318, 318, 318 | `Same` | `char_param_enemy.rs`, 22 | `enemy.rs` | c41bb8e |
| rSoundHitInfo (`.shi`) | 17, 17, 17 | `Same` | `sound_hit_info.rs`, 11 | `sound.rs` | de906dd |
| rStaminaDecTbl (`.sdt`) | 11, 11, 11 | `Same` | `stamina_dec_tbl.rs`, 14 | `tables.rs` | 53fbf8b |
| rGUIIconInfo (`.gii`) | 3, 3, 3 | `Same` | `gui_icon_info.rs`, 17 | `gui.rs` | a1f2954 |
| rNpcLedgerList (`.nll`) | 1, 1, 1 | `Same` | `npc_ledger_list.rs`, 17 | `tables.rs` | ec3e6d0 |

Each module is written from the class's `save` and checked against its `load`; no region is kept to the file's end (`verify`'s level is `load-deep`, carried 0, for all six).

### The PS4 routes, with their evidence

No PS4 file was read: the evidence is the loads' reads alone.

- **rkThinkData: `Ps4Route::Refused { what: "rkThinkData", … }`.** `rkThinkData::save` writes, before each table's rows, `(nInfoNum * sizeof(kTHINKDATA) + 15) & ~15`, and `kTHINKDATA` begins with a pointer: 160 bytes in the PC client (every one of the 381 files holds `nInfoNum * 160`), 168 in the PS4's (its DTI). The rows themselves are fixed-width (156 bytes). The reader refuses a size that is not the count's, by name (`nSizeBinary`), and the writer computes it. A `Direct` route would be one function of the layout (the save's formula with 168); it was not written, since the brief asks for `Refused` wherever the file is not the same bytes.
- **The other five: `Same`.** Each load reads only values of a fixed width (`u8`, `u32`, `s32`, `f32`, a `bool` as one byte, counted arrays of `f32`, NUL-terminated names in a sized buffer); no pointer, `size_t` or size of a record in memory is in the file.

### What each reader decides that the brief did not

- rCharParamEnemy: `mFlgEnemyFly` is computed from whether the model holds the flight settings (`Option<EnemyFly>`); a flag byte other than 0 or 1 is refused. `mEvaluationPLJobs`, `mEvaluationPLSex` and `mHoverAltitude` (`writeDataArray`: a count, then the floats) are lists whose count the writer computes: the game's save always writes 10, 2 and 4, and a file of another count still reads and writes back. `mScaleDispGui`, which the save writes after the flight settings, is the row `mpCharParamEnemy->mScaleDispGui` of the file's own record, with no member offset.
- rStaminaDecTbl: a list's length past the file is refused as `mStaminaDecList's length` at the length's own offset.
- rGUIIconInfo: the model is the icons (name and code); the count and `nameBufSize` are the writer's. A name buffer that is not exactly one NUL-ended name per icon is refused (`NAME_BUFFER`): the game's save would not write it back either.
- The tests' shared `round_trip` (`crates/ddon-client/tests/support/mod.rs`) stays in the PC layout for a class whose PS4 route is refused; before, no refused class used it.

## Gates, with their seconds (tip 3a710b5, run once, the three builds side by side)

| Gate | Result | Seconds |
|---|---|---|
| `cargo xtask check`, `DDON_CLIENT_DIR` unset | exit 0; coverage 87.9% (ddon-client 90.4%) | 593 beside the release build (schemas 0.4, lint 82, deny 3, coverage 362); 306 alone, on the tip before the last merge |
| `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo xtask conformance enemy sound tables gui` | 12 rows passed, 6 milestone rows left out | 0.7 of tests; 278 with the debug build |
| `verify` over `D:/DDON_02030004/nativePC/rom` | exit 0, the table above | 222 beside the other builds (72 and 122 on the runs before); the release build before it 592 (361 alone) |
| `cargo test --locked -p ddon-client --test think_data --test char_param_enemy --test sound_hit_info --test stamina_dec_tbl --test gui_icon_info --test npc_ledger_list` | 102 rows passed | under 0.3 each suite |

No whole-client suite ran: `DDON_CLIENT_DIR` was set only for `cargo xtask conformance <families>`.

What cost time: the lane's builds. A change to `ddon-client` rebuilds it four times (debug tests, release, xtask's own target, coverage's), 3 to 6 minutes each. All six classes had passed `verify` at 23:51Z, 54 minutes after the start (22:57Z); the two merges of main and the gates took the 38 minutes after.

## The tip

- Lane `D:/ddon-client-explorer-wt/font-read-1`, branch `typed-stream-1`, tip **3a710b5** (signed, clean, nothing pushed). It holds main 48ed3f3 (FIXED-RECORDS-1, LEDGER-1, MOD-CHECK-1), merged twice: at 97c9fff (four files with both sides' additions at one place, both kept: `lib.rs`, `catalog.rs`, and the `sound` and `tables` conformance families) and at 3a710b5 (clean).
- `git merge-tree --write-tree main HEAD` gives **6ce5db4d5500c35dca17bdfec408ac4e1f04eead**, the tip's own tree, with no conflict.
- Commits a392407 to ec3e6d0 hold a class each (module, rows, registry lines, conformance row; rStaminaDecTbl's conformance row is in ec3e6d0 with rNpcLedgerList's, both in `tables.rs`). The schemas of the last five are in b729a8c, so `schemas --check` passes from there on, not on those five alone. c23d53b takes out a lint expectation clippy did not fulfil.

## For the coordinator

- `crates/ddon-cli/tests/conformance/unread.txt` still names the six classes (lines 2, 4, 9, 15, 16, 18): left as told; the row reports them stale without failing.
- `crates/ddon-client/tests/catalog.rs`: the row for an extension with no reader named `.cpe` on main; it names `.plt` (rPlantTree) now.
- D has 75 GB free (the lane's `target/` is 31 GB).
- No receipt was recorded with the reconstructor's `receipt` tool: the package changed nothing in the reconstructor, and its gates are the explorer's, above.

No proposal for further work.
