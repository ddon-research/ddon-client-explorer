Slots: none.

# Brief: plan-SHADER-1: rShader2 (`.mfx`) and rShaderPackage (`.spkg`) in binrw, both layouts (037 B40)

Role: implementer, plan-SHADER-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: the user, 2026-12-01: "If we want to be able to adapt / modify model files and shaders we need to also be able to support exporting all necessary files to commonly supported shader and 3d model formats back and forth … We should also check back if the original shader code can be recovered and compiled"; and on the PS4 season 3 build: "that might help checking our parsing easier. But ultimately we have to deal with the PC version."

## Where you work

A new explorer worktree: `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/shader-1 -b shader-1 main` (main is at 20e7ab2). Work only there, with absolute paths; never push. **Disk:** build with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/shader-1` in every cargo and xtask call, never a target/ on D; scratch and copies only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/shader-1/`. The explorer's `AGENTS.md` (Architecture, Writing, Tests, Coverage, Never) is binding; its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build).

The user's rules, as they stand in that AGENTS.md: comments state what the code is now, with no reference to the reconstructor, "witnesses", task ids or provenance; dev tooling lives in xtask, never a product crate; shared behaviour through traits, generics and macros rather than per-class copies; tests in `tests/` against the public API; every season 2 client file reads and writes back, a version being data and never a reason to refuse.

MOTION-1 (`sound-1`), XFS-1 (`core-1`), TEXTURE-1 (`texture-1`) and SNGW-1 (`sngw-1`) run beside you. Shared files (`catalog.rs`, `core/*`, `ddon-client-derive`, `ddon-cli/src/{docs_check,fields,document}.rs`, `tests/conformance.rs`, `tests/catalog.rs`): keep your changes there small and additive; whichever branch merges second merges main first.

## Why

MODEL-SHADER-RESEARCH-1 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/model-shader-research-1/report.md`, §2a, §2d, §2f; its scripts `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/model-shader/{mfx_objects,spkg_programs,mod_survey,ps4_spkg}.py`) measured both files. The DWARF headers are the authority: `D:/ddon-data-s2/recompilation/src/XFramework/{rShaderPackage.h,rShader2.h,nDrawShader.h,nDrawInputLayout.h,sShader2.h,nDraw.h}`; the client docs page `D:/ddon-data-s2/docs/explanation/architecture/rendering/shaders.md` describes them.

- `.mfx` (PC: `D:/DDON_02030004/nativePC/usershader/DDOShaderPackage.mfx`, 1,315,517 bytes, major 0x4035, minor 33, `shader_version` 0x4363cdf4): 2,905 objects (FUNCTION 1,815, STRUCT 247, CBUFFER 202, TEXTURE 196, BLEND 138, INPUTLAYOUT 118, TECHNIQUE 70, SAMPLER 56, DEPTHSTENCIL 40, RASTERIZER 21, SAMPLERCMP 1, null 1). An input layout is `nDraw::OBJECT` (0x18), `element_num` u16, `stride` u16, a zero word, then `element_num` × (`sname` u32, bits u32: sindex:6, format:5, count:7, start:4, offset:9, instance:1).
- `.spkg` (PC: `sa/DX9/root.arc` → `sc\DX9\root.spkg`, 8,323,384 bytes; also `launcher.spkg`): `SPK\0`, `shader_version`, version 36, counts (6,738 shaders, vs 1,692, ps 1,412, gs 0, ia 75, 7,860 table entries, 14,333 resources), `body_offset` + `body_size` = file size; the `CORE` offsets are relative to the core's start (0x24); `SHADER_CODE.pcode` points at a program, `codesize` = `bits >> 10`, `crc` 0 in every entry. The body is 3,104 distinct D3D9 SM3 token streams (each ends at 0x0000FFFF) covering all 7,698,644 bytes.
- PS4 season 3 (evidence for the layout, never the target): `D:/research/DDON-binaries/PS4/PS4DDO/CUSA02053-app/nativePS4/usershader/` (`.mfx` with u64 pointers, the same 2,905 objects) and its `root.arc` (`sc\PS4\root`, SPK v36, `OrbShdr` containers). Read in place, never copy to D.

## The work

1. **rShader2** as a `Resource` with PC and PS4 layouts (the pointer width), versions as variants plus `Unknown { version, bytes }`: the header, the string pool, the object table; INPUTLAYOUT and CBUFFER objects decoded (elements, variables with their offsets), every other kind kept as bytes for now (a declared gap, named in the module text). Its writer recomputes offsets and the string pool.
2. **rShaderPackage** the same way: header, `CORE` tables (shaders, input layouts, the program lists with `pcode`/`codesize`), resources, and the body as the programs it holds, so a program can be replaced and the package written again with recomputed offsets.
3. **Conformance:** the PC `.mfx`, `root.spkg` and `launcher.spkg` read and write back byte for byte, with counts (objects by kind, programs by stage, layouts); the PS4 season 3 `.mfx` and package read through the PS4 layout as a cross-check test that is `unavailable` when its folder is absent.
4. **Tests in `tests/`:** the input-element bit fields (a table over each field's boundary values), a synthetic `.mfx` and `.spkg` round trip, a program replaced and read back, a truncated program refused with its offset.
5. Report, not build: how many of the 14,049 PC `.mod` primitives' `inputlayout` handles resolve through your decoded layouts (the research measured 188,920 of 188,920 through the low 12 bits), as the input for MODEL-VERTEX-1.

## Files

New `crates/ddon-schema/src/{shader,shader_package}.rs` (or a `shader/` module), their registry lines in `catalog.rs`, `crates/ddon-cli/tests/conformance.rs` (the usershader and `sa/DX9` files), new `crates/ddon-schema/tests/{shader,shader_package}.rs`.

## Gates

`cargo xtask check`; conformance before and after (release), no count lower.

## Done

Conformance before and after with the counts above, the layout-resolution count, `cargo xtask check` passing, signed commits on `shader-1`, and a final message with the branch tip, what changed and what is left (the object kinds still kept as bytes).
