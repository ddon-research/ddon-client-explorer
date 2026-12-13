# Feature Specification: Client Explorer Phase 2 (Modality Completeness, UX Parity, Visual Editors, and Full Metadata Enrichment)

**Feature Branch**: `037-client-explorer`

**Created**: 2026-12-10

**Status**: Closed 2026-12-12 (`037` close ceremony & retrospective recorded in [research/retrospective.md](research/retrospective.md) on 2026-12-13). Phase 1 finished (297 / 297 schema classes, 356,445 / 356,445 verify, 224 / 224 release conformance); Phases 2–4 delivered GUI/CLI parity and QA fixes; `SH1`–`SH5` and `B2919` moved to `041-shader-enrichment-docs`; the five external/sample-gated items (`B2161`, `B22`, `B2010`, `B85`, `B2700`) remain deferred outside this spec.

**Input**: User request: "Create an extension of the active 037 spec and plan in enhancements for the gaps" (following CLI plumbing cleanup at `a1199b2`, `297 / 297` schema classes, `356,445 / 356,445` verify, `224 / 224` release conformance).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Fix GUI-vs-CLI I/O & Viewport Parity Bugs (Priority: P1) 🎯 MVP

As a modder or explorer user working in `ddon-client-explorer-gui`, I want GUI exports, viewport controls, keyboard shortcuts, and texture/stage workflows to match the accuracy and round-trip behavior of the CLI instead of silently omitting sidecars, losing active custom settings, or hiding panes.

**Why this priority**: Currently several existing GUI features have concrete parity bugs against the CLI: GUI stage glTF exports omit `stNNNN.ddon-stage.json` (so `stage import` rejects them), `Export Screen PNG...` renders the default sequence instead of the active custom `Sequence`/`Language`/`GUI Nodes` view (while custom scrubbing freezes the UI thread), GUI PNG texture exports omit `<png>.json` hash sidecars and `Coverage::Alpha`/multi-layer support, and the Command Palette omits the `Table`, `Inspector`, and `Changes` panes.

**Independent Test**: Open a test client in `ddon-gui` (`egui_kittest` / unit tests): export a stage and confirm `stNNNN.ddon-stage.json` is written alongside `<stage>.gltf`; export a custom `rGUI` screen sequence PNG and verify it reflects the selected sequence/hidden nodes without blocking the UI thread; export/re-import an unchanged `.tex` PNG and verify byte equality via `<png>.json`; trigger shortcuts/palette entries for `Table`, `Inspector`, `Changes`, `Ctrl+S`, and 3D screenshots across all 3D resource kinds.

**Acceptance Scenarios**:

1. **Given** a stage opened in `Objects → Stages`, **When** the user runs **Export Stage glTF…**, **Then** the GUI writes both `<dir>/st<NNNN>.gltf` and `<dir>/st<NNNN>.ddon-stage.json` compatible with `stage import`.
2. **Given** an `rGUI` file in the `2D` pane with custom `Sequence`, `Language`, or hidden `GUI Nodes`, **When** the user clicks **Export Screen PNG…**, **Then** the background raster job writes the PNG matching those active choices rather than resetting to `DEFAULT`.
3. **Given** any file in `ddon-gui`, **When** the user opens the Command Palette (`Ctrl+Shift+P`) or presses pane shortcuts, **Then** `Table`, `Inspector`, and `Changes` are selectable, `Maps` automatically focus `Pane::Picture`, `Screenshot3d` works on all rendered 3D types (`rObjCollision`, `rNavigationMesh`, `rMotionList`, `rCameraList`, NPCs, Enemies, Equipment), and `model --status` / `enemy --erosion` presets can be chosen interactively.

---

### User Story 2 - Expose Missing Existing Export/Import Pipelines in the GUI (Priority: P1)

As a desktop modder, I want every export and import pipeline that already works in the CLI (`.lmt` motions, `.lcm` cameras, `.gui` screens, `stage import`, `event export`, `.spkg` shader program replacement/packing) available directly in `ddon-gui` so I do not have to extract archives manually and switch to a terminal.

**Why this priority**: `ddon-export` already implements glTF motion/camera export+import, `.gui` editable export (`--sprites`)+import, stage import, event export, and `.spkg` program replacement, yet the GUI hides those actions or treats `.lmt`/`.lcm`/Events as preview/list-only.

