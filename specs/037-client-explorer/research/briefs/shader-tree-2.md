Slots: none.

# Brief: plan-SHADER-TREE-2: the shader source's global declarations, so the written functions compile and match by fxc (037 B2186)

Role: implementer, plan-SHADER-TREE-2. Backlog B2186 (037). Size M. Time box: 2 hours 30. At 2 hours 15, commit and end with a handoff (`cut short: …`).

IDA: none.

## Why

SHADER-TREE-1 (explorer ed6b9d7; handoff `specs/037-client-explorer/research/shader-tree-1/`) decodes all 1,815 functions of `DDOShaderPackage.mfx` and writes them as HLSL (`shader source`). Of 36 compiles, 2 programs match byte for byte: **every other compile stops at an undeclared global**. SHADER-SOURCE-0's rules 3 and 4 are left:
- the packed constant buffers (`CB…__packedN`) and their order, which decides register allocation;
- the samplers' naming (`SS…__t…`).

Both are checked against each program's CTAB. Pairing techniques to programs, to replace the search, is the third piece.

**The count:** programs recompiled byte-identical by fxc 9.29 `/Zpr`, of 3,104 (5 known from bytecode; SHADER-TREE-1 matched 2, not checked against those 5). State the expected change before you build.

## Do

1. **Declarations:** write the effect's global variables, constant buffers and samplers from the `.mfx` tables, with the `CB…__packedN` / `SS…__t…` naming the CTAB confirms. Pin the packing order and the register assignment with rows, checked against the CTAB of programs that already compile.
2. **Pairing:** pair each technique's pass with its programs from the `.mfx` (shader state and function ids). Measure how many of the 3,104 the pairing places, and fall back to the search for the rest.
3. **The proof run:** compile each paired program's function with its globals, and count the byte-identical programs, of 3,104. Say whether SHADER-TREE-1's 2 are among the 5 known.

## Rules

- **The explorer lane:** `C:/ddon-client-explorer-wt/shader-tree-1`. Run `git switch -C shader-tree-2 main` there (main is ed6b9d7). Push nothing.
- **Files:** `crates/ddon-schema/src/shader/**` and `crates/ddon-cli/src/shader/**`, with their tests and conformance rows.
- Follow the explorer's `AGENTS.md`. Commit no game bytes and no shader sources. Never write to the client folder.
- guard_bash refuses the bare word `source` in a command line (filed as a backlog item); keep running the CLI through a script, as `probe.sh` does.
- **Memory:** `CARGO_BUILD_JOBS=12`. Run `cargo clean` at the end.

## Gates

| Gate | Seconds |
|---|---|
| Focused tests | under 20 |
| The proof run | about 14, more with pairing |
| `cargo xtask check` in the lane | about 600 |

## Done

- **The handoff and receipt** go under `specs/037-client-explorer/research/shader-tree-2/`. They give:
  - the declarations' rules pinned;
  - programs paired;
  - programs byte-identical, of 3,104;
  - what is left;
  - `done = "B2186"` only when every program is matched and proven or named.
