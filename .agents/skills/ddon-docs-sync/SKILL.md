---
name: ddon-docs-sync
description: Keep ddon-client-explorer manual pages, Risk R4/R5 entries, draw.io/SVG diagrams, and ddon-data-s2 cross-links synchronized after code or CLI changes.
---

# Syncing Docs & Diagrams in `ddon-client-explorer`

Use after changing CLI flags, shader commands, export behavior, risks, or public crate features.

## Checklist
1. **Locate affected pages** with bounded `rg -l <flag-or-type> docs/`.
2. **Update prose** in `docs/manual/` and `docs/developers/architecture/risks.md` to describe current behavior only — zero task/spec IDs, dates outside status banners, or "was X, now Y" phrasing. Verify flags directly against `crates/ddon-cli/src/`.
3. **Update diagrams** in `docs/diagrams/*.drawio`, export and SHA-256-stamp matching SVGs with `cargo xtask site --export "C:/Program Files/draw.io/draw.io.exe" --data-docs D:\ddon-data-s2\docs` (or `bash tools/docs/check.sh --export`), and keep the prose line explaining scope and arrows accurate.
4. **Run automated checks:**
   ```powershell
   cargo xtask site --data-docs D:\ddon-data-s2\docs
   uv run --project tools/docs --locked --quiet zensical build --strict --clean -f zensical.toml
   ```
5. **Polish with `ddon-editor`** on edited pages if prose changed materially, then confirm `git status` has no `tools/docs/site/` output.
