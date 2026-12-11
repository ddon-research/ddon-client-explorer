Slots: none.

# Brief: plan-E2D-EDIT-1: rEffect2D editable by field (037)

Role: implementer (IDA variant), plan-E2D-EDIT-1. Backlog B2697. Budget 2 h 30. At 2 h 15, commit what is green, write the receipt (`cut short: …`) and end.

Usage: the user, 2026-12-07: "Focus on 037 as it's relatively close to finishing"; "Continue until we run out of quota."

IDA: the PS4 02020005 database, read-only on a private copy, closed unsaved, for `cParticle2D`'s callers of the keyframe evaluators

No model call.

**Lead:** this moves 037's lead by 1, rEffect2D, toward 297. It is LEAD-037-FINAL's package P2. Read its section "The opaque fields left" and its rulings R11–R13 first:
- `specs/037-client-explorer/research/lead-037-final/report.md`;
- `specs/037-client-explorer/research/lead-037-plan/rulings.md`.

## What to build

In the explorer (`D:/ddon-client-explorer`, main 267c4cb or later; read its `AGENTS.md`):
1. **A buffer model for the EFL/E2D family** in a new `crates/ddon-schema/src/effect_buffer.rs`, which rEffectList reuses later. It holds a head, the index entries, and the record lists in kind order. The offsets derive from the order: ruling R12 rests on the census, records grouped by kind in entry order in 92 of 92 files and none shared. A move that is absent has offset 0.
2. **rEffect2D's `params` typed from DWARF** (`rEffect2D.h`):
   - `E2D_UNIT`, 448 bytes with six 64-byte paths;
   - `E2D_INDEX`, `type:8 | offset:24`;
   - the 9 kind and type pairs: `E2D_GENERATOR`, `E2D_LIFE_FRAME`, `E2D_LIFE_CURVEFRAME`, `E2D_MOVE_ADD`, `E2D_MOVE_MUL`, `E2D_PARTICLE_SPRITE`, `E2D_PARTICLE_MODEL`;
   - the particles' variable tails: `KEYFRAME_INDEX` with its keys, `E2D_PARAM_LEVEL_CORRECTION` and `E2D_PARAM_TEX_SCROLL`.

   Each key list's element type comes from the evaluator its caller uses: `calcKeyframeU32` 0x11505c0, `calcKeyframeF32` 0x1150d60, `calcKeyframeColor` 0x1152930, `calcGeneratorKeyframeVector` 0x114a8e0. Read `cParticle2D`'s callers in IDA.
3. **A field no reader reads** stays as read, with its census in the doc (R13).
4. **The gate:** the 92 loose files and the 92 archive entries round-trip byte for byte, and `fields --edits` counts rEffect2D. Set `DDON_CLIENT_DIR=D:\DDON_02030004\nativePC`; the folder is read-only.

## Where you work

- **Your worktree:** a worktree of `D:/ddon-client-explorer` on branch `e2d-edit-1` from main.
- **The public-API snapshot** changes; update it.
- **Gates:** unit tests, the conformance family you touched, then `cargo xtask check`.
- **Push** nothing. Commits are signed; the coordinator merges into explorer main.
- **Your receipt** goes in your worktree of this repository, on branch `037-e2d-edit-1`.
- **Waiting:** wait in the foreground.

## Done

- 184 of 184 round-trip.
- `fields --edits` shows rEffect2D.
- The explorer's check exits 0.
- The receipt names the IDA addresses and the lead before and after.
