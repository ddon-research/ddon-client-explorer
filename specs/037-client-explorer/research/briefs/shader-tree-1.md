Slots: none.

# Brief: plan-SHADER-TREE-1: the shader functions' statement trees decoded and printed as HLSL, proven by fxc byte equality (037 B2186)

Role: implementer, plan-SHADER-TREE-1. Backlog B2186 (037). Size L. Time box: 3 hours. At 2 hours 45, commit and end with a handoff (`cut short: …` with what is left).

IDA: none.

## Why

The user asked for a "clean deterministic way to fully reconstruct the shader source". SHADER-SOURCE-0 (`specs/037-client-explorer/research/shader-source-0/report.md`, read it whole: 7 KB) found the game's HLSL writer absent from every binary at hand. Its vocabulary survives, though:
- the PC season 3 tables `nDraw::FUNCTION_INFO` (109), `OP_INFO` (52, with precedence, right-to-left and link type) and `STATEMENT_ATTRIBUTE_INFO` (17), in `pc-s3-writer-tables.tsv`;
- the PS4 `sShader2` string pool (250 strings), in `ps4-sshader2-string-pool.tsv`;
- the tree types from DWARF: 11 `ST_*` structs, `STATEMENT_TYPE`, `SQ_BASE` with 7 `SQT_` kinds, and `writeStatement::BUSF`.

**The route** is to rebuild the writer from the `.mfx` trees and prove each program by fxc 9.29 `/Zpr` byte equality.

**The count:** programs recompiled byte-identical, of 3,104 (today 5, from bytecode). State the change you expect before you build.

## Do

1. **Decode** `pstatement` for the 1,815 functions into typed `ST_*`/`SQ_*` values. `crates/ddon-schema/src/shader/function.rs` already reads the pointer. First settle the report's unverified point: are the expression sequences stored in infix or postfix order? Every function's tree must decode, with none refused; a refusal is named with its node.
2. **Print** in this order of rules, each pinned by a test row:
   1. precedence and parentheses from `OP_INFO`;
   2. intrinsic spellings by id from `FUNCTION_INFO`;
   3. the packed constant-buffer naming (`CB…__packedN`) and its order, which the CTAB confirms;
   4. sampler naming (`SS…__t…`);
   5. static switches (`SST_FLOAT_ONE`/`ZERO`).
3. **Prove** on the 5 programs that already recompile byte-identical and on the smallest programs MODEL-SHADER-RESEARCH-1 decompiled by hand. Then measure every program you can match to its function and state. `calcShaderID` reproduces 0 ids, so match by search: compile the candidates and compare the bytes. Find the explorer's existing fxc route with `rg -n fxc` in the explorer before writing one.
4. **Expose** it as a `shader` subcommand or an option on the existing `shader hlsl` (`crates/ddon-cli/src/shader/hlsl.rs`), following the explorer's CLI rules.

## Rules

- **The explorer lane:** `C:/ddon-client-explorer-wt/shader-tree-1` on branch `shader-tree-1` from explorer main 34c3f3d. The coordinator made it; work only there, and push nothing.
- **Files:** `crates/ddon-schema/src/shader/**` and `crates/ddon-cli/src/shader/**` with their tests and conformance rows. `crates/ddon-gui/**` belongs to GUI-0, which runs in the D: lane.
- Follow the explorer's `AGENTS.md`: comments say what the code does, with no reconstructor references; dev tooling stays out of the product crates; tests go through the public API.
- No game bytes and no shader sources in commits: tests take the client from `DDON_CLIENT_DIR` (`D:/DDON_02030004/nativePC`) or use synthetic trees. Never write to the client folder.
- **Memory:** `CARGO_BUILD_JOBS=12`. Run `cargo clean` at the end: C: is under 150 GB free.

## Gates

| Gate | Seconds |
|---|---|
| Focused tests | under 20 |
| The proof run over the matched programs | measure it |
| `cargo xtask check` in the lane | about 600 |

## Done

- **The receipt and handoff** under `specs/037-client-explorer/research/shader-tree-1/`, committed on your reconstructor worktree's branch. They give:
  - the decode coverage, of 1,815 functions;
  - the rules pinned;
  - the programs byte-identical, of 3,104, and how many were matched;
  - what is left;
  - `done = "B2186"` only when every program is matched and proven, or each one left is named.
