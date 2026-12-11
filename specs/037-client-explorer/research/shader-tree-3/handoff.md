# SHADER-TREE-3 handoff (037 B2186)

The explorer lane is `C:/ddon-client-explorer-wt/shader-tree-1`, on branch `shader-tree-3` from main e0d6350. Commits 3abdfb3, 6d140cb and b045ae1, signed and not pushed. The lane's `cargo xtask check` has not passed: its one full run stopped only at ddon-cli coverage, 79.7%. b045ae1 moves the pass-stage enumeration into ddon-schema (`Effect::pass_stages`, `PassStage`, `Stage`, `Effect::name_of`, with 4 rows) to fix that. The rerun could not start: under cargo, rustc exits 0xc000012d (commitment limit). Run `cargo xtask check` in the lane first.

## The count

The count is the programs fxc 9.29 `/Zpr` recompiles byte-identical, of 3,104. It moved by **0**: the tree route still gives 7, and with the decompiler route's 5 the union is still 10.

- **Paired by the package's table: 15 stage programs of 3,104** (8 shaders of 6,738; 270 requests of the 7,860 table entries). Of those 15, 2 are byte-identical (2646 and 2872), 6 compile and differ, and 7 do not compile.
- **The library's program assembly reproduces SHADER-TREE-2's probe exactly**: 299 programs written (1 refused), 141 of 299 compile, and the same 7 byte-identical (`proof.sh`, 3 s).
- **Slot variants**: each pass stage under the draw's 30 slot choices (skinning 5, G-buffer encoding 3, colour space 2) gives 432 distinct programs. 155 compile, and the byte-identical programs stay at the same 7 (`variants.sh`, `st3_variants.rs`).

## Built

- **`Effect::program_writer().program(entry, &States)`** (`ddon-schema`, `shader/source/program.rs`) writes one Direct3D 9 file per program: `RESERVED_C0`, every structure, the globals of all the functions merged in declaration order, then each callee before its caller with the entry last.
- **Slot resolution.** A call to a function slot names the function the slot's state `crc` sets (`Effect::slot_function`: its index bits, when they name a function; otherwise the slot itself). This is how `sShader2::addShaderCRC` follows the slot.
- **`FunctionSource.callees`**: each function's calls, after slot resolution. The walk follows these calls, not `depends`. `depends` leaves out direct calls: walking it gave 39 `undeclared identifier 'initMaterialContext'` errors.
- **`shader programs <mfx> --out DIR`** (`ddon-cli`) writes each pass's vs and ps program at the default states, with `programs.tsv` (file, entry, target, technique, pass).
- **Rows.** `ddon-schema/tests/shader_source.rs` has 9 new rows: the slot at its default, set to another function, set with id bits, set to a non-function, and mutual calls written once. `ddon-cli/tests/shader_source.rs` has 3 new rows for `shader programs`: an effect with no technique, garbage, and an absent file. The conformance row is `every_pass_stage_writes_as_a_program` (496 pass stages, 299 written, 1 refused).

## What is left, by cause (B2186 not done)

1. **Pairing by the table needs the material's states.** A program has no key of its own: every `SHADER_CODE.crc` in `root.spkg` is 0 (`st3_probe.rs`). The only key is the `SHADER_TABLE` id, a hash of the whole request. The draw's slot choices × the 75 input sets × `encode_targets` 0..63 reach 270 requests of 7,860 (`st3_pair.rs`). The rest come from each material's function states and texture states. A texture state's crc is its texture's `getCRC` (format decode mode, sRGB bit). The next step is a harvest of every `.mrl` (function and texture states) and the formats of their textures, walked through `request_words` against the table.
2. **The request's head and texture states change the code, beyond the slots.**
   - The same stage text is proven for two different vertex programs (0253 and 1440, `proven.tsv`). The input layout changes the vertex program, so the writer adds input decoding by layout.
   - Texture `getCRC` modes (sRGB `0x80`, decode modes) plausibly give the colour squaring and `sqrt` that SHADER-TREE-2 saw in 2658. 2658 is table-paired here and differs.
   - Neither rule is in the `.mfx`.
3. **Vertex outputs are packed by the writer.** Every one of the 1,692 vertex programs declares its outputs as `position o0`, full `float4` `texcoordN` registers, and for 1,213 of them `color o1.xy` (`outsig.py`: 19 output signatures). Struct members of other widths (`float3 wnormal : WorldNormal`, `float2 uv_primary : UV_Primary`) are therefore packed into float4 interpolators. The member-to-register map is not in the `.mfx`, so renaming the semantics alone cannot give the programs' bytes. It needs the client's DX9 writer (DDO.exe, IDA). The 128 failing vertex compiles keep this cause.
4. **The other compile failures are unchanged from SHADER-TREE-2:**
   - a semantic on a void function (`FDissolve`, `FVertexDisplacement`);
   - overload arity (`FViewProj`, `sampleDepth`);
   - `Load` / `SampleCmpLevelZero` (5 functions; 1 pass entry, `VS_GSDOFFilter`).

## The scripts (`research/shader-tree-3/`)

- `programs.sh`: extracts `root.spkg`'s programs with their disassembly.
- `proof.sh` with `compile.py`: `shader programs`, then compile and match.
- `variants.sh` with `proven.py`, and `st3_variants.rs`: the slot variants and the table-proven pairs. Copy it into `crates/ddon-cli/examples/` to run it.
- `st3_pair.rs`: the table reach of the draw's choices.
- `outsig.py`: the vertex output signatures.

## Proof output

proof.sh (3 s): `496 pass stages: 299 programs written, 1 refused`; `compiled 141 of 299`; `programs byte-identical 7` (2277, 2334, 2573, 2646, 2872, 3001 and 3072, all ps).

variants.sh (about 5 s): `programs written 432`; `compiled 155 of 432`; `byte-identical 7`; `proven stage programs 15 {'differs': 6, 'not compiled': 7, 'byte-identical': 2}`.