**Independent Test**: In `ddon-gui` tests over synthetic archives: export and re-import `.lmt` and `.lcm` glTFs into the staged edit buffer, run `.gui` document export+import, run `stage import` from an exported stage glTF into staged edits, trigger `event export` from `Objects → Events`, and replace/pack a program inside an `.spkg` from the `Inspector` pane.

**Acceptance Scenarios**:

1. **Given** an `.lmt` motion list or `.lcm` camera list open in the `3D` pane, **When** the user invokes Export glTF/GLB or Import glTF/GLB, **Then** the GUI runs `ddon_export::{motion,camera}` and stages the rebuilt binary cleanly.
2. **Given** an event in `Objects → Events` (or an `.spkg` in `Inspector`, or a stage scene glTF on disk), **When** the user triggers **Export Event…** / **Replace Program…** / **Import Stage Mod…**, **Then** the GUI writes the requested bundle or stages the validated replacement bytes into `Changes`.

---

### User Story 3 - Human-Centric CLI Modding Workflows & Flag Consistency (Priority: P1)

As a mod author using `ddon-client-explorer` from a terminal, I want end-to-end modding (`mod init`, `mod add`, `mod build`, `mod check`) across all editable asset formats, direct archive path lookup without manual extraction, archive search, and predictable flags/help groups.

**Why this priority**: Today creating `mod.json` requires manual SHA-256 hashing, `mod build` excludes sounds/DDS/BMFonts/GUI docs/shaders, asset commands (`model`, `texture`, `sound`, `font`, `motion`, `camera`) force prior extraction to disk while scene commands read in-place, and flag names vary (`--client` vs `--rom` vs `--dir`, `--out` vs `-o` vs `--out-dir`).

**Independent Test**: In `ddon-cli` unit tests against a fake client folder: run `find` to locate entries by glob/class, run `mod init` + `mod add` to generate `mod.json`, run `mod build`/`mod check` on a mod containing `.wav`/`.dds`/`.fnt`/`.gui.json`/`.vso` replacements, invoke `texture`/`sound`/`model` directly with `--client`, and inspect grouped `--help` output.

**Acceptance Scenarios**:

1. **Given** a client folder, **When** a user runs `mod init` and `mod add <archive> <entry> <file>`, **Then** `mod.json` is generated/updated with the client build and entry `base_sha256`.
2. **Given** a mod containing edited audio (`.wav`/`.flac`/`.ogg`), `.dds`, multi-layer `.png`, BMFont `.fnt`, `.gui.json`, or extracted `.spkg` shaders, **When** `mod build` and `mod check` run, **Then** all formats compile, pack, and verify cleanly.
3. **Given** any asset export command (`model`, `texture`, `sound`, `font`, `motion`, `camera`), **When** passed `--client` and an archive entry path, **Then** it reads directly from the indexed archives without a separate `extract` step.

---

### User Story 4 - Modder & Translator Productivity in GUI Tree, Table, Search & Text Panes (Priority: P1)

As a translator or content modder navigating tens of thousands of records, I want global text/name search, full-table virtualization beyond 500 rows with multiline editing and bulk CSV/TSV import, folder batch extraction/export, visibility of non-class loose files, inline item icons, and proper Text editor navigation.

**Why this priority**: Translators working on `.gmd`/`.msg`/`.qtx` currently hit a 500-row table truncation, single-line detached editing, copy-only CSV/TSV, no cross-file message search, `Ctrl+F` stealing focus out of the Text editor, and invisible `.dds`/`.txt`/`.wmv` files in the Tree.

**Independent Test**: GUI integration tests verify searching across multiple `.gmd` records returns matches, a >600-row table renders past row 500 via `ScrollArea::show_rows` and round-trips a CSV/TSV bulk text import into staged edits, `rStageLayout` opens in Table view, multi-selected/folder Tree export writes files cleanly, "Other files" toggle shows `.dds`/`.txt`, `Ctrl+F` stays scoped when editing text, and JSON validation errors jump to the offending path.

**Acceptance Scenarios**:

1. **Given** a table with >500 rows (such as `rItemList` or `rGUIMessage`), **When** scrolled in the `Table` pane, **Then** every row renders smoothly via virtual scrolling and multiline strings can be edited directly or imported via CSV/TSV.
2. **Given** the `Tree` pane, **When** "Other files" is enabled or a folder batch-export action is triggered, **Then** `.dds`/`.txt`/`.tags`/`.wmv`/`.hlp` entries appear for inspection/extraction and folders batch-export selected assets.

---

