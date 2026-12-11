# Tasks: Documentation Overhaul & Zensical Styling Upgrade

**Input**: Design documents from `specs/038-docs-overhaul/`
**Prerequisites**: `plan.md`, `spec.md`

## Phase 1: Setup & Spec Tracking

- [x] T001 Create `specs/038-docs-overhaul/spec.md`, `plan.md`, `tasks.md` and update `.specify/active-specs.json` & `.specify/feature.json`

## Phase 2: Wave 1 — Zensical Styling, Wide Layout & Interactive Assets

- [x] T002 Port `docs/stylesheets/width.css` and `docs/stylesheets/zoom.css` from `D:\ddon-data-s2`
- [x] T003 [P] Port `docs/javascripts/mermaid-palette.js`, `zoom.js`, and `tablesort.js` from `D:\ddon-data-s2`
- [x] T004 Update `zensical.toml` with `extra_css`, `extra_javascript`, privacy/glightbox/meta-descriptions/git-revision-date plugins, and `mermaid` + `tasklist` markdown extensions
- [x] T005 Update `.github/workflows/docs.yml` checkout step with `fetch-depth: 0` and verify Wave 1 with `cargo xtask site --data-docs D:\ddon-data-s2\docs` and `zensical build --strict --clean`

## Phase 3: Wave 2 — Dedicated Feature Pages (Parallel)

- [x] T006 [P] [US2] Author `docs/manual/features/archives-and-containers.md` (`feat/docs-core`)
- [x] T007 [P] [US2] Author `docs/manual/features/documents-tables-and-text.md` (`feat/docs-core`)
- [x] T008 [P] [US2] Author `docs/manual/features/shaders.md` (`feat/docs-core`)
- [x] T009 [P] [US2] Author `docs/manual/features/modding-and-editing.md` (`feat/docs-core`)
- [x] T010 [P] [US2] Author `docs/manual/features/models-and-materials.md` (`feat/docs-3d-assets`)
- [x] T011 [P] [US2] Author `docs/manual/features/textures-and-icons.md` (`feat/docs-3d-assets`)
- [x] T012 [P] [US2] Author `docs/manual/features/fonts.md` (`feat/docs-3d-assets`)
- [x] T013 [P] [US2] Author `docs/manual/features/motions-and-cameras.md` (`feat/docs-3d-assets`)
- [x] T014 [P] [US2] Author `docs/manual/features/collisions-and-navmeshes.md` (`feat/docs-world-objects`)
- [x] T015 [P] [US2] Author `docs/manual/features/stages-and-layouts.md` (`feat/docs-world-objects`)
- [x] T016 [P] [US2] Author `docs/manual/features/maps-and-markers.md` (`feat/docs-world-objects`)
- [x] T017 [P] [US2] Author `docs/manual/features/npcs-enemies-and-items.md` (`feat/docs-world-objects`)
- [x] T018 [P] [US2] Author `docs/manual/features/sound-and-music.md` (`feat/docs-media-interactive`)
- [x] T019 [P] [US2] Author `docs/manual/features/gui-screens.md` (`feat/docs-media-interactive`)
- [x] T020 [P] [US2] Author `docs/manual/features/visual-effects.md` (`feat/docs-media-interactive`)
- [x] T021 [P] [US2] Author `docs/manual/features/events-cutscenes-and-dialogue.md` (`feat/docs-media-interactive`)

## Phase 4: Wave 3 — Index, Navigation, Writing Guide & Glossary

- [x] T022 Merge Wave 2 branches, author `docs/manual/features/index.md`, update `zensical.toml` `nav`, `docs/index.md`, `docs/manual/index.md`, `docs/about/writing.md`, `docs/reference/glossary.md`, regenerate `docs/includes/abbreviations.md`, and run strict Zensical check

## Phase 5: Wave 4 — Technical Editor Review & Final Verification

- [x] T023 [P] [US3] Run `ddon-editor` technical edit on `features/{index,archives-and-containers,documents-tables-and-text,models-and-materials,textures-and-icons,fonts,motions-and-cameras,collisions-and-navmeshes,stages-and-layouts}.md` (`edit/docs-part-1`)
- [x] T024 [P] [US3] Run `ddon-editor` technical edit on `features/{maps-and-markers,npcs-enemies-and-items,sound-and-music,gui-screens,visual-effects,events-cutscenes-and-dialogue,shaders,modding-and-editing}.md` + `docs/{index,manual/index,about/writing,reference/glossary}.md` (`edit/docs-part-2`)
- [x] T025 Merge editor branches, verify `cargo xtask site --data-docs D:\ddon-data-s2\docs`, `zensical build --strict --clean`, `cargo xtask lint`, built HTML assets, push signed `main`, and verify GitHub Actions `docs` deploy

## Phase 6: Feature Screenshots & Uniform GUI / CLI Mode Outlines

- [x] T026 Extend `specs/038-docs-overhaul/{spec.md,plan.md,tasks.md}` for Phase 6
- [x] T027 Implement headless `wgpu` + `egui` offscreen screenshot capture harness in `crates/ddon-gui/tests/window/doc_shots.rs` (wired into `main.rs`)
- [x] T028 Capture and visually inspect all 16 real client screenshots under `docs/images/features/<slug>.png` and verify `cargo xtask lint`
- [x] T029 [P] [US2] Add screenshots and explicit **GUI mode** / **CLI mode** outlines to `docs/manual/features/{archives-and-containers,documents-tables-and-text,shaders,modding-and-editing}.md` (`feat/docs-modes-core`)
- [x] T030 [P] [US2] Add screenshots and explicit **GUI mode** / **CLI mode** outlines to `docs/manual/features/{models-and-materials,textures-and-icons,fonts,motions-and-cameras}.md` (`feat/docs-modes-3d`)
- [x] T031 [P] [US2] Add screenshots and explicit **GUI mode** / **CLI mode** outlines to `docs/manual/features/{collisions-and-navmeshes,stages-and-layouts,maps-and-markers,npcs-enemies-and-items}.md` (`feat/docs-modes-world`)
- [x] T032 [P] [US2] Add screenshots and explicit **GUI mode** / **CLI mode** outlines to `docs/manual/features/{sound-and-music,gui-screens,visual-effects,events-cutscenes-and-dialogue}.md` (`feat/docs-modes-media`)
- [x] T033 Merge all 4 branches, update `docs/manual/features/index.md` & `docs/about/writing.md`, run `cargo xtask site`, `zensical build --strict --clean`, and `cargo xtask check`, commit signed `main`, push, and verify GitHub Actions `docs` + `CI` deploy
