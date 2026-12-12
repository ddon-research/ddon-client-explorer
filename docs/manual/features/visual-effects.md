# Visual effects

The explorer parses, edits, inspects and previews the client's five visual effect [resource classes](../../reference/glossary.md#class)—emitter lists, provider tables, texture-atlas animations, 2D effects and joint-following strip meshes—through both the desktop window's **Inspector** and **3D** panes (**GUI mode**) and the command line (**CLI mode**).

## At a glance

| Class | Extension | Version & magic | Layouts | Role | Reference |
| --- | --- | --- | --- | --- | --- |
| `rEffectList` | `.efl` | `0x20120306` (`EFL\0`) | `pc`, `ps4` (same bytes) | Emitter definitions, joints and typed parameter/keyframe records | [rEffectList](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/effect/rEffectList/) |
| `rEffectProvider` | `.epv` | `20` (`epv\0`) | `pc`, `ps4` (same bytes) | Unit effect provider tables linking `.efl`, `.e2d`, motion syncs and events | [rEffectProvider](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/effect/rEffectProvider/) |
| `rEffectAnim` | `.ean` | `0x20120224` (`EAN\0`) | `pc`, `ps4` (same bytes) | Texture-atlas UV animation sequences and `SEQ_PAT` frame rectangles | [rEffectAnim](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/effect/rEffectAnim/) |
| `rEffect2D` | `.e2d` | `0x20120306` (`E2D\0`) | `pc`, `ps4` (same bytes) | Screen-space / 2D effect units, generators, particles, life and move blocks | [rEffect2D](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/effect/rEffect2D/) |
| `rEffectStrip` | `.efs` | `0x20080912` (`EFS\0`) | `pc`, `ps4` (same bytes) | Ribbon/strip mesh parts (`PARTS_PARAM`, vertices and triangles) on model joints | [rEffectStrip](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/effect/rEffectStrip/) |

Sample documents, each written by `export --to json --enrich` from one file of the client's build 02030004 and kept in the client data repository: [`rEffectList`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/EM/EM010100/effect/efl/cm/cm000/l_cm001_53.efl.json), [`rEffectProvider`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/EM/EM010100/effect/epv/em/em0101/p_em0101.epv.json), [`rEffectAnim`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/EM/EM010100/effect/tex/cm/t_cm00_00.ean.json), [`rEffect2D`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/SHL/SHL_common_GR0/effect/rtt/cm/e_cm000_00.e2d.json), [`rEffectStrip`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/SHL/SHL_job06_GR13/effect/efs/cm/r_cm000_10.efs.json).

