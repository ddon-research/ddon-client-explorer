# DOCS-PAGES-1: the explorer's docs published to GitHub Pages

Sent to the MorphoServer session by message on 2026-12-07 (the user's GUI requests). Backlog B2672.

B2672 DOCS-PAGES-1 (the user, 2026-12-07: the explorer's docs are not published to GitHub Pages): .github/workflows/docs.yml on ubuntu-latest, triggered by docs/zensical/tools-docs changes on main and workflow_dispatch: uv, zensical build --strict, upload-pages-artifact, deploy-pages; pages and id-token write; concurrency pages with cancel-in-progress; timeout 15 min; no Rust. Moves no count. Done: first run green, https://ddon-research.github.io/ddon-client-explorer/ returns 200, README links it.

