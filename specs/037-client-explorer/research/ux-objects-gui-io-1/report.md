# UX, High-Level Object, Handler, and GUI Write/Export/Import Audit (`ddon-client-explorer` `332c05f`)

**Target:** `D:\ddon-client-explorer` at `332c05f`  
**Inspected crates & docs:** `crates/ddon-gui/src/**`, `crates/ddon-cli/src/**`, `crates/ddon-export/src/**`, `crates/ddon-client/src/**`, `crates/ddon-schema/src/**`, `docs/manual/reference/window.md`, `docs/manual/reference/commands.md`  
**Client assets inspected:** `D:\DDON_02030004\nativePC`

---

## Executive Summary (Ranked Findings & Proposed Packages)

1. **[P0] Read-Only Ceiling — 100% Write / Export / Import / Mod Gap (`crates/ddon-gui` vs `crates/ddon-cli` + `crates/ddon-export`):** `ddon-gui` performs zero exports, zero imports, zero validations, zero archive builds, and zero edits (`docs/manual/reference/window.md:3`), exposing only 6 `Copy command:` clipboard actions (`crates/ddon-gui/src/palette.rs:16-29`) out of 25+ CLI commands/subcommands (`crates/ddon-cli/src/lib.rs:54-163`).
2. **[P0] Major Missing & Partial High-Level Objects (`crates/ddon-gui/src/objects.rs`):** Two existing tabs (`Items`, `NPCs`) return errors when clicked (`crates/ddon-gui/src/objects/files.rs:106`), `Enemies`/`Quests`/`Events`/`Screens`/`Scenes`/`Dialogs` lack rich cross-linked asset views despite CLI/client support, and 7 major client-backed game concepts (Skills/Abilities/Jobs, Armor/Weapons & Crafting, VFX/Effects, BGM/Sound/Voices, Shops, Areas/Spots/Warps, Achievements/Tutorials/Emotes) have no Objects tab at all.
3. **[P0] Missing Use-Case Handlers & Unclickable Dependency Graph:** Over 100 resource classes (`crates/ddon-schema/src/catalog.rs:125-236`) fall back to flat JSON (`Text`), flat schema (`Fields`), 4KB hex without ASCII (`Hex`), and a non-navigable dependency tree (`Dependencies`, `crates/ddon-gui/src/ui.rs:487-520` cannot jump to a dependency record). Motion/animation timelines (`rMotionList`), camera paths (`rCameraList`), `.col` object collisions, `.efl`/`.epv` effects, `.mrl` materials, `.spkg` shaders, `.bft` fonts, and interactive `.gmd`/`.tbl2` tables lack tailored views.
4. **[P1] Desktop UX Deficits:** No persistent layout/settings/recents (`crates/ddon-gui/src/ui.rs:95-106`, `crates/ddon-gui/src/platform.rs:17-36`), tab-family auto-rearrangement destroys user dock splits (`crates/ddon-gui/src/tabs.rs:76-105`), unbounded background thread spawning without cancellation or numeric progress (`crates/ddon-gui/src/main.rs:16-18`, `crates/ddon-gui/src/state.rs:331-338`), silent failure on bad dropped/picked paths (`crates/ddon-gui/src/platform.rs:93-107`), unstyled plain-label errors, and no navigation history, text search, or keyboard traversal in Tree/Objects lists.

---

## 1. Missing "High-Level Object" Features in `ddon-gui`

### 1.1 Current State of the Objects Pane

The Objects pane (`crates/ddon-gui/src/objects.rs:36-89`, `crates/ddon-gui/src/objects_view.rs:18-118`) builds a `Catalogue` (`objects.rs:200-260`) over `Kind::ALL` (`objects.rs:62-73`) using `ddon_client::names::names` (`objects.rs:202`), `ddon_client::event_list`, `field_map::objects`, and `Tree::entries`:

