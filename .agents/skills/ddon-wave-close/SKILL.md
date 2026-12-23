---
name: ddon-wave-close
description: Standard low-load verification, cleanup, and signed-commit checklist for closing a wave or spec in ddon-client-explorer.
---

# Closing a Wave in `ddon-client-explorer`

Run checks sequentially when low CPU/RAM load is requested (`$env:CARGO_BUILD_JOBS="2"; $env:RUST_TEST_THREADS="1"; $env:RAYON_NUM_THREADS="2"`).

## 1. Gate Matrix
- **Inner wave:**
  1. `cargo test --locked -q -p <crate> ...` (`--all-features` for `ddon-export` `tests/it`)
  2. `cargo xtask lint` (rustfmt, clippy `-D warnings`, ast-grep, 800-line file cap)
  3. `cargo xtask schemas --check` (whenever schema-exported types changed)
  4. `cargo xtask check --changed`
  5. `cargo xtask conformance <family>...` (with `DDON_CLIENT_DIR` set)
- **Docs touched:** `cargo xtask site --data-docs D:\ddon-data-s2\docs` and `uv run --project tools/docs --locked --quiet zensical build --strict --clean -f zensical.toml`.
- **Spec end:** full unfiltered `cargo xtask check` (let `xtask` auto-serialize `ddon-render`), touched conformance families, and `cargo xtask release-check *> target/release-check.log` (when publishing metadata/APIs changed). Do **not** run live `cargo publish` unless explicitly requested.

## 2. Review & Cleanup
1. Run `ddon-reviewer` (`Role: "reviewer · <spec> <WAVE>-REV-<spec>: <scope>"`) on the wave diff and fix every reproduced **block** (and scoped **route**) finding.
2. Delete temporary build/log files:
   ```powershell
   Remove-Item -Recurse -Force -ErrorAction SilentlyContinue target/llvm-cov-target, target/doc, target/release-check, target/gate*.log, target/release-check*.log, target/ida/*
   ```
3. Check off finished `Tnnn` and `Bxxxx` rows in `specs/<spec>/tasks.md`.

## 3. Signed Commit
- Verify `git status --short` contains only intended files (no game files, dumps, binaries, `tools/docs/site/`, or scratch `.rs`).
- Commit with `git commit -S -m "<type>(<scope>): <summary>"` (never `--no-verify`, never `Co-Authored-By:`). Verify with `git log -1 --oneline --show-signature`.
