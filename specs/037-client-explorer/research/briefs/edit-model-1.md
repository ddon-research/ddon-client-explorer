Slots: none.

# Brief: plan-EDIT-MODEL-1: rModel editable by field, its joint table derived (037)

Role: implementer, plan-EDIT-MODEL-1. Backlog B2682. Budget 2 h. At 1 h 45, commit what is green, write the receipt (`cut short: …`) and end.

Usage: the user, 2026-12-07 ~21:10: "Focus on 037 as it's relatively close to finishing", after "Continue until we run out of quota."

IDA: none

No model call.

**Lead:** this moves 037's lead from 291 to 292 of 297. The lead counts classes editable by field: every value of the class's document is a named, typed field, or a payload with an interchange import that writes the unedited file back byte for byte (`fields --edits`, EDIT-LEDGER-1).

## The class

rModel's `joint_table` is still raw bytes. Ruling R8 of LEAD-037-PLAN (`specs/037-client-explorer/research/lead-037-plan/rulings.md`) says it is derived from the joints, where a census over all 14,049 `.mod` files rebuilds it byte for byte. MorphoServer's read reported that the census does.

## What to build

In the explorer (`D:/ddon-client-explorer`, main 696a86f or later; read its `AGENTS.md` first):
1. **The derivation:** the writer computes `joint_table` from the joints. The document no longer carries it as raw bytes; it is derived, as the other derived fields are.
2. **The census:** a conformance check over every `.mod` of the 2.3 client proves the derivation byte for byte. Set `DDON_CLIENT_DIR=D:\DDON_02030004\nativePC`; the folder is read-only for you. If any file differs, keep the field for those files as the reader found it, with the reason, and report the count: the class then counts only if the lead's rule allows it.
3. **Edits:** an edit to the joints (renaming, moving or adding one) gives a consistent table.
4. **The count:** `fields --edits` now counts rModel.

## Where you work

- **Your worktree:** a worktree of `D:/ddon-client-explorer` on branch `edit-model-1` from main.
- **Gates:** the explorer's process applies: no trains, corpus or golden. Unit tests plus the conformance family you touched (`cargo xtask conformance <family>`), then `cargo xtask check`.
- **Push** nothing. Commits are signed; the coordinator merges into explorer main.
- **Your receipt** goes in your worktree of this repository, on branch `037-edit-model-1`.
- **Waiting:** wait in the foreground.

## Done

- 14,049 of 14,049 `.mod` files round-trip with the derived table.
- `fields --edits` shows rModel.
- The explorer's check exits 0.
- The receipt names the lead's count before and after.
