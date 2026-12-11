Slots: none.

# Brief: plan-HLSL-1: `shader hlsl`'s compile bound, loop names and expressions (037 B57, B60, B56)

Role: implementer, plan-HLSL-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: shaders to source and back, for modding (the user, 2026-12-01). SHADER-HLSL-1 (312e178) decompiles all 3,104 root programs and recompiles each with fxc 9.29.952.3111 `/Zpr`. The results:
- 5 byte-identical;
- 128 instruction-identical;
- 2,548 differ, 1,549 of them first at a `def`;
- 423 hit the 30-second compile bound in the conformance run, against 20 in a solo run.

The user's sample shows two more problems: X3078 warnings from two loops sharing a counter (program 1, lines 62 and 86), and a `cmp` that recompiles to a `mov` (program 2000, instruction 8).

## Where you work

**After CRATES-1 has merged**, in the kept explorer worktree `D:/ddon-client-explorer-wt/model-vertex-1` (after MODEL-IMPORT-FOLLOWUPS-1) or `core-1` (after TEXTURE-RESOLVE-1), whichever is free first. Make a new branch `hlsl-1` from main, and use that worktree's target rule. Scratch goes under `C:/ddon-dwarf-reconstructor-rust/target/scratch/hlsl-1/`. fxc is `C:/Program Files (x86)/Microsoft DirectX SDK (June 2010)/Utilities/bin/x64/fxc.exe`, given through `DDON_FXC` or `--fxc`.

The explorer's `AGENTS.md` is binding, and its gate is `cargo xtask check` plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build). Comments state what the code is now, with no reference to the reconstructor, task ids or provenance. Tests drive public entries. Never push; never write into the client folders.

## Do

The steps run in this order, because each one's count is the next one's baseline.

1. **B57, the bound:**
   - Each program spawns its fxc from an unbounded `par_iter` (`ddon-cli/src/shader/hlsl.rs`); the limit is `COMPILE_LIMIT` (`shader/disasm.rs:9`).
   - Measure the timeouts with the number of concurrent fxc runs capped at a few values. Name them, for example 4, 8, 16 and unbounded. Run it inside the conformance run, where the 423 came from.
   - Set the cap, or the bound, so that no program times out there. The cap is an argument with a default; it is not a sleep or a retry.
2. **B60, the loop names:**
   - Two loops of one scope share `i{depth}` (`shader_package/hlsl/statement.rs`, the `38` arm). Give each loop its own counter: a number per function, not per depth.
   - Count the programs whose `.hlsl.err` is not empty, before and after. After, none holds X3078.
3. **B56, the expressions:**
   - First record the verdict classes over the 3,104, with step 1's bound in place. `shader hlsl` prints them through `verdict.class()`.
   - Then recover source-level expressions:
     - fold `mul` and `add` chains into `mad`;
     - merge swizzles and write masks;
     - write literals as typed constants in the expression rather than `def` registers.
   - Find whether the `-0.0` literal or the select's fold turns program 2000's `cmp` into a `mov`.
   - Count byte-identical and instruction-identical again, and each class before and after. A class that grows is named, with its reason.
4. **Tests:**
   - `crates/ddon-client/tests/shader_hlsl.rs`: synthetic token streams, one rstest row per folding rule and per loop shape;
   - one test for the cap's argument through the CLI.

   No test needs fxc unless it is marked `unavailable` without it.

## Files

`crates/ddon-client/src/shader_package/hlsl.rs`, `crates/ddon-client/src/shader_package/hlsl/{statement,decode}.rs`, `crates/ddon-cli/src/shader/{hlsl,disasm}.rs`, `crates/ddon-cli/src/shader.rs` (the argument only), `crates/ddon-client/tests/shader_hlsl.rs`, `crates/ddon-cli/tests/shader_programs.rs`, `crates/ddon-cli/tests/conformance/shader.rs`. The paths are as they stand after CRATES-1.

## Done

- 0 compile timeouts in the conformance run (B57).
- 0 `.hlsl.err` files with X3078 (B60).
- The verdict classes before and after, with byte- and instruction-identical counts against 5 and 128 (B56), and the `cmp` class explained.
- `cargo xtask check` green, and the handoff.

Hand back the tip; the coordinator reviews and merges.
