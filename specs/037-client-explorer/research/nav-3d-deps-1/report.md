# Audit: 3D Scene Navigation & Missing Dependency Resolutions

- **Target repo:** `D:\ddon-client-explorer` (`main` at `332c05f`)
- **Client sample:** `D:\DDON_02030004\nativePC`
- **Scope:** Read-only code audit + bounded empirical verification against the PC season 2 client.

---

## Executive Summary (Ranked by Impact)

1. **[P0 — 3D Nav] Fly speed (`orbit.radius * pace`) & min-zoom (`0.05 * orbit.radius`) make large stages (`st0100`, `st0200`, `st0113`) and large models (`sky_fineday.mod`) nearly unnavigable**, and **RMB+WASD pans instead of mouselooking**. On `st0200` (scroll collision radius `175.6 m`), normal fly speed is `175.6 m/s` (`Ctrl` slow is still `43.9 m/s`), minimum zoom distance is `8.78 m`, and `Shift` (fast fly) conflicts with `Shift+LMB` pan.
2. **[P0 — Deps] `deps::names_references` covers only 7 of ~290 resource classes**, leaving `.qtd`/`.mss` -> `.gmd` (`B38`), sound chains (`.srqr`/`.stqr` -> `.sbkr` -> `.xsew`/`.sngw`), effects (`.epv` -> `.efl`), motions, and `sa/DX9` shaders (`B2694`) unresolved, while `ArchiveIndex` skips all archives outside `rom/` and all loose files outside `["sngw", "mfx", "spkg"]`.
3. **[P1 — Deps] `ddon-gui` resolver callers drop context (`own: None`, `loaded: []`, `language: None`, `roots: []`, `effect: None`, `objects: None`)**. In `screen2d.rs` and `content.rs`, shared GUI textures (`ui\01_hud\hud00_ID.tex`, `ddo_font_vivi_00_ID_HQ.tex`) silently resolve from `launcher/ui/l_uGUITitle.arc` instead of `ui/gui_cmn.arc`, Dependencies tab fails to expand `rStageLayout` (`NoTable`), and `ResourceKey::Id` unwrapping in `stage_scene.rs` / `cli/model/client.rs` ignores `own` archive preference.
4. **[P1 — 3D Nav] Missing `Frame selection`, coarse 8-corner AABB picking, and async ground-load camera resets** break stage inspection. Clicking to focus the canvas fires `stage_scene::pick`, large AABBs swallow clicks on objects inside them, there is no way to pivot/frame on a picked object, and `ScrollCollision` finishing async resets the user's camera.
5. **[P2 — 3D Nav] Near/far clip ratio (`> 10^5:1`–`10^6:1` on large-extent scenes), hardcoded `1.0` framing aspect, `MAX_PITCH = 1.55` gimbal stop, and lack of orthographic/axis presets.**
6. **[P2 — Deps] Case-sensitive and separator-sensitive path/extension normalization** across `tree.rs`, `objects/files.rs`, `deps/gui.rs`, `cli/gui.rs`, `index/stage.rs`, and `resolve.rs`.

---

## Area 1: Bad Navigation in 3D Scenes

### 1.1 Fly Speed Scaling & RMB+WASD Mouselook Conflict (`[P0]`)

- **Sites:**
  - `crates/ddon-gui/src/steer.rs:53-62` (`Pace::speed`: `Normal => 1.0`, `Fast => 4.0`, `Slow => 0.25` framed radii/sec)
  - `crates/ddon-gui/src/steer.rs:182-187` (`apply` drag dispatch)
  - `crates/ddon-gui/src/steer.rs:195-206` (`apply` fly step)
  - `crates/ddon-gui/src/orbit.rs:128-132, 185-189` (`Orbit::fly`, `Orbit::move_target`)
  - `crates/ddon-gui/src/view3d.rs:364-370, 397-424` (`CONTROLS`, `steer_of`)
