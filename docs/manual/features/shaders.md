# Shaders

The explorer reads, inspects, extracts, repacks, decompiles, and translates the client's shader packages (`rShaderPackage`, `.spkg`) and effect definitions (`rShader2`, `.mfx`) in both the desktop window (**GUI mode**) and the command line (**CLI mode**). On the PC [layout](../../reference/glossary.md#layout), shader package programs are Direct3D 9 Shader Model 3 token streams that the explorer parses directly, decompiles to HLSL, or translates and validates as WGSL.

## At a glance

| Topic | Details |
| --- | --- |
| [Resource classes](../../reference/glossary.md#class) | `rShaderPackage` (`.spkg`) and `rShader2` (`.mfx`, e.g. `usershader/DDOShaderPackage.mfx`) |
| Program stages | Vertex (`vs`, `.vso`), pixel (`ps`, `.pso`), and geometry (`gs`, `.gso`) token streams |
| External compiler | Optional `fxc.exe` (`--fxc <path>` or on `PATH`; HLSL compile and replace also search `DDON_FXC` and Windows SDK paths) for `.asm` disassembly and compile-back verification |
| GUI mode | `ddon-client-explorer-gui`: **Inspector** (`.spkg` stage filters, program table, `D3DXSHADER_CONSTANTTABLE`, **Reverse-Map Candidates (.mfx)**, `.mfx`-enriched **HLSL** / **WGSL** tabs, **Extract Programs…**, **Replace Program…**, **Replace with HLSL…**, **Save HLSL…**, **Pack Folder…**; `.mfx` techniques, passes, and constant buffers; `rModel` / `rMaterial` **Shader Diagnostics** with **Output Encode**, **Vertex Layout**, **Lighting / Samplers**, and separate **G-Buffer (pass=1/2)** and **Shading (pass=0)** **VS #N** / **PS #N** jumps into `.spkg`), plus **Export HLSL…** / **Export WGSL…** ([The window](../reference/window.md#the-panes)) |
| CLI mode | `ddon-client-explorer`: `shader extract`, `shader replace` (including `--fork`), `shader add`, `shader compile`, `shader pack`, `shader hlsl`, `shader naga`, `shader source`, `shader programs`, `shader reverse`, `shader solve`, `shader mfx {inspect, export-json, import-json}` ([Commands](../reference/commands.md#2d-gui-and-audio)) |
| Format reference | [Shaders](https://ddon-research.github.io/ddon-data-s2/explanation/architecture/rendering/shaders/), [rMaterial](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/texture-and-material/rMaterial/) |

Sample documents, each written by `export --to json --enrich` from one file of the client's build 02030004 and kept in the client data repository: [`rShaderPackage`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/sa/DX9/launcher/sc/DX9/launcher.spkg.json), [`rMaterial`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/EM/EM010100/effect/mod/cm/m_cm01_00/m_cm01_00_00.mrl.json).

## Parsing, resolution and round-trip rules

How do `.spkg` shader packages and `.mfx` effect files flow through extraction, decompilation, translation, solving and repacking? Solid arrows show primary data flow from binary shader resources to source outputs, analysis reports or patched packages, and dashed arrows pass `solved.json` via `--solved`; node colours mark binary shader resources (amber), extraction, packing, solving and reverse-mapping commands (blue), and HLSL/WGSL generation and verification commands (green).

```mermaid
flowchart LR
    Mfx["rShader2 (.mfx)"]:::data --> Source["shader source<br/>(--dialect tree|d3d9)"]:::application
    Mfx --> MfxProgs["shader programs<br/>(programs.tsv / proven.json)"]:::application
    Spkg["rShaderPackage (.spkg)"]:::data --> Extract["shader extract<br/>(.vso/.pso/.gso + programs.json)"]:::framework
    Spkg --> Hlsl["shader hlsl<br/>(.hlsl + hlsl.json)"]:::application
    Spkg --> Naga["shader naga<br/>(validated .wgsl)"]:::application
    Spkg --> Reverse["shader reverse<br/>(reverse.json)"]:::framework
    Spkg --> Solve["shader solve<br/>(solved.json)"]:::framework
    Mfx --> Reverse
    Mfx --> Solve
    Solve -. "--solved" .-> MfxProgs
    Solve -. "--solved" .-> Reverse
    Extract --> Replace["shader replace /<br/>shader pack"]:::framework
    Replace --> Patched["Patched .spkg"]:::data
```

The explorer separates shader assets into two complementary classes:

- **`rShaderPackage` (`.spkg`)** stores compiled shader programs in vertex, pixel, and geometry lists (`vs_list`, `ps_list`, `gs_list`), input layouts (`ia_list`), and `SHADER` lookup tables. On the PC layout, each program is a little-endian 32-bit Direct3D 9 token stream starting with a version token (`0xFFFE` for vertex or `0xFFFF` for pixel plus shader model major/minor bytes), optional `CTAB` (`D3DXSHADER_CONSTANTTABLE`) comment blocks naming uniforms, register sets, and array dimensions, decoded Shader Model 3 opcodes and register operands, and the end token `0x0000FFFF`.
- **`rShader2` (`.mfx`)** stores effect-level definitions: object tables of techniques, passes, render states (blend, rasteriser, depth-stencil), constant buffers with initial values, and statement trees for shader functions.

Each shader workflow follows these parsing, lowering and verification rules:

- **`shader extract`:** Writes every program as `<index>_<vs|ps|gs>_<offset>.<vso|pso|gso>` alongside `programs.json` (and `.asm` listings when `--disasm` is passed with `fxc.exe`). With `--client [<dir>]` (or `DDON_CLIENT_DIR`), it resolves the [client folder's](../../reference/glossary.md#client-folder) `rMaterial` requests against the `.spkg` request table and records matching hits (technique, pass, draw-state switches, and function slots) inside `programs.json`.
- **`shader replace`, `shader add`, `shader compile`, and `shader pack`:** `shader replace` accepts either a compiled Direct3D 9 token stream matching the target program's stage or (with `--hlsl`) HLSL source compiled via `fxc.exe` against the target program's profile and `CTAB` flags, verifying L1 ABI parity (`--force` overrides ABI differences) alongside L2 quad semantic equivalence and L3 canonical similarity before updating package offsets and sizes. Passing `--fork` (PC layout, with `--shader <index>` or `--request-id <id>` and optional `--effect <mfx>`) isolates the replacement onto an appended shader entry—rebuilding PC parameters and resources and updating the request lookup table—without altering shared program slots or unrelated requests. `shader add` appends a new vertex/pixel shader pair (from `.vso`/`.pso` bytecode or HLSL with `--hlsl`, `--vs-entry`, `--ps-entry`, and `--fxc`), resolves input layouts from `--layout-streams <names>` or an existing `--playout <index>` alongside `--effect <mfx>`, and optionally registers a `--request-id <id>`. `shader compile` runs HLSL compilation and L1–L3 verification without modifying a package (optionally writing bytecode with `-o`). `shader pack` rebuilds a `.spkg` by reading every program file named in `programs.json` and recomputing package offsets and sizes. Passing an extracted folder containing `programs.json` to `mod add --file` lets `mod build` pack it directly into a [mod](../../reference/glossary.md#mod) [archive](../../reference/glossary.md#archive).
- **`shader hlsl`:** Decompiles `.spkg` programs to HLSL, reconstructing expressions such as `floor`, `trunc`, and `normalize` alongside constant-table ordering. Passing `--effect <mfx>` enriches each `.hlsl` file with comment annotations for `CB*__packedN` lanes, `SS*__t*` sampler/texture pairs, and `playout` `vN` vertex input layouts without changing the compiled bytecode. When `fxc.exe` is available, `shader hlsl` compiles each `.hlsl` file back in a temporary workspace (leaving `-o` free of scratch files, or saving `.hlsl.err` logs under `--log <dir>`) with row-major packing and records `creator`, `flags`, and four verification layers in `hlsl.json`:
  - **L1 (compile and ABI):** whether `fxc` succeeds and `canonical.abi_diffs` is empty.
  - **L2 (`semantic`):** differential quad VM evaluation across test inputs, reporting `equivalent`, `diverged`, or `error` with `max_abs_err`, `max_rel_err`, and `max_ulp`.
  - **L3 (`canonical`):** canonicalised ABI/body multi-diff recording `instr_delta`, `abi_diffs`, `def_diff`, `body_diff_count`, `body_buckets`, and `first_body_diffs`.
  - **L4 (`verdict`):** token-stream exactness (`byte_identical`, `instruction_identical`, `differs`, `compile_failed`, `refused`, or `unavailable`).
- **`shader naga`:** Translates vertex and pixel programs into naga modules and checks them with naga's validator. With `-o <dir>`, it writes validated `.wgsl` files as diagnostic and preview WGSL rather than a native `.spkg` or HLSL export format.
- **`shader source` and `shader programs`:** `shader source` writes an `.mfx` file's structures and functions as HLSL (`--dialect tree` for the full stored statement tree, or `--dialect d3d9` for Shader Model 3 with packed constants, stage semantics, and `// global` annotations). `shader programs` emits per-pass Direct3D 9 HLSL programs into `programs.tsv`; with `--fxc` or `--package <spkg>`, it compiles them into `compiled.tsv` and matches against `.spkg` default pass bindings as well as function-slot and draw-state specialisations. Passing `--proven` requires `--package` and enumerates table-proven requests from the effect against it; adding `--solved <solved.json>` merges hits from `shader solve` or a verified capture. It lowers each program through the Direct3D 9 bridge (handling `VPOS + 0.5`, `fScreenHalfPixelOffset`, `texture_crc` fetch decodes, `encode_targets`, `playout` unpacking, and VS→PS interpolator packing). It then deduplicates `(stage, program_index, hlsl_sha256)` targets, verifies each compiled target across L1–L4 (with `--ctab-align` aligning constants, samplers, booleans, integers, and vertex inputs by `CTAB` name and usage semantic during L2 semantic evaluation), and writes `proven.json`.
- **`shader reverse`:** Reverse-maps every `SHADER` record and compiled program in a `.spkg` back to ranked `(technique, pass)` candidates in `.mfx` using `SHADER::resources`, `CTAB` symbols, `playout` vertex semantics, and `SHADER::desc`, writing `reverse.json`. With `--validate-tier`, `--client`, or `--solved <solved.json>`, it evaluates Top-1, Top-3, and MRR accuracy against enumerated effect-table hits, client `rMaterial` hits, and solved hits.
- **`shader solve`:** Runs per-shader inverse constraint solving against an `.mfx` and `.spkg` (optionally seeded with `--tier` enumerations and `--client` `rMaterial` reachability), verifies each candidate cryptographically with `request_words` and `shader_id`, and writes `solved.json` with proven hits and per-shader residual diagnostics.
- **`shader mfx`:** Inspects and round-trips `.mfx` effect files as JSON. `shader mfx inspect` lists objects with index, kind, id, name, and compact body summaries (filterable by `--kind` and `--name`). `shader mfx export-json` writes a full effect file or a single `--object <index|name>` to JSON (refusing objects kept as opaque bytes). `shader mfx import-json` imports a full `.mfx` JSON or single-object JSON patch back into a PC `.mfx` binary. On the PS4 layout, the reader and writer parse and write back `Texture`, `Sampler`, `SamplerCmp`, `Rasterizer`, `Structure`, `Technique`, and `Function` records as typed structures.
- **Native SPKG 3D rendering:** When the **3D** viewport renders with the **Native SPKG** shading tier, `ddon-render` co-packs vertex attributes on the CPU according to each shader's `SHADER::playout` slot layout (falling back to `vertex_streams` when absent), binds per-scene `Rgba32Float` `tMatrixMap` textures for GPU skinning, and decodes linear HDR `encode_targets` outputs. Deferred materials run through a three-stage Light Pre-Pass: `pass=1` (single render target) or `pass=2` (two-target MRT) writes `gbuffer0`/`gbuffer1`, a fullscreen lighting pass accumulates diffuse RGB and specular luminance into `light_accum0` (`Rgba16Float`), and `pass=0` shades the surface sampling `tLightAccumulationTexture0` (`light_accum0`).

## GUI mode

![Inspector pane showing launcher.spkg rShaderPackage programs, D3DXSHADER_CONSTANTTABLE, and decompiled HLSL source](../../images/features/shaders.png)

*The **Inspector** pane open on `sa/DX9/launcher/sc/DX9/launcher.spkg` showing `rShaderPackage` (36 programs, 25 shaders, 9 input layouts), stage filters, the program table, the collapsible `D3DXSHADER_CONSTANTTABLE` block, and decompiled **HLSL** output. Click the screenshot to open it in a pan-and-zoom lightbox; double-click to reset the fit.*

In `ddon-client-explorer-gui`, selecting an `rShaderPackage` or `rShader2` entry opens its interactive shader view in **Inspector** (`Alt+I`):

- **Opening and finding:** Open `nativePC` (to index loose `usershader/DDOShaderPackage.mfx` and `sa/DX9/*.arc` packages alongside `rom`) or `rom`, and filter **Tree** (`Alt+1`) by **Class** (`rShaderPackage` or `rShader2`) or **Glob** (`**/*.spkg`, `**/*.mfx`). For `.spkg` packages in **Inspector**, narrow the program table with **All**, **VS**, **PS**, or **GS** stage toggles and the **Filter** box (matching target, index, or CRC). For `.mfx` files, use the **Filter** box to narrow the scrollable technique list.
- **Viewing and inspecting:**
  - **`rShaderPackage` (`.spkg`):** The program table lists **Index**, **Stage**, **Target**, **Offset**, **Size**, **Regs**, and **CTAB** constant count. Selecting a program expands its `D3DXSHADER_CONSTANTTABLE` (`Name`, `RegSet`, `Index`, `Count`, `Type`, `Shape`, target, creator, flags) and shows **Reverse-Map Candidates (.mfx)** (ranked top-3 `(technique, pass)` candidates with score, `strict`/`soft` mode, resource/`CTAB`/`playout`/`desc` match counts, and inferred function slots when `DDOShaderPackage.mfx` is loaded). It also switches between **HLSL** (enriched with `CB*__packedN`, `SS*__t*`, and `// inputs:` layout annotations when `.mfx` is loaded) and **WGSL** tabs with **Copy shader source**, or displays an inline refusal banner if an instruction or construct is unsupported.
  - **`rShader2` (`.mfx`), `rMaterial`, and 3D previews:** `.mfx` displays object kind counts, a scrollable technique list (noting segmented techniques), a **Pass / Type / VS / PS / Blend / Rasterizer / DepthStencil** grid for the selected technique, and collapsible **Constant Buffers** listing word counts and variable names. When inspecting `rMaterial`, `rModel`, equipment, NPCs, enemies or stages in **Inspector**, **Shader Diagnostics** (titled **3D Material & Shader Diagnostics** on 3D views) reports each material's active shading tier (**Standard**, **Technique-Mapped**, or **Native SPKG**), MFX technique, family, draw pass, blend/depth/cull state, resolved `.spkg` shader ID, **Output Encode** (`encode_targets`), **Vertex Layout** (`playout active (N slots)` or `fallback (vertex_streams)`), **Lighting / Samplers** (`tMatrixMap`, `tLightAccumulationTexture0`), clickable **VS #N** / **PS #N** buttons that jump directly to that program inside `root.spkg` (shown as separate **G-Buffer (pass=1/2)** and **Shading (pass=0)** rows for Light Pre-Pass materials), and any fallback reason.
- **Inline editing:** In **Inspector** for `.spkg`, **Replace Program…** swaps a single compiled shader stage bytecode stream, and **Pack Folder…** repacks an extracted program folder. **Replace with HLSL…** opens an inline HLSL editor pre-filled with decompiled HLSL: configure **Entry** and **fxc.exe** (**Browse fxc…** or **Auto-detect fxc**), load source with **Load .hlsl…** or **Reset to Decompiled**, run **Compile & Verify** in the background to inspect the L1 ABI / L2 Semantic / L3 Canonical preview (toggling **Force despite ABI mismatch** if needed), and stage the result with **Apply Replacement**. All three actions stage the updated `.spkg` bytes directly into the in-memory [edit buffer](../../reference/glossary.md#edit-buffer) for review in **Changes** (`Alt+C`).
- **Interactive export, import and staging:** Use **Extract Programs…** in **Inspector** to write `<index>_<vs|ps|gs>_<offset>.<vso|pso|gso>` files and `programs.json` to disk, **Save HLSL…** to save the selected program's decompiled `.hlsl` source, or run **Export HLSL…** and (for `.spkg`) **Export WGSL…** from **Text**, the **Tree** context menu, the **Export** menu, or the **Command palette** (`Ctrl+Shift+P`).

## CLI mode

Extract every program and `programs.json` from a shader package, with optional `fxc /dumpbin` disassembly (`.asm`) and client material matching:

```powershell
ddon-client-explorer shader extract work\files\pkg.spkg --disasm --client -o work\spkg
```

Decompile to HLSL (optionally saving `fxc.exe` diagnostics under `--log` and adding `--effect <mfx>` comment annotations), or translate and validate as WGSL:

```powershell
ddon-client-explorer shader hlsl work\files\pkg.spkg --effect "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" --fxc C:\path\to\fxc.exe --log work\hlsl-logs -o work\hlsl
ddon-client-explorer shader naga work\files\pkg.spkg -o work\wgsl
```

Replace a single program by its `programs.json` index (in place or forked with `--fork` onto a specific `--shader` or `--request-id`), append a new VS/PS shader entry with `shader add`, verify an HLSL edit standalone with `shader compile`, or repack a whole extracted directory:

```powershell
ddon-client-explorer shader compile work\files\pkg.spkg 42 work\edited.hlsl -o work\edited.pso
ddon-client-explorer shader replace work\files\pkg.spkg 42 work\edited.pso -o work\out\pkg.spkg
ddon-client-explorer shader replace work\files\pkg.spkg 42 work\edited.hlsl --hlsl --fork --request-id 0x1234 --effect "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" -o work\out\pkg.spkg
ddon-client-explorer shader add work\files\pkg.spkg --vs work\new_vs.hlsl --ps work\new_ps.hlsl --hlsl --effect "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" --playout 0 --request-id 0x5678 -o work\out\pkg.spkg
ddon-client-explorer shader pack work\files\pkg.spkg work\spkg -o work\out\pkg.spkg
```

Inspect `.mfx` effect source (`--dialect tree` or `--dialect d3d9`), inspect or round-trip `.mfx` objects as JSON (`shader mfx`), emit per-pass HLSL programs (`shader programs`, writing `programs.tsv`, `compiled.tsv`, or `proven.json` with `--proven`), solve `.spkg` request keys (`shader solve`, writing `solved.json`), or reverse-map a `.spkg` back to `.mfx` `(technique, pass)` candidates (`shader reverse`, writing `reverse.json`):

```powershell
ddon-client-explorer shader source "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" --dialect d3d9 -o work\effect.hlsl
ddon-client-explorer shader mfx inspect "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" --kind CBUFFER
ddon-client-explorer shader mfx export-json "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" --object TMaterialStd -o work\tech.json
ddon-client-explorer shader mfx import-json "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" work\tech.json -o work\out\DDOShaderPackage.mfx
ddon-client-explorer shader programs "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" --package work\files\pkg.spkg -o work\mfx_programs
ddon-client-explorer shader solve work\files\sa\DX9\root.spkg --effect "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" --tier small --tier tier1 --client -o work\solve
ddon-client-explorer shader programs "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" --package work\files\pkg.spkg --proven --solved work\solve\solved.json --tier tier1 --ctab-align --client -o work\mfx_proven
ddon-client-explorer shader reverse work\files\pkg.spkg --effect "$env:DDON_CLIENT_DIR\usershader\DDOShaderPackage.mfx" --solved work\solve\solved.json --validate-tier tier1 --client -o work\reverse
```

In `shader solve`, repeatable `--tier <small|tier1|tier2|all-tractable>` and `--client [<dir>]` seed `solved.json` before bounded per-shader inversion (`--budget <n>`, `--top-k <n>`, `--max-tex <n>`). In `shader programs --proven`, `--tier <small|tier1|tier2|all-tractable>` (default `tier1` when `--techniques` is empty), `--techniques <list>`, and `--passes <list>` scope the table-proven enumeration; `--solved <json>` adds verified hits from `solved.json`; `--ctab-align` aligns semantic evaluation bindings by `CTAB` name and usage semantic; and `--client [<dir>]` tags `reached_by_materials` and includes material-reached targets in `proven.json`. In `shader reverse`, `--top-k <n>` (default `3`) sets the candidate count per entry; `--validate-tier`, `--client [<dir>]`, and `--solved <json>` evaluate Top-1, Top-3, and MRR against enumerated effect-table hits, client `rMaterial` hits, and solved hits; `--unhashed-only` keeps entries outside the ground-truth or package table set; and `--program <n>` selects a single global program index.

`shader` subcommands take local `.spkg` and `.mfx` files (`--client [<dir>]` on `shader extract`, `shader solve`, `shader programs --proven`, and `shader reverse` reads archived `rMaterial` requests from the client folder). Extract archived `.spkg` files first with `extract`, and register extracted folders containing `programs.json` via `mod add --file <dir>` so `mod build` packs them into patched archives verified by `mod check` or `verify`.

| Command | Key flags and options | Purpose |
| --- | --- | --- |
| `shader extract` | `<spkg> -o <dir>`, `--disasm`, `--fxc <path>`, `--layout pc\|ps4`, `--client [<dir>]` | Write per-stage program files and `programs.json` |
| `shader replace` | `<spkg> <index> <file> -o <spkg>`, `--hlsl`, `--entry <name>`, `--fxc <path>`, `--force`, `--fork`, `--shader <index>`, `--request-id <id>`, `--effect <mfx>`, `--layout pc\|ps4` | Replace one program stream in place or forked onto a target shader/request (from bytecode or compiled HLSL) |
| `shader add` | `<spkg> --vs <file> --ps <file> --effect <mfx> -o <spkg>`, `--playout <index> \| --layout-streams <names>`, `--request-id <id>`, `--hlsl`, `--vs-entry <name>`, `--ps-entry <name>`, `--fxc <path>`, `--layout pc\|ps4` | Synthesize and append a new VS/PS shader entry (and optional request-id binding) to a PC `.spkg` |
| `shader compile` | `<spkg> <index> <hlsl>`, `[-o <bin>]`, `--entry <name>`, `--fxc <path>`, `--layout pc\|ps4` | Compile HLSL against a program's target and `CTAB` flags and verify L1–L3 equivalence |
| `shader pack` | `<spkg> <dir> -o <spkg>`, `--layout pc\|ps4` | Rebuild a `.spkg` from an extracted folder and `programs.json` |
| `shader hlsl` | `<spkg> -o <dir>`, `--program <n>`, `--effect <mfx>`, `--fxc <path>`, `--log <dir>`, `--layout pc\|ps4` | Decompile programs to HLSL, optionally annotate from `.mfx`, and run 4-layer `fxc` verification into `hlsl.json` |
| `shader naga` | `<spkg>`, `[-o <dir>]`, `--layout pc\|ps4` | Translate and validate vertex and pixel programs as diagnostic and preview WGSL |
| `shader source` | `<effect> -o <hlsl>`, `--dialect tree\|d3d9`, `--layout pc\|ps4` | Write `.mfx` effect structs and functions as HLSL |
| `shader programs` | `<effect> -o <dir>`, `--fxc <path>`, `--log <dir>`, `--package <spkg>`, `--proven`, `--solved <json>`, `--tier <tier>`, `--techniques <list>`, `--passes <list>`, `--ctab-align`, `--client [<dir>]`, `--layout pc\|ps4` | Emit trimmed `.mfx` pass stage HLSL, match against a `.spkg`, or run table-proven L1–L4 verification into `proven.json` |
| `shader reverse` | `<spkg> --effect <mfx> -o <dir>`, `--top-k <n>`, `--solved <json>`, `--validate-tier <tier>`, `--client [<dir>]`, `--unhashed-only`, `--program <n>`, `--layout pc\|ps4` | Reverse-map `.spkg` shaders and programs to `.mfx` `(technique, pass)` candidates in `reverse.json` |
| `shader solve` | `<spkg> --effect <mfx> -o <dir>`, `--tier <tier>`, `--client [<dir>]`, `--budget <n>`, `--top-k <n>`, `--max-tex <n>`, `--layout pc\|ps4` | Solve `.spkg` request keys via seeded enumeration, reachability, and bounded inverse search into `solved.json` |
| `shader mfx` | `inspect <mfx> [--kind <k>] [--name <s>]`, `export-json <mfx> -o <json> [--object <i\|name>]`, `import-json <mfx> <json> -o <mfx>`, `--layout pc\|ps4` | List `.mfx` objects, export full effects or single objects to JSON, and import JSON patches into PC `.mfx` binaries |

## Limits and further reading

- Geometry programs (`gs_list`) are extracted by `shader extract`, whereas `shader naga` translates vertex and pixel stages only.
- `shader replace` accepts a compiled Direct3D 9 token stream matching the target program's stage, or an HLSL source file with `--hlsl` when `fxc.exe` is available; `shader compile` runs HLSL compilation and L1–L3 verification without modifying a package (optionally writing compiled bytecode with `-o`).
- Some Shader Model 3 constructs or instructions in a `.spkg` may be refused by the HLSL decompiler or naga WGSL translator; refusal counts and reasons are printed in CLI summaries and shown inline in **Inspector**.
- See [Inspect and translate shaders](../how-to/inspect-and-translate-shaders.md), [Commands](../reference/commands.md#2d-gui-and-audio), and [The window](../reference/window.md#the-panes).
