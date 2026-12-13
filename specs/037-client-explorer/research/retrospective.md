# Spec 037 Retrospective — Client Explorer

**Spec**: `037-client-explorer`  
**Window**: 2026-11-30 to 2026-12-13  
**Final Commit on `main` before `041`**: `f653eec`  
**Related Spec Retired Alongside**: `038-docs-overhaul` (`13f0a1f`, all 33 checklist tasks complete)

---

## 1. Delivery Summary

Spec `037-client-explorer` took `ddon-client-explorer` from bootstrap (`206478e`) to a full-featured Season 2 client reader, writer, mod builder, 3D/2D/audio desktop explorer, and published documentation site:

1. **Phase 1 — Domain & Format Coverage (`297 / 297` classes, `356,445 / 356,445` verify):**
   - Decoded and round-trip verified `.arc`/`ARCC`/`ARCS` containers (with pure-Rust bit-exact `ddon-deflate`), `rTbl2`, `XFS`, `rTexture`, `rModel`, `rMaterial`, `rMotionList`, `rCameraList`, `rCollision`, `rObjCollision`, `rNavigationMesh`, `rLayout`, `rZone`, `rScheduler`, `rAIFSM`, `rScenario`, `rEffect*`, `rGUIMessage`, `rMsgSet`, `rQuestTextData`, `rGUI`, `rGUIFont`/`rBrowserFont`, `rShader2`, `rShaderPackage`, `rSound*`, and PC `savedata.dat` / `editdata<n>.dat`.
   - Enforced clean hexagonal crate boundaries (`xtask/tests/it/architecture.rs`, `crates.tsv`, `externals.tsv`, `deny.toml`, pure-crate `clippy.toml`), `cargo-hakari` workspace-hack unification, and `release-check` publishing readiness.
2. **Phase 2–4 — CLI/GUI Modality Parity & QA Hardening:**
   - Built `ddon-gui` (`eframe`/`egui` + `ddon-render` `wgpu`) covering 2D textures/fonts/maps/screens, 3D instanced scenes/models/NPCs/enemies/animations/effects/events/collisions/navmeshes, audio playback (`lewton` + ITU-R BS.775 stereo downmix), interactive material/placement/widget editors, virtualised spreadsheets (`Table`), inline validation (`Text`), and an in-memory staged `EditSession` (`Changes`, `mod build`/`check`, guarded archive replacement).
   - Resolved all 21 Milestone QA findings and 7 Phase 4 QA findings (`index_base` mesh stretching, 6-channel `.sngw` decoding, multi-skin NPC armor/weapon posing, OBB floor/spot marker alignment, cached effect simulation at 60 FPS, contextual 3D toolbar hiding, and inline item details deduplication).
   - Landed inline JSON/YAML enrichment (`Placement::Inline`, `--place`), `rLinkageEnemy`, and `savedata` export/import.
3. **Documentation Overhaul (`038-docs-overhaul`, `13f0a1f`):**
   - Ported `ddon-data-s2` Zensical wide layout, zoom/pan lightboxes, sortable tables, and Mermaid palette theming; authored 16 dedicated modality feature pages with matching `## GUI mode` / `## CLI mode` sections, headless `wgpu` feature screenshots, technical editor passes, and `ddon-data-s2` cross-link + v2 dump sample verification (`53/53` strict pages deployed to GitHub Pages).

---

## 2. Efficiency & Harness Retrospective

### Measured Antigravity Telemetry (Local Repo Only, `037` + `038`)

| Scope | Sessions | Turns | Theoretical List USD |
| --- | ---: | ---: | ---: |
| `037-client-explorer` | 106 | 15,747 (excl. unpriced turns) | \$609.44 |
| `038-docs-overhaul` | 10 | 302 | \$10.73 |
| **Total (`037` + `038`)** | **116** | **16,049** | **\$620.17** |

By model & host across priced turns: `gemini-4-hydrogen-high` (`local` \$349.45 / 6,538 turns, `nanopi` \$76.39 / 1,718 turns, `MorphoServer` \$36.05 / 848 turns) and `gemini-4-neon-high` (`local` \$84.73 / 696 turns, `MorphoServer` \$70.47 / 960 turns, `nanopi` \$3.09 / 75 turns); 5,214 early local unattributed-model turns had no model rate recorded.

### Key Operational & Harness Findings

