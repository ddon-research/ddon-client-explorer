Slots: none.

# Brief: plan-PUBLISH-READY-1: the explorer's library crates ready for crates.io, short of the first publish (037 B2169)

Role: implementer, plan-PUBLISH-READY-1. Backlog B2169 (037). Size S. Time box: 2 hours. At 1 hour 45, commit and end with a handoff and receipt.

IDA: none.

## Why

STATUS-037 (`specs/037-client-explorer/research/status-037/report.md`, its "Publishing the crate" and "Library API" rows): nothing of the explorer is on crates.io. Every crate is `publish = false`, version 0.1.0, the path dependencies carry no `version`, and the licence is "MIT" where the user's published licence is **MIT OR Apache-2.0** (the user's standing ruling; never ask). LIB-API-0's plan (`specs/037-client-explorer/research/lib-api-0/packages.tsv`, rows 1 LIB-API-1 and 8 PUBLISH-READY-1) lists the work. The zlib fork is already replaced by our `ddon-deflate` (B2236). This package makes every library crate pass `cargo publish --dry-run` in dependency order; **the first real publish, the crates.io owners and CI-PUBLISH-1 (B2161) stay the user's to confirm.**

## Do

1. **Which crates publish:** the library set (deflate, schema-derive, schema-api, schema, client-api, client, client-fs, export, and the cli if its README says it installs with `cargo install`); gui, client-test, render and xtask stay `publish = false` unless the README promises them. Write the set and the order (dependency order) into the handoff.
2. **Manifests:** `version` on every path dependency, `license = "MIT OR Apache-2.0"` with both licence files at the root and in each published package (`include` lists or `license-file` as cargo wants), `description`, `repository`, `readme`, `keywords`, `categories`, `documentation` (docs.rs), `rust-version` measured (`cargo hack --rust-version` or `cargo msrv` if pinned; the lowest that builds, recorded), and `publish = false` lifted for the published set only.
3. **Docs hygiene (LIB-API-1):** a crate-level `//!` doc with one example per library crate, `missing_docs` warn in the workspace lints if it passes, `cargo doc -D warnings` green.
4. **`cargo xtask release-check`:** `cargo package --no-verify` per crate (review `--list` for stray files: no client bytes, no fixtures over need), `cargo publish --dry-run` per crate in order, `cargo semver-checks` where a baseline exists (none yet: say so), `-Z direct-minimal-versions` on the nightly. Wire it into the explorer's `xtask check` only if it runs under a minute; else a separate xtask verb.
5. **Names:** check each crate name is still free on crates.io (read-only HTTP GET of `https://crates.io/api/v1/crates/<name>`, with a generic User-Agent); list a taken one.

## Today's layout

- **Where you work:** a new lane worktree from the explorer's main: `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/publish-ready-1 -b publish-ready-1 main` (main f813433 or later; if `D:/ddon-client-explorer-wt/model-vertex-1` is free when you start, AUDIT-P7 uses it, so do not). Its target dir stays on D:; `cargo clean` at the end.
- **Your receipt:** on branch `037-publish-ready-1` from develop in your own worktree, with the handoff under `specs/037-client-explorer/research/publish-ready-1/`.
- **Memory:** `CARGO_BUILD_JOBS=8`.
- **Never:** run `cargo publish` without `--dry-run`, `cargo login`, or touch the crates.io token file; push; change the explorer's main.

## Gates

| Gate | Seconds |
|---|---|
| the explorer's `cargo xtask check` on the lane | its measured value |
| `cargo xtask release-check` (or its commands) | its measured value |

## Done

- **The handoff** names the published set in order, the rust-version, each crate's `--list` review, and the dry-run results; the steps left for the user (owners, the first publish, the token's GitHub secret for B2161).
- `done = "B2169"` when every crate of the set passes `cargo publish --dry-run`.