- **Root causes:**
  1. **Speed scales with `orbit.radius` (`steer.rs:204`), not `orbit.distance` or local geometry scale:**
     `let step = orbit.radius * steer.pace.speed() * seconds;`
     Measured on `D:\DDON_02030004\nativePC`:
     - `st0200` scroll collision `lb000_00_h00.sbc` spans `[-15324.7, 9453.52, -11695.27]` to `[10937.08, 18066.26, 10134.98]` cm (`[-153.25, 94.54, -116.95]` to `[109.37, 180.66, 101.35]` m after `stage_scene::FRAME = 0.01` at `stage_scene.rs:33`), giving `radius ≈ 175.6 m`. Normal fly speed is **`175.6 m/s`**, `Slow` (`Ctrl`) is **`43.9 m/s`**, and `Fast` (`Shift`) is **`702.4 m/s`** — far too fast to walk inside buildings or inspect props.
     - On `scr\sky\sky_fineday.mod` opened directly in the 3D tab (`model3d::of`, no `0.01` scale), bounds are `[-1709124.25, -493762.06, -1709124.25]` to `[1709124.25, 572500.0, 1709124.25]`, radius **`2,475,206` units**, so fly speed is **`2.48M units/s`**.
  2. **RMB+WASD pans instead of rotating (no FPS mouselook):**
     `view3d.rs:367-368, 398` enables `Keyboard::Listening` while `PointerButton::Secondary` is held, implying a Blender/Unreal-style fly mode. However, `steer.rs:183-186` maps only `(Button::Primary, Shift::Up)` to `orbit.rotate(...)` and maps all other drags (`Secondary`, `Middle`, `Shift+Primary`) to `orbit.pan(...)`. Holding RMB + WASD therefore pans the distant target instead of turning the camera's look direction.
  3. **`Shift` modifier collision:**
     Holding `Shift` for `Pace::Fast` (`view3d.rs:418-419`) while dragging LMB switches LMB from `rotate` to `pan` (`steer.rs:183-185`).
  4. **Hard `limit` box stalls flying:**
     `Orbit::fly` calls `move_target`, clamping `self.target` to `whole ± extent * 1.0` (`orbit.rs:73, 81-84, 187`). Once `target` reaches the box boundary, WASD stops moving completely.

### 1.2 Zoom Limits (`ZOOM`) & Cursor-Zoom Target Drift (`[P0]`)

- **Sites:**
  - `crates/ddon-gui/src/orbit.rs:54, 96-113, 177-181` (`Orbit::ZOOM`, `Orbit::zoom`, `Orbit::zoom_toward`, `Orbit::on_target_plane`)
  - `crates/ddon-gui/src/steer.rs:169, 188-194` (`WHEEL`, `apply`)
  - `crates/ddon-gui/src/view3d.rs:403-407` (`smooth_scroll_delta.y`)
- **Root causes:**
  1. **`ZOOM = (0.05, 50.0)` locks out close-up inspection on stages:**
     `Orbit::zoom` clamps `self.distance` to `[self.radius * 0.05, self.radius * 50.0]`. On `st0200` (`radius ≈ 175.6 m`), you **cannot zoom closer than `8.78 m`** to the target. On larger stages (`st0100` Lestania) or if `ScrollCollision` has not loaded yet (`framed = bounds`), the floor is tens to hundreds of metres away. Conversely, on tiny props (`radius = 0.05`–`0.5`), `50 * radius` caps max distance tightly while `MIN_RADIUS = 1.0e-3` (`orbit.rs:71`) sets a flat floor only for degenerate zero-size boxes.
  2. **`zoom_toward` drifts on oblique views and empty sky:**
     `on_target_plane` intersects the cursor ray with a plane through `self.target` perpendicular to view direction, not with scene depth. Zooming with the cursor off-center at a grazing angle or over sky drags `target` sideways across the plane (and clamps asymmetrically at `self.limit`), shifting the pivot unintentionally.

### 1.3 Pivot, Focus-on-Selected, Picking & Async Camera Resets (`[P1]`)

- **Sites:**
  - `crates/ddon-gui/src/view3d.rs:291-297, 328-341, 449-479` (`stage`, `canvas`, `controls`)
  - `crates/ddon-gui/src/stage_scene.rs:412-439` (`pick`)
  - `crates/ddon-gui/src/state/game.rs:260-268` (`Message::StageMesh`)
  - `crates/ddon-gui/src/objects_view.rs:218-232` (`picked`)