| Kind (`objects.rs:37-58`) | Naming / Source | Current Files & View (`objects/files.rs:45-108`) | Gaps / Partialities |
| --- | --- | --- | --- |
| **Stages** (`Kind::Stage`) | `Space::Stages` (`stage_list.slt` + `stage_list.gmd`, area via `area_stage_list.ars` + `area_list.gmd`) | Full `stage_tree`, 3D scene (`stage_scene.rs`), layer toggles, layout filter, object picking, completeness report | No jump to linked Map, no StartPos (`rStartPos`) / Adjoin (`rStageAdjoinList`) / Enemy placement overlay, no stage export button |
| **Maps** (`Kind::Map`) | `stage_maps()` + `field_map::LANDS` (`field_map.rs:60-64`, `stage_list.gmd` / `land_name.gmd`) | `rGUIMapSetting`, tiled floor textures (`rTexture`), `rFieldMapData` points, `rMapSpotData` spots in 2D (`map2d.rs`) | No link back to Stage object in 3D, no warp/area-master spot detail (`rWarpLocation`, `rAreaMasterSpotData`), no image export |
| **Quests** (`Kind::Quest`) | `Space::Quests` (`quest/qNNNNNNNN/ui/00_message/quest_info/qNNNNNNNN_00.gmd` msg 0) | Lists raw entries inside `quest/qNNNNNNNN*.arc` (`files.rs:60-65`) | Does not link `QuestSequence.qsq`, `QuestText` `.qtd`, `QuestList`, `QuestMarkerInfo`, `cycle_quest_info.cqi`, quest NPCs, stages, or rewards |
| **Items** (`Kind::Item`) | `Space::Items` (`base/etc/itemlist.ipa` + `item_name.gmd`) | **Broken/Stubbed:** `files.rs:106` returns `Err(reason)` (*"no export follows an item"*) | Missing `item_info.gmd` description (`enrich.rs:196`), item params (`rItemList` record), icon textures, equip models (`armor/`, `wp/`), crafting recipes |
| **NPCs** (`Kind::Npc`) | `Space::Npcs` (`npc/npc_common/etc/npc/npc.nll` + `npc_name.gmd`) | **Broken/Stubbed:** `files.rs:106` returns `Err(reason)` (*"resolved by `npc export` alone"*) | `ddon-cli/src/npc.rs` already resolves looks (`n<id>_<look>.ned`), body/face edits, `pl_parts`, `equip_parts`, `weapon_offset` into glTF — GUI does none of it |
| **Dialogs** (`Kind::Dialog`) | `TALK_FOLDER` (`ui\00_message\npc\base\nNNNN`) named by `Space::Npcs` (`objects.rs:311-330`) | Lists entries in the `nNNNN.arc` archive (`files.rs:66-88`) | Misses pawn talk (`game_common/ui/00_message/pw/pwtlk01..08.{gmd,mss}`), clan pawn talk (`clankyoten/ui/00_message/pawn/clan/{ppm,ppo}001..008.gmd`), `talk_item.gmd`, `func_select_name.gmd` |
| **Enemies** (`Kind::Enemy`) | `Space::Enemies` (`enemy_group.emg` + `enemy_name.gmd`) | Resolves `ala\NN` archive list + tagged resources (`files.rs:198-240`) | No assembled 3D enemy preview (unlike `ddon-cli/src/enemy.rs` spawn montages + motions), misses `named_param.ndp`, `em_base_info_sv.ebi_sv`, `char_param_enemy.cpe`, `human_enemy_param.hmeparam` |
| **Events** (`Kind::Event`) | `base/event/event_list.evp` (`objects.rs:351-369`), listed as `stNNNNevMMM` | Lists entries in `event/stNNNN/stNNNNevMMM.arc` (`files.rs:90-95`) | Unamed beyond `stNNNNevMMM` + `fname`; no parsed `evMMM.gmd` dialogue script, no stage/quest link (`rEventParam` has `stage` & `quest_id`, `enrich/rules.rs:192,234`), no `.lcm`/`.lmt`/`.sdl` playback |
| **Scenes** (`Kind::Scene`) | `Tree::entries` where `class == "rScene"` (`objects.rs:210-225`) | Lists only the single `.sce` record itself (`files.rs:96-105`) | No dependency resolution, no human-readable grouping by folder/stage |
| **Screens** (`Kind::Gui`) | `Tree::entries` where `class == "rGUI"` (`objects.rs:210-225`) | Lists only the single `.gui` record itself (`files.rs:96-105`) | Does not populate its `gui deps` tree (`ddon_client::deps::gui`), even though `ddon-cli/src/gui.rs` and `screen2d.rs` already resolve its textures, fonts, messages, and included screens |

### 1.2 Missing Major Game Concepts & Client Backing Files (`D:\DDON_02030004\nativePC`)

All of the following concepts are backed by clean, deterministic client files (most already parsed by `ddon-schema` / `ddon-client::server_catalog::tables` / `ddon-client::enrich`):

