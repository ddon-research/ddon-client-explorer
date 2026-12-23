---
name: ddon-docs-review
description: Audit and polish ddon-client-explorer documentation (docs/, README.md, zensical.toml) using xtask site, zensical build --strict --clean, and ddon-editor.
---

# Reviewing Documentation in `ddon-client-explorer`

Follow `.agents/rules/docs.md` and `AGENTS.md` (`## Writing`).

## Steps
1. **Verify automated checks first:**
   ```powershell
   cargo xtask site --data-docs D:\ddon-data-s2\docs
   uv run --project tools/docs --locked --quiet zensical build --strict --clean -f zensical.toml
   ```
   Confirm diagram freshness, data-docs link validity, and zero provenance findings (`xtask/src/site/internals.rs`).
2. **Slice by area** for large reviews:
   - User manual (`docs/manual/{tutorials,how-to,features,explanation,reference}/`)
   - Developer architecture (`docs/developers/`, `docs/diagrams/*.{drawio,svg}`)
   - Entry point (`README.md`, `zensical.toml`)
3. **Polish with `ddon-editor`:** invoke with `Role: "editor · <spec> DOCS-<id>: <area>"`. Have it tighten phrasing, cut provenance/history/spec IDs/dates outside status banners, check command flags against `crates/ddon-cli/`, and never alter facts.
4. **Re-verify** with `cargo xtask site --data-docs D:\ddon-data-s2\docs` and `zensical build --strict --clean`, and confirm `tools/docs/site/` is not staged before committing (`git commit -S`).
