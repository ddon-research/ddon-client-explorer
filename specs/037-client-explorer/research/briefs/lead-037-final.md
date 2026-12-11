Slots: none.

# Brief: plan-LEAD-037-FINAL: the last four classes, each cut into packages (037)

Role: planner (read-only), plan-LEAD-037-FINAL. Backlog B2563. Budget 60 min.

Usage: the user, 2026-12-07 ~21:10: "Focus on 037 as it's relatively close to finishing", after "Continue until we run out of quota."

IDA: the PC 2.3 and PS4 02020005 databases, read-only on private copies, closed unsaved, for the loads of the classes below

No model call.

**Lead:** 037's lead is classes editable by field, 292 of 297 once EDIT-SPKG-1 (merged, explorer 267c4cb) is counted, and 293 when EDIT-MODEL-1 lands. This plan decides how the last four are reached.

## The four classes

From LEAD-037-PLAN's rulings (`specs/037-client-explorer/research/lead-037-plan/rulings.md`), each deferred at "3–5 packages before a +1":
- **rShader2:** ruling R4 types the blend `wmask` as `[u8; 8]`. EDIT-SPKG-1 says the explorer now finds rShader2's files by type id. Find what else is opaque.
- **rGUI:** ruling R9 derives the value pools and `strings` from the records that reach them, where a census shows that every byte is reached.
- **rEffect2D and rEffectList:** B2563, EFFECT-FAMILY-REPLAN. They need a buffer model for the EFL/E2D family (a head, entries with derived offsets, record lists in kind order). EFFECT-RECORDS-2's map is in MorphoServer's `F:/scratch/effect-records-2` (reach it with `ssh MorphoServer`, read-only).

## What to produce

Read explorer main (`D:/ddon-client-explorer`): `fields --edits` and the schemas. For each class:
- each opaque field, with its reader (an IDA address) and what types it;
- the files and the census each needs;
- packages cut so that each lands a +1 where possible, with owning files and a budget;
- what could be ruled (payload, derived, width) instead of read, with the precedent (R1, R6, R7, R10).

Write the report to `specs/037-client-explorer/research/lead-037-final/report.md` in your worktree of this repository, on branch `037-lead-037-final`, with one table at the end: package, classes, +count, machine, budget. End with the order you recommend.

## Where you work

- Read-only on the explorer and the client (`D:\DDON_02030004\nativePC`).
- Commit the report signed; push nothing.