| Missing Object Kind | Backing Tables, Archives & GMDs in `D:\DDON_02030004\nativePC` | Existing Crate Support |
| --- | --- | --- |
| **Armor & Weapons (Equipment)** | `rom/base/etc/itemlist.ipa` (item category/equip IDs), `rom/armor/<id>.arc`, `rom/wp/<id>.arc`, `rom/wep_res_table.arc`, `rom/Human.arc` (`pl_parts`, `equip_parts`), `ui/gui_cmn/ui/00_message/common/item_name.gmd`, `ui/item_info/ui/00_message/common/item_info.gmd`, `weapon_ctgr.gmd` | `ItemList`, `PlPartsInfo`, `EquipPartsInfo`, `ModelMontage`, `ItemColor`, `ModelFile` (`ddon-schema/src/catalog.rs:140,145,147-148,155`) |
| **Jobs, Skills & Abilities** | `rom/skill/normal_skill_data_NN/ui/00_param/skill_ability/normal_skill_data_NN.nsd`, `costom_skill_data_NN.csd`, `ui/gui_cmn/ui/00_param/skill_ability/ability_data.abd`, `base/obj/pl/pl000000/param/etc/abilityinfo.abl`, `jobMasterCtrl.jmc`; GMDs: `job_name.gmd`, `job_info.gmd`, `normal_skill_name_NN.gmd`, `custom_skill_name_NN.gmd`, `ability_name.gmd`, `ability_info.gmd`; job effect/motion archives `rom/job01..job06*.arc` | `Space::Jobs` (`names.rs:80`), `enrich/rules.rs:109-126`, `server_catalog/tables.rs:76-105` (`job_base_param`, `job_level_up`, `custom_skill_data`, `normal_skill_data`, `ability_list`, `ability_data`, `ability_add_data`) |
| **Effects (VFX)** | `rom/effect_common/effect/{efl,epv,grw,mod,rtt,tex}/**`, `rom/effect_event.arc`, `rom/jobNN/effect/**`, `rom/game_common/effect/**`, `rom/ui/GUIField/effect/**` | `EffectList` (`.efl`), `EffectProvider` (`.epv`), `EffectAnim` (`.ean`), `Effect2D` (`.e2d`), `EffectStrip` (`.efs`) (`ddon-schema/src/catalog.rs:129,135,144,215-216`) |
| **BGM, Sound Effects & Voices** | `nativePC/sound/stream/{bgm,ev,note,quest,sfx,vo}/**/*.sngw`, `rom/sound/voice/pl_voice_{f09..f12,m01..m12}.arc`, `rom/sound/wep/wep300..313.arc`, `rom/game_common/sound/se/**/*.xsew`, `rom/ui/gui_cmn/sound/se/**` | `Wave`, `OggVorbis`, `SoundBank`, `SoundRequest`, `StreamRequest`, `SoundBossBgm`, `SoundMotionSe`, `SoundSequenceSe`, `SoundAttributeSe` (`catalog.rs:127-128,132-134,177-179,226`) |
| **Shops & Crafting** | `rom/sg300000/etc/goods_{equip,item,material,general,dogma01..03}.spg_tbl`, `ui/uGUIShop/ui/00_message/ui/{shop,item_strage_box}.gmd`, `shop_title.gmd`; `rom/craft_common/craft/*.{ccp,cee,cuex,ckc,cks}`, `rom/game_common/craft/craft_quality.cqr` | `server_catalog/tables.rs:108-113,141-144` (`shop_goods`, `craft_cap_pass`, `craft_quality`, etc.) |
| **Areas, Spots, Lands & Warps** | `game_common/scr/{area_list.ari,area_stage_list.ars,land_list.lai}`, `game_common/etc/FieldArea/field_area_list.fal`, `ui/gui_cmn/ui/03_warp/warpLocationList.wal`, `ui/gui_cmn/scr/msd/mapSpotStageList.msl`; GMDs: `area_list.gmd`, `field_area_name.gmd`, `spot_name.gmd`, `land_name.gmd` | `Space::Areas`, `Space::Spots`, `Space::Lands` (`names.rs:72-79`), `server_catalog/tables.rs:40-75` |
| **Named Enemies & Enemy Groups** | `game_common/param/enemy_group.emg`, `named_param.ndp`, `ui/gui_cmn/ui/00_message/named/named_param.gmd` | `NameKind::EnemyGroup`, `NameKind::NamedEnemy` (`enrich.rs:62-67,202-206`), `server_catalog/tables.rs:83-90` |
| **Achievements, Emotes & Tutorials** | `ui/gui_cmn/ui/00_param/achievement.acv` + `achievement_name.gmd`, `emotion_text.tmc` + `emote_text.gmd`, `tutorial_guide/ui/00_param/tutorial_guide/*.tdm` + `tutorial_guide.gmd` | `EmoteGroup`, `ACHIEVEMENT_NAMES`, `TUTORIAL_GUIDE`, `tutorial_steps` (`enrich.rs:224-235`, `rules.rs:141-149`, `catalog.rs:221`) |

---

## 2. Missing Use-Case-Specific Object Handlers in `ddon-gui`

