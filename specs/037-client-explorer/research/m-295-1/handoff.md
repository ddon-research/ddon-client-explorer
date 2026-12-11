# Handoff: plan-M-295-1 (037 B2126)

State: done. `verify` walks the client's native folder, the three catalog classes beside `rom` read and write back byte for byte, and rLinkageEnemy has its reader (3 of 3).

## The lead number

Classes read and written back byte for byte (`verify` from the release CLI over `D:/DDON_02030004/nativePC/rom`; the lines are in `verify-lines.txt`, each prefixed by its run's file).

| Run | Tree | Lead line | Seconds |
|---|---|---|---:|
| `verify-before.txt` | main 80b83c7, walks `rom` only | classes read 285 of 291; writing back 285 | 116 |
| `verify-after.txt` | 49b94bc, this package on 80b83c7 | classes read 289 of 295; writing back 289 | 173 |
| `verify-tip.txt` | bcb1496, the tip (holds main ae3773e, LAST-READERS-2's four classes) | classes read 293 of 295; writing back 293 | 264 |

This package moved the numerator by 4 (285 to 289 on the same main) and the denominator from 291 to 295. On the tip, the two left are LAST-READERS-2's rPawnAIAction and rPriorityThink. The time grows with `sound`'s 19,274 `.sngw` (2.06 GB) and the size reads of `movie`'s 11 `.wmv` (1.94 GB); the tip run was 264 s on a loaded machine, the same binary shape 173 s before.

## Per new class

| Class | Files | Read | Round trip | First failure |
|---|---:|---:|---:|---|
| rShader2 (`usershader/*.mfx`) | 1 | 1 | 1 | - |
| rShaderPackage (`sa/**/*.spkg`) | 2 | 2 | 2 | - |
| rSoundSourceOggVorbis (`sound/*.sngw`) | 19,274 | 19,274 | 19,274 | - |
| rLinkageEnemy (`rom/EM/**/*.lae`) | 3 | 3 | 3 | - |

No model needed a fix. New rows beside `rom`: `unread wmv no class 11`, `unread hlp no class 1` (`system/help/system.hlp`), and `sound/`'s second `.sbb` (rSoundBossBgm, read on the tip).

## What changed (explorer lane `D:/ddon-client-explorer-wt/verify-unread-1`, branch `m-295-1`)

Commits, all signed, nothing pushed: 49b94bc (the change), 091876e (merge of main c35d511; it also carries the README's `verify` row), 5b18a65 (rustfmt, an unfulfilled `expect`), bcb1496 (merge of main ae3773e, clean), a272738 (merge of main 93e6a52, clean). The tip is a272738.

- **`verify`** (`crates/ddon-cli/src/lib.rs`): the argument goes through `ClientFolder::resolve`'s existing rule. A native folder, or a folder named `rom`, walks the whole native folder; any other folder (under `rom`) walks itself alone, as before. Paths in the report are now relative to the native folder (`rom/…`, `sound/…`). No new type or parameter.
- **rLinkageEnemy** (`crates/ddon-client/src/linkage_enemy.rs`, one catalog line, its schema): magic `lae\0`, version 1, the `cEmInfo` list (u8, s32, s32, the `cEmOperateParam` list of u8, s32), the `cEmParamInfo` list (`mParamID` only). The module doc cites `rLinkageEnemy::load` 0xAAA0A0 (readers 0xAA91D0, 0xAA9390, 0xAA94D0) and `save` 0xAAA340 in the 03.04 PC client's executable, and says it is another build than the files'. The unnamed members are named by type and offset (`u8_04`, `s32_08`, `s32_0c`, `list_10`). The PS4 route is `Refused { "rLinkageEnemy's PS4 layout", "the season 2 PS4 build has no such class" }`.
- **One divergence from the brief:** another version is **kept as bytes** (`Unknown { version, bytes }`, `VersionStatus::Unknown`), not refused. The explorer's AGENTS.md (Coverage: it never refuses a file because the game's load would) and every sibling resource (`#[resource]`'s `Unknown` variant) require it. Another magic is refused.

## Rows

- `crates/ddon-client/tests/linkage_enemy.rs`, 18: round trip (no entry, one, an enemy without operates, many), the save order, refusals (empty file, enemy count / operate count / parameter count past the file, a trailing byte, another magic), another version kept as bytes, the catalog's `.lae` lookup and PS4 route, field table rows.
- `crates/ddon-cli/tests/verify_client.rs`, 3 (through `run` with a fake `Context`): the native folder and the `rom` folder each count a class file in `sound/` and list `movie/*.wmv` as no class; a folder under `rom` walks itself alone.
- Conformance, family `enemy`: `an_enemys_linkage_gives_its_lists_and_writes_back`, one row per named `.lae` (6, 9, 0 enemies; parameter ids 1..5, 1..10, 1..3); rLinkageEnemy joins the family's `versioned` list.

## Gates

| Gate | Tree | Result | Seconds |
|---|---|---|---:|
| `cargo xtask check` | 5b18a65 | ok (coverage 470 s cold) | 479 |
| `cargo xtask check` | bcb1496 (holds main ae3773e) | ok (lint 133 s, deny 6 s, coverage 663 s on a loaded machine) | 1,041 |
| clippy `--workspace --all-targets -D warnings`, `linkage_enemy` 18, `verify_client` 3 | a272738, the tip (merge of main 93e6a52: npc/model files only, disjoint from this package) | 0 errors, all passed | 543 |
| `conformance enemy the_classes_with_files_and_no_reader`, `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` | 49b94bc | 7 passed, 1 ignored (milestone) | 109 (95 in xtask) |
| `verify`, release | see the lead table | exit 0 | 116 / 173 / 264 |
| focused rows (`linkage_enemy`, `catalog`, `verify_*`, the CLI's lib tests) | 49b94bc | all passed | under 1 each |

`git merge-tree --write-tree main HEAD` gives 2f0e988c, the tip a272738's own tree, so the tip holds main 93e6a52.

## Proposed

- `[[proposed]]` file the explorer repository's `AGENTS.md` (Commands, the milestone run): old ``ddon-client-explorer verify <rom>` (every known file and archive read, written back and compared; 85 s)`, new ``ddon-client-explorer verify <rom>` (every known file and archive under the native folder read, written back and compared; 173 to 264 s)`. Moves no count; it corrects the documented time.