### User Story 5 - Complete JSON `--enrich` Metadata Parity with `ddon-extractor` (Priority: P2)

As a server developer or data researcher exporting client documents to JSON/YAML with `--enrich`, I want XFS documents (`rScenario`), remaining bundle enums, out-of-closure ELF DWARF enums, and derived cross-table joins named alongside raw IDs.

**Why this priority**: `--enrich` currently resolves `186 / 4,970` schema fields, leaving XFS documents unwalked (`rScenario`), ~18 remaining reader-proven bundle enums unnamed, 65 ELF-only DWARF enum types (74 fields) unharvested by `cargo xtask enums`, and ~30 cross-table derived joins missing compared to `ddon-extractor`.

**Independent Test**: Unit and `conformance enrich` rows verify `rScenario` `.sce` XFS leaves enrich `SCENARIO_TASK_ENUM` / `SCENARIO_BOOT_ENUM`, new IDA-proven bundle & ELF enum rules enrich their target classes without altering non-`--enrich` round-trip bytes, and `cargo xtask enums --source D:/ddon-data-s2 --check` passes cleanly.

**Acceptance Scenarios**:

1. **Given** an `.sce` (`rScenario`) or newly covered table exported with `--enrich`, **When** inspected, **Then** `enriched` lists the matching enum/flag/derived labels while plain `import` and `check` remain byte-identical and unchanged.
2. **Given** `D:/ddon-data-s2` headers and ELF DWARF data, **When** running `cargo xtask enums --check`, **Then** generated `crates/ddon-client/src/enrich/enums.rs` is deterministic and up to date.

---

### User Story 6 - Interactive Visual Editors for Materials, Stages & GUI Screens (Priority: P2)

As a modder customizing shaders, stage layouts, or HUD layouts visually, I want live GUI property controls (`.mrl` material swatches/scalars/textures, `.lot` stage placement transforms + `rZone` overlay, and clickable `rGUI` widget bounds) that stage binary edits directly without manual JSON hacking.

**Why this priority**: After fixing core I/O parity (`US1`/`US2`), visual editors eliminate the biggest remaining manual-JSON bottlenecks in look customization, stage prop placement, and UI tweaking.

**Independent Test**: `ddon-gui` tests verify editing an `.mrl` color/scalar in Material Inspector updates staged bytes and refreshes the 3D scene, editing a picked stage object's transform updates the staged `.lot` entry, toggling `Zones` overlays `rZone` wireframes, and clicking a widget in `rGUI` 2D view highlights its node and properties.

**Acceptance Scenarios**:

1. **Given** an `.mrl` material in `Inspector` alongside a `3D` model, **When** a user adjusts a diffuse/specular color or constant, **Then** the edit stages into `Changes` and re-renders live in `3D`.
2. **Given** a stage in `3D`, **When** the user picks an object placement and edits its position/rotation/scale or toggles `rZone` wireframes, **Then** `rZone` bounds render and transform edits stage cleanly into the `.lot` document.

---

### User Story 7 - Event Cutscene Replay, Scheduler Timeline & Conversation Flow UI (Priority: P3)

As a lore researcher or cutscene modder, I want in-app playback of exported event timelines/subtitles/audio in `Objects → Events`, an `rScheduler` timeline scrubber, and a node-graph view connecting `rAIFSM` / `rScenario` state flows to `.gmd` / `rPawnQuestTalk` dialogue lines.

**Why this priority**: Cutscenes currently require external Blender playback (`event export`) and NPC/quest conversations cannot be traced across FSM/scenario branches inside the explorer.

**Independent Test**: GUI tests verify `rScheduler` displays unit tracks/frame keys interactively, `Objects → Events` previews timeline/subtitles/audio cues, and `rAIFSM` / `rScenario` graph viewer resolves linked `.gmd` / `rPawnQuestTalk` lines without panicking.

**Acceptance Scenarios**:

1. **Given** a cutscene event or `.sdl` scheduler, **When** opened in `ddon-gui`, **Then** a timeline scrubber displays camera cuts, actors, subtitles, and audio cues over frames.
2. **Given** an `.fsm` or `.sce` file referencing conversation/quest messages, **When** opened in the graph/flow view, **Then** branching states display resolved `.gmd` dialogue text.

---

### User Story 8 - Navmesh Export/Import, Stitched Map Export & 3D Effect Preview (Priority: P3)