1. **Unbounded Tool Output & Context Bloat:**
   - Uncapped `rg`, `fd`, and verbose `cargo test` commands flooded early context windows until `.agents/scripts/agy_hook_bridge.py` (`pre-tool` + `post-tool`) enforced `-m`/`--max-results`/`-q` caps, read-offset hints, and `ddon-client-explorer`-only path scoping.
2. **Worktree Hygiene, Disk Space, & Windows `MAX_PATH`:**
   - Stale git worktrees and orphaned `target/` build caches once exhausted `C:` free space and caused Windows `MAX_PATH` (>260 char) failures on `link.exe` (`LNK1104`) and `zensical`'s `mypyc` imports.
   - **Rulings applied:** `cargo xtask clean-stale` prunes stale incremental/fingerprint directories; `cargo-hakari` avoids redundant cross-crate rebuilds; worktree `xtask` runs pass `--target-dir C:/Users/morph/.cargo/xtask-<tag>` (cleaned on landing); Zensical builds run from the shorter `D:\ddon-client-explorer` checkout path; completed worktrees are removed immediately after merge.
3. **Repository Isolation & Board Scoping:**
   - `.agents`, `.specify`, `specs/`, and `AGENTS.md` were consolidated inside `D:\ddon-client-explorer` with hard blocks against reading/modifying `C:\ddon-dwarf-reconstructor-rust`.
   - `ddon-board` (`server/index.mjs`) and `.agents/scripts/agy_telemetry.py` were updated at `037` close to remove remaining fallback references to external repositories and external spec patterns (`035`, `036`, `039`) and disable automatic SSH remote sync unless explicitly requested.
4. **Sequential Concurrency Discipline:**
   - Multi-machine fan-out during Phase 1–4 accelerated throughput, while single-agent sequential execution on the local machine cleanly avoided git/build contention once Claude resumed parallel work on the other machines.

---

## 3. Python-to-Rust Tooling Audit

Per the `ddon-coordinate` end-of-spec rule (`AGENTS.md` & `ddon-coordinate/SKILL.md`):

- **Product & Build Tooling (All Rust):** Formatters, linters (`clippy`, `ast-grep`, 800-line check), architecture enforcement (`xtask/tests/it/architecture.rs`), `tbl2` / `dti` / `dti-names` / `enums` / `schemas` generators, `release-check`, `conformance`, `clean-stale`, and `site` (draw.io, internals, glossary abbreviations, external `ddon-data-s2` link verification) are all implemented in Rust under `xtask/`.
- **Agent Harness & Telemetry (Kept Python, Compliant):** Only `.agents/scripts/agy_hook_bridge.py` and `.agents/scripts/agy_telemetry.py` remain Python under `.agents/scripts/`, matching `AGENTS.md` ("Python is limited to local agent hooks and telemetry under `.agents/`") — no build helpers, generators, or verification gates rely on Python. `tools/docs/` uses upstream `zensical` via `uv` solely to compile the static MkDocs/Zensical HTML site.
- **Residual Spec Scripts:** `fd -e py -e sh -e ps1 -e rs . specs/037-client-explorer` confirmed `0` leftover scripts in `specs/037-client-explorer/`.

---

## 4. Final Open-Item Disposition

| Item | Decision | Destination / Status |
| --- | --- | --- |
| `SH1`, `SH2`, `SH3`, `SH4`, `SH5` | **Carried forward** | Moved to active Spec `041-shader-enrichment-docs` (`specs/041-shader-enrichment-docs/tasks.md`) |
| `B2919` | **Carried forward** | Moved to active Spec `041-shader-enrichment-docs` (`specs/041-shader-enrichment-docs/tasks.md`) |
| `B2161` | **Deferred (user-gated)** | `.github/workflows/publish.yml` landed (`bb4aafc`); awaits user `CARGO_REGISTRY_TOKEN` secret & first crates.io publish confirmation |
| `B85` | **Deferred (external repo)** | Explorer export docs landed (`be67191`, `de843bd`); remaining game-logic internals belong to `D:/ddon-data-s2/docs` |
| `B22` | **Deferred (external sample)** | PS4 `rZone` file unavailable for comparison (`Ps4Route::Refused` kept by design) |
| `B2010` | **Deferred (external input)** | `quest events <id>` requires captured S2C `CDataQuestProcessState` packets |
| `B2700` | **Deferred (no 2.3 input)** | Unencountered E2D record types refused safely on read until a client file uses them |
