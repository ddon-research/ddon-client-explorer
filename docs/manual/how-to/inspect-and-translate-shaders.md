# Inspect and translate shaders

This guide extracts, decompiles, translates and packs the client's shader packages (`rShaderPackage`, `.spkg`) and effect files (`rShader2`, `.mfx`). What each [class](../../reference/glossary.md#class) holds is on the client data site's [resource classes](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/) page.

You need the `.spkg` or `.mfx` file (either from `nativePC\usershader\DDOShaderPackage.mfx`, `sa\DX9\*.arc`, or extracted from `rom`).

## 1. Extract, decompile and translate a shader package

Extract every program of a `.spkg` file and its `programs.json` constant-table index:

```powershell
ddon-client-explorer shader extract work\files\<archive>\<pkg>.spkg --client -o work\spkg
```

Add `--disasm` (with `--fxc <path>` if `fxc.exe` is not on `PATH`) to write `.asm` listings beside each `.vso`/`.pso` token stream, or `--client` to match the client's materials into `programs.json`. To replace programs and pack a new `.spkg`, use `shader replace <spkg> <index> <file> -o <spkg>` or `shader pack <spkg> <dir> -o <spkg>`; you can also point `mod add --file` at an extracted shader directory containing `programs.json` so `mod build` packs it into the [mod's](../../reference/glossary.md#mod) archives.

Decompile programs to HLSL or validate them as WGSL with naga:

```powershell
ddon-client-explorer shader hlsl work\files\<archive>\<pkg>.spkg -o work\hlsl
ddon-client-explorer shader naga work\files\<archive>\<pkg>.spkg -o work\wgsl
```

When `--fxc` is available, `shader hlsl` compiles each HLSL file back and records in `hlsl.json` whether it is byte-identical, instruction-identical or differs.

## 2. Inspect an effect file's source and pass programs

Write every structure and function of an `.mfx` file as HLSL (`--dialect tree` as stored, or `--dialect d3d9` for Shader Model 3):

```powershell
ddon-client-explorer shader source "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" --dialect d3d9 -o work\effect.hlsl
```

Or emit each pass stage's HLSL program and `programs.tsv` (and optionally compile with `--fxc` and match against a `.spkg` with `--package`):

```powershell
ddon-client-explorer shader programs "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" -o work\mfx_programs
```

In [the window's Inspector pane](../reference/window.md#the-panes), `.spkg` files show program tables, constant tables, and **HLSL** / **WGSL** tabs (and offer **Replace Shader Program…** / **Pack Shader Folder…**), while `.mfx` files browse techniques, passes and render states. [The commands](../reference/commands.md#2d-gui-and-audio) lists all options.
