Slots: none.

# Brief: plan-EFL-EDIT-1: rEffectList's skeleton, joint index and non-particle records typed (037)

Role: implementer (IDA variant), plan-EFL-EDIT-1. Backlog B2704. Budget 2 h 30. At 2 h 15, commit what is green, write the receipt (`cut short: …`) and end.

Usage: the user, 2026-12-07: "Focus on 037 as it's relatively close to finishing"; "Continue until we run out of quota."

IDA: the PS4 02020005 database, read-only on a private copy, closed unsaved, for `getJointParam` and the readers the census names

No model call.

**Lead:** this moves 0 by itself. It is the first of the three packages that take rEffectList, the last class, to editable (P6 of EFL-REACH-1's re-cut; P8 brings the +1 to 297). Read the census report's re-cut and the rulings first:
- `specs/037-client-explorer/research/efl-reach-1/report.md` on develop;
- `specs/037-client-explorer/research/lead-037-plan/rulings.md`, R11–R13.

## What to build

In the explorer (`D:/ddon-client-explorer`, main 4f91142 or later; read `AGENTS.md`), on E2D-EDIT-1's `effect_buffer.rs`:
- **rEffectList's skeleton:** `EFL_HEADER`, `EFL_INDEX`'s packed words, and the joint index after the index.
  - The joint index holds one `JointParamOffset` per entry naming an `EFL_JOINT`, then zeros to the 16-byte line (fill, R2).
  - 27,599 joint-index words lie past their buffer. Read `getJointParam` in IDA to type what those words are.
- **The non-particle records,** generators, lives, moves, joints and unit records, typed at their DWARF sizes from `rEffectList.h`.
  - Offsets stay typed integers kept as read: records are shared, and repeated sub-records sit at a second offset.
- **The particles stay as they are** for P7. Keep the census row passing.

## Where you work

- **Your worktree:** a worktree of `D:/ddon-client-explorer` on branch `efl-edit-1` from main. Set `DDON_CLIENT_DIR=D:\DDON_02030004\nativePC`; the folder is read-only.
- **Gates:** unit tests, the effect conformance and the census row, then `cargo xtask check`.
- **Push** nothing. Commits are signed.
- **Your receipt** goes in your worktree of this repository, on branch `037-efl-edit-1`.
- **Waiting:** wait in the foreground.

## Done

- All 34,362 files and entries still round-trip.
- The census's unreached bytes fall by what this package types.
- The check exits 0.
- The receipt gives the remaining unreached bytes by place.
