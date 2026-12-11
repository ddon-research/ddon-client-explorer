
# PREP4-SCENE: the stage and scene export as ready implementer briefs (037 B109, for B64, B79-B83, B95, B99, B100)

The ten brief drafts and the count script are written. I expect the Write tool to refuse report.md as it did last time, so this message is the report for the hook to save.

**Basis:**
- Explorer main is f121e24 (CRATES-1).
- MODEL-IBM-1 is now committed: 23933dc on `model-ibm-1`, 13 files, +1083 −54.
- PARTS-DISPLAY-1 is in `montage-1`.
- No git state or code changed, and I made no model call.

## 1. Measurements this cut rests on

**Loose file counts** (measured: `bash specs/037-client-explorer/research/scripts/prep4-scene/counts.sh`, this run):

| Class | Files | Class | Files | Class | Files |
|---|---:|---|---:|---|---:|
| `.sti` | 293 | `.omp` | 2 | `.slt` | 1 |
| `.nav` | 438 | `.sdl` | 2,476 | `.lot` | 13,648 |
| `.sbc` | 3,350 | `.col` | 1,383 | `.gpl` | 2,054 |
| `.occ` | 46 | `.oce` | 17 | `.grs` | 429 |
| `.sky` | 64 | `.wsi` | 299 | `.lcd` | 33 |
| `.sar` | 596 | `.zon` | 3,141 | | |

**Stage 200's files are loose** beside their archives (same run), so conformance can name them directly:
- `stage/st0200/st0200/scr/st0200/etc/st0200.sti`
- `.../scr/lb/lb000/sdl/lb000_m00.sdl`
- `.../scr/lb/lb000/etc/lb000_nav.nav`
- `.../scr/lb/lb000/collision/lb000_00_h00.sbc`
- `stage/st0200/lot/st0200_00m00n/scr/st0200/etc/st0200_00m00n_s00.lot`
- `game_common/obj/om/pmparam.omp`

