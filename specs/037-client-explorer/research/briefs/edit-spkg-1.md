Slots: none.

# Brief: plan-EDIT-SPKG-1: rShaderPackage found and editable by field (037)

Role: implementer (IDA variant), plan-EDIT-SPKG-1. Backlog B2683, B2578. Budget 2 h 30. At 2 h 15, commit what is green, write the receipt (`cut short: …`) and end.

Usage: the user, 2026-12-07 ~21:10: "Focus on 037 as it's relatively close to finishing", after "Continue until we run out of quota."

IDA: the PC 2.3 database (`ida-tooling` skill: the 02030004 .i64) or the PS4 02020005 database, read-only on a private copy, closed unsaved, for rShaderPackage's load

No model call.

**Lead:** this moves 037's lead by 1 of 297 (292 to 293 once EDIT-MODEL-1 has landed). The lead counts classes editable by field (`fields --edits`, EDIT-LEDGER-1).

## The class

LEAD-037-PLAN (`specs/037-client-explorer/research/lead-037-plan/rulings.md`):
- **Side finding A (B2578):** rShaderPackage's two files live outside `rom`, in `nativePC/sa/DX9/root.arc` and `launcher.arc`. Extraction names them by type hash (`root.02358e1a`), not `.spkg`, so `verify` over the rom reports 0 files.
- **One IDA read:** the class needs one IDA read of its load, to type its remaining raw values.

## What to build

In the explorer (`D:/ddon-client-explorer`, main 696a86f or later; read its `AGENTS.md` first):
1. **Find the files:** type 0x02358e1a gets its `.spkg` extension in the type table. `extract`, `verify` and the client index then find both files, including archives under `sa/`, not only `rom/`. `verify` reports 2 files.
2. **Type the raw values:** read rShaderPackage's load in IDA and type each remaining raw value. Name and type each field from the load. A value the load copies whole without reading it is typed at its width (the same kind of ruling as R1 for rMaterial): write the ruling you apply in the receipt.
3. **Round trip:** both files round-trip byte for byte, and `fields --edits` counts rShaderPackage.

## Where you work

- **Your worktree:** a worktree of `D:/ddon-client-explorer` on branch `edit-spkg-1` from main (rebase onto EDIT-MODEL-1 if it lands first).
- **The client folder:** `DDON_CLIENT_DIR=D:\DDON_02030004\nativePC`, read-only.
- **Gates:** unit tests plus the conformance family you touched, then `cargo xtask check`.
- **Push** nothing. Commits are signed; the coordinator merges into explorer main.
- **Your receipt** goes in your worktree of this repository, on branch `037-edit-spkg-1`.
- **Waiting:** wait in the foreground.

## Done

- `verify` finds and round-trips both files.
- `fields --edits` shows rShaderPackage.
- The explorer's check exits 0.
- The receipt names the IDA addresses read and the lead before and after.
