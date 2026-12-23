# Inspect and translate shaders

This guide extracts, decompiles, translates and packs the client's shader packages (`rShaderPackage`, `.spkg`) and effect files (`rShader2`, `.mfx`). What each [class](../../reference/glossary.md#class) holds is on the client data site's [resource classes](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/) page.

You need the `.spkg` or `.mfx` file (either from `nativePC\usershader\DDOShaderPackage.mfx`, `sa\DX9\*.arc`, or extracted from `rom` in your [client folder](../../reference/glossary.md#client-folder)).

## 1. Extract, decompile and translate a shader package

Extract every program of a `.spkg` file and its `programs.json` constant-table index:

```powershell
ddon-client-explorer shader extract work\files\<archive>\<pkg>.spkg --client -o work\spkg
```

`--client` matches the client's materials into `programs.json`, and `--disasm` (with `--fxc <path>` if `fxc.exe` is not on `PATH`) writes `.asm` listings beside each `.vso`/`.pso`/`.gso` token stream.

To modify, verify or repack a `.spkg`:

- Verify an HLSL edit: `shader compile <spkg> <index> <hlsl> [-o <file>] [--entry <name>] [--fxc <path>]`
- Replace a program in place or forked onto a target shader or request: `shader replace <spkg> <index> <file> [--hlsl] [--entry <name>] [--fxc <path>] [--force] [--fork (--shader <index> | --request-id <id>) [--effect <mfx>]] -o <spkg>`
- Append a new VS/PS entry: `shader add <spkg> --vs <file> --ps <file> --effect <mfx> (--playout <index> | --layout-streams <names>) [--request-id <id>] [--hlsl] [--vs-entry <name>] [--ps-entry <name>] [--fxc <path>] -o <spkg>`
- Rebuild a `.spkg` from an extracted folder: `shader pack <spkg> <dir> -o <spkg>`

Point `mod add --file` at an extracted shader directory containing `programs.json` so `mod build` packs it into the [mod's](../../reference/glossary.md#mod) archives.

Decompile programs to HLSL (keeping `-o` free of scratch files, writing optional `fxc.exe` diagnostics to `--log`, and optionally passing `--effect <mfx>` to add comment-only `CB*__packedN`, `SS*__t*` and `playout` `vN` annotations) or validate them as diagnostic WGSL with naga:

```powershell
ddon-client-explorer shader hlsl work\files\<archive>\<pkg>.spkg --effect "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" -o work\hlsl
ddon-client-explorer shader naga work\files\<archive>\<pkg>.spkg -o work\wgsl
```

When `fxc.exe` is available (on `PATH` or via `--fxc`), `shader hlsl` compiles each HLSL file back in a temporary workspace and records in `hlsl.json` its `CTAB` `creator` and `flags`, bytecode verdict (`byte_identical`, `instruction_identical`, `differs`, `compile_failed` or `refused`), quad semantic equivalence (`semantic`), and canonicalised ABI/body multi-diff (`canonical`); add `--log <dir>` to keep per-program compiler logs.

## 2. Inspect an effect file's source, proven targets and reverse mappings

Write every structure and function of an `.mfx` file as HLSL (`--dialect tree` as stored, or `--dialect d3d9` for Shader Model 3), or inspect and round-trip `.mfx` objects as JSON with `shader mfx`:

```powershell
ddon-client-explorer shader source "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" --dialect d3d9 -o work\effect.hlsl
ddon-client-explorer shader mfx inspect "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" --kind TECHNIQUE
ddon-client-explorer shader mfx export-json "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" --object TMaterialStd -o work\tech.json
ddon-client-explorer shader mfx import-json "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" work\tech.json -o work\out\DDOShaderPackage.mfx
```

Solve `.spkg` request keys into `solved.json` (combining optional `--tier` enumeration seeds, `--client` material reachability, and bounded inverse constraint solving), then feed `solved.json` into `shader programs --proven` or `shader reverse`:

```powershell
ddon-client-explorer shader solve work\files\sa\DX9\root.spkg --effect "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" --tier small --tier tier1 --client -o work\solve
```

Emit each pass stage's trimmed HLSL program and `programs.tsv`. Add `--package` to match against a `.spkg`, or combine `--package --proven` (with optional `--solved`, `--tier`, `--techniques`, `--passes`, `--ctab-align`, and `--client`) to lower table-proven, solved, and material-reached states through the Direct3D 9 bridge and write layered verification results to `proven.json`:

```powershell
ddon-client-explorer shader programs "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" --package work\files\sa\DX9\root.spkg --proven --solved work\solve\solved.json --ctab-align -o work\mfx_proven
```

To map unhashed `.spkg` shaders and programs back to candidate `.mfx` techniques, passes and inferred slot branches (writing `reverse.json`, with optional validation via `--solved`, `--validate-tier`, or `--client`), run:

```powershell
ddon-client-explorer shader reverse work\files\sa\DX9\root.spkg --effect "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" --solved work\solve\solved.json --validate-tier small --client -o work\reverse
```

In [the window's Inspector pane](../reference/window.md#the-panes), `.spkg` files show program tables, constant tables, **Reverse-Map Candidates (.mfx)**, `.mfx`-enriched **HLSL** and **WGSL** tabs, **Extract Programs…**, **Replace Program…**, **Replace with HLSL…**, **Save HLSL…**, and **Pack Folder…**. For `.mfx` files, **Inspector** browses techniques, passes and render states, while `rModel` and `rMaterial` **Shader Diagnostics** display **Output Encode** (`encode_targets`), **Vertex Layout** (`playout` co-packing), **Lighting / Samplers** (`tMatrixMap`, `tLightAccumulationTexture0`), and clickable **VS #N** / **PS #N** buttons that jump into `root.spkg` (with separate **G-Buffer (pass=1/2)** and **Shading (pass=0)** rows for Light Pre-Pass materials). In **3D**, the **Native SPKG** shading tier co-packs `SHADER::playout` vertex slots, samples `tMatrixMap` for GPU skinning, decodes linear HDR `encode_targets` outputs, and runs the three-stage Light Pre-Pass (`pass=1/2` G-buffer into `light_accum0` followed by `pass=0` shading). [The commands](../reference/commands.md#2d-gui-and-audio) lists all options.