- **Root causes:**
  1. **No `Frame selection` / pivot-to-picked:** `controls` offers only `Frame all`, `Wireframe`, and `Normal shading`. When an object is picked in a stage (`StageView.picked`), there is no button or shortcut (`Shift+F` / `.`) to frame or re-center the orbit pivot on that placed object, nor any 3D selection highlight.
  2. **Focus click triggers unintended pick on stages:** `view3d.rs:330-332` requires a click or drag to gain keyboard focus (`response.request_focus()`), and `view3d.rs:291-296, 337` fires `stage_scene::pick` on every `response.clicked()`, so clicking the viewport just to enable WASD/`F` overwrites `stage.picked`.
  3. **Coarse AABB screen-box picking:** `stage_scene::pick` projects the 8 local AABB corners of each placed mesh; skips any mesh where `< 8` corners have `clip.w > 0` (`projected.len() < 8`, `stage_scene.rs:428`), and checks 2D screen-rect containment selecting the smallest `low.z` (`stage_scene.rs:433-435`). Large scenery/room meshes cover the screen-space AABB of smaller props inside them and win by `low.z`.
  4. **Async `ScrollCollision` arrival yanks user camera:** `state/game.rs:262-268` re-runs `stage.orbit = Some(Orbit::fitting(mesh.framing()))` when `grounded && !stage.grounded`. If the user begins navigating after `Scenery`/`Objects` appear, `ScrollCollision` finishing later resets their camera.

### 1.4 Near/Far Clip Ratios, Aspect Framing, Pitch Lock & Missing Views (`[P2]`)

- **Sites:**
  - `crates/ddon-gui/src/orbit.rs:50, 52, 68, 90-93, 143-155, 165-169`
  - `crates/ddon-render/src/camera.rs:53-117`
  - `crates/ddon-render/src/gpu.rs:84, 330-336` & `crates/ddon-render/src/gpu/frame.rs:219`
- **Root causes:**
  1. **Extreme `far / near` depth ratios (z-fighting):** `Orbit::camera` sets `reach = self.extent * 1.05 + (self.target - self.limit.center()).length()`, `near = (self.distance - reach).max(self.distance * 1.0e-3)`, `far = self.distance + reach`, rendered with standard `[0, 1]` `Depth32Float` (`CompareFunction::Less`, `clear(1.0)` — no reversed-Z). Whenever `extent` is large relative to `distance` (e.g., `st0200` with a huge sky or wide stage bounds zoomed in to `8.78 m`), `far / near` scales as `2 * reach / (0.001 * distance)` (easily `> 40,000:1` to `> 10^5:1`), wasting mantissa bits near `far`.
  2. **Square aspect assumption in `Orbit::fitting`:** `orbit.rs:68` calls `Camera::fit(framed, 1.0)` regardless of viewport aspect ratio; on narrow/tall panes (`aspect < 1.0`), `Frame all` clips the model horizontally.
  3. **Hard pitch stop & fixed sensitivity/direction:** `MAX_PITCH = 1.55` rad (`~88.8°`, `orbit.rs:50`) prevents zenith/nadir inspection; `TURN = 0.01` rad/pt (`orbit.rs:52`) has no viewport/DPI normalization or invert-Y/X option.
  4. **No orthographic projection, axis presets, or FOV control:** `Camera` (`camera.rs:53-117`) supports only perspective with hardcoded `FOV_Y = 40°` (`camera.rs:68`). No Top/Front/Side/Back presets or orthographic toggle exist.

---

## Area 2: Missing Dependency Resolutions

### 2.1 Unindexed Archives & Loose Files Outside `rom/` (`B2694`, `LOOSE_EXTENSIONS`, `Resolver::roots`) (`[P0]`)

- **Sites:**
  - `crates/ddon-client-fs/src/source.rs:73-96, 110-120` (`FsSource::loose`, `FsSource::names`)
  - `crates/ddon-client-fs/src/archives.rs:18-32` (`archive_paths`)
  - `crates/ddon-client/src/index.rs:36` (`LOOSE_EXTENSIONS = ["sngw", "mfx", "spkg"]`)
  - `crates/ddon-client/src/resolve.rs:135, 469-488, 500-517` (`Resolver::roots` vs `Resolver::native`)
  - `crates/ddon-gui/src/content.rs:90-101`, `crates/ddon-cli/src/model/client.rs:58-69`, `crates/ddon-client/src/index/stage_tree.rs:57-61`, `crates/ddon-gui/src/screen2d.rs:61-70`
