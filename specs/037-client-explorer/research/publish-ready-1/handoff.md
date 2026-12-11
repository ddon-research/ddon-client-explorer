# PUBLISH-READY-1 handoff (B2169)

Explorer lane `D:/ddon-client-explorer-wt/publish-ready-1`, branch `publish-ready-1` at 8ac5f4e (from main f813433), local and unpushed. Nothing was published: only `cargo publish --dry-run`.

## The published set, in publish order

`cargo xtask release-check` derives it from `cargo metadata` (the crates without `publish = false`, each after the workspace crates it needs):

1. ddon-deflate
2. ddon-schema-derive
3. ddon-schema-api
4. ddon-client-api
5. ddon-schema
6. ddon-client
7. ddon-client-fs
8. ddon-export

Not published (`publish = false`): ddon-cli (the README builds it from the repository, no `cargo install` promise), ddon-render (only the CLI's and the window's), ddon-gui, ddon-client-test, xtask.

Every name was free on crates.io on 2026-12-06 (a read-only GET of `https://crates.io/api/v1/crates/<name>`: 404 for all eight). None is taken.

## Manifests

- Licence MIT (the user's ruling of 2026-12-06 superseded the brief's MIT OR Apache-2.0); ddon-deflate is `MIT AND Zlib`, its `LICENSE-ZLIB` packaged beside `LICENSE`.
- `version = "0.1.0"` on the eight crates' workspace path dependencies; ddon-client-test and ddon-render stay path-only, so a package leaves them out (they are dev-dependencies or unpublished).
- ddon-schema-derive's dev-dependency on ddon-schema-api is a path alone: ddon-schema-api depends on the derive, and a versioned dev-dependency back is a cycle the dry run refused (`no matching package named ddon-schema-api`).
- description, repository, readme, keywords, categories, `documentation` (docs.rs) and `include` were already there; ddon-deflate gained its docs.rs link.
- `rust-version = "1.89"`, measured: serde-saphyr 2.2 (ddon-schema's `document` feature) needs 1.89, the highest of the 146 packages the set builds; the code itself needed 1.98 for `Option::map_or_default` (7 calls in ddon-schema, ddon-client and ddon-export, now `map(...).unwrap_or_default()`). `cargo +1.89 check --all-features` of the set passes; 1.93 and 1.96 failed only on `map_or_default`. clippy's `incompatible_msrv` now guards the set at 1.89.
- Dependency floors: every `[workspace.dependencies]` requirement raised to the locked version (caret kept, e.g. `serde = "1.0.229"`), since `-Z direct-minimal-versions` failed at `serde_json = "1.0"` resolving to 1.0.0 (no `float_roundtrip`).

## Each package's `--list`

Only `src/**/*.rs`, `Cargo.toml`, `Cargo.toml.orig`, `Cargo.lock`, `.cargo_vcs_info.json`, `LICENSE` (and `LICENSE-ZLIB`) and `README.md`: no tests, no fixtures, no client bytes. Packaged sizes (files, uncompressed / compressed): schema-derive 11, 42.3 / 12.8 KiB; schema-api 19, 102.4 / 27.6 KiB; client-api 8, 24.3 / 8.2 KiB; deflate 12, 53.7 / 15.4 KiB; schema 169, 2.0 MiB / 444.3 KiB (the largest source, `src/tbl2/classes.rs`, 399 KB, the generated rTbl2 class table); client 43, 356.2 / 92.9 KiB; client-fs 13, 79.7 / 22.9 KiB; export 62, 653.1 / 170.5 KiB. `release-check` refuses any other file (`xtask::release::strays`).

## Docs hygiene

`missing_docs = "warn"` was already in the workspace lints, and clippy runs at `-D warnings`. ddon-deflate, ddon-schema-api, ddon-client and ddon-export gained a crate-root example (the other four had one); their doc tests pass. `cargo doc -D warnings` runs in the lane's `cargo xtask check` (its `doc` step).

## `cargo xtask release-check`

A new xtask verb, not part of `check` (minutes, not seconds). Measured on the lane, CARGO_BUILD_JOBS=8, its target folders cold: package lists a few seconds; `publish --dry-run` of all eight 50.0 s (exit 0, each verified); the rust-version build 363.7 s (a cold 1.89 build); direct-minimal-versions 63.3 s, the lockfile put back after. About 8 minutes in all. `cargo semver-checks`: unavailable, no published version to compare with yet.

## Left for the user

1. The first publish, in the order above: `cargo publish -p <crate>` each (or `cargo publish --workspace`, which orders them itself), with the crates.io token.
2. The crates.io owners (a team or co-owners) once the crates exist.
3. CI-PUBLISH-1 (B2161): the token as the repository's GitHub secret, and a publish job.
4. Whether `release-check` runs in CI (8 minutes cold) or only before a release.
