Slots: none.

# Brief: plan-SHADER-EXTRACT-1: `shader extract` and `shader replace` for the shader package (037 B42)

Role: implementer, plan-SHADER-EXTRACT-1. Time box: 2 hours. At 1.75 hours, commit and end with a handoff.

IDA: none.

Usage: 037 runs beside 036 by the user's order; the user wants shaders in common formats and HLSL. This is the step before HLSL (SHADER-HLSL-1): every program out of the package as a file the standard tools read, and back in.

## Where you work

The kept explorer worktree `D:/ddon-client-explorer-wt/core-1` (its target/ on D is warm), on a new branch: `git -C D:/ddon-client-explorer-wt/core-1 switch -c shader-extract-1 main` (main has MOD-FORMAT-1, MODEL-VERTEX-1, MOD-PACK-1). The explorer's `AGENTS.md` is binding; its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build). Comments state what the code is now, with no reference to the reconstructor, task ids or provenance; dev tooling lives in xtask; shared behaviour through traits, generics and macros; tests in `tests/` against the public API; every season 2 client file reads and writes back, a version being data and never a reason to refuse. Never push; never write into the client folders. MODEL-GLTF-EXPORT-1 runs beside you in the model-vertex-1 worktree (a `model export` command): add your own command module, and touch `lib.rs` only for your subcommand line.

## What exists

SHADER-1 (merged 9a98aa3) reads rShader2 (`.mfx`) and rShaderPackage (`.spkg`) byte for byte. MODEL-SHADER-RESEARCH-1 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/model-shader-research-1/report.md`, §2d and the closing list): `sa/DX9/root.arc` holds `sc\DX9\root.spkg` with 1,692 `vs_3_0` and 1,412 `ps_3_0` programs (3,104 distinct, each with a CTAB); `fxc /dumpbin`, modern or the June 2010 SDK's (`C:/Program Files (x86)/Microsoft DirectX SDK (June 2010)/Utilities/bin/x64/fxc.exe`, 9.29.952.3111), disassembles them.

## Do

1. **`shader extract <spkg> --out <dir>`:** each program as `<index>_<vs|ps>_<offset>.vso`/`.pso` (the D3D9 token stream exactly as stored), plus `programs.json`: index, kind, size, the CTAB's constants (name, register set, index, count) and the effect file's technique and pass that reference it where the package says. Disassembly: with `--disasm`, run `fxc /dumpbin` when it is on PATH or named by `--fxc`, writing `.asm` beside each; otherwise each program's disassembly reads `unavailable` in the JSON, never an error.
2. **`shader replace <spkg> <index> <file> --out <spkg>`:** the program's bytes replaced, the package's offsets and sizes laid out again; a file that is not a D3D9 token stream of the same kind is refused by name.
3. **Tests** (`tests/`): extract then repack reproduces the package byte for byte; a replaced program reads back as the new bytes and every other program is unchanged; the refusals; the CTAB parse on a fixture program. One case table.
4. **Conformance:** every `.spkg` in the client: extract then repack byte-identical, the program counts by kind, and with fxc present, how many disassemble.

## Done

The tip with `cargo xtask check` green, the counts, and the handoff. Hand back the tip; the coordinator reviews and merges.