- **Root causes & measurements on `D:\DDON_02030004\nativePC`:**
  1. **`nativePC/sa/DX9/` archives excluded (`B2694`):** `FsSource::names()` only calls `archive_paths(rom)`. Running `ddon-client-explorer index` on `D:\DDON_02030004\nativePC` yields `16,923` archives (all under `rom/`), skipping `sa/DX9/root.arc` (`1,871,672` B) and `sa/DX9/launcher.arc` (`37,600` B). (In `D:\DDON_02030004\nativePC`, `loose` reported `19,277` = `19,274` `.sngw` + `1` `.mfx` + `2` pre-extracted `.spkg` files, which do not exist in an unextracted client.)
  2. **Loose non-`sngw/mfx/spkg` files excluded from `ArchiveIndex` and `Tree`:** Counting actual files outside `rom/` in `D:\DDON_02030004\nativePC`:
     - `sound/`: `19,274` `.sngw`, **`675` `.stqr`**, **`1` `.sbb`** (`676` files unindexed)
     - `system/`: **`7` `.tex`** (`Gothic_AM_NOMIP.tex`, `DefaultCube_CM.tex`, `XfPCFNoise.tex`, etc.), **`1` `.mod`** (`FBIKHuman.mod`), **`1` `.mrl`** (`FBIKHuman.mrl`), **`1` `.hlp`** (`10` files unindexed)
     - `movie/`: **`1` `.rtex`** (`fullscreen.rtex`, unindexed)
  3. **`Resolver::roots` is never populated with `native`:** `Resolver::find` (`resolve.rs:469-488`) only searches `self.roots` for `ResourceKey::Path` and only searches `self.native` for `ResourceKey::File` (`EFFECT_FILE`). Because `Records::resolver()`, `client::resolver()`, `stage_tree()`, and `screen2d.rs` all leave `roots: Vec::new()`, any `ResourceKey::Path` pointing to a loose file in `nativePC/system/` or `nativePC/sound/` fails to resolve via `Resolver`.

### 2.2 Resource Classes Whose References `deps::references` Ignores (`B38` & Audio/Effect/Motion/Objects) (`[P0]`)

- **Sites:**
  - `crates/ddon-client/src/deps.rs:446-479` (`names_references`, `references`)
  - `crates/ddon-cli/src/modding/references.rs:92-95` (`added`)
  - `crates/ddon-gui/src/sound.rs:179-222` (`bank`, `element_sound`)
  - `crates/ddon-client/src/deps/stage.rs:278-291` (`layout` `NotApplied` edges)
  - `crates/ddon-gui/src/objects.rs:93-113` & `crates/ddon-gui/src/objects/files.rs:45-108`
