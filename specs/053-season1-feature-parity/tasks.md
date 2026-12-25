---

description: "Task list for Spec 053 — Season 1 Feature Parity (Stage 3D, Equipment/NPC, Effects, Map/GUI & xtask)"
---

# Tasks: Season 1 Feature Parity (Stage 3D, Equipment/NPC, Effects, Map/GUI & xtask)

**Input**: Design documents from `/specs/053-season1-feature-parity/`

**Prerequisites**: `plan.md`, `spec.md`

## Phase 1: Setup

- [x] T001 Activate Spec `053` in `.specify/active-specs.json` (when ready to execute), confirm `D:\DDON_01010004\nativePC` and `D:\ddon-data-s1` are readable, and record baseline line counts for `crates/ddon-gui/src/objects/files.rs` and `crates/ddon-gui/src/state.rs`.

---

## Phase 2: User Story 1 — Stage 3D Export, Stage Tree/Events/Deps & Map Overlays (Wave 1)

- [x] T002 [US1] Support `OmParamTable::V54` in `crates/ddon-client/src/index/stage.rs`, `StageLayout::V82` in `crates/ddon-export/src/stage.rs` (3D glTF export), and `StageLayout::V82` in `crates/ddon-gui/src/stage_scene/edit.rs` (in-place placement editing preserving version 82), with synthetic unit tests.
- [x] T003 [US1] Support `StageInfo::V74` in `crates/ddon-client/src/stage_events.rs`, `crates/ddon-client/src/index/stage_tree.rs`, `crates/ddon-client/src/deps/stage.rs`, `crates/ddon-cli/src/map.rs`, and `crates/ddon-gui/src/objects.rs`, plus `FieldMapData::V9` in `crates/ddon-cli/src/map.rs`, `crates/ddon-gui/src/field_map/plan.rs`, and `crates/ddon-gui/src/objects_panel/data_areas.rs`.
- [x] T004 [US1] Verify synthetic tests plus live Season 1 `stage export`, `stage events`, `stage deps`, and `map export` against `D:\DDON_01010004\nativePC` (no extracted files committed) and run `WAVE1-REV-053`.

---

## Phase 3: User Story 2 — `ItemList::V47` Equipment/Model Fields & NPC/Item 3D Parity (Wave 2)

- [x] T005 [US2] Run read-only IDA audit (`ddon-researcher-ida` on private copy of `PC_01010004` / `D:\ddon-data-s1`) into `specs/053-season1-feature-parity/research/s1-item-warp-audit.md` proving exact `ItemParamV47` equipment/model/color field semantics and `rWarpLocation` v304 `field_04`/`field_08` semantics; delete private IDA copy afterward.
- [x] T006 [US2] Expose strictly additive Season 1 equipment/item accessors on `ItemList` (citing `PC_01010004` functions/offsets), and update `CWarpLocationS1` / `server_catalog` only if T005 proves a valid key field exists in v304 (otherwise document refusal).
- [x] T007 [US2] Split `crates/ddon-gui/src/objects/files.rs` conceptually below 800 lines, wire `ItemList::V47` into `crates/ddon-export/src/npc/look.rs`, `crates/ddon-gui/src/objects.rs`, `objects/domains.rs`, `objects/domains/equipment.rs`, `objects/files.rs` (split module), `objects/item_npc_3d.rs`, and `objects_panel/item.rs`, add synthetic unit tests, and run `WAVE2-REV-053`.

---

## Phase 4: User Story 3 — Effects, Enemies, Areas & GUI Build Sync (Wave 3)

- [x] T008 [US3] Support `EffectProvider::V16` alongside `V20` in `crates/ddon-client/src/deps/effect.rs`, `crates/ddon-gui/src/handlers/effects.rs`, and `crates/ddon-gui/src/handlers/effects_3d/asset.rs`, with synthetic unit tests.
- [x] T009 [US3] Support `CharParamEnemy::V3` in `ddon-gui` (`objects/files.rs` split module), `AreaInfo::V2S1` in `crates/ddon-gui/src/objects/domains/areas.rs`, and Season 1 `rEventParam` in `crates/ddon-client/src/stage_events.rs` (discovered during Wave 1 live `stage events 202`), with synthetic unit tests.
- [x] T010 [US3] Update `State::sync_build_from_name` in `crates/ddon-gui/src/state.rs` (extract helper if needed to stay under 800 lines) to invalidate/reload `self.game.catalogue` cleanly on committed build change (not per keystroke), add unit test, and run `WAVE3-REV-053`.

---

## Phase 5: User Story 4 — Enrichment Parity, `xtask conformance` Ergonomics & Gated Conformance (Wave 4)

- [x] T011 [US4] Add `CPawnAIActionS1` and audit all remaining Season 1 `rTbl2` record structs for enrichment rule parity in `crates/ddon-client/src/enrich/class_rules.rs` with synthetic unit tests.
- [x] T012 [US4] Update `xtask/src/main.rs` (`conformance`) so `client_01010004`/`season1` run with only `DDON_CLIENT_S1_DIR` set and `client_02030010` runs with only `DDON_CLIENT_02030010_DIR` set, expand `crates/ddon-cli/tests/conformance/client_01010004.rs` with fast named rows (`stage export`, `stage events`, `.sti`/`.epv` deps, NPC/item lookups, zero `walked()`), verify unset/set behavior, and run `WAVE4-REV-053`.