Currently `crates/ddon-gui/src/tabs.rs:12-71` routes only 8 classes across 3 specialized tabs (`2D`: `rTexture`, `rGUIFont`, `rGUI`; `3D`: `rModel`, `rCollision`; `Sound`: `rSoundSourceMSADPCM`, `rSoundSourceOggVorbis`, `rSoundBank`). All remaining ~100+ classes in `ddon-schema/src/catalog.rs:125-236` (including all 161 `rTbl2` classes per `crates/ddon-schema/src/tbl2.rs:1` and XFS classes) fall back exclusively to `Text` (JSON), `Fields` (table), `Hex` (raw hex), and `Dependencies`.

### 2.1 Unhandled Classes & Missing Capabilities in Existing Handlers

| Class / Domain | Current GUI Handler | Missing Handler / Interactive Capabilities | Existing Library Backing |
| --- | --- | --- | --- |
| **Motion Lists (`rMotionList` `.lmt`)** | Fallback (`Text` JSON / `Fields` / `Hex`) | **3D Animation Player:** motion clip list (`<list>_<index>`), play/pause/scrub timeline at `FRAMES_PER_SECOND`, skeleton binding (pick `.mod` or joint-node rig), root travel vs in-place toggle | `ddon_client::pose`, `ddon_export::motion` (`crates/ddon-export/src/motion.rs`) |
| **Camera Lists (`rCameraList` `.lcm`)** | Fallback (`Text` JSON) | **3D Camera Path Preview:** cut selector, animated eye/target/up gizmo & frustum preview, FOV curve graph, timeline scrubber | `ddon_export::camera` (`crates/ddon-export/src/camera.rs`) |
| **Object Collision (`rObjCollision` `.col`) & NavMesh (`rNavigationMesh` `.nav`)** | Fallback (`Text` JSON) | **3D Shape/Mesh View:** `rObjCollision` capsules/spheres/boxes attached to skeleton joints; `rNavigationMesh` walkable polygon mesh; **Collision Overlay** toggle directly inside standalone `rModel` 3D view (not just full `Stage`) | `ddon_export::collision` (`ddon-cli/src/collision.rs:17-18` already handles `.col`) |
| **Collision Mesh (`rCollision` `.sbc`)** | `3D` (`model3d.rs:76`) with flat per-part color (`view3d.rs:468-471`) | Part visibility checklist, collision material legend (`MaterialInfo` / surface types), triangle picking showing `material_index` / `attribute` / `adjustParam` | `ddon_export::collision` (`ddon-cli/src/collision.rs:5-11`) |
| **Models (`rModel` `.mod`)** | `3D` (`model3d.rs:75`) static mesh, wireframe, normal shading (`view3d.rs:455-466`) | Skeleton/bone hierarchy tree & joint gizmo overlay, material/mesh part list with solo/hide & bounding boxes, vertex attribute/channel modes (UVs, vertex color, weights), lighting direction control | `ddon_client::model`, `ddon_export::model`, `ddon_render` |
| **Materials (`rMaterial` `.mrl`)** | Fallback (`Text` JSON) | **Material Inspector & Shader Ball:** clickable texture slots (jump/thumbnail), material scalar/vector parameters, blend/cull/depth state decoded from `DDOShaderPackage.mfx`, live 3D sphere/quad preview | `ddon_client::material`, `ddon_client::shader::Effect` |
| **Shader Packages & Effects (`rShaderPackage` `.spkg`, `rShader` `.mfx`)** | `Text` tab appends raw HLSL after JSON (`content.rs:162-197`) | **Dedicated Shader Inspector:** program table (index, VS/PS/GS stage, target `vs_3_0`/`ps_3_0`, offset, size), constant table grid (`D3DXSHADER_CONSTANTTABLE`), syntax-highlighted HLSL / WGSL (`shader naga`) / disassembly tabs, technique/pass browser for `.mfx` | `ddon_client::shader_package`, `ddon_export::shader`, `ddon-cli/src/shader.rs` |
| **Effects (`rEffectList` `.efl`, `rEffectProvider` `.epv`, `rEffectAnim` `.ean`, `rEffect2D` `.e2d`, `rEffectStrip` `.efs`)** | Fallback (`Text` JSON) | **VFX Inspector & Timeline:** emitter/particle tree, color/alpha/scale keyframe curve plots, linked texture/model thumbnails, playback timeline for `.ean`/`.e2d` | `ddon_schema` structs (`catalog.rs:129,135,144,215-216`) |
| **Messages (`rGUIMessage` `.gmd`, `rMsgSet` `.mss`, `rQuestText` `.qtd`)** | Fallback (`Text` JSON) | **Interactive Message Table:** searchable/sortable grid (`Index`, `Key`, `Client Text`, `Translation JP`, `Translation EN`), inline copy/edit, speaker/quest context header | `ddon_client::gui_message`, `ddon_client::enrich::Translation` |
| **Static Parameter Tables (`rTbl2` 161 classes, `rTable`, XFS)** | Fallback (`Text` JSON with `"enriched"` block) | **Spreadsheet / Record Table View:** tabular rows & columns with inline enriched labels (badges/tooltips for stage, item, NPC, enemy, enum, `cResPath` links that click-to-open), column filter/sort, CSV/TSV copy | `ddon_schema::tbl2`, `ddon_client::enrich` |
| **Screens (`rGUI` `.gui`)** | `2D` (`screen2d.rs`) `DEFAULT` sequence frame slider (`view2d.rs:136-138`) | **UI Sequence & Hierarchy Inspector:** sequence picker (all `sequences`), Play/Pause/Loop button, node/element tree with hide/show checkboxes (`Request.hidden`), text/message override fields (`Request.texts`/`messages`), bounding-box overlay, click-to-inspect element properties | `ddon_client::gui_scene::Request` (`screen2d.rs:71-78`) |
| **Fonts (`rGUIFont` `.gfd`, `rBrowserFont` `.bft`)** | `2D` (`picture.rs:245-298`) for `rGUIFont` only; `rBrowserFont` falls back to `Text`/`Hex` | Add `rBrowserFont` (`.bft`) 2D page rendering; make `GlyphBox` (`picture.rs:50-61`) interactive (hover/click shows codepoint, glyph char, XYWH, kerning/advance), add glyph search & live sample-text preview strip | `ddon_export::font::browser`, `ddon_export::font::pages` |
| **Sounds (`rSoundSourceMSADPCM`, `rSoundSourceOggVorbis`, `rSoundBank`, `rSoundRequest` `.srq`, `rSoundStreamRequest` `.stq`)** | `Sound` (`viewsound.rs`) plays `.xsew`, `.sngw`, `.sbk` with waveform & seek | Add volume/mute slider, loop toggle & loop-point markers on waveform, per-channel waveform view; add `Sound` tab support for `.srq`/`.stq`/`rSoundMotionSe`/`rSoundSequenceSe` by resolving their referenced `.sbk`/`.xsew`/`.sngw` | `ddon_client::{sound_request, stream_request}`, `ddon_export::sound` |
| **Stage Layouts (`rStageLayout` `.lot`, `rStartPos` `.stp`)** | Fallback (`Text` JSON) when opened directly | Spatial 2D/3D placement table + preview of layout records (`OmParam` references, coordinates, rotations, quest/flag conditions) | `ddon_export::stage::records`, `ddon_client::deps::stage` |