- **Root causes & real client samples:**
  `deps::names_references` only recognizes **7** classes (`rModel`, `rMaterial`, `rStageInfo`, `rScheduler`, `rStageLayout`, `rGUI`, `rGUIFont`). Every other class produces empty dependencies (and `mod check` / `modding::references` skips it):
  1. **`.qtd` (`rQuestTextData`), `.mss` (`rMsgSet`), `.tdm`, `.ams` -> `.gmd` (`rGUIMessage`) (`B38`):**
     `enrich/rules.rs:128-160` encodes the exact conventions (e.g., `n0001.mss` in `npc/n0001.arc` -> `n0001.gmd`; `q00000012_00.qtd` in `quest/q00000012.arc` -> `quest/q00000012/ui/00_message/quest_info/q00000012_00.gmd`), yet `deps::references` does not emit or resolve them.
  2. **Audio chains (`rSoundRequest` `.srqr` -> `rSoundBank` `.sbkr` -> `rSoundSourceMSADPCM` `.xsew`; `rSoundStreamRequest` `.stqr` -> `rSoundSourceOggVorbis` `.sngw`):**
     - Verified in `stage/st0200/st0200.arc`: `bg_st0200.srqr` names `bank_paths: ["sound\\se\\st\\st0200\\bg_st0200"]` (cross-archive: `bg_st0200.sbkr` is not inside `st0200.arc`).
     - Verified in `EM/EM010100.arc`: `em010100.srqr` names `["sound\\se\\em\\em010100\\se\\em010100"]`; `em010100.sbkr` names `("sound\\se\\em\\em010100\\se\\wave\\em010100_walk_left", 0x724df879)`.
     - Verified loose in `sound/stream/sfx/id_start/id_start.stqr`: `streams` names `"sound\\stream\\sfx\\id_start\\wave\\sfx_gamestart"` (`.sngw`).
     - `ddon-gui/src/sound.rs` plays `.xsew`/`.sngw`/`.sbkr` only, ignores `.srqr`/`.stqr`, and resolves `.sbkr` elements via `index.resolve` (`sound.rs:216-220`), bypassing `Resolver` and loose roots.
  3. **Effects (`rEffectProvider` `.epv` -> `rEffectList` `.efl` -> textures/models):**
     - Verified in `EM/EM010100.arc`: `p_em0101.epv` names cross-archive `effect\efl\cm\cm000\l_cm003_05`. Neither `.epv` nor `.efl` is walked by `deps::references`, even though `rStageInfo` (`mepv`) and `rOmParam` (`mrEffectProvider`) link to `.epv`.
  4. **Motions, NPCs, Enemies, Items, Quest Conditions in `stage deps` & GUI:**
     - `deps/stage.rs:278-291` stops at `Npc`, `Enemy`, and `Condition` (`quest_flag`) as `Need::NotApplied` (`stage deps` counts: `st0100` `180`, `st0200` `53`, `st0113` `51`, `st0400` `14`, `st0500` `84` not-applied nodes), and `objects/files.rs:106` leaves `Kind::Item` and `Kind::Npc` unresolved in the GUI (`npc export` exists only in CLI).
  5. **Render targets & shader packages:**
     - `st0200` `stage deps` fails 1 node as `RunTimeOnly` (`scr\sky\DDCube4_CM.rtex`); `EM010100` reports `run-time scr\sky\DDCube0_CM`. `deps::model` links `EFFECT_FILE` (`DDOShaderPackage.mfx`) only, not `sa/DX9/*.arc` `.spkg`.

### 2.3 Missing Resolver Context in `ddon-gui` & `ResourceKey::Id` Unwrapping (`[P1]`)

- **Sites:**
  - `crates/ddon-gui/src/content.rs:90-101, 238-249, 285-309` (`Records::resolver`, `Dependency::root`, `content::references`, `content::located`)
  - `crates/ddon-gui/src/state.rs:418-425, 737-741` (`Message::Read`, `root_references`)
  - `crates/ddon-gui/src/screen2d.rs:61-70` (`screen`)
  - `crates/ddon-gui/src/stage_scene.rs:195-208` (`build`)
  - `crates/ddon-cli/src/model/client.rs:215-229` (`fetch`)
- **Root causes & measurements:**
  1. **GUI Dependencies tab drops `own`, `effect`, `objects`:** `Records::resolver()` sets `own: None`, and `state.rs:737-741` / `content.rs:286-290` set `effect: None, objects: None`. Selecting a record in a non-first archive resolves its dependencies against the alphabetically-first archive; material texture edges degrade to `table <n>`; and expanding a `rStageLayout`'s `LayoutUnit` fails with `ReferenceError::NoTable` (`"no rOmParamTable table to read the record in"`).
  2. **GUI 2D screen renderer drops `--loaded` (`ui/gui_cmn.arc`) & `--language`:**
     Measured via `ddon-client-explorer gui deps`:
     - `gui deps ui/01_hud/gauge_exp` without `--loaded ui/gui_cmn.arc` resolves `ui\01_hud\hud00_ID.tex` and `ui\00_font\ddo_font_vivi_00_ID_HQ.tex` from **`launcher/ui/l_uGUITitle.arc`** instead of `ui/gui_cmn.arc` (because `launcher/` sorts before `ui/`).
     - Even with `--archive ui/uGUITitle.arc`, `gui deps ui/05_title/title_00` still pulls `hud00_ID.tex` and `ddo_font_vivi_00_ID_HQ.tex` from `launcher/ui/l_uGUITitle.arc`.
     - `crates/ddon-cli/tests/conformance/gui_deps.rs:248` records **`491` nodes with differing holders across `484` screens**. Because `screen2d.rs:61-70` leaves `loaded: []` and `language: None`, in-GUI screen previews render with launcher textures and untranslated tokens.
  3. **`ResourceKey::Id` unwrapping bypasses `own` archive:** `stage_scene.rs:197-205` and `cli/model/client.rs:217-227` convert `ResourceKey::Id` to `ResourceKey::Path` using `holders_of_key(*id).first()`, ignoring `own` (unlike `Resolver::holder_of_id` at `resolve.rs:607-616`).

