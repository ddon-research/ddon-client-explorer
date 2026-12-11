Slots: none.

# Brief: plan-EFL-REACH-1: rEffectList's reach census, and its packages re-cut (037)

Role: implementer, plan-EFL-REACH-1. Backlog B2701. Budget 1 h 30. At 1 h 20, commit what is green, write the receipt (`cut short: …`) and end.

Usage: the user, 2026-12-07: "Focus on 037 as it's relatively close to finishing"; "Continue until we run out of quota."

IDA: none

No model call.

**Lead:** this moves nothing by itself. It is LEAD-037-FINAL's package P3 and measures what rEffectList, the last class, needs. Read the plan's rEffectList row and rulings R11–R13 first:
- `specs/037-client-explorer/research/lead-037-final/report.md`;
- `specs/037-client-explorer/research/lead-037-plan/rulings.md`.

## What to build

In the explorer (`D:/ddon-client-explorer`, main b2c8988 or later, which holds E2D-EDIT-1's `crates/ddon-schema/src/effect_buffer.rs`), a census command or test over every rEffectList file of the 2.3 client: 17,181 loose files and 17,181 archive entries.
- **Types each record at its DWARF size,** reusing the buffer model. The layout is `EFL_HEADER` (0x30 bytes, four head offsets at 0x20) and `EFL_INDEX`'s packed words.
- **Follows each record's sub-records:** keyframes, paths, `EFL_PARAM_RPATH`.
- **Reports the bytes nothing reaches,** by place: after the index (16, 32, 48 or more bytes in every file) and inside records. Also reports any record two entries share, and whether it is written once.

## Output

- `specs/037-client-explorer/research/efl-reach-1/report.md` in your worktree of this repository, on branch `037-efl-reach-1`.
- The census numbers, with the census code committed in the explorer.
- The rEffectList packages re-cut from them (P6–P8 in the plan), each with its +count, files and budget.
- For every unreached region, a ruling proposed: fill (R2), as read (R13), or typed from its reader.

## Where you work

- **Your worktree:** a worktree of `D:/ddon-client-explorer` on branch `efl-reach-1` from main. Set `DDON_CLIENT_DIR=D:\DDON_02030004\nativePC`; the folder is read-only.
- **Gates:** unit tests and `cargo xtask check`.
- **Push** nothing. Commits are signed.
- **Waiting:** wait in the foreground.

## Done

- The census runs over all 34,362 files and entries.
- The report re-cuts P6–P8.
- The check exits 0.