---

## 3. Desktop Application UX Best Practices Audit

Inspected across `crates/ddon-gui/src/{main.rs,platform.rs,ui.rs,ui/launcher.rs,palette.rs,tabs.rs,state.rs,state/game.rs,objects_view.rs,pick.rs,view2d.rs,view3d.rs,viewsound.rs}`:

1. **Zero Session & Layout Persistence (`ui.rs:95-106`, `main.rs:20-41`, `platform.rs:17-36`):**
   - `Explorer::new` creates a fresh `DockState` with fixed `0.35` split (`ui.rs:106`) on every launch. Window size/position, dock tab layout, last opened client folder, recent clients list, last translation CSV, `open_folders`, and 2D/3D view preferences (`View`, `Look`) are never persisted.
   - `tabs::arrange` (`tabs.rs:76-105`) calls `dock.retain_tabs(...)` (`tabs.rs:81`) whenever `Family` changes, forcefully destroying user-customized dock splits (e.g., docking `3D` beside `Text` or `Fields`).
2. **Async Execution, Progress & Cancellation (`main.rs:16-18`, `state.rs:331-338`, `state/game.rs:335-345`):**
   - `spawn` runs `std::thread::spawn` without a thread pool limit or cancellation handle (`state.rs:331-338`). Rapidly clicking files or toggling stage layers spawns concurrent worker threads whose stale results are only ignored on receipt via `generation`/`selection`/`choice` counters (`state.rs:403-463`).
   - Progress is binary (indefinite `ui.spinner()` at `ui.rs:277,397`, `objects_view.rs:25,104,154,242`, `view2d.rs:84,107`, `view3d.rs:244,272`, `viewsound.rs:28`, `map2d.rs:78`) with no `M / N` progress bar for archive indexing, catalogue building, stage layer building, or map tile decoding.
   - **Silent drop/open failure (`platform.rs:93-107`):** Dropping or picking a folder that fails `ClientFolder::resolve` or an `.arc` whose `std::fs::read` fails returns silently without reporting `Opening::Failed(...)` to `State`.