### 2.4 Cross-Archive Scoping, Case Sensitivity, and Extension Normalization (`[P2]`)

- **Sites:**
  - `crates/ddon-gui/src/tree.rs:106-116` (`Tree::record`, `Tree::loose`)
  - `crates/ddon-gui/src/objects.rs:269` & `crates/ddon-gui/src/objects/files.rs:63, 171`
  - `crates/ddon-client/src/deps/gui.rs:55-88, 239-245` (`replace_tokens`, `gui::font`)
  - `crates/ddon-cli/src/gui.rs:157-160` (`locate`)
  - `crates/ddon-client/src/resolve.rs:477-478, 507` (`Resolver::find`, `Resolver::loose`)
  - `crates/ddon-client/src/index/stage.rs:26-57` (`layouts`, `folder_of`)
  - `crates/ddon-client/src/enrich/rules.rs:110-160`
- **Root causes:**
  1. **Case-sensitive archive/loose matching in GUI:** `Tree::record` (`name == archive`), `Tree::loose` (`name == file`), `objects.rs:269` (`strip_suffix(".arc")`), and `objects/files.rs:63, 171` (`archive == ...`) use `==` instead of `eq_ignore_ascii_case` / `same_archive`.
  2. **Case-sensitive extension stripping & token substitution:** `deps/gui.rs:245` uses `strip_suffix(".tex")`; `cli/gui.rs:159` uses `strip_suffix(".gui")`; `deps/gui.rs:69` (`replace_tokens`) compares language/platform 3-char tokens case-sensitively (`"JPN"`/`"ENG"` fail); `enrich/rules.rs:110-160` uses case-sensitive `strip_suffix` / `split_once`.
  3. **Loose path & extension double-append / case:** `resolve.rs:507` calls `loose_name(path, &ext)` which unconditionally appends `.{ext}` (breaking if a reference path already includes its extension) and probes `root.stamp(&file)` case-sensitively (failing on Linux or `MemorySource`). `resolve.rs:477-478` does the same for `ResourceKey::File`.
  4. **Stage layout sibling folder assumption:** `index/stage.rs:26-57` finds layouts only in exact sibling `<parent>/lot` using `/` splitting (`folder_of`).
  5. **ID-list archives (`ARCS`) & unclassed DTI:** `ArchiveIndex` counts `1,995` `.arc` ID lists (`id_lists: 1995`, `skipped arc 1995`) and `3` records of unknown DTI `0x53dec7d3`, which remain invisible in `Tree::of`.

---

## Proposed Package Cuts

### Track A — 3D Scene Navigation (`ddon-gui`, `ddon-render`)
1. **`NAV-FLY-LOOK-1` [P0] — Distance/scale-adaptive fly speed, RMB mouselook, and modifier decoupling:**
   - Scale fly speed dynamically by `orbit.distance.max(min_step)` (or an explicit speed slider + wheel-adjustable fly speed while RMB is held) instead of `orbit.radius`.
   - When `PointerButton::Secondary` is held (or in Fly mode), map mouse drag to FPS camera rotation (`eye` fixed or `target` rotated in front of `eye`) rather than `pan`; keep `Middle` / `Alt+LMB` for pan; decouple `Shift` (fast fly) from LMB pan when flying or move pan-with-LMB to `Middle` / `Alt+LMB`.
   - Allow `Orbit::fly` to move past `whole` limits (or enlarge/drop the clamp during fly).
