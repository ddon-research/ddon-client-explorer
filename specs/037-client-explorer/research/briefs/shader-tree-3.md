Slots: none.

# Brief: plan-SHADER-TREE-3: static-switch variants per program key, so each of the 3,104 programs is written from its function (037 B2186)

Role: implementer, plan-SHADER-TREE-3. Backlog B2186 (037). Size M. Time box: 2 hours 30. At 2 hours 15, commit and end with a handoff (`cut short: …`).

IDA: none.

## Why

The count is programs recompiled byte-identical by fxc 9.29 `/Zpr`, of 3,104: **10** today (explorer main e0d6350).
- SHADER-TREE-1 decodes all 1,815 functions of `DDOShaderPackage.mfx` into statement trees.
- SHADER-TREE-2 writes the Direct3D 9 dialect (`shader source --dialect d3d9`, 1,810 of 1,815 functions), with the globals named and ordered as each program's CTAB confirms.
- The 248 passes give 300 entry points, but the 3,104 programs come from those 300 entries **through static-switch variants keyed per program**.

Read SHADER-TREE-2's handoff first: `specs/037-client-explorer/research/shader-tree-2/` (handoff, `probe.sh`, `write.sh`, the proof output). Its "Left" list, in order:
1. **Static-switch variants per program key.** This covers most of the remaining programs.
2. **Vertex output semantics:** 128 vertex-shader compiles fail.
3. **A program-assembly entry point in the library.** The c0 reserve and the merging of globals across callees live only in `probe.sh` today; move them into `ddon-schema`/`ddon-cli`.

## Do

1. **The variants:** find where each program's key selects its static switches (the `.mfx` tables, `SST_*`, `writeSwitchStatement`). Write the entry once per key with those switches fixed, and pair each of the 3,104 programs to its entry and key, by the tables and never by name.
2. **Vertex outputs:** fix the 128 failing vertex compiles' output semantics.
3. **Program assembly:** move into the library, with rows.
4. **The proof run:** byte-identical programs of 3,104, with each failing family named.

## Rules

- **The explorer lane:** `C:/ddon-client-explorer-wt/shader-tree-1`. Run `git switch -C shader-tree-3 main` there (main is e0d6350). Push nothing.
- **Files:** `crates/ddon-schema/src/shader/**` and `crates/ddon-cli/src/shader/**`, with their tests and conformance rows.
- Follow the explorer's `AGENTS.md`. Commit no game bytes and no shader sources. Never write to the client folder. Run the CLI's `shader source` through a script (Claude Code's own check refuses the bare word).
- **Memory:** `CARGO_BUILD_JOBS=12`. Run `cargo clean` at the end.

## Gates

| Gate | Seconds |
|---|---|
| Focused tests | under 20 |
| The proof run | measure it |
| `cargo xtask check` in the lane | about 600 |

## Done

- **The handoff and receipt** go under `specs/037-client-explorer/research/shader-tree-3/`. They give:
  - programs paired and byte-identical, of 3,104;
  - the families left, each with its cause;
  - `done = "B2186"` only when every program is proven or named.