3. **Keyboard Shortcuts, Navigation & Discoverability (`palette.rs:182-196`, `ui.rs:184-205,307-335`, `ui/launcher.rs:111-210`):**
   - Shortcuts are limited to `Ctrl+Shift+P`, `Ctrl+O`, `Ctrl+Shift+O`, `F5`, `Ctrl+F`, `Ctrl+Shift+C`, `Alt+1..9` (`palette.rs:182-196`), plus 3D `WASDQEF` (`view3d.rs:427-444`).
   - **No keyboard navigation** in the Tree (`ui.rs:307-335`) or Objects list (`objects_view.rs:62-76`) (Up/Down/Left/Right/Enter), no `Space` play/pause in Sound/Screen, no `Alt+Left`/`Alt+Right` Back/Forward selection history, no `Escape` to clear filters, and no in-app Shortcut Cheat Sheet / Help menu.
   - Top bar (`ui.rs:184-205`) has only 4 buttons (`Open client folder`, `Open archive`, `Open translation`, `Command palette`) with no menu bar, no Rescan button, and no Recent Clients menu.
   - **Command Palette bugs/rough edges (`ui/launcher.rs:166-209`):** `edit.request_focus()` (`ui/launcher.rs:173`) forces focus every frame while open; `Ctrl+Shift+P` does not toggle-close an already open palette; the 20-item result list (`ui/launcher.rs:177-194`) lacks a `ScrollArea`; matching (`palette.rs:493`) is strict substring `contains` rather than multi-term or fuzzy matching.
4. **Navigation, Cross-Linking & Multi-View Ergonomics:**
   - **Unclickable `Dependencies` (`ui.rs:487-520`):** Expanding a dependency node shows `[Resolved]`/`[Absent]` and `Completeness`, but resolved dependency nodes are plain `ui.label(line)` (`ui.rs:510`) with no button/link to jump to and select that file in the Tree!
   - **No History / Breadcrumbs / Multi-Tab Pinning:** Only one `State::selected` (`state.rs:207`) exists; users cannot keep two files open in tabs or compare two records side-by-side.
   - **Search & Filter Friction (`ui.rs:350-383`, `objects_view.rs:31-76`):**
     - `TextEdit` changes in Tree Search/Glob trigger immediate worker re-filtering on every keystroke (`ui.rs:368-380`, `state.rs:504-524`) without debouncing, and have no inline clear (`×`) button.
     - `objects_view.rs:33-37` recalculates `catalogue.objects.iter().filter(...).count()` for all 10 `Kind`s every frame (`~10x` full scan per UI frame), and uses fixed `LIST_ROWS = 12.0` (`objects_view.rs:15,64,126`) regardless of viewport height.
     - `Text` tab (`ui.rs:399-406`) lacks in-document Find (`Ctrl+F`), JSON folding, and syntax coloring; `Fields` (`ui.rs:413-438`) lacks search/filter and PS4 layout comparison (which CLI `fields` has at `crates/ddon-cli/src/fields.rs:39-90`); `Hex` (`ui.rs:440-471`) omits the ASCII column (`content.rs:207-219`) and offset jump/search.
5. **Error / Refusal Banners, Status Bar, DPI & Theming:**
   - **Unstyled error text:** Refusals render as plain `ui.label("Refused: ...")` (`ui.rs:202,284,408,448`, `view2d.rs:88,99`, `view3d.rs:248,278,319,323`, `viewsound.rs:32,49,109`, `objects_view.rs:107,149,237`) with no severity color/icon, no copy-error action, and no guided remediation.
   - **Dropped cache warning (`state.rs:466-500`):** `indexed.unwritten` (`client.rs:154`) is never surfaced in the UI when the index cache fails to write.
   - **Status bar (`ui.rs:209-238`):** Lacks selected file path/archive/decoded size, GPU adapter name (`Device.adapter` at `view3d.rs:29`), and active job indicator. Furthermore, `BuildShown::Absent(name)` (`ui.rs:212-216`) lets the user type a build name into `state.build`, but `state.client_build` (`state.rs:194,346`) is never updated from it!
   - **Theming & DPI (`platform.rs:17-36`):** No Light/Dark/High-Contrast theme switcher, no UI scale slider, and `platform::options()` hardcodes `Backends::DX12` on Windows (`platform.rs:23`) without user-selectable fallback.

---

## 4. GUI Write / Overwrite / Export / Import Parity Gap

### 4.1 Complete CLI + Export vs GUI Parity Matrix

