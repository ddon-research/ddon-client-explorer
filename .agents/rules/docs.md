---
trigger: glob
description: "Documentation guidelines for docs/, README.md, and zensical.toml."
globs: "**/docs/**/*.md, **/README.md, **/zensical.toml"
---

# Documentation instructions

- Follow `AGENTS.md`'s `## Writing` rules and the site structure in `zensical.toml`: Diátaxis for user manual pages (`tutorial`, `how-to`, `explanation`, `reference`) and arc42 for `docs/developers/`.
- Document behavior as it exists in `crates/` and `xtask/` at the current commit; verify every CLI flag, pane name, file extension, and setting against source code before documenting it.
- Never include provenance trails, task/spec/package IDs (`B2755`, `037`), phase labels, historical rulings, dates outside status pages, or file-count tallies inside `docs/` (`cargo xtask site` enforces clean prose via `xtask/src/site/internals.rs`).
- Keep glossary hover forms valid and keep draw.io `.drawio` / rendered SVG assets paired cleanly.
- Cross-links into the client-data site (`https://ddon-research.github.io/ddon-data-s2/`) must point to existing pages when `D:\ddon-data-s2\docs` is checked.
- Never commit generated site output (`tools/docs/site/`) or `.venv/`.
- Verify documentation changes locally with:
  - `cargo xtask site --data-docs D:\ddon-data-s2\docs`
  - `uv run --project tools/docs --locked --quiet zensical build --strict --clean -f zensical.toml`