As an environment and VFX modder, I want navmeshes (`.nav`) exportable/importable as glTF, stitched 2D Maps exportable as PNGs, and visual effects (`.efl`/`.epv`/`.ean`/`.e2d`/`.efs`) previewable in 3D instead of text trees alone.

**Why this priority**: Completes visual/interchange coverage across the final partial-loop modalities (`rNavigationMesh`, `rFieldMapData`, and effect resources).

**Independent Test**: Unit/integration tests verify `.nav` round-trips through glTF export/import within tolerance, `Objects → Maps` exports a stitched map PNG, and `view3d` builds a preview render plan for `.efl`/`.e2d` billboard/emitter frames without GPU validation errors.

**Acceptance Scenarios**:

1. **Given** an `.nav` navmesh, **When** exported to glTF and imported back unmodified, **Then** it round-trips cleanly and reflects edited triangle geometry/walkability.
2. **Given** an `.efl` effect file or Map view, **When** previewed or exported, **Then** the GUI renders the emitter preview in `3D` or writes the stitched map PNG.

---

### User Story 9 - Smooth Stereo Playback for Multi-Channel BGM Streams (Priority: P1) (`B2742` `AUDIO-6CH-FIX-1`)

As an explorer user playing `Stream bgm/bgm_battle` (6-channel 48 kHz `.sngw` Vorbis streams), I want crisp stereo playback without L/R alternating stuttering, plus an optional stem/mix selector.

**Independent Test**: Unit test verifies >65k-sample 6-ch PCM produces continuous non-rotating 2-ch stereo; `ddon-gui` test exercises channel-mix selection.

**Acceptance Scenarios**:
1. **Given** a 6-channel `.sngw` stream (`bgm/bgm_battle/wave/*`), **When** played in `ddon-gui`, **Then** `DeviceSpeaker` downmixes channels cleanly to interleaved stereo before queueing `SamplesBuffer`, avoiding `rodio`'s `32768`-sample span misalignment.
2. **Given** `channels > 2` in the Sound pane, **When** switching mix mode (`Stereo Downmix`, `Ch 1-2`, `Ch 3-4`, `Ch 5-6`), **Then** playback uses the selected downmix/stem cleanly.

---

### User Story 10 - Accurate NPC Shading, Palette Switching & Enemy-Backed NPCs (Priority: P1) (`B2743` `NPC-SHADING-CORE-1`)

As an explorer user inspecting NPCs (`Female Soldier 538`, `Skeleton 525`), I want `"Shaded"` mode and color variants to shade skin, face, armor, and weapons properly, and enemy-backed NPCs to render in 3D.

**Independent Test**: Unit and conformance tests verify zero phantom `[0.5, 0.5, 0.5]` emissive on Female Soldier `538` (default & color variants) & Stage `301`, plus clean `Skeleton (525)` glTF export.

**Acceptance Scenarios**:
1. **Given** `Female Soldier (538)` or any material whose `FEmission` is disabled (`"FEmission"`), **When** exported to glTF/3D scene, **Then** default `$Globals.fEmissionColor = [0.5, 0.5, 0.5]` is not emitted as grey emissive, and Default plus `KHR_materials_variants` colors run `surface_maps` identically.
2. **Given** an NPC with `mUnitType = 3` (`Skeleton 525` -> `em010300`), **When** inspected or opened in `Objects → NPCs`, **Then** it resolves its enemy model instead of failing with `no n0525_<look>.ned look`.

---

### User Story 11 - Seamless 2D Map Stitching, Lestania Map, Spot Filter & Live Markers (Priority: P1) (`B2744` `MAP-2D-FIX-1`)

As a map user inspecting `rm105_m00`, `rm000_m00`, `Lestania`, `Craft Room (202)`, and `rm110_01`, I want seamless 2D maps without horizontal cuts, false missing-part errors, or un-toggleable markers.

**Independent Test**: Window tests verify monotonic `MapPlan` IDs invalidate stale tile caches, `Markers` toggles live overlay dots, `mapSpotStageList.msl` filters spot lookups, and Lestania resolves `field000_m00`.

**Acceptance Scenarios**:
1. **Given** switching between 2-tile and 2×2 maps (`pd011_m21` → `rm000_m00`/`rm105_m00`), **Then** `map2d::Tiles` keys textures by monotonic `plan_id` rather than heap pointer addresses and never mixes tiles from two maps.
2. **Given** `Lestania` (`fd000_m00`) and `Craft Room` stage 202 (`st0202_msd`), **Then** Lestania resolves `field000_m00` and spot `.msd` lookup checks `mapSpotStageList.msl`.
3. **Given** the `Markers` checkbox on `rm110_01`, **When** toggled, **Then** live 2D overlay dots hide/show immediately as well as affecting PNG export.

