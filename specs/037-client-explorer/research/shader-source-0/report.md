
- **The writer's code is absent.** The PC 2.3 `DDO.exe` is packed, and in the readable season 3 PC dump the writer's code is gone, as it is on PS4. Its lookup tables survive in that dump but nothing references them.
- **Those tables, with the PS4 DWARF and string pool, define the writer's vocabulary.** The tree node types, the intrinsic ids and names, the operators with their precedence and associativity, the attributes, and the type and qualifier spellings are all known.
- **Source route:** rebuild the writer from the trees and prove it program by program with fxc 9.29 `/Zpr`. First package: SHADER-TREE-1.
- **GUI route:** translate the SM3 bytecode straight into naga IR. Of the routes compared, it alone takes all 3,104 programs deterministically.
- **DXVK:** current DXVK has no option to read a replacement SPIR-V. It would need a small fork, or Mesa's `MESA_SPIRV_READ_PATH` on Linux.

## 1. Is the writer present? No

All counts are in `evidence.tsv`.
- **PC 2.3 `DDO.exe`** (sha256 prefix `b36a542d314e`): `rg -a -c` gives 0 for `CB__packed`, `SS__t` and `convertToHLSL`, and also 0 for `mTraceHLSLCode` and `[SHADERKEY]`. It is packed: two `.text` sections, and only the import names are readable. `D:/research/DDON-binaries/PC/DDO_v2.3.0.exe` is the same file.
- **The season 3 dump `2022_01_29_DDO_DUMP_FIX.exe`** (`f1c974d0e529`, IDA input SHA-256 matches), opened in a private copy `target/ida/pcshader0`:
  - The three strings: 0 each. The format strings a writer would need (`register(c%d)`, `float%d`, `%s__packed`, `struct %s`, `cbuffer `): 0 each.
  - `D3DXCompileShader` has one caller chain, ending in `cBrowserPC::initialize`. It compiles the browser overlay's two inline vs_2_0/ps_2_0 shaders, not anything in `sShader2`.
  - The one use of `__packed` (`sub_1573680`, 552 B) looks a parameter up by name. It reads the writer's names; it does not write them.
- **Three tables survive in the dump as data nothing references** (`pc-s3-writer-tables.tsv`):

| Table | Rows | Matches in the PS4 DWARF |
|---|---|---|
| `nDraw::FUNCTION_INFO` | 109 | ids match `FUNCTION_TYPE` (`FT_ABS`=2 … `FT_RESTART_STRIP`=0x6D) |
| `nDraw::OP_INFO` | 52 | optype matches `OPERATOR_TYPE`; each row also has priority, right-to-left and link type |
| `STATEMENT_ATTRIBUTE_INFO` | 17 | matches `STATEMENT_ATTRIBUTE_TYPE` (the game spells one `forcecace`) |

  A byte scan of both `.text` sections, `.rdata` and `.data` found 0 code references into these tables.
