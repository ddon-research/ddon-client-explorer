# Feature Specification: Documentation Overhaul & Zensical Styling Upgrade

**Feature Branch**: `main`

**Created**: 2026-12-11

**Status**: Closed 2026-12-13 (completed at `13f0a1f`, all `T001`–`T033` `[x]`, `cargo xtask site` + `zensical build --strict --clean` + `cargo xtask check` + GitHub Pages deploy green)

**Input**: Enhance `ddon-client-explorer` documentation with dedicated feature-by-feature pages covering parsing, reading, writing, exporting, importing, visualising, playback, and editing, alongside `ddon-data-s2` Zensical wide layout, zoom/lightbox, sortable tables, and Mermaid theming enhancements.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Wide Layout, Interactive Diagrams, and Sortable Tables (Priority: P1)

Modders and developers reading the site on desktop viewports get a fluid grid width matching `ddon-data-s2`, readable prose columns, click-to-zoom pan/zoom lightboxes for both SVGs and Mermaid diagrams, theme-aware Mermaid palette colours, sortable lookup tables, and privacy/revision-date plugin integration.

**Why this priority**: All new feature pages rely on wide tables, Mermaid pipeline diagrams, and lightbox zoom to remain readable.

**Independent Test**: Run `cargo xtask site --data-docs D:\ddon-data-s2\docs` and `uv run --project tools/docs --locked --quiet zensical build --strict --clean -f zensical.toml`, and inspect generated HTML for `width.css`, `zoom.css`, `zoom.js`, `tablesort.js`, `mermaid-palette.js`, and theme features.

**Acceptance Scenarios**:

1. **Given** the updated stylesheets, JavaScript files, and `zensical.toml`, **When** `zensical build --strict --clean` runs, **Then** the build succeeds with exit code 0 and preserves theme features, privacy caching, glightbox, meta-descriptions, and git revision dates.
2. **Given** a page with a Mermaid fence or draw.io SVG and data tables, **When** rendered in the browser, **Then** tables sort on header click, prose lines cap at 45rem while tables expand to 96vw, and clicking a diagram opens a pan/zoom lightbox.

---

### User Story 2 - Dedicated Per-Feature Documentation Pages (Priority: P1)

Every major client modality and explorer capability—covering archives, structured documents/tables/text, models/materials, textures/icons, fonts, motions/cameras, collisions/navmeshes, stages/layouts/lighting, 2D maps/markers, NPCs/enemies/items/equipment, sound/music playback, GUI screens, visual effects, events/cutscenes/dialogue graphs, shaders, and modding/edit safety—has its own dedicated feature page under `docs/manual/features/` plus a sortable master index.

**Why this priority**: Users need end-to-end documentation per capability explaining how reading, writing, export, import, visualisation, playback, and editing work across both CLI and GUI, without repeating format layouts owned by `ddon-data-s2`.

**Independent Test**: Every feature page passes `cargo xtask site --data-docs D:\ddon-data-s2\docs`, `zensical build --strict --clean`, and technical editor review against `docs/about/writing.md` and `.agents/rules/docs.md`.

**Acceptance Scenarios**:

1. **Given** any of the 16 feature domains, **When** a user navigates to **User manual -> Features**, **Then** each domain has its own page linking `ddon-data-s2` resource class references, CLI flags verified against `crates/`, and GUI pane controls verified against `crates/ddon-gui`.

---

### User Story 3 - Navigation, Glossary, Writing Guide & Technical Edit Parity (Priority: P2)

Site entry points (`docs/index.md`, `docs/manual/index.md`), navigation (`zensical.toml`), style contract (`docs/about/writing.md`), and hover glossary (`docs/reference/glossary.md`, `docs/includes/abbreviations.md`) reflect the expanded Features section and pass automated checks and technical editing.

**Why this priority**: Keeps site discovery cohesive and ensures zero broken anchors, stale abbreviations, or writing-contract violations.

**Independent Test**: `cargo xtask site --write --data-docs D:\ddon-data-s2\docs`, `cargo xtask lint`, and GitHub Actions `docs` deploy succeed cleanly on `main`.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: `docs/stylesheets/width.css`, `docs/stylesheets/zoom.css`, and `docs/javascripts/{zoom,tablesort,mermaid-palette}.js` MUST match `ddon-data-s2` behavior and clean prose/comment rules.
- **FR-002**: `zensical.toml` MUST configure `extra_css`, `extra_javascript`, `[project.plugins.{privacy,meta-descriptions,glightbox,git-revision-date-localized}]`, `pymdownx.superfences.custom_fences` for `mermaid`, `pymdownx.tasklist`, and the `manual/features/` navigation entries.
- **FR-003**: `.github/workflows/docs.yml` MUST fetch full git history (`fetch-depth: 0`) so `git-revision-date-localized` populates commit revision dates.
- **FR-004**: `docs/manual/features/` MUST contain `index.md` plus 16 dedicated feature pages documenting exact implemented CLI and GUI behavior verified against `crates/`.
- **FR-005**: All new and updated pages MUST adhere to British spelling, present-tense as-is descriptions, `xtask/src/site/internals.rs` prose checks, valid `ddon-data-s2` cross-links, and technical editing via `ddon-editor`.
- **FR-006**: Each of the 16 feature pages under `docs/manual/features/` MUST include a visually verified real window screenshot captured headlessly into `docs/images/features/<slug>.png` and explicit, consistently structured **GUI mode** and **CLI mode** sections.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: `cargo xtask site --data-docs D:\ddon-data-s2\docs` exits 0 with zero findings across draw.io diagrams, internals checks, glossary abbreviations, and external `ddon-data-s2` cross-links.
- **SC-002**: `uv run --project tools/docs --locked --quiet zensical build --strict --clean -f zensical.toml` exits 0 and emits built HTML containing `width.css`, `zoom.css`, `zoom.js`, `tablesort.js`, `mermaid-palette.js`, theme features, all 17 `manual/features/` pages, and all 16 `images/features/*.png` screenshots wrapped with `glightbox`.
- **SC-003**: `cargo xtask check` passes cleanly (`schemas --check`, `lint`, `deny`, `coverage`), all 16 feature screenshots pass visual QA, and `.github/workflows/docs.yml` builds and deploys cleanly to GitHub Pages on `origin/main`.