| Capability | `ddon-cli` / `ddon-export` | `ddon-gui` (`332c05f`) | Gap |
| --- | --- | --- | --- |
| **Client & Index** | `client`, `layouts`, `index [--cache --rescan]`, `verify [--recompress --entries]` (`lib.rs:56-62,141-162`) | Open folder/archive, cached index, `F5` rescan (`ui.rs:186-190`, `client.rs:164-236`) | No `verify` runner / round-trip health check UI |
| **Archive Extract / Pack / Replace** | `extract [--filter]`, `pack --manifest --out`, `replace --out` (`extract.rs`, `pack.rs`) | **None** | Full gap: cannot extract files/folders, pack `.arc`, or replace entries |
| **Document Export / Import / Check** | `export --to json\|yaml --enrich --translation`, `import --out`, `check` (`export.rs`, `ddon-export::document`) | Read-only `Text` JSON view + `Copy text` (`ui.rs:389-411`, `content.rs:140-166`) | No Save/Export JSON/YAML, no Import back to binary, no schema `check` UI, no `--effect` enrichment in GUI `Text` (`content.rs:154` passes `effect: None`) |
| **Fields & Edit Ledger** | `fields [<class>] --format json\|md --edits` (`fields.rs`, `ddon-export::edit_ledger`) | `Fields` tab shows PC layout only (`ui.rs:413-438`, `content.rs:200-204`) | Missing PS4 layout column, JSON/MD export, and Edit Ledger (`editable`/`payload`/`derived`/`opaque`) badges |
| **Mod Build / Check / Diff** | `mod build`, `mod check`, `mod diff` (`modding.rs`, `modding/check.rs`, `modding/diff.rs`, `mod_manifest.rs`) | **None** | Full gap: no mod project, manifest generation, SHA-256 verification, tolerance check, or archive diffing |
| **Textures** | `texture --to dds\|png [--mip --coverage]`, `texture --from dds\|png --like --out` (`texture.rs`, `ddon-export::texture`) | `2D` viewer (`view2d.rs`, `picture.rs`) | Missing Save DDS/PNG export and Import DDS/PNG replacement |
| **Fonts** | `font export` / `font import` for `.gfd` & `.bft` (`font.rs`, `ddon-export::font`) | `2D` viewer for `.gfd` only (`picture.rs:245-298`) | Missing `.bft` view, BMFont+PNG export, and font import |
| **Sounds** | `sound --to wav\|flac`, `sound import --like` (`sound.rs`, `sound/import.rs`, `ddon-export::sound`) | `Sound` player (`viewsound.rs`, `sound.rs`) | Missing WAV/FLAC export and WAV/FLAC/OGG import |
| **Models & Render** | `model export --client --strict`, `model import --sidecar`, `render --out --size` (`model.rs`, `render.rs`) | `3D` viewer (`view3d.rs`, `model3d.rs`) | Missing glTF/GLB + sidecar export, model import, and PNG screenshot export |
| **Motion & Camera Lists** | `motion export` / `motion import`, `camera export` / `camera import` (`motion.rs`, `camera.rs`) | **None** | Neither previewed nor exported/imported in GUI |
| **Collision** | `collision export` for `.sbc` & `.col` (`collision.rs`) | `3D` viewer for `.sbc` only (`model3d.rs:76`) | Missing `.col` viewer and glTF/GLB export |
| **Stages, NPCs, Enemies** | `stage deps\|export\|import`, `npc export`, `enemy export` (`stage.rs`, `npc.rs`, `enemy.rs`) | `Stage` 3D view (`stage_scene.rs`); `Copy command:` strings for `stage deps/export`, `enemy export`, `npc export` (`palette.rs:255-314`) | No in-app export/import for Stage glTF, no in-app `npc export` / `enemy export` preview or write |
| **Screens (`rGUI`) & Events** | `gui deps`, `gui render`, `event list` (`gui.rs`, `gui/render.rs`, `event.rs`) | `rGUI` `DEFAULT` frame slider (`screen2d.rs`), `Events` list (`objects.rs:351`) | Missing PNG/report export, multi-sequence render, `gui deps` tree in Objects, `event list` TSV export |
| **Shaders (`.spkg`, `.mfx`)** | `shader extract\|pack\|replace\|hlsl\|naga\|source\|programs` (`shader.rs`) | HLSL appended in `Text` tab (`content.rs:162-197`) | Missing extract/pack/replace, WGSL (`naga`) check/export, `.mfx` HLSL export |
| **Server Catalogue & Names** | `catalog export [--check]`, `names export [--check]`, `names compare` (`catalog.rs`, `names.rs`) | `Objects` consumes `names::names` in memory (`objects.rs:202`) | Missing `catalog export` / `names.tsv` export & comparison UI |

### 4.2 Proposed Concrete Safe Workflow for `ddon-gui`

To preserve the repository's hexagonal architecture (`AGENTS.md`: pure domain crates, `platform.rs` owning `rfd` dialogs and disk writes, and never mutating the base `nativePC/rom` silently):