- **PS4:** LLM-SPEND-32 showed the code was stripped, but the `sShader2` string pool survives: 250 strings (`ps4-sshader2-string-pool.tsv`). They include type names, qualifiers written with their trailing space (`nointerpolation `, `row_major `), the `sampler2D `/`Texture2D ` declarators, the `SV_` semantics and the `gl_FragCoord.*` replacements.
- **The trees, from the DWARF (via IDA's `.h`):** 11 `ST_*` statement structs, `STATEMENT_TYPE` (14 values) and `sShader2::writeStatement::BUSF` (immediates as bool/u32/s32/f32). `ST_EXPRESSION` holds token sequences (`SQ_BASE`, 7 `SQT_` kinds), and `OP_INFO`'s precedence turns them into infix with the right parentheses.

## 2. Recommended source route (step 3)

Derive the writer from the trees, with every naming rule taken from the tables above, and prove each program by fxc byte equality.

First package, SHADER-TREE-1:
- (a) Decode `pstatement` for the 1,815 functions into typed `ST_*`/`SQ_*` values. The explorer's `shader/function.rs` already reads the pointer.
- (b) Print them using `OP_INFO` precedence and the `FUNCTION_INFO` and attribute names.
- (c) Write the declarations with the `CB…__packedN` / `SS…__t…` naming the CTAB confirms.

The first rules to pin:
1. Precedence and parentheses, from `OP_INFO`.
2. Intrinsic spellings, by id.
3. Packed constant-buffer naming and its order. This decides register allocation.
4. Sampler naming.
5. Static switches (`SST_FLOAT_ONE`/`ZERO`, `writeSwitchStatement`).

Programs to pin them: the 5 that already recompile byte-identical and the smallest ones decompiled by hand in MODEL-SHADER-RESEARCH-1. I did not pick program ids. The count this moves is byte-identical programs out of 3,104 (today 5, from bytecode).

**Main risk:** knowing which function and shader state produced each program. `calcShaderID` reproduces 0 of 3,104 ids. Until it does, each program has to be matched by search, compiling candidates and comparing bytes.

## 3. The GUI's shader route

- **DXC `-spirv`:** DXC's own porting guide deprecates `tex2D`/`sampler2D`, so the SM3 dialect would first have to be ported to `Texture2D`/`SamplerState`.
- **Clang HLSL:** its HLSLSupport page names DXIL and SPIR-V as targets, and ExpectedDifferences says it aims at "HLSL 2021 as implemented by DXC". Neither page mentions DXBC or SM2/3, so Clang does not cover this dialect.
- **shaderc:** its HLSL front end is being dropped.
- **Recommended: our own SM3 bytecode → `naga::Module`**, handed to wgpu as naga IR or WGSL. `shader hlsl` already parses all 3,104 programs with none refused, so this route covers all of them by construction, needs no outside compiler and is deterministic. Its gate: naga validates 3,104 of 3,104.
- **DXVK:** current master's `dxvk_shader.cpp` only has a getter for `DXVK_SHADER_DUMP_PATH`, and `d3d9_shader.cpp` only dumps the SM3 bytes (`.sm3_dxbc`), now through dxbc-spirv (DXVK 3.0). There is no read option. A small fork could load a SPIR-V keyed by the shader key. On Linux, Mesa's `MESA_SPIRV_READ_PATH` (keyed by the SPIR-V's BLAKE3 hash) already replaces shaders at the driver.
- **`D3DDisassemble`** (`d3dcompiler_47`, Windows): a usable in-process disassembly oracle. I did not test it on SM3; measure it on the 3,104 programs.

## 4. The decompilers

Full rows in `decompilers.tsv`.

| Project | Target | Licence |
|---|---|---|
| AndresTraks/HlslDecompiler | SM1–5 and fx_2_0 effects; SM3 yes | MIT |
| etnlGD/HLSLDecompiler | DXBC SM4/5 (3Dmigoto) | MIT |
| YYadorigi/HLSL-Decompiler | DXBC, DXIL, SPIR-V | none: all rights reserved |
| iw4x-community/dexilifier | DX9 compiled shaders | GPL-3.0 |
| aizvorski/dx-shader-decompiler | SM3 | GPL-2.0, stale since 2015 |

- **AndresTraks** is the reference for the 2,548 programs that still differ: it has an instruction-per-statement mode like ours, and structure recovery.
- **dexilifier**'s detection of variants of one master shader matches our 3,104 programs from 1,815 functions. Its licence allows taking ideas only, not code.

## Not verified

- Whether the PC 2.3 exe, once unpacked, holds the writer. Only the season 3 dump could be read.
- Whether `D3DDisassemble` accepts SM3 bytecode.
- Whether the expression sequences are stored in infix or postfix order.

## Questions for you

1. Do you have an unpacked PC 2.3 dump, or another MT Framework binary from a development build (tools or editor) that might keep the writer?
2. Is a GUI route that does not go through HLSL (bytecode → naga) acceptable, with HLSL kept for source and mods?
3. Should a DXVK fork with replacement SPIR-V be in scope, or is the SM3 route on the stock game enough?

Files are in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/shader-source-0/`:
- `evidence.tsv`
- `pc-s3-writer-tables.tsv`
- `ps4-sshader2-string-pool.tsv`
- `decompilers.tsv`
- `scripts/strings_at.py`
- `scripts/pool_tsv.py`

IDA copy: `C:/ddon-dwarf-reconstructor-rust/target/ida/pcshader0/2022_01_29_DDO_DUMP_FIX.exe.i64`, read only, no changes.
