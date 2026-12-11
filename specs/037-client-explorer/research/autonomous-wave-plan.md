# Spec 037 Autonomous Master Wave Plan

**Base commit:** `332c05f` (`main` at `296 of 297`, `SHADER2-EDIT-2` -> `297 of 297` running on MorphoServer)

## Coordinator Rulings
- **`B2694` (`INDEX-SA-ARCHIVES-1`):** Option A — add `SourceName::NativeArchive(String)` to `ddon-client-api` (preserves `Archive`'s strict `rom/` contract, avoids `../` traversal in `extract`/`entry_path`, bumps `TableCache::MAGIC`, updates `xtask/public-api/{ddon-client-api,ddon-client,ddon-client-fs}.txt`).
- **`hound` / `flacenc` (`GUI-EXPORT-IMPORT-1`):** Move pure `wav`/`flac` encoding from `ddon-cli/src/sound.rs` into `ddon-export::sound` (`externals.tsv` + `deny.toml` `wrappers` + `release-check` MSRV `1.89`).
- **Persistence (`GUI-UX-1`):** `serde` + `serde_json` under `%LOCALAPPDATA%/ddon-client-explorer/settings.json` (no `eframe/persistence`).
- **Direct `.arc` overwrite (`GUI-IO-BUFFER-1`):** Safe out-of-place `Save Mod…` + `Build Modded Archives…` by default; `Replace in Archive…` behind explicit modal + `.bak` + `base_sha256` verification.
- **Effect 3D runtime (`GUI-HANDLERS-1`):** Structured emitter/keyframe summary inspector (full 3D particle simulation deferred).

## Active & Queued Waves (Strictly Disjoint Per Machine)

### Running Now (Wave 0 / Wave 1)
1. **MorphoServer:** `SHADER2-EDIT-2` (`B2713`, P5 -> **297/297**) [`ddon-schema/src/shader/`, `rShader2.schema.json`] -> follow immediately upon landing with **`B2693`** (`conformance/shader.rs:347`) + `cargo xtask public-api` + milestone `verify`.
2. **NanoPi:** `OBJECTS-COMPLETE-1` [`ddon-export/src/{npc,enemy}*`, `ddon-cli/src/{npc,enemy}.rs`, `ddon-gui/src/{objects*,state/game.rs}`].
3. **Local #1:** `YCCA-DECODE-1` (`B2274`) [`ddon-export/src/{texture.rs, texture/format.rs, gui_raster/screen.rs, font/pages.rs}`].
4. **Local #2:** `PERF-VERIFY-DEFLATE-1` [`ddon-deflate/src/`, `ddon-client/src/container/{verify,archive}.rs`, `ddon-client-fs/src/{verify.rs, verify/entries.rs, archives.rs}`, `ddon-cli/src/lib.rs` lines 286-313].

### Next Disjoint Queue (by Machine)
- **MorphoServer (`F:\DDON_02030004`, Vega 8 GPU, UI/3D):**
  1. `GUI-UX-1` (`ui.rs`, `state.rs`, `tabs.rs`, `palette.rs`, `platform.rs`, `main.rs`, `tree.rs`, `view2d.rs`, `view3d.rs`, `viewsound.rs`)
  2. `NAV-FLY-LOOK-1` (`orbit.rs`, `steer.rs`, `view3d.rs`) — after `GUI-UX-1`
  3. `GUI-IO-BUFFER-1` (`ddon-export/src/modding*`, `ddon-cli/src/modding*`, `ddon-gui/src/{edit.rs, changes_view.rs, state.rs, ui.rs, tabs.rs, platform.rs}`) — after `GUI-UX-1`
  4. `NAV-ZOOM-FOCUS-1` (`orbit.rs`, `steer.rs`, `stage_scene.rs`, `state/game.rs`, `view3d.rs`) — after `NAV-FLY-LOOK-1` & `OBJECTS-*`
  5. `GUI-EXPORT-IMPORT-1` (`export_io.rs`, `ddon-export/src/sound.rs`, `ui.rs`, `view2d.rs`, `view3d.rs`, `viewsound.rs`, `objects_view.rs`) — after `GUI-IO-BUFFER-1`, `OBJECTS-COMPLETE-1`, `YCCA-DECODE-1`
  6. `GUI-HANDLERS-1` (`handlers/*`, `content.rs`, `screen2d.rs`, `model3d.rs`, `view*`) — after `GUI-EXPORT-IMPORT-1` & `NAV-ZOOM-FOCUS-1`
  7. `NAV-CAMERA-PRO-1` (`ddon-render/src/{camera, gpu, gpu/frame}.rs`, `orbit.rs`, `view3d.rs`) — after `NAV-ZOOM-FOCUS-1` & `GUI-HANDLERS-1`
  8. `PERF-RENDER-1` (`ddon-render/src/{gpu, gpu/frame, gpu/upload, scene/build}.rs`) — after `NAV-CAMERA-PRO-1`

- **NanoPi (Linux aarch64, pure/catalogue/non-GPU):**
  1. `OBJECTS-DOMAINS-1` (`ddon-gui/src/{objects.rs, objects/files.rs, objects/domains.rs, objects_view.rs, state/game.rs}`) — after `OBJECTS-COMPLETE-1`
  2. `DEPS-NATIVE-INDEX-1` (`ddon-client-api`, `ddon-client-fs`, `ddon-client/{index*, resolve, source}`, `ddon-cli/src/index.rs`) — after `PERF-VERIFY-DEFLATE-1`
  3. `PERF-INDEX-CACHE-1` (`ddon-client-api` `stamps`, `index/cache.rs`, `ddon-client-fs`, `ddon-cli/{index,lookup,export,names,catalog}`) — after `DEPS-NATIVE-INDEX-1`
  4. `DEPS-COVERAGE-1` (`ddon-client/{deps*, enrich/rules}`, `ddon-cli/modding/references`, `ddon-gui/sound.rs`) — after `DEPS-NATIVE-INDEX-1` & `GUI-IO-BUFFER-1`

- **Local PC (IDA + GPU + quick cleanups):**
  1. Quick follow-ups after `SHADER2-EDIT-2`: `B2693` (conformance shader expected counts) + `B2613` (2 docs fixes)
  2. `PERF-MEDIA-EXPORT-1` (`ddon-export/src/{texture*, sound.rs, scene*}`, `ddon-cli/src/sound.rs`) — after `YCCA-DECODE-1` & `GUI-EXPORT-IMPORT-1`
  3. `PERF-GUI-1` (`ddon-gui/src/{client, tree, ui, state, state/game, stage_scene*}`) — after `OBJECTS-COMPLETE-1`, `GUI-UX-1`, `NAV-ZOOM-FOCUS-1`, `PERF-INDEX-CACHE-1`
  4. `DEPS-GUI-CONTEXT-1` (`content.rs`, `screen2d.rs`, `stage_scene.rs`, `state.rs`, `tree.rs`, `objects*`, `ddon-client/{deps/gui,index/stage}`, `ddon-cli/{gui,model/client}`) — after `GUI-HANDLERS-1`, `NAV-ZOOM-FOCUS-1`, `DEPS-NATIVE-INDEX-1`
  5. Remaining backlog checks (`B2337` render split, `B2617` CI checks).