1. **In-Memory Edit Buffer & Workspace (`EditSession` in `ddon-gui::state`):**
   - Store pending edits keyed by `(archive: String, entry: String, type_id: u32)` alongside `base_sha256` (of the original inflated client bytes), `EditPayload` (parsed `AnyResource` / JSON document / imported asset bytes + optional interchange source & sidecar), dirty flag, and undo/redo history.
   - Every view (`3D`, `2D`, `Sound`, `Text`, `Hex`) reads from the buffered overlay bytes first when an entry is dirty, enabling instant live preview of edits before writing anything to disk.
2. **Schema & Structural Validation Gate (`ddon-schema` + `ddon-export`):**
   - Run `ddon_export::document::import` + `ClassInfo::findings` (`crates/ddon-schema/src/catalog.rs:324-329`) + `ddon_export::edit_ledger` checks continuously or on "Validate" in memory, reporting structured errors with JSON pointer paths (matching `ddon-cli check`).
   - Run reference integrity checks (extracting `crates/ddon-cli/src/modding/references.rs` into `ddon-client` / `ddon-export`) to warn when an edited file introduces missing `cResPath` / layout / material / texture references.
3. **Diff, Round-Trip & Tolerance Preview:**
   - Show an in-app **Changes / Staging Pane** listing all modified entries, field-level JSON diffs (`serde_json` diff), byte size delta, and `mod check`-style round-trip tolerance metrics (`position_tolerance`, `rotation_tolerance`, `translation_tolerance`, `texel_tolerance` from `crates/ddon-cli/src/modding/check.rs:44-58`).
4. **Export / Import & Safe Output Targets (via `rfd` in `platform.rs`):**
   - **Per-File Export / Import:** Context action & toolbar buttons on any selected record (`Export JSON/YAML`, `Export PNG/DDS`, `Export WAV/FLAC`, `Export glTF/GLB + Sidecar`, `Export BMFont`, `Extract Raw`, `Import Replacement…`), passing bytes through `ddon-export` sinks to `platform.rs` save dialogs.
   - **Mod Folder Output (`Save Mod…`):** Writes `mod.json`/`mod.yaml` (`ModManifest` at `crates/ddon-export/src/mod_manifest.rs:13`) + edited documents/assets + `base_sha256` into a user-chosen folder, 100% interoperable with `ddon-cli mod build` / `mod check`.
   - **Modded Archive Build (`Build Modded Archives…`):** Runs `mod build` pre-flight checks (`base_sha256` match + importer validation) atomically in memory; if any entry fails, refuses all disk writes and shows a structured error banner; if clean, writes patched `.arc` files into a separate `--out` directory.
   - **Explicit Overwrite / `.arc` Rebuild Guard:** Any direct `.arc` overwrite (`Replace in Archive…` / `Pack Archive…`) must be opt-in, display the target path + affected entries + SHA-256 status in a confirmation modal, optionally write a `.bak` backup, and trigger `State::rescan()` on completion.

---

## 5. Proposed Implementation Packages (Prioritized)

| Priority | Package Scope | Key Modules / Crates Touched |
| --- | --- | --- |
| **1 (P0)** | **GUI Safe Edit Buffer, Validation & Mod Export/Build Workflow** | `ddon-gui/{state,ui,platform}`, `ddon-export/{document,mod_manifest}`, extract `modding/references.rs` helper to `ddon-client`/`ddon-export` |
| **2 (P0)** | **Per-Record Export/Import Dialogs (Documents, Textures, Sounds, Fonts, Models, Stages)** | `ddon-gui/{ui,view2d,view3d,viewsound,platform}` wired to `ddon-export` |
| **3 (P0)** | **Complete Existing Objects Tabs (`NPCs` 3D look, `Enemies` 3D montage, `Items` + `Quests` + `Screens` deps + `Events` script)** | `ddon-gui/{objects,objects_view,model3d,stage_scene}`, reuse `ddon-cli/{npc,enemy}` assembly logic moved to `ddon-export::scene` |
| **4 (P1)** | **New High-Level Object Tabs (Equipment, Skills/Jobs, VFX/Effects, Audio/BGM/Voices, Shops/Craft, Areas/Spots/Warps)** | `ddon-gui/{objects,objects_view}`, `ddon-client::names` / `server_catalog` |
| **5 (P1)** | **Use-Case Handlers: Interactive GMD/Tbl2 Table View, Shader/Material Inspector, Motion/Camera 3D Timeline, `.col` & `.bft` Viewers** | `ddon-gui/{tabs,view2d,view3d,viewsound,content}`, `ddon-export/{motion,camera,collision,font,shader}` |
| **6 (P1)** | **Desktop UX Polish: Persistence, Cancellable Worker Pool + Progress Bars, Clickable Dependencies, History, Shortcuts, Theme/DPI** | `ddon-gui/{main,platform,ui,ui/launcher,palette,state,tabs,tree}` |
