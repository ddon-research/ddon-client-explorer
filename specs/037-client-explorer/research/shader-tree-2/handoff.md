# SHADER-TREE-2 handoff (037 B2186)

The explorer lane is `C:/ddon-client-explorer-wt/shader-tree-1`, on branch `shader-tree-2` from main ed6b9d7. Commits: 8c50890, 9044ab1 and 48762e2, all signed and not pushed.

## The count

The count is the programs fxc 9.29 `/Zpr` recompiles byte-identical, of 3,104.

Before the build I expected a rise into the tens, with the packing and register rules as the risk. The result:

- **Tree route: 7 programs** (SHADER-TREE-1 had 2): 2277, 2334, 2573, 2646, 2872, 3001 and 3072 (ps).
- **Union with the decompiler route: 10.**

The decompiler route (`shader hlsl`, rerun here) has exactly 5 byte-identical programs: 2020, 2609, 2646, 2872 and 2912. They are the 5 programs with no constants. SHADER-TREE-1's 2 (2646, 2872) are among them, so the tree route adds 5 new programs. All 5 new ones read constant buffers and samplers.

## Built (`shader source --dialect tree|d3d9`)

- `Effect::effect_source(dialect)` writes the whole file (structures, then each function with its `// global` lines) with the counts; the CLI only writes it out.
- `Dialect::{Tree, Direct3D9}` is now a parameter of `Effect::function_sources`, `function_source` and `struct_sources`. `FunctionSource.globals` is a `Vec<Global { owner, object, offset, declaration }>`.
- Direct3D 9 writes 1,810 of 1,815 functions. The 5 refused read a texture through `Load` (4) or `SampleCmpLevelZero` (1), and each refusal names the method and texture. The conformance row checks both dialects on the client.

## Rules pinned

The rows are in `crates/ddon-schema/tests/shader_source.rs`, 64 in all. Each rule below was confirmed on the client by CTAB names and registers.

1. **Packing.** A variable with `VARIABLE_ATTRIBUTE` 0x8000 that is a scalar or vector and not an array is read as `<buffer>__packed<offset/4>`. Its components start at `offset%4` and run for the variable's width: `CBFog__packed0.w`, `CBFog__packed1.yz`. `$Globals` is written as `Globals`. Every other variable keeps its own name and declaration, such as `float4x4 fViewProj`. The source of this rule is the `.mfx`'s own attribute and offset, as the CTAB names confirm (`CBFog__packed0..4`, `Globals__packedN`).
2. **Sampler naming.** A texture method on texture `t` with sampler `S` becomes `tex<dim>(S__t, …)`, with `<dim>` from the texture's `TT_` type (IDA `.h` `nDraw::TEXTURE.ttype`).
   - `Sample` with an offset becomes `uv + offset * __t__invsize.xy`, and `float4 __t__invsize` is declared (CTAB `__tMatrixMap__invsize`).
   - `SampleBias` and `SampleLevel` pass `float4(uv, 0…, x)`, and `SampleGrad` becomes `tex<dim>grad`.
3. **Declaration order, which decides the registers.** Constant buffers come first, then textures. Within each group, objects are ordered by the function's first read and then by word offset.
4. **Semantics.** `SV_Target`, `SV_Position` and `SV_Depth` become `COLOR`, `POSITION` and `DEPTH`.
5. **c0 is reserved.** Every program leaves c0 free. The probe declares `float4 __reserved0 : register(c0);`, which fxc leaves out of the CTAB because nothing reads it. This rule lives in the probe, not in the library: program assembly is not a library API yet.

**Register check.** Of the paired compiles, 60 have a program with the same constant names. With rules 3 and 5, all 60 have the same registers too. Before: 46 (first-read order, no reserve), then 57 (c0 reserved), then 58 (objects in first-read order), then 60 (buffers before textures).

## Pairing

Each technique's pass (`Pass.vs_handle` / `ps_handle`, low 12 bits) names a function object; all 300 handles are FUNCTION objects. 248 passes give 95 VS and 205 PS entry points. Compiling only those, each in its own stage, gives 141 of 299 compiles and the same 7 programs as the search over all 1,810 functions × 2 stages (144 of 3,620). The pairing replaces the search for finding entry points.

A program is one *variant* of its entry, though: 3,104 programs from 300 entries. The pairing does not yet place individual programs.

## Proof run

`research/shader-tree-2/probe.sh`, with output in `proof-paired.txt` (40 s) and `proof-all.txt` (55 s).

## What is left (B2186 not done)

1. **Static-switch variants. This is most of the 3,104.** In the compiles whose CTAB matches, the remaining differences are feature code. For example, 2658 squares its color (`mul r0, r0, r0`) or takes `sqrt` (rsq/rcp) where ours does not, and 2395 reads `v0.zw` where ours declares a second texcoord. Each program is its entry with switch values from its key, through the tree's switch statements (`writeSwitchStatement`). The next step is to read the switches a key sets: `shader_pick`'s `request_words`/`shader_id` already pairs material keys to package entries. Then compile each variant with its switch values.
2. **Vertex output semantics.** 128 VS compiles stop at "must write all four components of POSITION", with more at `WorldNormal`, `Direction`, `VertexColor` and similar outputs. DX10 user semantics need SM3 registers, likely TEXCOORDn in declaration order, and an output `Position` that is not `SV_Position` must be renamed. The writer's mapping is not recovered.
3. **Functions with a semantic on a void or inout argument.** `FDissolve` (32 compiles) and `FVertexDisplacement`: SM3 drops the semantic on a non-entry function.
4. **Overloads called with the wrong arity** (`FViewProj`, 12), and **`Load` / `SampleCmpLevelZero`**, which have no SM3 form here (5 functions).
5. **Pinned only by the probe:** the c0 reserve and the program assembly (structures, then globals merged across callees, then callees first, then the entry). The next step is a library or CLI program-assembly entry point.