---

## Phase 6: User Story 5 — Documentation Sync, Full Gates & 5-Pillar Retrospective (Wave 5)

- [ ] T013 [US5] Sync affected `docs/` pages for newly supported Season 1 features, polish via `ddon-editor` (`ddon-docs-sync`), and verify `cargo xtask site --data-docs D:\ddon-data-s2\docs` and `uv run --project tools/docs --locked --quiet zensical build --strict --clean -f zensical.toml`.
- [ ] T014 [US5] Refresh `cargo xtask schemas` / `xtask/public-api/` if changed (strictly additive `0.2.0`), run full gates (`cargo xtask check`, `cargo xtask doc`, conformance suites), clean temporary/IDA outputs, write `specs/053-season1-feature-parity/research/retrospective.md` revalidating **docs, tests, performance, tools (`xtask`), and harness/hooks (`.agents/`)**, close `spec.md`, clear `.specify/active-specs.json` to `[]`, and sign-commit (`RETRO-053`).
- [ ] T015 [US5] Run CPU (`cargo xtask profile cpu`) and heap (`cargo xtask profile heap`) profiling passes on representative Season 1/2 workloads after Wave 4, compare against prior baselines, record measurements in `specs/053-season1-feature-parity/research/retrospective.md`, and clean `target/profile/` before closing Spec 053.

---

## Backlog

- [x] B3023 [high] S1-STAGE-3D-053 (`specs/053-season1-feature-parity/tasks.md#phase-2`, T002): `OmParamTable::V54` object table resolution and `StageLayout::V82` 3D export + GUI edit.
- [x] B3024 [high] S1-STAGE-MAP-053 (`specs/053-season1-feature-parity/tasks.md#phase-2`, T003): `StageInfo::V74` and `FieldMapData::V9` across stage events/tree/deps, map CLI, and GUI overlays.
- [x] B3025 [high] S1-STAGE-VERIFY-053 (`specs/053-season1-feature-parity/tasks.md#phase-2`, T004): live Season 1 stage/map verification and `WAVE1-REV-053`.
- [x] B3026 [high] S1-ITEM-WARP-IDA-053 (`specs/053-season1-feature-parity/tasks.md#phase-3`, T005): read-only IDA audit of `ItemParamV47` equipment fields and `rWarpLocation` v304 `field_04`/`field_08`.
- [x] B3027 [high] S1-ITEM-ACCESSORS-053 (`specs/053-season1-feature-parity/tasks.md#phase-3`, T006): additive `ItemList::V47` equipment accessors and evidence-backed `CWarpLocationS1` decision.
- [x] B3028 [high] S1-NPC-GUI-ITEM-053 (`specs/053-season1-feature-parity/tasks.md#phase-3`, T007): split `ddon-gui/src/objects/files.rs`, wire `ItemList::V47` into NPC look assembly and GUI item/equipment panels.
- [x] B3029 [medium] S1-EFFECT-053 (`specs/053-season1-feature-parity/tasks.md#phase-4`, T008): `EffectProvider::V16` deps, GUI inspector, and 3D effect preview.
- [x] B3030 [medium] S1-ENEMY-AREA-053 (`specs/053-season1-feature-parity/tasks.md#phase-4`, T009): `CharParamEnemy::V3` and `AreaInfo::V2S1` GUI detail panels.
- [x] B3031 [medium] S1-GUI-BUILD-SYNC-053 (`specs/053-season1-feature-parity/tasks.md#phase-4`, T010): committed build-change catalogue invalidation/reload in `ddon-gui`.
- [x] B3032 [medium] S1-ENRICH-053 (`specs/053-season1-feature-parity/tasks.md#phase-5`, T011): `CPawnAIActionS1` and Season 1 `rTbl2` enrichment rule audit.
- [x] B3033 [medium] S1-XTASK-CONF-053 (`specs/053-season1-feature-parity/tasks.md#phase-5`, T012): standalone `DDON_CLIENT_S1_DIR`/`DDON_CLIENT_02030010_DIR` conformance runs in `xtask` and expanded `client_01010004.rs`.
- [ ] B3034 [medium] DOCS-053 (`specs/053-season1-feature-parity/tasks.md#phase-6`, T013): sync docs and polish via `ddon-editor`.
- [ ] B3035 [medium] GATES-053 (`specs/053-season1-feature-parity/tasks.md#phase-6`, T014): full spec-end gates, additive `0.2.0` API check, and temp/IDA cleanup.
- [ ] B3036 [medium] RETRO-053 (`specs/053-season1-feature-parity/tasks.md#phase-6`, T014): write `research/retrospective.md` covering all 5 pillars before closing Spec 053.
- [ ] B3037 [medium] PROFILE-053 (`specs/053-season1-feature-parity/tasks.md#phase-6`, T015): post-spec CPU and heap profiling runs (`cargo xtask profile cpu|heap`) recorded in `retrospective.md` and cleaned from `target/profile/`.