---

### User Story 12 - High-Resolution Field Sectors, Stage Lights & Auxiliary Accounting (Priority: P1) (`B2745` `STAGE-3D-HD-LIGHTS-1`)

As a 3D user opening Lestania (`st0100`) or House `301` (`st0301`), I want high-resolution terrain sectors instead of only the `dv000` distant-view proxy, interior point/hemisphere lighting, and clear separation between missing files and auxiliary records.

**Independent Test**: Render pixel tests verify multi-light point lighting and `double_sided_override`; conformance verifies Stage `100` sectors and Stage `301` (`rm000_l02.sdl`) extracted lights.

**Acceptance Scenarios**:
1. **Given** stage `100` (Lestania), **When** inspected or loaded in 3D, **Then** its 24 sector archives (`st0100_00..23.arc`) are discovered and selectable/loadable alongside `st0100.arc`, and non-geometry `OmResource` entries are reported separately from missing files.
2. **Given** stage `301` (`rm000_l02.sdl` `DayNightPointLight*`, `s_li_cm.sdl`), **When** viewed in 3D, **Then** point/directional/hemisphere stage lights illuminate the interior and an interior double-sided toggle keeps enclosed walls visible.

---

### User Story 13 - Clean Right-Panel State, Working `Back` Navigation, Scenarios & Activity Log (Priority: P1) (`B2746` `GUI-NAV-STATE-1`)

As an explorer user browsing `Objects`, I want switching objects to reset stale right-panel previews and `Planning the map` spinners, hide `"No record selected"` tabs, keep `Back` working after clicking a stage texture, auto-open `Screens` & `Effects`, populate `Scenarios` (`rScenario` `.sce`), and inspect activity logs cleanly.

**Independent Test**: Window tests verify `Maps -> Quests` never sticks on `"Planning the map"`, `Back` returns from a clicked stage texture to the Stage, `Screens`/`Scenarios` auto-focus, and Activity Log toggles cleanly.

---

### User Story 14 - Real Item Icons, Item 3D Models & NPC Motion Cycling (Priority: P1) (`B2747` `ITEMS-ICON-3D-1`)

As a user browsing `Objects → Items` and `NPCs`, I want crisp 64×64 per-item icons (`ii{icon_no:06}.arc`), 3D models for equipable items, and playable `.lmt` motion cycling on NPCs & Enemies.

**Independent Test**: GUI + conformance tests confirm `ii{icon_no:06}.arc` decoding removes the collage fallback, `Kind::Item` previews equip 3D models, and NPCs cycle `.lmt` animations cleanly.

---

### User Story 15 - Interactive Right-Hand Object Panels (Priority: P2) (`B2749` `OBJECTS-RICH-PANELS-1`)

As a user browsing `Dialogs` (`n0007`), `Jobs & Skills`, `Areas & Warps`, `Shops & Craft`, `Awards & Guides`, or `Quests`, I want rich, interactive right-hand UI panels (dialogue reader, level-stepped skill/ability menu, pinned 2D/3D warp preview, itemized shop & craft browser, and enriched achievement cards + illustrated tutorial pages).

**Independent Test**: Window tests verify each object kind populates interactive right-dock UI and navigates warps cleanly.

---

### User Story 16 - Live Textured 3D Particle Effects & Multi-Actor 3D Event Playback (Priority: P2) (`B2748` `EFFECTS-EVENTS-3D-1`)

As a user inspecting `Effects` and `Events`, I want textured/evaluated particle animations (`update_billboards` uploading real textures + `rEffectList`/`.epv` emitter curves) and live synced 3D event cutscenes (multi-actor `.lmt` poses, `.lcm` camera, stage lights, subtitles, and audio cues).

**Independent Test**: Render pixel tests verify updated billboards draw textured pixels; GUI tests verify emitter evaluation and multi-actor 3D event frame stepping.

---

### User Story 17 - Unwarped Stage Meshes Across Nonzero `index_base` Models (Priority: P1) (`B2750` `MODEL-INDEXBASE-1`)

