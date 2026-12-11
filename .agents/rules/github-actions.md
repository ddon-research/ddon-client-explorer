---
trigger: glob
description: "Rules for GitHub Actions workflows and Dependabot configuration."
globs: "**/.github/workflows/**, **/.github/dependabot.yml"
---

# GitHub Actions instructions

- **`ci.yml`:** runs on Windows (`x86_64-pc-windows-msvc`) with `cargo xtask check --no-gpu` (`schemas`, `lint`, `deny`, `xtask-tests`, and `coverage` skipping GPU drawing tests by name).
- **`docs.yml`:** runs on `ubuntu-latest` when `docs/**`, `zensical.toml`, `tools/docs/**`, or `.github/workflows/docs.yml` changes, building with `uv run --project tools/docs --locked --quiet zensical build --strict --clean -f zensical.toml` and deploying GitHub Pages.
- **`publish.yml`:** handles ordered crates.io dry-run / release publishing for publishable library crates (excluding `publish = false` workspace binaries/GUI/renderer/xtask).
- **Workflow hygiene:** default to minimal read-only `permissions`, set `timeout-minutes` and `concurrency` cancellation, install prebuilt tools via `taiki-e/install-action` with `fallback: none` where supported, and use `--locked` for Cargo invocations.
- **No proprietary files on hosted runners:** client game files (`DDON_CLIENT_DIR`), IDA databases, and extracted assets stay strictly local; conformance and client `verify` checks run locally rather than in GitHub Actions.