Stage 200 also holds files for the other readers' classes:
- `st0200_{s,p,n}.gpl` (B95);
- `st0200.lcd` (B99);
- `st_all_sky_F.sky` and `ddstar.stc` (B100);
- `w_st_def.wsi` and `st0200.sar` (PREP4-READERS' FRAMED-1);
- 8 `lb000_occ00_N.occ` and 3 `lb000_0N.grs` (SCENERY-IMAGE-1).

**Two code facts change the research's drafts:**
- **`mSetInfoNeedNums` cannot be derived on write.** `stage_layout.rs` and the docs (`stage-layouts.md`, "How the load builds it") say the file keeps the 22 reservations as written. A file can hold records of a kind whose slot is 0, and six kinds have no slot (`newInstance`). So B82's finding is "a record of a slotted kind past its slot's reservation", not equality.
- **B83's cause is one line.** `crates/ddon-cli/src/model.rs`'s `effect_file` does `rom.parent().unwrap_or(rom).join(EFFECT)`, which is right only when the folder named is `rom`.

## 2. The order, dependencies and globs

| # | Package | Item | After | Can start now? | Main globs (explorer) | Box |
|---|---|---|---|---|---|---|
| plan-S1 | STAGE-READERS-1 (sti, omp, slt, scheduler tracks) | B79 | — | **yes** | new `ddon-client/src/{stage_info,om_param,stage_list}.rs`; new `scheduler/tracks.rs`; `scheduler.rs` (lines); `lib.rs`, `catalog.rs` (lines); new tests; `conformance/stage.rs` | 3.5 h |
| plan-S2 | NAV-READ-1 (rNavigationMesh, split out of B79) | B79 | — | **yes** | new `ddon-client/src/navigation.rs` (+`navigation/`); lines; new tests; `conformance/stage.rs` (one line) | 3 h |
| plan-S3 | LAYOUT-CHECK-1 | B82 | — | **yes** | new `stage_layout/reserve.rs`; new `collision/bounds.rs`; their mod lines; `ddon-cli/src/export.rs` (`check`, `import`); `tests/check.rs`; new tests; `conformance/stage.rs` | 2.5 h |
| plan-S4 | MODEL-EFFECT-PATH-1 | B83 | MODEL-IBM-1's merge | core lane, next | `ddon-client-fs/src/lib.rs`; `ddon-client-fs/tests/`; `ddon-cli/src/model.rs` (`effect_file`) | 1 h |
| plan-S5 | COLLISION-GLTF-1, export half | B47 / B64 | MODEL-IBM-1's merge | once merged | new `collision/mesh.rs`; `obj_collision.rs` (accessor); new `ddon-cli/src/collision.rs`; `ddon-cli/src/lib.rs`; maybe a glTF builder moved out of `model/document.rs`; new tests; `conformance/collision.rs` | 2.5 h |
| plan-S6 | SCENE-EVIDENCE-1 (researcher, scripted IDA, read-only) | B81's evidence | — | **yes** (no worktree) | `research/scene-evidence-1/`, `research/scripts/scene-evidence-1/` | 1.5 h |
| B95 | LAYOUT-GROUP-1 | B95 | — | **yes** | as drafted by PREP4-READERS | 4 h |
| B99 | STAGE-STREAM-1 | B99 | — | **yes** | as drafted by PREP4-READERS | 6 h |
| B100 | SCENERY-READ-1 | B100 | — | **yes** | as drafted by PREP4-READERS | 5 h |
| plan-S7 | STAGE-RESOLVE-1 | B80 | B107 RESOLVE-1 (after B59 and B58), S1, S2 | no | new `ddon-client/src/deps/stage.rs`; `deps.rs` (`Edge` variants); new `ddon-cli/src/stage.rs`; `ddon-cli/src/lib.rs`; new tests; `conformance/stage_deps.rs` | 3 h |
| plan-S8 | STAGE-EXPORT-1 | B81 | S7, S5, S2, S6, MODEL-IBM-1 | no | new `ddon-cli/src/stage/{scene,layers,images}.rs`; `stage.rs`; new tests; `conformance/stage_export.rs` | 3.5 h |
| plan-S9 | STAGE-IMPORT-1 (NOT READY) | B82's tail | S8, S3 | no | new `ddon-cli/src/stage/import.rs` | 3 h |

**What starts now and what waits:**
- **Beside the running packages now:** S1, S2, S3, S6 (a researcher, outside the implementer cap), B95, B99 and B100. Their files are disjoint from MODEL-IBM-1 (`ddon-cli/src/model*`, the vertex format) and from PARTS-DISPLAY-1 (`montage/`, `parts_*`). They overlap each other only in registry lines and one-line additions to `conformance/stage.rs`.
- **Waiting:**
  - S4 and S5 wait for MODEL-IBM-1's merge, which is imminent: 23933dc is committed.
  - S7 waits for the core lane's chain: ARC-MANIFEST-1 → TEXTURE-RESOLVE-1 (B59) → RESOLVE-1 (B107).
  - S8 waits for S7, S5, S2 and S6.
  - S9 waits for S8 and S3.

**Critical path to `stage export`:** ARC-MANIFEST-1 → B59 → B107 → S7 → S8, about 16 h in sequence (estimate: the briefs' boxes). S1 and S2 must be merged before S7 starts, so they have at least 9 h of slack.

**Where S4 goes:** in the core lane, right after MODEL-IBM-1 and before TEXTURE-RESOLVE-1. TEXTURE-RESOLVE-1's index reads the same client folder, so the `nativePC`/`rom` rule belongs in `ddon-client-fs` first.

**Additions to the three PREP4-READERS drafts.** They are ready as written; each only needs its stage-200 check added to Done:
- **B95:** `st0200_{s,p,n}.gpl` read.
- **B99:** `st0200.lcd` read.
- **B100:** `st_all_sky_F.sky` and `ddstar.stc` read.

When each lands, S7 turns that class's node from NotApplied("no reader") into Resolved content. B95 also lets S7 name the layout groups; their conditions stay NotApplied.

## 3. The first to start

1. **plan-S1 STAGE-READERS-1:** `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/stage-readers-1 -b stage-readers-1 main`, with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/stage-readers-1`. It heads the scene's own chain, and is pure domain work.
2. **plan-S3 LAYOUT-CHECK-1:** `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/layout-check-1 -b layout-check-1 main`. It turns the user's silent bad edits into refusals, and depends on nothing.
3. **Beside them, outside the implementer cap:** plan-S6 SCENE-EVIDENCE-1, a read-only researcher on a private `.i64` copy.

S2 NAV-READ-1 is next when a slot frees. That will not happen soon: the queue already holds TEXTURE-IMPORT-1's handoff, VERIFY-UNREAD-1, FONT-READ-1, GUI-READ-1, ARC-MANIFEST-1 and MATERIAL-STATES-1, under a cap of 4 implementers.

## 4. Coupling across packages

| Pair | What overlaps | Resolution |
|---|---|---|
| S1 and PREP4-READERS' FRAMED-1 / TABLES-REST-1 | `xtask/src/tbl2/**` (FRAMED-1 skips `sti`; TABLES-REST-1 may take rOmParam) | S1 writes hand modules, never through the generator. If TABLES-REST-1 lands rOmParam first, S1 adds only its id type and accessor. |
| S1 and B38 MOD-BYTES-1 | the scheduler's data bytes | S1 adds read accessors only. B38 keeps S1's API. |
| S3 and S5 | `collision.rs` (`bounds.rs` beside `mesh.rs`) | one mod line each; trivial |
| S3 and B38 | stale collision boxes | S3 detects and refuses (`--allow-stale` names the finding class); B38 rebuilds later |
| S5 and MODEL-IBM-1 / P8 MATERIAL-TRANSLATE-1 | the glTF builder in `model/document.rs` | S5 moves a shared builder out, never copies it; it runs after MODEL-IBM-1, and P8 rebases on the move |
| S4 and TEXTURE-RESOLVE-1, RESOLVE-1 | `ddon-client-fs/src/lib.rs`, `ddon-cli/src/model.rs` | the core lane, in sequence, S4 first |
| S7 and NPC-EXPORT-1 (P9) | `deps.rs`'s `Edge` enum; both after RESOLVE-1 | additive variants; whichever lands second rebases. Both can run in parallel in different worktrees. |
| S7 and S8 | `ddon-cli/src/stage.rs` | sequence |
| S1, S2, S3, B95, B99 | one-liners in `conformance/stage.rs`, `lib.rs`, `catalog.rs` | resolved at merge |

## 5. Rules and checks carried into the drafts

**From the research (labelled in each draft):**
- A placed object reaches its model through rOmParam's `u64` resource id `0x58a15856<<32 | jamcrc(path)`: 83 of 83 ids match. A file-name rule fails on 3, for example `om502612` → `om522612.mod`.
- 5 units have no model, holding 161 records. They get no model edge, and are not counted as Missing.
- The 53 NPC records are NotApplied: an NPC export never merges into a scene.
- The 9 shadow units are dropped by MODEL-IBM-1's data rule, `draw_mode` without `MODE_DEFAULT`, never by name.

**Acceptance is in Rust on stage 200** (Blender only a preview), with the sample as the bar:
- 434 placements of 80 meshes;
- at most 342 images;
- smaller than 582 MB;
- placement error 0 on the 3 sampled records;
- median ground distance ≤ 0.1 m (the sample has 0.082 m), computed by a ray test against the collision triangles;
- no object outside the city's box: the 2 skinned objects that exploded in the sample must stay inside.

**Checks reported as warnings:**
- scheduler offsets, strings and DTI ids over the 2,476 `.sdl`;
- navigation indices and links;
- a placed object outside the collision box;
- a layout unit with no rOmParam record.

## 6. Decisions

**For the user:** none new. The scope (stage-own models, layouts and collision; NPCs as marks) is the user's own ruling and is in every draft.

**For the coordinator:**
- **C1:** split B79 into S1 and S2. Navigation is 438 files and 91.6 MB (measured: prep4-readers `census.md`) and will not fit the 3 h box beside the other three readers.
- **C2:** B82 becomes "a record past its slot's reservation", not "derive `need_nums`" (§1). This is also how S9 raises the count.
- **C3:** S6 runs before S8. Until it reports, these stay unproven, and S8 must not settle them by file name or size:
  - the rotation order (80 records have pitch or roll);
  - the data rule for backdrops and water (up to 10 km);
  - the light colour scale;
  - what the `_e` collision meshes are for.
- **C4:** S4 runs in the core lane before TEXTURE-RESOLVE-1.

## Files

Drafts, in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep4-scene/`:
- `brief-draft-stage-readers-1.md` (S1)
- `brief-draft-nav-read-1.md` (S2)
- `brief-draft-layout-check-1.md` (S3)
- `brief-draft-model-effect-path-1.md` (S4)
- `brief-draft-collision-gltf-1.md` (S5)
- `brief-draft-scene-evidence-1.md` (S6)
- `brief-draft-stage-resolve-1.md` (S7)
- `brief-draft-stage-export-1.md` (S8)
- `brief-draft-stage-import-1.md` (S9, not ready)

B95, B99 and B100 keep PREP4-READERS' drafts, with §2's stage-200 additions.

Count script: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/prep4-scene/counts.sh`

Each draft uses CRATES-1's paths, sends conformance to `cargo test --release --locked -p ddon-cli --test conformance` with `DDON_CLIENT_DIR`, and builds into `C:/ddon-dwarf-reconstructor-rust/target/explorer/<worktree>`.

One correction to my previous handback (PREP4-NPC-EXPORT): MODEL-IBM-1 has since committed (23933dc), and its diff now also includes `README.md`, `tests/model_skin.rs` and `conformance/model_gltf/scene.rs`. The order in that report is unchanged.