| Mode | Capabilities | Reference |
| --- | --- | --- |
| **GUI mode** (`ddon-client-explorer-gui`) | **Objects -> Effects** catalogue, **3D** billboard and strip simulation (`Alt+5`) with **Play** / **Time** scrubber and **Save 3D Screenshot PNG…**, **Inspector** emitter/keyframe tree (`Alt+I`) with clickable jumps, and inline JSON editing in **Text** (`Alt+3`) | [The window](../reference/window.md#the-panes) |
| **CLI mode** (`ddon-client-explorer`) | `export`, `check`, and `import` JSON/YAML round-trips for `.efl`, `.epv`, `.ean`, `.e2d`, and `.efs`, plus `mod add`, `mod build`, and `mod check` | [Commands](../reference/commands.md#modding) |

## Parsing, resolution and round-trip rules

The diagram below answers how the five effect classes link to one another and feed the **Inspector** tree and **3D** particle simulation. Arrows show resource references and preview flow; node colours mark effect files (amber), referenced textures and models (grey), the particle simulator (blue) and **Inspector** or **3D** views (green).

```mermaid
flowchart LR
  Epv["rEffectProvider (.epv)"]:::data --> Efl["rEffectList (.efl)"]:::data
  Epv --> E2d["rEffect2D (.e2d)"]:::data
  Efl --> Ean["rEffectAnim (.ean)"]:::data
  Efl --> Efs["rEffectStrip (.efs)"]:::data
  Efl --> Tex["rTexture (.tex) & rModel (.mod)"]:::external
  Efl --> Insp["Inspector Tree & Jump Links"]:::application
  Epv --> Sim["Cached 3D Particle Simulation"]:::framework
  Efl --> Sim
  Ean --> Sim
  E2d --> Sim
  Efs --> Sim
  Sim --> View3d["3D Viewport Billboards & Strips"]:::application
```

- **Shared PC and PS4 bytes:** All five effect classes store fixed-width structures without pointer-sized fields in their binary files, so the PC and PS4 [layouts](../../reference/glossary.md#layout) produce identical bytes.
- **`rEffectList` (`.efl`) and `rEffect2D` (`.e2d`):** Both store a fixed header (`BaseFps`, `ParamBuffSize` and index counts) followed by an offset-addressed parameter buffer containing emitter indices (`Generator`, `Particle`, `Life`, `Move`) and typed parameter or keyframe blocks (`KeyframesU32`, `KeyframesF32`, `KeyframesColor`, `KeyframesVector3`, `Billboard`, `Model`, `Polygon`, `Line`, `Screen`). The writer validates buffer boundaries and recomputes `ParamBuffSize` and block offsets cleanly on [round trip](../../reference/glossary.md#round-trip).
- **`rEffectProvider` (`.epv`), `rEffectAnim` (`.ean`) and `rEffectStrip` (`.efs`):** `rEffectProvider` holds three counted lists (`mpEffectIndex` elements each naming up to 8 `.efl` lists and 1 `.e2d`, `mpMotSyncList` and `mpEventList`). `rEffectAnim` stores sequential `SEQ_INDEX` and `SEQ_PAT` UV pattern records and refuses zero-byte parameter buffers. `rEffectStrip` computes `PartsNum` and `ParamBuffSize` from its vertex and triangle part list.
- **Asset resolution:** For **3D** preview and **Inspector** jumps, the explorer resolves referenced `.tex`, `.mod`, `.ean`, `.efs`, `.efl`, `.e2d` and `.srqr` paths through the client's [archives](../../reference/glossary.md#archive) and loose native files once per selected record and caches them in memory.

## GUI mode

![3D pane on l_cm001_70.efl at 0.30s showing 7 emitters, 7 billboards, Play button, Time scrubber, camera controls, and Save 3D Screenshot PNG button](../../images/features/visual-effects.png)

*The **3D** pane simulating `effect/efl/cm/cm000/l_cm001_70.efl` at `0.30s`, showing `7 emitters, 7 billboards` over the ground plane alongside **Play**, the **Time** scrubber, camera controls, and **Save 3D Screenshot PNG...**. Click any image to zoom and pan.*

In `ddon-client-explorer-gui`, selecting any of the five effect classes populates **Inspector** and activates live preview in **3D**:

- **Objects -> Effects:** Groups effect archives and sub-folders across the client (`effect_common`, `effect_event`, job effect archives, `game_common`, `ui/GUIField` and other VFX archives) and opens the primary `.efl` or `.epv` preview directly in **3D** ([The window](../reference/window.md#game-objects)).
- **3D billboard and strip simulation (`Alt+5`):**
  - Evaluates cached camera-facing particle billboards and strip meshes over a reference ground plane, supporting alpha and additive blending, `.ean` pattern cycling, `TexScroll` UV scrolling, fade-in/keep/vanish curves and keyframe colour/size interpolation.
  - Controls above the viewport provide **Save 3D Screenshot PNG...**, **Play** / **Pause**, a **Time** scrubber slider (in seconds, wrapping at the effect's computed loop duration), a live `<N> emitters, <M> billboards` readout and camera presets (**Frame all**, **Orthographic**, axis buttons, **FOV**, **Sensitivity**, **Invert Y**, **Fly speed**).
  - For `.ean` files without a parent `.efl`, a procedural UV atlas highlights sequence pattern rects; for `.efs` files, strip triangles render directly in the 3D scene.
- **Inspector emitter and keyframe tree (`Alt+I`):**
  - Displays a top summary line (base FPS, emitter, joint, keyframe and linked-resource counts) and deduplicated **Linked resources:** quick-jump buttons at the top.
  - Expands into collapsible hierarchies per format: **Emitters** (`Generator`, `Particle`, `Life`, `Move`) and **Parameter & Keyframe Records** (with byte offsets and key counts) for `.efl`; **EffectIndex** elements, **Motion Syncs** and **Events** for `.epv`; **Sequence** and **Pattern** UV rects for `.ean`; **2D Emitter** entries for `.e2d`; and **Strip Part** vertex/triangle counts for `.efs`.
  - Any node referencing a texture (`tex:`), model (`mod:`), animation (`ean:`), strip (`efs:`), sub-effect (`efl:`, `e2d:`) or sound request (`srqr:`) renders clickable `-> <path>` jump buttons that select the target asset directly in **Tree**.
- **Inline editing:** In the **Text** pane (`Alt+3`), **Edit JSON** opens an inline editor with line numbers, **Validate**, **Apply** (`Ctrl+S`) and **Cancel**, staging modified effect binaries into **Changes** (`Alt+C`). **Fields** (`Alt+7`), **Hex** (`Alt+8`) and **Dependencies** (`Alt+9`) remain available alongside **Inspector**.

## CLI mode

In `ddon-client-explorer`, every effect class (`.efl`, `.epv`, `.ean`, `.e2d`, `.efs`) exports to editable JSON or YAML [documents](../../reference/glossary.md#document), validates in memory, and compiles back byte for byte through the generic document commands ([Commands](../reference/commands.md#modding)):

```powershell
ddon-client-explorer export work\effect\ef_fire.efl --to json -o work\docs
ddon-client-explorer check work\docs\ef_fire.efl.json
ddon-client-explorer import work\docs\ef_fire.efl.json -o work\rebuilt
```

### `export`, `check` and `import` flags

| Command | Flag | Purpose |
| --- | --- | --- |
| `export <in…>` | `--to json\|yaml` | Output [document](../../reference/glossary.md#document) format |
| `export <in…>` | `-o, --out <dir>` | Destination folder; recursive input folders keep their relative paths |
| `export <in…>` | `--layout pc\|ps4` | Binary layout of input files (default `pc`) |
| `export <in…>` | `--enrich <rom>` | Write `cResPath` resource paths and enum names beside their values, in a document for reading (alias `--client`) |
| `export <in…>` | `--translation <csv>` / `--no-cache` / `--rescan` | Add translation CSV text beside each name, bypass the index cache, or rescan archives |
| `check <in…>` | `--layout pc\|ps4` | Validate edited documents in memory against writer rules; defaults to each document's layout |
| `import <in…>` | `-o, --out <dir>` | Destination folder for rebuilt `.efl`, `.epv`, `.ean`, `.e2d` or `.efs` files |
| `import <in…>` | `--layout pc\|ps4` | Override the layout recorded in the document |

- **Modding workflow (`mod build`, `mod check`):** Stage edited `.efl.json` / `.yaml` (and sibling `.epv`, `.ean`, `.e2d`, `.efs`) documents in `mod.json` with `mod add`, build patched archives with `mod build`, and verify read-back against both the edited documents and unchanged client entries with `mod check` ([Commands](../reference/commands.md#modding)).

## Limits and further reading

- **Preview approximation:** The **3D** particle simulator previews billboard, UV-scroll, curve and strip approximations for visual inspection rather than reproducing every game-engine shader, distortion pass or stage collision bounce.
- **No external VFX interchange:** Effect resources are edited as structured JSON or YAML documents rather than exported to glTF/GLB.
- **Further reading:** [Commands](../reference/commands.md#modding), [The window](../reference/window.md#the-panes), [Export a model to glTF](../how-to/export-a-model.md), and [Effect classes](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/effect/) on the client data site.