As a user inspecting Craft Room `202` (`st0202`), Sea Dragon Inn `331` (`st0331`), and the remaining 121 stage models with nonzero `index_base`, I want `Primitive::vertex_range()` to include `index_base` and re-import `lay_out()` to clear `primitive.index_base = 0` so no triangles stretch across rooms.

---

### User Story 18 - Bit-Accurate 6-Channel `.sngw` Audio Decoding & Smooth Rodio Playback (Priority: P1) (`B2751` `AUDIO-VORBIS-FIX-1`)

As a user playing `.sngw` tracks (`02bgm_b_007end`, `sfx_gamestart`, `bgm/bgm_battle`), I want clean Vorbis residue decoding preserving DDON's WAVE 5.1 channel order (`[FL, FR, FC, LFE, RL, RR]`), accurate ITU-R BS.775 stereo downmixing, artifact-free `rodio::Player::new()` startup, and zero-reallocation live volume control.

---

### User Story 19 - Multi-Skin NPC Armor Posing, Attached Weapons & Instanced Stage Lighting (Priority: P1) (`B2752` `RENDER-NPC-POSE-1`)

As a user cycling NPC motions in 3D, I want worn armor, hair, capes, and attached weapons (`skins[1..N]` + `<part>/attachment` rigid nodes) to follow `skins[0]` joint poses (and sit at their attachment offsets at rest), and instanced stage draws to honor scene lights, lighting time, and `double_sided_override`.

---

### User Story 20 - Exact `uGUIMap` Spot Label Alignment, OBB Floor Filtering & Focus Pins (Priority: P1) (`B2753` `MAP-MARKERS-FIX-1`)

As a user viewing 2D maps (`st0200`, `st0418`, `sfield000`) and clicking Areas & Warps pins, I want `.msd` spots filtered via `cGUIFloorManager` OBB hit tests when `floor_no == -9999`, rendered as centered text-only region labels at `(px, py + 24)` matching `uGUIMap`, scaled for `--tile-side`, resolved with real `SPOT_NAME` GMDs in CLI, and pinned via real world-to-map projection instead of raw `.wal`/`.ari` widget coordinates.

---

### User Story 21 - Cached Effect Asset & 60 FPS Animation Repaint Cap (Priority: P1) (`B2754` `EFFECTS-PERF-1`)

As a user previewing animated `Effects` in 3D, I want shared archive reads (`Resolver::read_first`) and texture/AST decoding to happen once on load (zero per-frame 1,269-archive scans or pixel hashing) with ~60 FPS repaint throttling (`request_repaint_after(16ms)`).

---

### User Story 22 - Situational 3D Toolbar Controls & Rich Item/Left-Panel Deduplication (Priority: P2) (`B2755` `GUI-UX-CLEANUP-1`)

As a user browsing objects and 3D views, I want inapplicable 3D toolbar/overlay/export controls hidden cleanly, Items & Equipment rendered in right-hand `Pane::ObjectDetails`, and duplicated detail metadata suppressed on the left `Objects` panel whenever `supports_rich_panel` is true.

---

### Edge Cases

