# Shaders

`ddon-client-explorer` reads, inspects, extracts, repacks, decompiles, and translates Dragon's Dogma Online's shader packages (`rShaderPackage`, `.spkg`) and effect definitions (`rShader2`, `.mfx`). On the PC client, shader package programs are Direct3D 9 Shader Model 3 token streams that the explorer parses directly and can decompile to HLSL or translate and validate as WGSL.

## At a glance

| Topic | Details |
| --- | --- |
| Resource classes | `rShaderPackage` (`.spkg`) and `rShader2` (`.mfx`, e.g. `usershader/DDOShaderPackage.mfx`) |
| Program stages | Vertex (`vs`, `.vso`), pixel (`ps`, `.pso`), and geometry (`gs`, `.gso`) token streams |
| CLI commands | `shader extract`, `shader replace`, `shader pack`, `shader hlsl`, `shader naga`, `shader source`, `shader programs` |
| External compiler | Optional `fxc.exe` (`--fxc <path>` or on `PATH`) for `.asm` disassembly and compile-back verification |
| GUI pane | **Inspector** (`.spkg` program table, `D3DXSHADER_CONSTANTTABLE`, **HLSL** / **WGSL** tabs, package actions; `.mfx` techniques, passes, constant buffers) |
| Format reference | [Shaders](https://ddon-research.github.io/ddon-data-s2/explanation/architecture/rendering/shaders/), [rMaterial](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/texture-and-material/rMaterial/) |

The diagram below answers how `.spkg` shader packages and `.mfx` effect files flow through extraction, decompilation, WGSL translation and repacking. Arrows show data flow from binary shader resources to source outputs or patched packages; node colours mark shader binaries (amber), CLI extraction and packing steps (blue) and translated source outputs (green).

```mermaid
flowchart LR
    Mfx["rShader2 (.mfx)"]:::data --> Source["shader source<br/>(--dialect tree|d3d9)"]:::framework
    Mfx --> MfxProgs["shader programs<br/>(programs.tsv)"]:::framework
    Spkg["rShaderPackage (.spkg)"]:::data --> Extract["shader extract<br/>(.vso/.pso + programs.json)"]:::framework
    Spkg --> Hlsl["shader hlsl<br/>(hlsl.json)"]:::application
    Spkg --> Naga["shader naga<br/>(validated .wgsl)"]:::application
    Extract --> Replace["shader replace /<br/>shader pack"]:::framework
    Replace --> Patched["Patched .spkg"]:::data
```

## Parsing, resolution and round-trip rules

The explorer separates shader assets into two complementary classes:

- **`rShaderPackage` (`.spkg`)** stores compiled shader programs in vertex, pixel, and geometry lists (`vs_list`, `ps_list`, `gs_list`), input layouts, and `SHADER` lookup tables. On the PC [layout](../../reference/glossary.md#layout), each program is a little-endian 32-bit Direct3D 9 token stream starting with a version token (`0xFFFE` for vertex or `0xFFFF` for pixel plus shader model major/minor bytes), optional `CTAB` (`D3DXSHADER_CONSTANTTABLE`) comment blocks naming uniforms, register sets, and array dimensions, decoded Shader Model 3 opcodes and register operands, and the end token `0x0000FFFF`.
- **`rShader2` (`.mfx`)** stores effect-level definitions: object tables of techniques, passes, render states (blend, rasteriser, depth-stencil), constant buffers with initial values, and statement trees for shader functions.

When extracting or replacing programs:

- `shader extract --client [<dir>]` (or `DDON_CLIENT_DIR`) resolves the [client folder's](../../reference/glossary.md#client-folder) `rMaterial` requests against the `.spkg` request table and records matching hits (technique, pass, draw-state switches, and function slots) inside `programs.json`.
- `shader replace` checks that the replacement file is a valid Direct3D 9 token stream matching the target program's shader stage before updating offsets and sizes.
- `shader pack` rebuilds a `.spkg` by reading every program file named in `programs.json` and recomputing package offsets and sizes. You can also pass an extracted folder containing `programs.json` to `mod add --file` so `mod build` packs it directly into a [mod](../../reference/glossary.md#mod) archive.
- `shader hlsl` decompiles programs to HLSL; when `fxc.exe` is present, it compiles each generated HLSL file back with row-major packing and records in `hlsl.json` whether the result is `byte_identical`, `instruction_identical`, `differs`, `compile_failed`, or `refused`.
- `shader naga` translates vertex and pixel programs into naga modules, validates them with naga's validator, and optionally writes validated `.wgsl` files.

## Exporting, importing and editing

### Command line

Extract every program and `programs.json` from a shader package, with optional `fxc /dumpbin` disassembly (`.asm`) and client material matching:

```powershell
ddon-client-explorer shader extract work\files\pkg.spkg --disasm --client -o work\spkg
```

Decompile to HLSL or translate and validate as WGSL:

```powershell
ddon-client-explorer shader hlsl work\files\pkg.spkg --fxc C:\path\to\fxc.exe -o work\hlsl
ddon-client-explorer shader naga work\files\pkg.spkg -o work\wgsl
```

Replace a single program by its `programs.json` index, or repack a whole extracted directory:

```powershell
ddon-client-explorer shader replace work\files\pkg.spkg 42 work\edited.pso -o work\out\pkg.spkg
ddon-client-explorer shader pack work\files\pkg.spkg work\spkg -o work\out\pkg.spkg
```

Inspect `.mfx` effect source (`--dialect tree` for the stored statement tree or `--dialect d3d9` for Shader Model 3 output with packed constants and `// global` annotations) or emit pass stage HLSL programs (`programs.tsv`, plus `compiled.tsv` when `--fxc` and optional `--package <spkg>` are supplied):

```powershell
ddon-client-explorer shader source "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" --dialect d3d9 -o work\effect.hlsl
ddon-client-explorer shader programs "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" --package work\files\pkg.spkg -o work\mfx_programs
```

### In the window

Selecting an `rShaderPackage` or `rShader2` file opens its dedicated view in the **Inspector** pane (alongside **Text** JSON/YAML export and raw extraction):

- **For `.spkg` packages**: **Extract Programs…**, **Replace Program…**, and **Pack Folder…** buttons run extraction or stage replacement/packed package bytes directly into the in-memory edit buffer.
- **For `.spkg` and `.mfx`**: **Export HLSL…** and (for `.spkg`) **Export WGSL…** are available from **Text**, the **Tree** context menu, the **Export** menu, and the command palette.

## Visualisation, playback and inspection

In **Inspector**, shader packages and effect files present structured interactive views:

- **`rShaderPackage` (`.spkg`)**:
  - **Stage filters**: toggle **All**, **VS**, **PS**, or **GS** and filter by target, index, or CRC in the **Filter** box.
  - **Program table**: lists **Index**, **Stage**, **Target**, **Offset**, **Size**, **Regs**, and **CTAB** constant count.
  - **Constant table**: expands `D3DXSHADER_CONSTANTTABLE` (`Name`, `RegSet`, `Index`, `Count`, `Type`, `Shape`, target, creator, flags).
  - **HLSL / WGSL tabs**: switches between decompiled HLSL and naga-validated WGSL with a **Copy shader source** button, or displays a translation refusal banner if an instruction or construct is unsupported.
- **`rShader2` (`.mfx`)**:
  - Displays object kind counts, a **Technique filter**, a scrollable technique list (noting segmented techniques), a **Pass / Type / VS / PS / Blend / Rasterizer / DepthStencil** grid for the chosen technique, and collapsible **Constant Buffers** listing word counts and variable names.

## Limits and further reading

- Geometry programs (`gs_list`) are extracted by `shader extract`, whereas `shader naga` translates vertex and pixel stages only.
- `shader replace` requires a compiled Direct3D 9 token stream matching the target program's stage; compiling HLSL back to bytecode requires an external `fxc.exe`.
- Some Shader Model 3 constructs or instructions in a `.spkg` may be refused by the HLSL decompiler or naga WGSL translator; refusal counts and reasons are printed in CLI summaries and shown inline in **Inspector**.
- See [Inspect and translate shaders](../how-to/inspect-and-translate-shaders.md), [Commands](../reference/commands.md#2d-gui-and-audio), and [The window](../reference/window.md#the-panes).
