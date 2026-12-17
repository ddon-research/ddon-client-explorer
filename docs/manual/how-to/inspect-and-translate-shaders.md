# Inspect and translate shaders

This guide extracts, decompiles, translates and packs the client's shader packages (`rShaderPackage`, `.spkg`) and effect files (`rShader2`, `.mfx`). What each [class](../../reference/glossary.md#class) holds is on the client data site's [resource classes](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/) page.

You need the `.spkg` or `.mfx` file (either from `nativePC\usershader\DDOShaderPackage.mfx`, `sa\DX9\*.arc`, or extracted from `rom`).

## 1. Extract, decompile and translate a shader package

Extract every program of a `.spkg` file and its `programs.json` constant-table index:

```powershell
ddon-client-explorer shader extract work\files\<archive>\<pkg>.spkg --client -o work\spkg
```

`--client` matches the client's materials into `programs.json`, and `--disasm` (with `--fxc <path>` if `fxc.exe` is not on `PATH`) writes `.asm` listings beside each `.vso`/`.pso`/`.gso` token stream. To replace programs and pack a new `.spkg`, use `shader replace <spkg> <index> <file> -o <spkg>` or `shader pack <spkg> <dir> -o <spkg>`; you can also point `mod add --file` at an extracted shader directory containing `programs.json` so `mod build` packs it into the [mod's](../../reference/glossary.md#mod) archives.

Decompile programs to HLSL (keeping `-o` free of scratch files, writing optional `fxc.exe` diagnostics to `--log`, and optionally passing `--effect <mfx>` to add comment-only `CB*__packedN`, `SS*__t*` and `playout` `vN` annotations) or validate them as diagnostic WGSL with naga:

```powershell
ddon-client-explorer shader hlsl work\files\<archive>\<pkg>.spkg --effect "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" -o work\hlsl
ddon-client-explorer shader naga work\files\<archive>\<pkg>.spkg -o work\wgsl
```

When `fxc.exe` is available (on `PATH` or via `--fxc`), `shader hlsl` compiles each HLSL file back in a temporary workspace and records in `hlsl.json` its `CTAB` `creator`/`flags`, bytecode verdict (`byte_identical`, `instruction_identical`, `differs`, `compile_failed` or `refused`), pure-Rust quad semantic equivalence (`semantic`), and canonicalised ABI/body multi-diff (`canonical`); add `--log <dir>` to keep per-program compiler logs.

## 2. Inspect an effect file's source, proven targets and reverse mappings

Write every structure and function of an `.mfx` file as HLSL (`--dialect tree` as stored, or `--dialect d3d9` for Shader Model 3):

```powershell
ddon-client-explorer shader source "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" --dialect d3d9 -o work\effect.hlsl
```

Or emit each pass stage's trimmed HLSL program and `programs.tsv` (matching against a `.spkg` with `--package`, or adding `--proven` with `--tier`, `--techniques`, `--passes` and `--client` to lower table-proven and material-reached states through the Direct3D 9 bridge rules and write layered verification results to `proven.json`):

```powershell
ddon-client-explorer shader programs "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" --package work\files\sa\DX9\root.spkg --proven -o work\mfx_proven
```

To map unhashed `.spkg` shaders and programs back to candidate `.mfx` techniques, passes and inferred slot branches (writing `reverse.json` and optional ground-truth recall via `--validate-tier` / `--client`), run:

```powershell
ddon-client-explorer shader reverse work\files\sa\DX9\root.spkg --effect "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" --validate-tier small --client -o work\reverse
```

In [the window's Inspector pane](../reference/window.md#the-panes), `.spkg` files show program tables, constant tables, and **HLSL** / **WGSL** tabs (and offer **Extract Programs…**, **Replace Program…**, and **Pack Folder…**), while `.mfx` files browse techniques, passes and render states. [The commands](../reference/commands.md#2d-gui-and-audio) lists all options.