- What happens when a GUI PNG import receives an image whose dimensions or channel count do not match `--like`, or uses a BC4/BC5/BC7 format without a pure-Rust encoder? It must refuse clearly with the format/dimension reason without corrupting the staged entry.
- What happens when a global search or CSV import touches a table with >10,000 rows or binary-typed fields? Virtualization must keep UI frame times responsive and CSV import must refuse malformed/out-of-range cells atomically before staging.
- What happens when `stage import` or GUI visual stage editing targets a parts layout (`scr\pd\...`)? It must respect existing `not-applied` group rules and refuse ambiguous edits cleanly.
- What happens when `--enrich` encounters an XFS node or DWARF enum value not defined in `enums.rs`? It emits no fabricated label (`unnamed`) and keeps plain `import`/`check` 100% unchanged.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: GUI `export_stage` MUST emit `stNNNN.ddon-stage.json` beside `<stage>.gltf` compatible with CLI `stage import`.
- **FR-002**: GUI `rGUI` rendering and PNG export MUST run custom sequence/language/node rastering off the UI thread and export the user's active view settings.
- **FR-003**: GUI texture PNG export/import MUST write/read `<png>.json` (`pixels_sha256`) for lossless unchanged round-trips, expose `Coverage::Alpha`, and support multi-layer cube/array PNGs.
- **FR-004**: GUI Command Palette and keyboard navigation MUST expose `Pane::Table`, `Pane::Inspector`, `Pane::Changes`, `Ctrl+Z`/`Ctrl+Y`/`Ctrl+S`, auto-switch Maps to `Pane::Picture`, support `Screenshot3d` across all 3D views, and expose `model --status` & `enemy --erosion`.
- **FR-005**: `ddon-gui` MUST expose GUI actions for `.lmt` motion glTF, `.lcm` camera glTF, `.gui` doc export/import, `stage import`, `event export`, and `.spkg` program replace/pack.
- **FR-006**: `ddon-cli` MUST provide `mod init`/`mod add`, expand `mod build`/`mod check` to audio/DDS/multi-layer PNG/BMFont/GUI/`.spkg`, support in-place `--client` reading on asset commands, add archive `list`/`find`, and unify CLI flags/grouped `--help`.
- **FR-007**: `ddon-gui` MUST add global `.gmd`/`.msg`/`.qtx`/enriched search, virtualized multiline `Table` editing (`>500` rows) + CSV/TSV import + `rStageLayout`, folder batch extract/export, toggleable loose non-class file visibility, inline item icons, and scoped Text find/error jump.
- **FR-008**: `ddon_client::enrich` MUST traverse XFS documents (`rScenario`), add IDA-proven bundle & ELF-only DWARF enums via `cargo xtask enums`, and add derived cross-table joins.
- **FR-009**: `ddon-gui` MUST provide live Material Inspector editing, 3D stage object transform editing + `rZone` overlay, and interactive `rGUI` widget selection.
- **FR-010**: `ddon-gui` MUST provide cutscene/scheduler timeline scrubbing and `rAIFSM`/`rScenario`/`.gmd` dialogue graph visualization.
- **FR-011**: `ddon-export`/`ddon-cli`/`ddon-gui` MUST support `.nav` glTF round-trips, stitched Map PNG export, and 3D particle emitter previews.
- **FR-012**: `DeviceSpeaker::play` MUST downmix `channels > 2` streams to 2-channel stereo prior to `rodio::SamplesBuffer`.
- **FR-013**: `ddon_export::model` MUST gate `emissive_factor`/`specular`/burn by shader functions (`FEmission`, `FSpecularDisable`) before variant cloning, and `ddon_export::npc` MUST route `mUnitType == 3` NPCs to enemy models.
- **FR-014**: `ddon-gui` `map2d` MUST key tile caches by monotonic `plan_id`, map `fd000_m00` to `field000_m00`, filter `.msd` checks with `mapSpotStageList.msl`, and toggle live markers.
- **FR-015**: `ddon-client`/`ddon-export`/`ddon-render` MUST discover stage sector archives (`stNNNN_XX.arc`), separate auxiliary non-geometry `OmResource` entries from missing files, extract stage light schedulers, and render multi-light stage illumination cleanly in `ddon-render`.
- **FR-016**: `ddon-gui` navigation MUST clear stale selections & `Flat::Map`, track unified `NavTarget` history for `Back`, replace `"rScene"` with `"rScenario"`, auto-focus `Screens`/`Effects`/`Scenarios`, and expose an optional collapsible Activity Log panel.
- **FR-017**: `ddon-gui` Items & NPCs MUST decode `ii{icon_no:06}.arc` 64×64 icons, load 3D item equipment models, and wire `.lmt` motion cycling for NPCs.
- **FR-018**: `ddon-gui` MUST provide dedicated right-hand `ObjectDetails` UI for `Dialogs`, `Jobs & Skills`, `Areas & Warps` (pinned 2D/3D target), `Shops & Craft`, and `Awards & Guides` (using `ACHIEVEMENT_INFO` & `TUTORIAL_GUIDE_CATEGORY`).
- **FR-019**: `ddon-render` & `ddon-gui` MUST upload billboard textures across `update_billboards`, evaluate `rEffectList`/`.epv` emitters, and play synced multi-actor 3D event timelines.
- **FR-032**: `ddon_schema::model::Primitive::vertex_range()` MUST offset by `vertex_ofs + index_base`, and `ddon_export::model::import::buffers::lay_out()` MUST reset `primitive.index_base = 0`.
- **FR-033**: `ddon_export::sound` MUST decode 6-ch `.sngw` Vorbis streams without cross-channel residue corruption via `lewton`, preserve WAVE 5.1 `[FL, FR, FC, LFE, RL, RR]` order, apply ITU-R BS.775 stereo downmixing, use glitch-free `rodio::Player::new()`, and support live `set_volume`.
- **FR-034**: `ddon_render::Scene` MUST retain full glTF node hierarchy and evaluate `skins[0..N]` plus attached rigid weapons at rest and during animation, and `InstancedDrawList::build` MUST honor scene lights, `lighting_time`, and `double_sided_override`.
- **FR-035**: `ddon-export` / `ddon-cli` / `ddon-gui` map pipelines MUST apply OBB floor hit-testing for `floor_no == -9999`, render `MarkerKind::Spot` as centered `(px, py + 24)` text labels without pin dots, scale markers by `tile_side / 512.0`, filter `disp_wide_map` on `Land` maps, resolve `SPOT_NAME` GMDs in CLI, fix `MarkerKind::FieldPoint` PNG export, and project `data_areas.rs` `MapFocusPin` from world coordinates.
- **FR-036**: `ddon_client_fs::Resolver::read_first`, `EffectPlayer` once-per-load `EffectAsset` caching, `(texture_gen, texture_index)` billboard GPU keys, and `request_repaint_after(16ms)` throttling MUST eliminate effect animation UI lag.
- **FR-037**: `ddon-gui` `view3d` / overlays / export actions MUST hide inapplicable controls contextually across preview kinds.
- **FR-038**: `ddon-gui` MUST render rich Item/Equipment views in `Pane::ObjectDetails` (`objects_panel/item.rs`) and suppress duplicated `files.details` / `files.links` on the left `Objects` panel whenever `supports_rich_panel` is true.

