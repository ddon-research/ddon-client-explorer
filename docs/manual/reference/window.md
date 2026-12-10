# The window

`ddon-client-explorer-gui` is a window over a [client folder](../../reference/glossary.md#client-folder) or one [archive](../../reference/glossary.md#archive): a tree and object catalogue on the left, and docked panes on the right that inspect, draw, play and edit each selected record. It opens the client read-only and stages edits in memory: you can export individual assets, write an out-of-place [mod](../../reference/glossary.md#mod) folder (`Save Mod…`) or verified patched archives (`Build Modded Archives…`), or overwrite a single archive through the guarded `Replace in Archive…` confirmation modal.

## Menu bar, toolbar and opening a client

The top of the window holds a menu bar above a toolbar:

| Menu | What it holds |
| --- | --- |
| **File** | **Open client folder…**, **Open archive…**, **Open translation…**, **Recent clients** (the last ten opened paths, with **Clear recent clients**), **Rescan client folder**, **Save Mod…**, and **Build Modded Archives…**. |
| **Export** | All 16 export actions (raw bytes, JSON/YAML documents, PNG/DDS textures, BMFont + PNG pages, screen PNG, glTF/GLB + sidecar, 3D screenshot PNG, WAV/FLAC sound, HLSL/WGSL shaders, `names.tsv`, `catalogue.tsv`) and 6 import actions (JSON/YAML document, PNG/DDS texture, BMFont, glTF + sidecar, collision glTF/GLB, WAV/FLAC/OGG sound), enabled when the selection supports them. |
| **View** | **Theme** (`System`, `Dark`, `Light`), **UI scale** (`75%`, `100%`, `125%`, `150%`), **Graphics backend (next launch)** (`Auto`, `DX12`, `Vulkan`), and **Reset layout**. |
| **Help** | **Keyboard shortcuts**, opening a reference sheet of every key binding. |

The toolbar holds **Back** (`Alt+Left`) and **Forward** (`Alt+Right`) selection history buttons, four main buttons (**Open client folder**, **Open archive**, **Open translation**, **Command palette**), and the open state (*No client open*, *Indexing*, the folder's name, or an error banner).

You can also open a client folder, an `.arc` archive, or a translation CSV by dragging and dropping it onto the window, or start the window with `DDON_CLIENT_DIR` set to open that client folder at launch. Opening `nativePC` indexes archives under `rom` as well as archives outside `rom` (such as `sa/DX9/*.arc`) and loose native files; opening `rom` indexes only `rom`.

## The status bar

At the bottom: the [client build](../../reference/glossary.md#client-build) the folder records (or an editable **Build name** field where none is recorded), the record and archive counts, the index cache state, *rescanning* while scanning for added archives, the loaded translation CSV, the selected record's path, archive and stored/decoded byte sizes, `GPU: <adapter>` (or `GPU: unavailable`), and active background jobs with a **Cancel** button.

## The tree

The **Tree** pane lists every file whose extension names a [class](../../reference/glossary.md#class) the explorer reads, by its path, in folders you open and close; files of unrecognised extensions are counted above the list. Modified records staged in the edit buffer carry a `* ` marker before their name. Four filters narrow the tree:

- **Class** and **Archive**: drop-downs of the classes and the archives listed;
- **Glob**: a path pattern, such as `**/*.mod` for every model;
- **Search**: a part of a file's path (with an inline `×` clear button).

Every drop-down opens on a search field: type any part of a choice, in any case, to keep matching entries; arrow keys move the highlight, `Enter` picks it and `Escape` closes the list. Right-clicking a record opens a context menu with **Extract Raw…**, **Export JSON…**, **Export YAML…**, **Import JSON / YAML…**, and the export/import actions that apply to that class. `Up` / `Down`, `Right` / `Left` and `Enter` navigate folders and select records from the keyboard.

## Game objects

The **Objects** pane lists the client's game objects across **17 kinds**, a tab per kind with its count. **Find** filters by name, id or detail; **Export Names TSV…** writes `names.tsv` and **Export Catalogue TSV…** writes the loaded catalogue as TSV. Selecting an object lists its metadata, cross-link jump buttons to related objects, and clickable buttons for every file in its dependency set (missing files are named in place).

| Kind | Named by | What it shows and exports |
| --- | --- | --- |
| **Stages** | the stage list's names, with each stage's area | its dependency tree (`stage deps`), **Show the stage in 3D**, **Export Stage glTF…**, per-layer checkboxes (**scenery**, **objects**, **object collision**, **scroll collision**, **effect collision**, **shadow proxy**), **Layout** picker with on-demand **Load object layouts** for heavy stages, **completeness** summary, and click-to-pick placement inspection |
| **Maps** | the stage or land name | stage jump buttons, floor and mark counts, **Show the map in 2D**, floor picker, tile/spot markers in the 2D pane, and missing-part details |
| **Quests** | quest names' messages | quest archives (`quest\qNNNNNNNN`), `QuestSequenceList`, and `CycleQuestInfo` (`qci_`) quests |
| **Items** | the item list's names | item metadata, icon/craft details, and cross-links |
| **Equipment** | item names for weapons and armour | **Show equipment in 3D**, linked **Model** variant picker, and model/material files |
| **NPCs** | the NPC ledger's names | **Look** selector (`n<id>_<look>.ned`), **Show NPC in 3D**, **Export NPC glTF…**, and assembled part/equipment files |
| **Dialogs** | the NPC ledger's name of the NPC | the NPC's talk message files (`ui\00_message\npc\base\nNNNN`) |
| **Enemies** | the enemy groups' names | **Spawn montage** selector (`Montage N`), **Show enemy in 3D**, **Export Enemy glTF…**, motion list summary, completeness line, and archive-list files |
| **Jobs & Skills** | job and skill names | job parameters, normal/custom skill tables, and ability tables |
| **Areas & Warps** | area, land, field area, spot and warp names | area adjacency lists, field area tables, spot data, and warp locations |
| **Shops & Craft** | shop goods and craft tables | shop goods entries and crafting parameter records |
| **Effects** | domain and archive (no name table in the client) | effect archives, providers, and emitter files |
| **Audio** | stream group or archive (no name table in the client) | **Preview in Sound** button opening the first playable stream, wave or bank, plus audio records |
| **Awards & Guides** | achievement, emote and tutorial guide tables | achievement lists, emote groups, and tutorial dialog records |
| **Events** | stage and number (`stNNNNevMMM`; no name table in the client) | the records of the event's archive and its line message file (`ui\00_message\event\stNNNN\evMMM`) |
| **Scenes** | path (no name table in the client) | the file itself and its dependencies |
| **Screens** | path (title set in code, no name table in the client) | the screen file and its dependencies |

## The panes

The dock holds **12 panes**: **Tree** and **Objects** on the left, and **10 content panes** on the right. Content tabs appear only for the file kinds they apply to; when a new selection hides the focused tab, the file's main tab takes focus (`3D` for a mesh, `2D` for a picture, `Sound` for a sound, `Table` for a table, `Inspector` for a shader/material/effect, `Text` otherwise).

| Pane | Shown for | What it shows |
| --- | --- | --- |
| **Text** | every file | The [document](../../reference/glossary.md#document) with **Copy text**, **Edit JSON** (inline editor with **Validate**, **Apply**, **Cancel**), **Import file…**, **Undo** (`Ctrl+Z`), **Redo** (`Ctrl+Y` / `Ctrl+Shift+Z`), **Revert Entry**, **Modified** byte delta, and class-specific export/import buttons. |
| **Table** | `rGUIMessage`, `rMsgSet`, `rQuestTextData`, every `rTbl2` and `XFS` class, plus `rTable` and 23 table classes | Searchable, column-filterable, sortable spreadsheet with inline scalar/string editing into the edit buffer, **Copy CSV**, **Copy TSV**, edit-ledger badge and collapsible field list, enriched name badges, and clickable `cResPath` jump buttons. |
| **Inspector** | `rShaderPackage`, `rShader2`, `rMaterial`, `rEffectList`, `rEffectProvider`, `rEffectAnim`, `rEffect2D`, `rEffectStrip` | `.spkg` program table, constant table, and **HLSL** / **WGSL** tabs; `.mfx` techniques, passes, and render states; `.mrl` clickable `.tex` jumps, colour swatches, switches, and decoded blend/rasterizer/depth-stencil states; and effect emitter/keyframe trees with clickable jumps. |
| **2D** | `rTexture`, `rGUIFont`, `rBrowserFont`, `rGUI`, and **Maps** | **Nearest** / **Linear** filtering, **R** / **G** / **B** / **A** toggles, **1:1** / **Fit** zoom, **Layer** / **Level** pickers, and PNG/DDS/BMFont/Screen export & import buttons. Fonts add **Glyph boxes**, click-to-inspect **Selected glyph**, and live **Sample text** preview. `rGUI` adds **Sequence** and **Language** pickers, **Play** / **Pause** (`Space`), **Loop**, **Frame** slider, and collapsible **GUI Nodes** visibility filtering. |
| **3D** | **6 classes** (`rModel`, `rCollision`, `rObjCollision`, `rNavigationMesh`, `rMotionList`, `rCameraList`), plus **Stages**, **NPCs**, **Enemies** and **Equipment** | Offscreen-rendered viewport with **Export glTF + Sidecar…**, **Export GLB + Sidecar…**, **Import glTF + Sidecar…**, **Import Collision glTF / GLB…**, **Save 3D Screenshot PNG…**, **Frame all**, **Frame selection** (stages), **Wireframe**, shading modes (**Unlit**, **Lit**, **Shaded**, **Normals**), **Show helper proxies**, **Orthographic** (`5`), axis views (**Top** `7`, **Front** `1`, **Right** `3`, **Back** `Ctrl+1`, **Left** `Ctrl+3`, **Bottom** `Ctrl+7`), **FOV** (`20°–90°`), **Sensitivity**, **Invert Y**, and **Fly speed** (`0.01x–100x` with `1x` reset). Models show **Show skeleton bones**, **Bone Hierarchy**, **Parts**, and **Variant** presets; collisions pick triangles, show **Parts** and **Material Legend**, and import edited glTF/GLB geometry; `rObjCollision` toggles nodes; `rNavigationMesh` toggles **Walkable** / **Disconnected**; `rMotionList` plays posed skeleton skinning clips with **Root Travel** / **In-Place**, **Mirror**, and tree skeleton binding; `rCameraList` plays cuts with **View from cut** and an eye/target/up frustum overlay. |
| **Sound** | **7 classes** (`rSoundSourceMSADPCM`, `rSoundSourceOggVorbis`, `rSoundBank`, `rSoundRequest`, `rSoundStreamRequest`, `rSoundMotionSe`, `rSoundSequenceSe`) | **Play** / **Pause** (`Space`), **Stop**, position slider, waveform overview, and **Export WAV…**, **Export FLAC…**, and **Import WAV / FLAC / OGG…** buttons. |
| **Fields** | every file | Live **Filter** (`record, field or kind`, with `×` clear button) over the class's PC and PS4 field offsets and widths. |
| **Hex** | every file | File bytes with **Previous page**, **Next page**, and **Offset** + **Jump** (`Enter`). |
| **Dependencies** | every file | Expandable dependency tree (`+ ` buttons) with clickable buttons that jump straight to resolved entries. |
| **Changes** | every file | Staged edits table (`Archive`, `Entry`, `Class`, `Delta`, `Status`, **Inspect** / **Validate** / **Revert Entry**), **Undo**, **Redo**, **Revert All**, **Save Mod…**, **Build Modded Archives…**, **Replace in Archive…** (opening the **Confirm Archive Overwrite** modal with pre-flight SHA-256 and read-back verification plus **Create .bak backup before overwriting**), and field-level JSON diffs with validation, round-trip, tolerance, and reference warnings. |

### 3D mouse and keyboard controls

The 3D viewport responds to these mouse and keyboard bindings when hovered or focused:

| Input | Action |
| --- | --- |
| **Left drag** | Orbit around the target |
| **Right drag** | Look around in place (first-person fly look) |
| **Middle drag, Shift+middle drag, or Alt+left drag** | Pan the camera |
| **Wheel** | Zoom toward the cursor (or scale fly speed while holding the right mouse button) |
| **W A S D / Q E** | Fly forward, left, back, right, down, up (when focused or holding the right mouse button); **Shift** flies 4× faster, **Ctrl** 0.25× slower |
| **1 / 3 / 7** (`Ctrl+` for opposite) | Front / Right / Top (Back / Left / Bottom) axis views; **5** toggles Orthographic |
| **Double-click or F** | Frame all; **Shift+F** frames the picked placement in a stage |

## The command palette

**Ctrl+Shift+P**, or the **Command palette** button, opens the palette: a launcher of window actions, CLI copy actions, exports, imports, game objects, and tree paths. Type part of a name in any case; arrow keys move the highlight, `Enter` or a click runs it, and `Escape` closes the palette. Prefix the query with `>` for actions alone, or `＠` (`@`) for game objects alone. Actions that do not apply to the selection appear greyed out with their reason.

| Group | Actions and shortcuts |
| --- | --- |
| **Client & tree** | **Open client folder** (`Ctrl+O`), **Open archive** (`Ctrl+Shift+O`), **Open translation**, **Rescan the client folder** (`F5`), **Clear filters**, **Find a path in the tree** (`Ctrl+F`), **Show the stage in 3D** |
| **Panes & text** | **Show Tree** (`Alt+1`), **Show Objects** (`Alt+2`), **Show Text** (`Alt+3`), **Show 2D** (`Alt+4`), **Show 3D** (`Alt+5`), **Show Sound** (`Alt+6`), **Show Fields** (`Alt+7`), **Show Hex** (`Alt+8`), **Show Dependencies** (`Alt+9`), **Copy text** (`Ctrl+Shift+C`) |
| **Copy command** | **fields**, **gui deps**, **stage deps**, **stage export**, **enemy export**, **npc export** (copies the terminal command acting on the selection) |
| **Export** | **Extract Raw…**, **Export JSON…**, **Export YAML…**, **Export PNG…**, **Export DDS…**, **Export BMFont + PNG Pages…**, **Export Screen PNG…**, **Export glTF + Sidecar…**, **Export GLB + Sidecar…**, **Save 3D Screenshot PNG…**, **Export WAV…**, **Export FLAC…**, **Export HLSL…**, **Export WGSL…**, **Export Names TSV…**, **Export Catalogue TSV…** |
| **Import** | **Import JSON / YAML into Edit Buffer…**, **Import PNG / DDS…**, **Import BMFont…**, **Import glTF + Sidecar…**, **Import Collision glTF / GLB…**, **Import WAV / FLAC / OGG…** |

## Persistence

On exit, the window saves its preferences to `%LOCALAPPDATA%\ddon-client-explorer\settings.json` (or `$XDG_CONFIG_HOME` / `$XDG_CACHE_HOME` on non-Windows): window size and position, maximised state, dock split and active tabs, up to ten recent client paths, the last translation CSV path, expanded tree folders, 2D channel/filtering settings, 3D shading/wireframe settings, theme, UI scale, and graphics backend override.
