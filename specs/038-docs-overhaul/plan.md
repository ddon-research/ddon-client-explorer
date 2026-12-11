# Implementation Plan: Documentation Overhaul & Zensical Styling Upgrade

**Branch**: `main` | **Date**: 2026-12-11 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/038-docs-overhaul/spec.md`

## Summary

Port Zensical wide-layout stylesheets, lightbox/panzoom scripts, sortable tables, Mermaid palette theming, and Zensical plugins from `ddon-data-s2`, author 16 dedicated per-feature documentation pages plus a master index under `docs/manual/features/`, wire site navigation and glossary abbreviations, run a parallel `ddon-editor` technical editing pass, and verify strict build and GitHub Pages deployment.

## Technical Context

**Site Builder**: Zensical >= 0.0.71 via `uv run --project tools/docs --locked --quiet zensical build --strict --clean -f zensical.toml`
**Site Validator**: `cargo xtask site --data-docs D:\ddon-data-s2\docs` (checks draw.io SVGs, internals rules, glossary abbreviations, and external `ddon-data-s2` links)
**Workspace Lint**: `cargo xtask lint`
**Target Platform**: Static HTML site deployed to GitHub Pages via `.github/workflows/docs.yml`

## Constitution Check

- No Rust crate behavior changes unless required; docs reflect verified current `crates/` implementation.
- Zero `ddon-dwarf-reconstructor-rust` access; `D:\ddon-data-s2` inspected read-only.
- Signed commits (`git commit -S`), zero `Co-Authored-By:` trailers, clean git worktrees after merges.

## Project Structure

```text
specs/038-docs-overhaul/
├── spec.md
├── plan.md
└── tasks.md

docs/
├── stylesheets/{ddon-palette.css,width.css,zoom.css}
├── javascripts/{mermaid-palette.js,tablesort.js,zoom.js}
├── manual/features/{index.md, 16 feature pages}
├── index.md
├── manual/index.md
├── about/writing.md
├── reference/glossary.md
└── includes/abbreviations.md
```

## Waves

1. **Wave 1 — Zensical Styling & Plugins:** Port CSS/JS assets, update `zensical.toml` and `.github/workflows/docs.yml`, run strict build smoke test.
2. **Wave 2 — 16 Feature Pages (4 Parallel Subagents):**
   - Branch `feat/docs-core`: archives, structured documents/tables/text, shaders, modding & edit safety.
   - Branch `feat/docs-3d-assets`: models & materials, textures & icons, fonts, motions & cameras.
   - Branch `feat/docs-world-objects`: collisions & navmeshes, stages & layouts, 2D maps & markers, NPCs/enemies/items/equipment.
   - Branch `feat/docs-media-interactive`: sound & music playback, GUI screens, visual effects, events/cutscenes/dialogue graphs.
3. **Wave 3 — Integration:** Merge Wave 2 branches, author `docs/manual/features/index.md`, update `zensical.toml` nav, `docs/index.md`, `docs/manual/index.md`, `docs/about/writing.md`, `docs/reference/glossary.md`, and regenerate `docs/includes/abbreviations.md`.
4. **Wave 4 — Technical Edit & Verify:** Run 2 parallel `ddon-editor` subagents (`edit/docs-part-1`, `edit/docs-part-2`), merge, run `cargo xtask site --data-docs D:\ddon-data-s2\docs`, `zensical build --strict --clean`, `cargo xtask lint`, push signed `main`, and confirm GitHub Actions `docs` deploy succeeds.
5. **Phase 6 — Feature Screenshots & Uniform GUI / CLI Mode Outlines:** Implement headless `wgpu` + `egui` capture harness in `crates/ddon-gui/tests/window/doc_shots.rs`, capture and visually verify 16 window screenshots under `docs/images/features/*.png`, restructure all 16 feature pages with clickable screenshots and explicit **GUI mode** and **CLI mode** outlines across 4 parallel workers, update `docs/manual/features/index.md` and `docs/about/writing.md`, and verify `cargo xtask site`, `zensical build --strict --clean`, `cargo xtask check`, and GitHub Actions `docs` + `CI` deploy.