2. **`NAV-ZOOM-FOCUS-1` [P0/P1] — Unclamped/scale-aware zoom, `Frame selection`, click-vs-focus fix, and depth-based picking:**
   - Replace `ZOOM = (0.05, 50.0) * radius` with scene-independent near-zero floor (e.g., `1e-3 * extent.min(1.0)` or `0.01 m` floor) and generous far ceiling so stages can be inspected up close without hitting an `8.78 m` wall.
   - Add `Frame selection` (`Shift+F` / toolbar button) centering and framing `StageView.picked`'s world AABB; draw a wireframe/highlight box around the picked placement.
   - Do not run `stage_scene::pick` on the click that focuses an unfocused canvas (or distinguish click vs focus-click / require unmodified click without drag), and replace 8-corner AABB screen-box picking with ray-vs-mesh (or ray-vs-OBB/triangle) intersection.
   - Stop `Message::StageMesh` from overwriting `stage.orbit` once the user has interacted with the stage camera (`user_moved` flag).
3. **`NAV-CAMERA-PRO-1` [P2] — Clip plane / reversed-Z, aspect-aware framing, pitch/presets, and orthographic views:**
   - Pass actual viewport aspect to `Orbit::fitting`, add reversed-Z (`CompareFunction::Greater`, depth clear `0.0`, infinite or tighter far/near projection) or tighten near/far around visible geometry, add axis presets (`Top`, `Front`, `Right`, `Back`, `Left`, `Bottom` + numpad bindings), orthographic toggle, FOV control, and invert-Y / sensitivity options.

### Track B — Dependency Resolution (`ddon-client`, `ddon-client-fs`, `ddon-gui`, `ddon-cli`)
4. **`DEPS-NATIVE-INDEX-1` [P0] — Index `sa/DX9` archives (`B2694`), index all loose client extensions, and wire `Resolver::roots`:**
   - Extend `SourceName` / `FsSource::names` to include `sa/DX9/*.arc` (resolving `B2694`'s API ruling) and generalize loose file discovery beyond `["sngw", "mfx", "spkg"]` (covering `sound/**/*.stqr/.sbb`, `system/**/*.{tex,mod,mrl}`, `movie/*.rtex`).
   - Populate `Resolver::roots` with `native` in `Records::resolver()`, `client::resolver()`, `stage_tree()`, and `screen2d.rs`, with case-insensitive lookup and no double-extension appending.
5. **`DEPS-COVERAGE-1` [P0] — Add reference walkers for `.qtd`/`.mss` -> `.gmd` (`B38`), audio (`.srqr`/`.stqr`/`.sbkr`), and effects (`.epv`/`.efl`):**
   - Implement `deps::references` rules for `rQuestTextData` / `rMsgSet` / `rTutorialDialog` / `rAreaMasterSpot` -> `.gmd` (reusing `enrich/rules.rs` path conventions so `mod check` catches stale `.gmd` links per `B38`), `rSoundRequest` -> `rSoundBank` -> `.xsew`, `rSoundStreamRequest` -> `.sngw`, and `rEffectProvider` -> `rEffectList` -> textures/models.
   - Update `ddon-gui/src/sound.rs` to route `.sbkr`/`.srqr`/`.stqr` through `Resolver` (including loose roots).
6. **`DEPS-GUI-CONTEXT-1` [P1] — Fix GUI resolver context, `ResourceKey::Id` `own` priority, and normalization bugs:**
   - Pass `own: Some(selected.archive)`, loaded effect (`DDOShaderPackage.mfx`), and cached `OmParamTable` into `Dependency::root` / `expand` (`state.rs`, `content.rs`), and default `ui/gui_cmn.arc` (plus language selector) into `screen2d.rs` and `gui` CLI defaults.
   - Route `ResourceKey::Id` through `Resolver::lookup` directly in `stage_scene.rs` and `cli/model/client.rs` instead of `.holders_of_key().first()`.
   - Normalize ASCII case, `/` vs `\`, and extension stripping (`deps/gui.rs`, `cli/gui.rs`, `tree.rs`, `objects/files.rs`, `index/stage.rs`, `enrich/rules.rs`).