### Key Entities

- **GuiDocument / StageSidecar / ModManifest**: Serializable interchange documents and sidecars preserving unedited binary regions (`kept`) and validating edited entries before archive packing.
- **EnrichRule / Lookup (`Enum`, `Flags`, `Kind`, `Message`, `Resource`, Derived)**: Typed read-only enrichment mappings attaching human labels under top-level `enriched` keys without mutating round-trip payloads.
- **StagedEdit (`EditBuffer`)**: In-memory transactional replacement buffer in `ddon-gui` supporting undo/redo, JSON/field validation, and checked archive emission.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: 100% of existing `ddon-export` interchange pipelines (models, motions, cameras, collisions, stages, GUIs, textures, fonts, sounds, events, shaders) are reachable directly inside `ddon-gui` with parity sidecars.
- **SC-002**: Unchanged GUI round-trips of textures and stage exports preserve byte identity (`<png>.json` SHA-256 verification and `stNNNN.ddon-stage.json` validation).
- **SC-003**: `mod build` and `mod check` support mods mixing edited models, collisions, motions, cameras, textures, fonts, sounds, `.gui` screens, and `.spkg` shaders in one manifest.
- **SC-004**: `Export --enrich` closes the remaining XFS (`rScenario`), bundle enum, ELF-only DWARF enum, and derived-table gaps toward full parity with `ddon-extractor`'s `308` metadata fields without regressing any of the `297` round-trip classes.
- **SC-005**: Workspace `cargo xtask doc`, `cargo xtask check` (`lint`, `deny`, `coverage >= 80%`), `cargo xtask site` + `zensical build --strict`, `cargo xtask release-check`, and `cargo xtask conformance` pass after every wave.
- **SC-006**: All 21 QA defects reproduced on `D:\DDON_02030004\nativePC` (audio choppiness, map cut/markers/`st0202_msd`/`fd000_m00`/quest loader, `Shaded` NPC greyout, `Skeleton 525`, item collage/model, Lestania sectors & `st0301` lights, empty/stale panels, `Screens`/`Effects`/`Events`/`Scenes`) are verified resolved by automated unit, GUI window, pixel-render, and client conformance tests.
- **SC-007**: `cargo xtask doc`, `cargo xtask check`, `cargo xtask check --no-gpu`, `cargo xtask release-check`, `cargo xtask site` + `zensical build --strict`, `ddon-cli verify`, full release `cargo xtask conformance`, and GitHub Actions `CI` + `docs` all pass after Wave 16 landing.
- **SC-008**: All 7 Phase 4 QA defects reported on `d476f85` (`st0202`/`st0331` warped meshes, 6-ch `.sngw` audio distortion, NPC armor/weapon pose & instanced lighting, map `.msd` labels/OBB floors/focus pins, effect animation 60 FPS cache, situational 3D toolbar hiding, Item Details & left/right deduplication) pass unit, conformance, visual map, `ffmpeg` audio comparison, `release-check`, `ddon-cli verify`, and CI gates on clean `main`.
