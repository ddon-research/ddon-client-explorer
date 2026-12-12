# Events, cutscenes and dialogue

The explorer resolves, exports and plays the client's cutscene timelines, AI state machines, conversation scripts and localised message packages through both the desktop window's **Inspector** and **Details** panes (**GUI mode**) and the command line (**CLI mode**). It pairs `event` CLI exports (animated glTF/GLB cutscenes, WebVTT subtitles and audio cues) with live 3D cutscene scrubbing, pan-and-zoom node graphs and a searchable dialogue reader in the window.

## At a glance

| Class | Extension | Version & magic | Layouts | Role | Reference |
| --- | --- | --- | --- | --- | --- |
| `rScheduler` | `.sdl` | `22` (`SDL\0`) | `pc`, `ps4` | Cutscene and event timeline tracks, keyframes, cameras, actors, lights, subtitles and audio cues | [rScheduler](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/event-and-camera/rScheduler/) |
| `rAIFSM` | `.fsm` | `2` ([XFS](../../reference/glossary.md#xfs)) | `pc`, `ps4` | AI finite state machine nodes, clusters, actions and conditional transitions | [rAIFSM](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/ai-and-fsm/rAIFSM/) |
| `rScenario` | `.sce` | `6` ([XFS](../../reference/glossary.md#xfs)) | `pc`, `ps4` | Scenario and NPC dialogue flow graphs referencing `.gmd` message indices | [rScenario](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/event-and-camera/rScenario/) |
| `rPawnQuestTalk` | `.pqt` | `1` (`PQT\0`) | `pc`, `ps4` | Pawn quest talk dialogue trees (`cTalkData`) | [rPawnQuestTalk](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/game-data-other/rPawnQuestTalk/) |
| `rGUIMessage` | `.gmd` | `0x10302` (`GMD\0`) | `pc`, `ps4` | Localised message packages with hashed keys and UTF-8 or code page 932 text | [rGUIMessage](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/gui-and-text/rGUIMessage/) |

Sample documents, each written by `export --to json --enrich` from one file of the client's build 02030004 and kept in the client data repository: [`rScheduler`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/base/fade/fade_in.sdl.json), [`rAIFSM`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/event/st0100/st0100ev010/event/st0100/ev010/fsm/n0008.fsm.json), [`rScenario`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/stage/st0100/st0100_00/scr/st0100/etc/st0100_door_00.sce.json), [`rPawnQuestTalk`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/MyRoom/etc/npc/PawnQuestTalk.pqt.json), [`rGUIMessage`](https://github.com/ddon-research/ddon-data-s2/blob/main/client/02030004-v2/MyRoom/ui/00_message/common/furniture_group_name.gmd.json).

| Mode | Capabilities | Reference |
| --- | --- | --- |
| **GUI mode** (`ddon-client-explorer-gui`) | **Objects -> Events** / **Dialogs** / **Scenarios**, **Inspector** timeline scrubber (`Alt+I`) with **Cue Markers**, **All Timeline Cues** and live **3D Cutscene Preview**, **2D** pan-and-zoom `.fsm`/`.sce`/`.pqt` node graphs, **Details** dialogue reader (`Alt+D`), and **Table** (`Alt+T`) / **Text** (`Alt+3`) editing | [The window](../reference/window.md#the-panes) |
| **CLI mode** (`ddon-client-explorer`) | `event list`, `event resolve`, `event export` (glTF/GLB, `.timeline.json`, `.vtt`, `.audio.json` and WAV), generic `export` / `check` / `import` for `.sdl`, `.fsm`, `.sce`, `.pqt` and `.gmd`, plus `mod build` and `mod check` | [Commands](../reference/commands.md#3d-and-scenes) |

## Parsing, resolution and round-trip rules

The diagram below answers how an event (`stNNNNevMMM`) or dialogue flow connects `.sdl` timelines, `.fsm`/`.sce`/`.pqt` graphs and `.gmd` messages into exported files and interactive panes. Arrows show resolution and export flow; node colours mark client files (amber) and exported or window outputs (green).

```mermaid
flowchart LR
  Evp["event_list.evp"]:::data --> Sdl["rScheduler (.sdl)"]:::data
  Sdl --> Cam["uOfsMotionCamera (.lcm)"]:::data
  Sdl --> Actors["Models & Motions (.mod / .lmt)"]:::data
  Sdl --> Lights["Punctual Lights"]:::data
  Sdl --> Telop["uGUITelop -> rGUIMessage (.gmd)"]:::data
  Sdl --> Sound["uSoundStream (.stqr -> .sngw/.xsew)"]:::data
  Fsm["rAIFSM / rScenario / rPawnQuestTalk"]:::data --> Telop
  Cam --> Gltf["glTF / GLB + timeline.json + .vtt + audio"]:::application
  Actors --> Gltf
  Lights --> Gltf
  Telop --> Gltf
  Sound --> Gltf
  Sdl --> Insp["Inspector Timeline, 3D Preview & Node Graph"]:::application
```

- **`rScheduler` (`.sdl`):** The explorer reads `HEADER` (`frame_max`, `floor_frame`, `crc`), `TRACK` hierarchy and keyframe/value blocks relative to the data block start. It supports both PC and PS4 [layouts](../../reference/glossary.md#layout) (`pc32` rules widen header, tracks and resource values to 8-byte alignment on PS4) at 30 frames per second.
- **Event lookup (`event_list.evp`):** `base/event/event_list.evp` registers event IDs, `stNNNNevMMM` names, types, flags and archive paths under `rom/event/stNNNN/stNNNNevMMM.arc`. Resolution searches the event's own [archive](../../reference/glossary.md#archive), any `--loaded` archives in order, remaining indexed archives and loose native files.
- **State and dialogue graphs (`.fsm`, `.sce`, `.pqt`):** `rAIFSM` and `rScenario` are [XFS](../../reference/glossary.md#xfs) graphs; `rPawnQuestTalk` is a versioned framed class (`PQT\0` version `1`). All three round-trip as JSON/YAML [documents](../../reference/glossary.md#document) (`rAIFSM` and `rScenario` retain [by-files](../../reference/glossary.md#by-files) raw bytes only when a file carries values without a typed XFS representation).
- **`rGUIMessage` (`.gmd`):** Stores key names, a 256-bucket `HASH_TABLE_NODE` table and NUL-terminated message strings (UTF-8 or code page 932). The writer recomputes hashes, flags, links and buffer sizes automatically when you edit keys or strings.

## GUI mode

![Inspector pane on st0201ev010.sdl showing Cue Markers, 540 tracks, 98 cues, Frame 105, and All Timeline Cues (98)](../../images/features/events-cutscenes-and-dialogue.png)

*The **Inspector** pane open on `event/st0201/ev010/st0201ev010.sdl` at **Frame 105** (`540 tracks`, `98 cues`), showing the **Cue Markers** ruler, track keyframe diamonds and expanded **All Timeline Cues (98)** panel. Click any image to zoom and pan.*

In `ddon-client-explorer-gui`, cutscenes, AI state machines, scenarios and dialogue files open across **Objects**, **Inspector**, **Details**, **Table** and **Text**:

### Cutscene timeline and live 3D preview (`rScheduler`)

- **Objects -> Events:** Lists every `stNNNNevMMM` event with **Open Cutscene Timeline** (plus per-file buttons when an archive holds multiple `.sdl` schedules), **Include stage geometry** and **Decode audio to WAV** toggles, **Export Event...** and its dependency files (including `ui\00_message\event\stNNNN\evMMM`) ([The window](../reference/window.md#game-objects)).
- **Inspector timeline scrubber (`Alt+I`):**
  - Header showing `frame_max`, duration at 30 fps, track/cue counts and `crc`.
  - Transport bar: **Play** / **Pause**, **Step Back**, **Step Forward**, **Stop**, **Loop** checkbox, **Frame** integer slider (`0..=max`), timestamp readout, and **Tracks** filter with **Clear**.
  - **Cue Markers** ruler (clickable to jump directly to cue frames), virtualised track keyframe diamond canvas, **Sampled Frame** summary with **All Timeline Cues**, **Event Archive Audio**, **Active Sampled Tracks** and automatic `.gmd` subtitle and archive audio cue playback.
- **Live synced 3D Cutscene Preview:** Embedded beneath the timeline in **Inspector**, showing **Play 3D** / **Pause 3D**, **Prev**, **Next**, **Cutscene Cam** / **Orbit Cam** toggle (with camera frustum gizmo when orbiting), **Frame**, **Meshes**, **Skeletons**, **Lights** and **Stage** checkboxes, posed actors and a live `.gmd` subtitle banner synchronised with the active frame.

### Node graphs, dialogue reader and inline editing

- **Objects -> Dialogs & Details pane (`Alt+D`):** Lists NPC dialogue groups (`ui\00_message\npc\base\nNNNN`) and displays a searchable `.gmd` dialogue reader (**Search dialogue:** input, **Clear**, **Copy** per message, **Open Conversation Graph** and **Show NPC in 3D**).
- **Objects -> Scenarios:** Lists `rScenario` (`.sce`) files and opens the conversation graph automatically in **Inspector**.
- **2D pan-and-zoom node-graph viewer (`Alt+I`):** Renders `.fsm`, `.sce` and `.pqt` graphs with drag-to-pan, scroll-to-zoom, **Find node** search (**Clear**, **Prev Match**, **Next Match**), **Center Selected**, **Fit**, **1:1**, `-` / `+` zoom buttons, and a **Messages (.gmd)** selector (with `[msg #N]` fallback when no `.gmd` is chosen). The right-hand detail panel lists node metadata, **Actions** or **Dialogue Text**, clickable **Outgoing Transitions (`-> ...`)** and **Incoming Transitions (`<- ...`)** jump buttons, and a filtered node directory.
- **Table and Text editing:** In **Table** (`Alt+T`), edit `rGUIMessage` (`.gmd`) and XFS classes (`.fsm`, `.sce`) in a virtualised spreadsheet with CSV/TSV export and import; in **Text** (`Alt+3`), **Edit JSON** edits `.sdl`, `.fsm`, `.sce`, `.pqt` and `.gmd` documents inline and stages changes into **Changes**.

## CLI mode

In `ddon-client-explorer`, use `event list`, `event resolve` and `event export` for cutscenes, and `export` / `check` / `import` for `.sdl`, `.fsm`, `.sce`, `.pqt` and `.gmd` documents:

```powershell
ddon-client-explorer event list
ddon-client-explorer event resolve st0120ev045 --json --strict
ddon-client-explorer event export st0120ev045 --stage --audio -o work\events\st0120ev045.glb
ddon-client-explorer export work\ai\em010100.fsm --to json -o work\docs
ddon-client-explorer import work\docs\em010100.fsm.json -o work\rebuilt
```

### `event` and document flags

| Command | Flag | Purpose |
| --- | --- | --- |
| `event list` | `--rom <folder>` | Client folder (`nativePC` or `rom`); defaults to `DDON_CLIENT_DIR` (alias `--client`) |
| `event resolve [<event>]` | `--timeline <sdl>` | Repeatable explicit `.sdl` timeline path inside the event or client archives |
| `event resolve [<event>]` | `--archive <arc>` / `--loaded <arc>` | Event archive searched first, and repeatable preloaded archives searched in order |
| `event resolve [<event>]` | `--client <folder>` / `--json` | Client folder (alias `--rom`) and JSON report output |
| `event resolve [<event>]` | `--strict` / `--strict-applied` | Exit `1` on missing nodes (excluding runtime-drawn nodes), or also on unapplied nodes |
| `event export [<event>]` | `-o, --out <dir\|gltf\|glb>` | Output folder, `.gltf` path or `.glb` path |
| `event export [<event>]` | `--client <folder>` / `--archive <arc>` / `--timeline <sdl>` | Client folder (alias `--rom`), repeatable extra archives (alias `--loaded`), and explicit `.sdl` timelines |
| `event export [<event>]` | `--stage` / `--audio` | Merge stage scenery and object geometry (alias `--include-stage`), and decode `.sngw`/`.xsew` cues to 16-bit PCM WAVs |
| `event export [<event>]` | `--strict` / `--strict-applied` | Exit `1` on missing resources (or also unapplied resources) |
| `export <in…>` / `check` / `import` | `--to json\|yaml`, `-o, --out <dir>`, `--layout pc\|ps4` | Export, validate or rebuild `.sdl`, `.fsm`, `.sce`, `.pqt` and `.gmd` files byte for byte |

- **`event list`:** Reads `base/event/event_list.evp` and walks `rom/event`, printing tab-separated rows (`id`, `name`, `type`, `flags`, `fname`, `archive`), shadowed-ID warnings, archives without records and totals.
- **`event resolve`:** Resolves one event (`stNNNNevMMM` or archive path) or explicit `.sdl` timelines, listing every unit (`uOfsMotionCamera`, actors, lights, `uGUITelop`, `uSoundStream`), resource property edge, transitive dependency and [completeness](../../reference/glossary.md#completeness) count.
- **`event export`:**
  - Passing a directory writes `<stem>.gltf` (+ `<stem>.bin` + textures); passing `.gltf` or `.glb` sets the stem and container format directly.
  - **Cameras, actors and lights:** Evaluates `uOfsMotionCamera` (`mpCameraList` `.lcm`, `mCut`, `mFrame`, `mSpeed`) into animated perspective glTF cameras, exports posed/animated actor skeletons and meshes, and writes `KHR_lights_punctual` lights (`uPointLight`, `uSpotLight`, `uInfiniteLight`, `uBlinkPointLight`, `uHemiSphereLight`, `uDayNightPointLight`, `uDayNightSpotLight` and siblings). Pass `--stage` to merge stage scenery and object geometry.
  - **Timeline, subtitles and audio:** Always writes `<stem>.timeline.json`, `<stem>.vtt` (WebVTT subtitles from `uGUITelop` `(frame, MessageIndex)` cues and `.gmd` packages at 30 fps) and `<stem>.audio.json` (stream cue manifest from `uSoundStream` units). Pass `--audio` to decode referenced `.sngw` and `.xsew` streams to 16-bit PCM WAV files.
- **Modding workflow (`mod build`, `mod check`):** Register edited `.sdl`, `.fsm`, `.sce`, `.pqt` or `.gmd` JSON/YAML documents in `mod.json` with `mod add`, then build and verify patched archives with `mod build` and `mod check` ([Commands](../reference/commands.md#modding)).

## Limits and further reading

- **One-way cutscene export:** `event export` produces read-only glTF/GLB scenes, WebVTT subtitles, timeline manifests and decoded WAVs; there is no `event import` command to write an edited glTF cutscene back into `.sdl`.
- **Talk-only events:** Dialogue-only events without camera or actor units skip `.gltf`/`.glb` scene output and emit `.timeline.json`, `.vtt` and `.audio.json` alone.
- **Further reading:** [Commands](../reference/commands.md#3d-and-scenes), [The window](../reference/window.md#the-panes), [Export a camera, collision or navmesh to glTF](../how-to/export-camera-and-collision.md), [rScheduler](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/event-and-camera/rScheduler/) and [rAIFSM](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/ai-and-fsm/rAIFSM/) on the client data site.
