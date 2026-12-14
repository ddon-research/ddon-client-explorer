# Shaders

`ddon-client-explorer` reads, inspects, extracts, repacks, decompiles, and translates Dragon's Dogma Online's shader packages (`rShaderPackage`, `.spkg`) and effect definitions (`rShader2`, `.mfx`). On the PC client, shader package programs are Direct3D 9 Shader Model 3 token streams that the explorer parses directly and can decompile to HLSL or translate and validate as WGSL.

## At a glance

| Topic | Details |
| --- | --- |
| Resource classes | `rShaderPackage` (`.spkg`) and `rShader2` (`.mfx`, e.g. `usershader/DDOShaderPackage.mfx`) |
| Program stages | Vertex (`vs`, `.vso`), pixel (`ps`, `.pso`), and geometry (`gs`, `.gso`) token streams |
| External compiler | Optional `fxc.exe` (`--fxc <path>` or on `PATH`) for `.asm` disassembly and compile-back verification |
| GUI mode | `ddon-client-explorer-gui`: **Inspector** (`.spkg` stage filters, program table, `D3DXSHADER_CONSTANTTABLE`, **HLSL** / **WGSL** tabs, **Extract Programs…**, **Replace Program…**, **Pack Folder…**; `.mfx` techniques, passes, and constant buffers), plus **Export HLSL…** / **Export WGSL…** |
| CLI mode | `ddon-client-explorer`: `shader extract`, `shader replace`, `shader pack`, `shader hlsl`, `shader naga`, `shader source`, `shader programs` |
| Format reference | [Shaders](https://ddon-research.github.io/ddon-data-s2/explanation/architecture/rendering/shaders/), [rMaterial](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/texture-and-material/rMaterial/) |

Sample documents, each written by `export --to json --enrich` from one file of the client's build 02030004 and kept in the client data repository: [`rShaderPackage`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/sa/DX9/launcher/sc/DX9/launcher.spkg.json), [`rMaterial`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/EM/EM010100/effect/mod/cm/m_cm01_00/m_cm01_00_00.mrl.json).

## Parsing, resolution and round-trip rules

How do `.spkg` shader packages and `.mfx` effect files flow through extraction, decompilation, WGSL translation and repacking? Arrows show data flow from binary shader resources to source outputs or patched packages; node colours mark shader binaries (amber), CLI extraction and packing steps (blue), and translated source outputs (green).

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

The explorer separates shader assets into two complementary classes:

- **`rShaderPackage` (`.spkg`)** stores compiled shader programs in vertex, pixel, and geometry lists (`vs_list`, `ps_list`, `gs_list`), input layouts, and `SHADER` lookup tables. On the PC [layout](../../reference/glossary.md#layout), each program is a little-endian 32-bit Direct3D 9 token stream starting with a version token (`0xFFFE` for vertex or `0xFFFF` for pixel plus shader model major/minor bytes), optional `CTAB` (`D3DXSHADER_CONSTANTTABLE`) comment blocks naming uniforms, register sets, and array dimensions, decoded Shader Model 3 opcodes and register operands, and the end token `0x0000FFFF`.
- **`rShader2` (`.mfx`)** stores effect-level definitions: object tables of techniques, passes, render states (blend, rasteriser, depth-stencil), constant buffers with initial values, and statement trees for shader functions.

When extracting or replacing programs:

- `shader extract --client [<dir>]` (or `DDON_CLIENT_DIR`) resolves the [client folder's](../../reference/glossary.md#client-folder) `rMaterial` requests against the `.spkg` request table and records matching hits (technique, pass, draw-state switches, and function slots) inside `programs.json`.
- `shader replace` checks that the replacement file is a valid Direct3D 9 token stream matching the target program's shader stage before updating offsets and sizes.
- `shader pack` rebuilds a `.spkg` by reading every program file named in `programs.json` and recomputing package offsets and sizes. You can also pass an extracted folder containing `programs.json` to `mod add --file` so `mod build` packs it directly into a [mod](../../reference/glossary.md#mod) archive.
- `shader hlsl` decompiles programs to HLSL (reconstructing expressions such as `floor`, `trunc`, `normalize` and constant-table ordering while keeping the `-o` directory clean of temporary `.o` or `.err` scratch files); pass `--log <dir>` to retain per-program `fxc.exe` diagnostics. When `fxc.exe` is present, it compiles each generated HLSL file back with row-major packing and records in `hlsl.json` whether the result is `byte_identical`, `instruction_identical`, `differs`, `compile_failed`, or `refused`.
- `shader naga` translates vertex and pixel programs into naga modules, validates them with naga's validator, and writes WGSL strictly as a diagnostic or GUI preview/execution path rather than a native `.spkg`/HLSL export format.
- `shader programs --package <spkg>` matches `.mfx` pass stage programs against `.spkg` function-slot and draw-state specialisations as well as default pass bindings.

## GUI mode

![Inspector pane showing launcher.spkg rShaderPackage programs, D3DXSHADER_CONSTANTTABLE, and decompiled HLSL source](../../images/features/shaders.png)

*The **Inspector** pane open on `sa/DX9/launcher/sc/DX9/launcher.spkg` showing `rShaderPackage` (36 programs, 25 shaders, 9 input layouts), stage filters, the program table, the collapsible `D3DXSHADER_CONSTANTTABLE` block, and decompiled **HLSL** output. Click the screenshot to open it in a pan-and-zoom lightbox; double-click to reset the fit.*

In `ddon-client-explorer-gui`, selecting an `rShaderPackage` or `rShader2` entry opens its interactive shader view in **Inspector** (`Alt+I`):

- **Opening and finding:** Open `nativePC` (to index loose `usershader/DDOShaderPackage.mfx` and `sa/DX9/*.arc` packages alongside `rom`) or `rom`, and filter **Tree** (`Alt+1`) by **Class** (`rShaderPackage` or `rShader2`) or **Glob** (`**/*.spkg`, `**/*.mfx`). For `.spkg` packages in **Inspector**, narrow the program table with **All**, **VS**, **PS**, or **GS** stage toggles and the **Filter** box (matching target, index, or CRC). For `.mfx` files, use **Technique filter** to narrow the scrollable technique list.
- **Viewing and inspecting:**
  - **`rShaderPackage` (`.spkg`):** The program table lists **Index**, **Stage**, **Target**, **Offset**, **Size**, **Regs**, and **CTAB** constant count. Selecting a program expands its `D3DXSHADER_CONSTANTTABLE` (`Name`, `RegSet`, `Index`, `Count`, `Type`, `Shape`, target, creator, flags) and switches between **HLSL** and **WGSL** tabs with **Copy shader source**, or displays an inline refusal banner if an instruction or construct is unsupported.
  - **`rShader2` (`.mfx`):** Shows object kind counts, a scrollable technique list (noting segmented techniques), a **Pass / Type / VS / PS / Blend / Rasterizer / DepthStencil** grid for the selected technique, and collapsible **Constant Buffers** listing word counts and variable names. When inspecting 3D models, equipment, NPCs, enemies or stages in **Shaded** mode, **Inspector** also reports each material's MFX technique, family, draw pass, blend/depth/cull state, resolved `.spkg` VS/PS program indices and shader ID, active shading tier (**Standard**, **Technique-Mapped**, or **Native SPKG**), and any fallback reason.
- **Inline editing:** In **Inspector** for `.spkg`, **Replace Program…** swaps a single shader stage bytecode stream and **Pack Folder…** repacks an extracted program folder, staging the updated `.spkg` bytes directly into the in-memory [edit buffer](../../reference/glossary.md#edit-buffer) for review in **Changes** (`Alt+C`).
- **Interactive export, import and staging:** Use **Extract Programs…** in **Inspector** to write `<index>_<vs|ps|gs>_<offset>.<vso|pso|gso>` files and `programs.json` to disk, or run **Export HLSL…** and (for `.spkg`) **Export WGSL…** from **Text**, the **Tree** context menu, the **Export** menu, or the **Command palette** (`Ctrl+Shift+P`).

## CLI mode

Extract every program and `programs.json` from a shader package, with optional `fxc /dumpbin` disassembly (`.asm`) and client material matching:

```powershell
ddon-client-explorer shader extract work\files\pkg.spkg --disasm --client -o work\spkg
```

Decompile to HLSL (optionally saving `fxc.exe` diagnostics under `--log`), or translate and validate as WGSL:

```powershell
ddon-client-explorer shader hlsl work\files\pkg.spkg --fxc C:\path\to\fxc.exe --log work\hlsl-logs -o work\hlsl
ddon-client-explorer shader naga work\files\pkg.spkg -o work\wgsl
```

Replace a single program by its `programs.json` index, or repack a whole extracted directory:

```powershell
ddon-client-explorer shader replace work\files\pkg.spkg 42 work\edited.pso -o work\out\pkg.spkg
ddon-client-explorer shader pack work\files\pkg.spkg work\spkg -o work\out\pkg.spkg
```

Inspect `.mfx` effect source (`--dialect tree` for the full stored statement tree, or `--dialect d3d9` for Shader Model 3 output with packed constants, stage semantics, and `// global` annotations) or emit per-pass HLSL programs (`shader programs`, which trims each pass file to its reachable structs and constants and writes `programs.tsv`, plus `compiled.tsv` when `--fxc` or `--package <spkg>` is supplied; pass `--log <dir>` to save compiler logs):

```powershell
ddon-client-explorer shader source "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" --dialect d3d9 -o work\effect.hlsl
ddon-client-explorer shader programs "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" --package work\files\pkg.spkg -o work\mfx_programs
```

`shader` subcommands take local `.spkg` and `.mfx` files (`shader extract` accepts `--client [<dir>]` to match archived `rMaterial` requests into `programs.json`); extract archived `.spkg` files first with `extract`, and add extracted folders containing `programs.json` via `mod add --file <dir>` so `mod build` packs them into patched archives verified by `mod check` or `verify`.

| Command | Key flags and options | Purpose |
| --- | --- | --- |
| `shader extract` | `<spkg> -o <dir>`, `--disasm`, `--fxc <path>`, `--layout pc\|ps4`, `--client [<dir>]` | Write per-stage program files and `programs.json` |
| `shader replace` | `<spkg> <index> <file> -o <spkg>`, `--layout pc\|ps4` | Replace one program stream and update package offsets |
| `shader pack` | `<spkg> <dir> -o <spkg>`, `--layout pc\|ps4` | Rebuild a `.spkg` from an extracted folder and `programs.json` |
| `shader hlsl` | `<spkg> -o <dir>`, `--program <n>`, `--fxc <path>`, `--log <dir>`, `--layout pc\|ps4` | Decompile programs to HLSL and optionally verify with `fxc` |
| `shader naga` | `<spkg>`, `[-o <dir>]`, `--layout pc\|ps4` | Translate and validate vertex/pixel programs as diagnostic/preview WGSL |
| `shader source` | `<effect> -o <hlsl>`, `--dialect tree\|d3d9`, `--layout pc\|ps4` | Write `.mfx` effect structs and functions as HLSL |
| `shader programs` | `<effect> -o <dir>`, `--fxc <path>`, `--log <dir>`, `--package <spkg>`, `--layout pc\|ps4` | Emit trimmed `.mfx` pass stage HLSL and match against a `.spkg` |

## Limits and further reading

- Geometry programs (`gs_list`) are extracted by `shader extract`, whereas `shader naga` translates vertex and pixel stages only.
- `shader replace` requires a compiled Direct3D 9 token stream matching the target program's stage; compiling HLSL back to bytecode requires an external `fxc.exe`.
- Some Shader Model 3 constructs or instructions in a `.spkg` may be refused by the HLSL decompiler or naga WGSL translator; refusal counts and reasons are printed in CLI summaries and shown inline in **Inspector**.
- See [Inspect and translate shaders](../how-to/inspect-and-translate-shaders.md), [Commands](../reference/commands.md#2d-gui-and-audio), and [The window](../reference/window.md#the-panes).
