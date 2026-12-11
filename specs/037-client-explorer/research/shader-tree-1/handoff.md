# SHADER-TREE-1 handoff (037 B2186)

Explorer lane `C:/ddon-client-explorer-wt/shader-tree-1`, branch `shader-tree-1` from main 34c3f3d: ff567b2, ac41cee, 303d88f (signed, not pushed).

## The count

The lead count is programs recompiled byte-identical, of 3,104. Expected change, stated before the build: 0 to a few. The decode and the writer were the deliverable, and the CB/sampler naming was the open risk.

Moved: the tree route proves **2 programs** byte-identical through fxc 9.29 `/Zpr` (`2872_ps_006d5278`, `2646_ps_00645a64`). 9 functions were matched to them by search over all 3,104 programs. Both programs take no constants, and this route found no program outside that class. Whether they are among the 5 from the decompiler route was not checked.

## What was built

- **`ddon-schema` shader `statement.rs`.** `pstatement` decodes into typed `Statement` (ST_ BLOCK…DISCARD, plus `Empty` for a null child) and `Sequence` (SQ_ 1–14) values, in both layouts. A refusal names the statement's offset and the field.
  - **Decode coverage: 1,815 of 1,815 functions.**
  - **Sequences are postfix.** This is settled by stack balance over every expression.
  - `SQ_OPERATOR.argument_num` is 0, so arity comes from the operator.
  - `?:` is `OP_QUESTION(cond, OP_COLON(a, b))`.
  - `SQ_FUNCTION.function` and `SQ_VARIABLE.cbuffer` are effect object indexes, where `cbuffer` 0 is a local.
  - `SQ_MFUNCTION` pops its arguments and the object.
- **`function.rs`.** `Effect::function_bodies()` gives `FunctionBody` (ret, locals with arguments first, immediates, statement). The variable records are read in place, with their annotations and values.
- **`source.rs` + `source/expression.rs`.**
  - `Effect::function_sources()` returns `FunctionSource { text, unresolved }`, and `Effect::struct_sources()` returns each structure.
  - `intrinsic_name()` names each intrinsic.
  - 1,815 of 1,815 functions are written, and none is left unresolved.
- **CLI.** `shader source <mfx> --out <file> [--layout]` writes the structures and then the functions, and prints the counts and each refusal.

## Rules pinned (crates/ddon-schema/tests/shader_source.rs, 53 rows, both layouts)

- **Precedence from OP_INFO.** A looser operand is parenthesized. A tie is parenthesized on the right for left-to-right operators and on the left for assignments.
- **Operators.** Prefix and postfix operators, and `?:`.
- **FUNCTION_INFO names.** id 1 is unnamed, 2 is `abs`, 45 is `max`, 96 is `Sample`, 109 is `RestartStrip`, and 0 and 110 are none.
- **Literals.** `SST_FLOAT_ONE` and `SST_FLOAT_ZERO` are `1.0` and `0.0`. A negative immediate binds as a prefix.
- **Access.** Swizzles are `xyzw`. Matrix elements are `_mRC`.
- **Calls and casts.** Effect function calls, structure casts and members.
- **Structure declarations.**
- **Refusals.** Each one names its node.

The conformance row (crates/ddon-cli/tests/conformance/shader.rs) checks 1,815 of 1,815 on the PC client. The CLI rows (tests/shader_source.rs) cover a synthetic effect file, a file that is not an effect file, and an absent file.

## Proof run

`research/shader-tree-1/probe.sh` + `match.py` → `match.txt`, 14 s.

1. `shader source` writes the functions.
2. Each function is compiled as entry point, as both vs_3_0 and ps_3_0, after all structures and its transitive callees.
3. Each output's SHA-256 is matched against the 3,104 programs that `shader extract` wrote from `sa/DX9/root.arc`.

Result: 36 of 3,630 compile, and 2 programs match.

## What is left (B2186 not done)

1. **Global declarations.** Every other compile stops at an undeclared global: textures `tBaseMap` and `tShadowMapCombineN`, constants `fCameraPos` and `fViewProj`. The rest of the brief's rule list follows from this:
   - the `CB…__packedN` packing and its order;
   - the sampler naming `SS…__t…`;
   - the CTAB's register order.

   These rules are not built, so they are not pinned. The next step is writing each CBUFFER's variables and each texture and sampler object, then checking the register binding against each program's CTAB. The `shader extract` listing already has it.
2. **Entry points that are not functions as written.** 64 compiles fail with "function return value missing semantics", for example FSampleCount. These are helpers, not entry points. Static switches and techniques' pass entry selection (which function a pass binds, with which switch values) are not read. That pairing would replace the search.
3. **Matching.** The search compiles every function, but a program's key-to-entry pairing (`calcShaderID`) is still unknown.
4. **Not checked.** The 5 programs from the decompiler route.

Lane `cargo xtask check`: see receipt measured.
