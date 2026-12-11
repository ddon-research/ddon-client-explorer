# Stages and layouts

`ddon-client-explorer` resolves whole stages from [`rStageInfo`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/stage-and-map/rStageInfo/), [`rLayout`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/stage-and-map/rLayout/) (`.lot`), [`rZone`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/stage-and-map/rZone/) and stage scheduler files into layered 3D scenes, inspects stage events and dependencies, and brings moved objects, edited models and edited collisions back as [mods](../../reference/glossary.md#mod).

## At a glance

| Capability | CLI command | Window surface | Notes |
| --- | --- | --- | --- |
| Dependency tree | `stage deps <number>` | **Objects -> Stages** (`completeness` & collapsible skip lists) | Separates missing geometry from auxiliary non-geometry & deferred entries |
| Stage 3D export | `stage export <number> -o <dir>` | **Export Stage glTF…** in **Objects -> Stages** & **3D** | Exports per-layer glTF scene (`st<NNNN>.gltf`) + `st<NNNN>.ddon-stage.json` [sidecar](../../reference/glossary.md#sidecar) |
| Stage 3D import | `stage import <scene.gltf> --client <rom> --client-build <build> -o <mod>` | **Import Stage glTF…** -> **Confirm Stage Import Edits** modal | Stages moved `.lot` placements plus edited models and collisions |
| Stage events | `stage events <number> [--json]` | — | Walks stage `rAIFSM` trees and joins against the event register & archive index |
| Interactive 3D inspection | — | **Objects -> Stages** + **3D** pane | Layer toggles, **Sectors** / **Load High-Res Sectors**, **Load object layouts**, **Zone bounds**, **Day** / **Night** lights, live **Pos (cm)** / **Rot (deg)** / **Scale** editing |

## Parsing, resolution and round-trip rules

Starting from a stage number (`mStageNo`), the explorer reads the stage list (`scr\stage_list`, `rStageList`), matches stage names from `ui\00_message\common\stage_list`, locates the stage's `rStageInfo` in its own archive (`st<NNNN>.arc`) and walks every linked resource across the [client folder](../../reference/glossary.md#client-folder).

```mermaid
flowchart TD
  INFO["rStageInfo (stNNNN.arc)"]:::data --> SDL["Model, light & effect schedulers (.sdl)"]:::framework
  INFO --> SBC["mprScrSbc / mprEffSbc (.sbc)"]:::framework
  INFO --> LOT["rLayout files (.lot) & sibling sectors (stNNNN_XX.arc)"]:::framework
  SDL -->|MODE_DEFAULT set| SCENERY["scenery layer"]:::application
  SDL -->|MODE_DEFAULT clear| PROXY["shadow proxy layer"]:::application
  LOT -->|om records| OBJ["objects & object collision layers"]:::application
  SBC --> COL["scroll & effect collision layers"]:::application

  classDef foundation fill:#ede9fe,stroke:#6d28d9,color:#1e1b4b
  classDef framework fill:#dbeafe,stroke:#1d4ed8,color:#0c1a3d
  classDef application fill:#dcfce7,stroke:#15803d,color:#052e16
  classDef external fill:#f1f5f9,stroke:#64748b,color:#0f172a
  classDef data fill:#fef3c7,stroke:#b45309,color:#451a03
```

The diagram answers how a stage's dependency tree maps into 3D scene layers; arrows show how scheduler flags, collision slots and layout records assign geometry to layers.

- **Six scene layers:** Stage planning places geometry into six layers: `scenery` (scheduler units with `MODE_DEFAULT` set, transformed by `mPos`, `mAngle` and `mScale`), `shadow proxy` (scheduler units lacking `MODE_DEFAULT`), `objects` (`rLayout` object records `mrModel` transformed by `T(mPosition) · Ry · Rx · Rz · S(mScale)`), `object collision` (`mrObjCollision` `.col` shapes at each object placement), `scroll collision` (`mprScrSbc` `.sbc`) and `effect collision` (`mprEffSbc` `.sbc`).
- **Sibling sector archives:** When a stage has sibling high-resolution sector archives beside its main archive (`<stage>_<digits>.arc`, such as `st0100_00.arc`), they are discovered automatically and sorted by sector index.
- **Stage light schedulers:** Light and effect `rScheduler` tracks (`uHemiSphereLight*`, `uPointLight*`, `uDirectionalLight*`, `uAmbientLight*` and equivalents) extract both daytime and nighttime RGB colours, positions, directions and falloff ranges for **Day** and **Night** lighting presets.
- **Separated missing-file vs auxiliary non-geometry counts:** Auxiliary non-geometry slots (`mrCollision*`, `mrSoundRequest`, `mrEffectProvider`, `mrMotionList`, `rNavigationMesh`, `rZone`, `rWeather*`, `mpGrass`, `OmResource` and non-model scheduler units) and deferred gameplay records (`npc`, `enemy`, `quest flag`) are counted separately from true missing geometry or layout files so [completeness](../../reference/glossary.md#completeness) stays accurate.
- **Parts layouts:** Layouts under `scr\pd\` (`parts_layouts`) depend on run-time `mPartsOffset` spacing computed when the stage builds; `stage export` draws them without that offset, logs `not-applied\tgroup offset`, and `stage import` refuses moves inside them.

## Exporting, importing and editing

### Command line

```powershell
# Inspect dependencies or FSM event calls
ddon-client-explorer stage deps 100 --strict
ddon-client-explorer stage events 100 --json

# Export stage 100, edit in Blender, and import back as a mod
ddon-client-explorer stage export 100 --out work\stage\st0100
ddon-client-explorer stage import work\stage\st0100\st0100.gltf --client "$env:DDON_CLIENT_DIR\rom" --client-build 02030004 -o work\mod
```

- `stage deps <number>` accepts `--client <dir>`, `--json`, `--strict` (exits 1 on missing non-runtime resources) and `--strict-applied` (also exits 1 on unapplied nodes).
- `stage export <number>` writes `<out>/st<NNNN>.gltf` (scaled `0.01` from centimetres to metres under layer root nodes `st<NNNN> <layer>`), `<out>/st<NNNN>.ddon-stage.json` and per-model/per-collision subfolders (`<folder>/<name>.gltf`, `.bin`, PNG textures and `.ddon.json` sidecars), printing `drawn`, `layer`, `not-applied` and `completeness` lines.
- `stage import <scene.gltf> --client <rom> --client-build <build> -o <mod>` verifies every client entry's SHA-256 hash against `st<NNNN>.ddon-stage.json`, exports JSON [documents](../../reference/glossary.md#document) for layouts with moved, rotated or scaled records (`mPosition`, `mAngle`, `mScale`), copies any modified scenery, object or collision subfolder files (with `.ddon.json` for models) and writes `mod.json`. Unchanged layouts are checked in memory for byte-identical round-trip and omitted from the mod.
- `stage events <number>` walks `rAIFSM` files in the stage's archives and prints `fsm`, `node`, `action`, `event`, `stage_no`, `event_no`, event register metadata (`id`, `type`, `flags`), archive status and referenced NPC IDs (`--json` for structured output).

### In the window

- **Exporting and importing from Objects -> Stages:** **Export Stage glTF…** writes the same scene and sidecar bundle from the window. **Import Stage glTF…** validates the edited `st<NNNN>.gltf` and opens the **Confirm Stage Import Edits** modal listing changed vs unchanged file counts, summary lines and byte sizes before staging them into **Changes** on **Stage <N> Edit(s)**.
- **Live placement editing in 3D:** Clicking any object placement in the **3D** viewport selects it and displays its **Picked: <name> (<layout>, record <id>)** summary, clickable file links and live **Pos (cm)**, **Rot (deg)** and **Scale** drag fields. Adjusting a value updates the GPU instanced transform immediately and stages the modified `rLayout` record into the edit buffer when the drag or edit finishes.

## Visualisation, playback and inspection

Choosing a stage in **Objects -> Stages** opens its controls and GPU-instanced **3D** viewport ([The window](../reference/window.md#the-panes)):

- **Per-layer checkboxes:** Six checkboxes toggle **scenery**, **shadow proxy**, **objects**, **object collision**, **scroll collision** and **effect collision** individually, each labelled with its placement count.
- **Sector picker and high-res sectors:** When sibling sector archives exist, the **Sectors** drop-down switches between **Base stage only**, **All sectors** and individual sectors, paired with a quick **Load High-Res Sectors** / **Base Stage Only** button.
- **On-demand layout loading:** Heavy stages with more than 16 layout files defer layout parsing until needed; clicking **Load object layouts (<N>)** resolves and draws them in the background without blocking initial scenery display. **Layout** filters placements to a single `.lot` file.
- **Viewport overlays and lighting:** In the **3D** toolbar, **Zone bounds** renders `rZone` boundary shapes as a depth-tested wireframe overlay, **Day** / **Night** switches extracted scheduler lights under **Lit** or **Shaded** mode, **Interior 2-sided** overrides single-sided backface culling on indoor faces, **Frame selection** (`Shift+F`) frames the picked placement and **completeness** plus collapsible **<N> parts missing or not applied** and **Auxiliary & deferred details (<N>)** sections report resolution status.

## Limits and further reading

- `stage import` refuses added or deleted object nodes, duplicate placement of the same `(file, mID)`, missing `extras.file`/`extras.id` custom properties, moves in `scr\pd\` parts layouts and mesh edits saved only inside the combined scene buffer rather than the file's own subfolder `.gltf`.
- Step-by-step walkthrough: [Export and import a stage](../how-to/export-a-stage.md).
- Full CLI options and GUI dock reference: [Commands](../reference/commands.md#3d-and-scenes) and [The window](../reference/window.md#game-objects).
- Underlying client formats: [`rStageInfo`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/stage-and-map/rStageInfo/), [`rLayout`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/stage-and-map/rLayout/), [`rZone`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/stage-and-map/rZone/), [Stage structure](https://ddon-research.github.io/ddon-data-s2/explanation/resources/stage-structure/) and [Stage layouts](https://ddon-research.github.io/ddon-data-s2/explanation/resources/stage-layouts/).
