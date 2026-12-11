Slots: none.

# Brief: plan-SHADER-HLSL-1: the shader key hash and HLSL for every PC shader program, proven by recompiling (037 B48)

Role: implementer, plan-SHADER-HLSL-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: 037 runs beside 036 by the user's order; the user wants shaders as HLSL. SHADER-EXTRACT-1 (your package, merged 9f4dab7) put every program out as a file; this package gives each one HLSL source that compiles back.

## Where you work

The kept explorer worktree `D:/ddon-client-explorer-wt/core-1`, on a new branch: `git -C D:/ddon-client-explorer-wt/core-1 switch -c shader-hlsl-1 main` (main 9f4dab7). The explorer's `AGENTS.md` is binding; its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build) with `DDON_FXC` set to the June 2010 x64 fxc. Comments state what the code is now, with no reference to the reconstructor, task ids or provenance; dev tooling lives in xtask; shared behaviour through traits, generics and macros; tests in `tests/` against the public API; a version is data and never a reason to refuse. Never push; never write into the client folders. MODEL-GLTF-EXPORT-1 runs beside you in another worktree (`model export`): touch `lib.rs` only for your subcommand line.

## What is known

MODEL-SHADER-RESEARCH-1 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/model-shader-research-1/report.md`, §2e and the closing list):

- Every PC program was built by fxc 9.29.952.3111 (the June 2010 SDK, installed at `C:/Program Files (x86)/Microsoft DirectX SDK (June 2010)/Utilities/bin/x64/fxc.exe`) with row-major packing: the CTAB flags 0x108, which `/Zpr` reproduces. Two hand-decompiled programs (the smallest ps and vs) recompile byte for byte with `/T ps_3_0 /E main /Zpr`; the bytes depend on how the HLSL declares and binds each variable (eight other declarations of one constant differ at its register index or the CTAB's Reserved field).
- The generator's names are in the CTAB: `CB<buffer>__packed<N>` for packed constants, `SS<sampler>__t<texture>` for samplers.
- The game's HLSL writer (`sShader2::convertToHLSL`, `writePacked`, `writeVertexShader`, `writePixelShader`, `writeSwitchStatement`) is declared in DWARF but has no code in the season 2 PS4 ELF, so the source cannot be regenerated from the effect file's statement trees directly.
- **The key hash has code:** `sShader2::calcShaderID(nDraw::PASS const*, nDraw::SHADER_STATE const*, unsigned int const*, unsigned int, unsigned int*)` at 0x127e170 (0x237 bytes) in the season 2 PS4 ELF (`D:/research/DDON-binaries/IDA9.3/PS4_DDON_02020005_2016_12_21/DDOORBIS.elf`; IDA's decompiled text beside it in `DDOORBIS.elf.c`, read with `rg -F 'calcShaderID'`, never whole).

## Do

1. **`calcShaderID`:** port it from that body (an ordinary function, its inputs the pass, the shader state and the defines), and prove it: every package entry's stored id reproduced from the key the effect file gives for it. Count matched of 3,104. If the inputs cannot be assembled from the files alone, say which input is missing.
2. **HLSL by decompiling the token stream:** `shader hlsl <spkg> [--program N] --out <dir>`: each program's D3D9 SM3 token stream to HLSL, declaring every constant and sampler with its CTAB name, register set, index and count in the generator's form (`register(cN)`, the packed names), the inputs and outputs by their semantics, and the instructions as HLSL statements (a maintained crate for the token decode if one exists; else your SHADER-EXTRACT-1 reader).
3. **The proof, per program:** compile the HLSL with fxc 9.29 `/Zpr` for its stage and compare: byte-identical, else instruction-identical after the CTAB (say which), else differs (the first differing token). Report the three counts out of 3,104, and the classes of difference by count.
4. **Tests** (`tests/`): the two programs the research reproduced, byte for byte (fxc present) or the HLSL text pinned (fxc absent, the compile `unavailable`); one row per instruction class the decompiler writes; refusal rows (a token it does not cover is refused by name, never guessed).

## Done

The tip with `cargo xtask check` green, the calcShaderID count, the three proof counts and the difference classes, and the handoff. Hand back the tip; the coordinator reviews and merges.
