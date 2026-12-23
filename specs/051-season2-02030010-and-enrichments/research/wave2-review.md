# Wave 2 Review (`02030010` Catalogue, GUI Build Guard, Conformance & Audit)

**Verdict:** `findings (0 block, 5 route)`
**Scope:** Uncommitted Wave 2 diff on `main` (9 modified files + `crates/ddon-cli/tests/conformance/client_02030010.rs`).
**Production edits made:** None.

---

## Findings

### `route` 1 — Double-variable `unavailable` message in `client_02030010` conformance
- **Location:** `crates/ddon-cli/tests/conformance/client_02030010.rs:17` (interacting with `crates/ddon-client-fs/src/lib.rs:123`)
- **Reproduction:**
  ```powershell
  Remove-Item Env:DDON_CLIENT_02030010_DIR -ErrorAction SilentlyContinue
  cargo test --locked -q -p ddon-cli --test conformance client_02030010 -- --nocapture
  ```
  Prints:
  ```text
  conformance: client_02030010: unavailable (DDON_CLIENT_02030010_DIR: DDON_CLIENT_DIR is not set)
  ```
  because `ddon_client_fs::Unavailable::NotNamed` formats `CLIENT_DIR_VAR` (`"DDON_CLIENT_DIR"`) verbatim.
- **Proposed fix:** Match `ddon_client_fs::Unavailable::NotNamed` explicitly in `client_02030010_dirs()`:
  ```rust
  ClientFolder::Unavailable(ddon_client_fs::Unavailable::NotNamed) => {
      eprintln!("conformance: client_02030010: unavailable ({CLIENT_02030010_VAR} is not set)");
      None
  }
  ClientFolder::Unavailable(reason) => {
      eprintln!("conformance: client_02030010: unavailable ({CLIENT_02030010_VAR}: {reason})");
      None
  }
  ```

### `route` 2 — Lower off-by-one build boundary (`02030003`) missing from `server_catalog` test table
- **Location:** `crates/ddon-client/tests/it/server_catalog.rs:153-174` (and `crates/ddon-cli/tests/it/catalog.rs:212-215`)
- **Evidence:** `only_season_2_builds_are_read` tests `2_030_004`, `2_030_010`, `2_030_011`, `1_000_000`, and `None`, omitting `2_030_003` (lower off-by-one). `BuildRange::contains` itself is covered for `02030003` in `crates/ddon-schema-api/tests/it/build.rs:57`, so `require_build` behaves correctly, but adding `02030003` closes the boundary table in `server_catalog`.
- **Proposed fix:** Add `#[case::before_season_2(Some(2_030_003), Some("the client is build 02030003; the catalogue reads season 2 builds 02030004..=02030010 only"))]` to `only_season_2_builds_are_read`.

### `route` 3 — `BuildShown::Absent(name)` accepts arbitrary non-build text into `mod.json` `client`
- **Location:** `crates/ddon-gui/src/edit.rs:716-718` (pre-existing behavior preserved by this diff)
- **Evidence:** When `dlinfo/versionlist` is absent and the user types non-numeric text (e.g. `"custom"`) in the status bar `Build name` box, `sync_build_from_name()` (`crates/ddon-gui/src/state.rs:327-340`) runs `jobs::parse_build_name` (`crates/ddon-gui/src/ux/jobs.rs:445-463`), leaving `client_build().number == None`. `manifest_client_version()` then returns `Ok(name.trim().to_owned())` verbatim, writing `"custom"` into `ModManifest.client`. `ModManifest.client` (`crates/ddon-cli/schemas/mod.schema.json:44-47`) is an unconstrained `string`, whereas CLI `mod init` (`crates/ddon-cli/src/modding/init.rs:175-195`) only writes a validated 8-digit `BuildNumber`.
- **Proposed fix:** Decide whether GUI custom build labels are intentional (document it and add a test row) or should require a parsed `BuildNumber` (`"02030010"` / `"pc 02030010"`), rejecting unparsed strings in `manifest_client_version()`.

### `route` 4 — Incomplete edge-case coverage in `ddon-gui` `prepare_save_mod` test
- **Location:** `crates/ddon-gui/tests/window/edit.rs:108-148`
- **Evidence:** `prepare_save_mod_uses_02030010_and_refuses_missing_build` verifies recorded `02030010` and `VersionList::Absent` with empty name, but does not cover:
  - `VersionList::Malformed(...)`
  - whitespace-only `BuildShown::Absent("   ")`
  - explicit user-typed `BuildShown::Absent("02030010")` (or custom text, per `route` 3)
  - Note: in `crates/ddon-gui/src/edit.rs:603`, `manifest_client_version()` now runs before `build_mod_folder_bundle`'s `edits.is_empty()` check; harmless for GUI buttons (disabled when `dirty_count == 0`), only changes error priority for direct `prepare_save_mod()` calls with no dirty edits and no build.
- **Proposed fix:** Expand into an `rstest` table covering recorded `02030010`, absent empty, absent whitespace-only, malformed, and explicit `BuildShown::Absent("02030010")`.

### `route` 5 — Stale doc comments referencing only `02030004` / `DDON_CLIENT_DIR`
- **Locations:**
  - `crates/ddon-client/tests/it/server_catalog.rs:3` — says `only build 02030004 read`
  - `crates/ddon-cli/tests/it/catalog.rs:2` — says `refused by name where it is not 02030004`
  - `xtask/src/main.rs:730` — doc comment on `ClientEnv` mentions only `DDON_CLIENT_DIR`, though line 747 also removes `DDON_CLIENT_02030010_DIR`
- **Proposed fix:** Update all three comments to match the current behavior (`02030004..=02030010` and `DDON_CLIENT_02030010_DIR`).

---

## Ruled-Out Checks

- **`pub const BUILD` preserved for public API compatibility:** `crates/ddon-client/src/server_catalog.rs:36` keeps `pub const BUILD: u32 = 2_030_004;` matching `xtask/public-api/ddon-client.txt:1346`. `pub const BUILDS: BuildRange = SEASON2;` is additive (`ruled out by reading`).
- **`SEASON2` range is inclusive `02030004..=02030010`:** `crates/ddon-schema-api/src/build.rs:157-159, 176-179` uses `from <= number && number <= to` with `from: Some(BuildNumber(2_030_004))`, `to: Some(BuildNumber(2_030_010))` (`ruled out by reading`).
- **`manifest.json` records actual client build (`02030010` vs `02030004`):** `crates/ddon-client/src/server_catalog.rs:422-425` formats `build.number` via `number.to_string()`, never `BUILD`. Verified by `cargo test --locked -q -p ddon-cli --test it catalog` (`8 passed`, includes `build_02030010_exports_and_checks`).
- **No remaining silent `"02030004"` / `2_030_004` / `BUILD` fallbacks in `crates/ddon-gui/src/`:** Verified by bounded `rg` across `crates/ddon-gui/src/` (0 hits).
- **`open_state_with_client` does not silently test `02030004`:** `crates/ddon-gui/tests/window/common.rs:148-151` hardcodes `BuildNumber::new(BUILD)`, and `crates/ddon-gui/tests/window/edit.rs:102` explicitly overrides `client.build.number = build_number` (`ruled out by reading`).
- **`xtask` strips `DDON_CLIENT_02030010_DIR` on every `ClientEnv::Remove` path:** All 3 call sites (`xtask/src/main.rs:239, 343`, `xtask/src/coverage.rs:52`) go through `tool()` at `xtask/src/main.rs:745-749`, which removes both `ddon_client_fs::CLIENT_DIR_VAR` and `"DDON_CLIENT_02030010_DIR"` (`ruled out by reading`).
- **Zero `walked()` calls, zero silent passes, real byte-for-byte round-trips in `client_02030010.rs`:** Verified by reading and running both without and with `DDON_CLIENT_02030010_DIR`:
  - Without env var: 3/3 printed `unavailable` to stderr (0.00s).
  - With `$env:DDON_CLIENT_02030010_DIR = "D:\DDON_02030010\nativePC"`: 3/3 passed in 1.08s (`ao270029_00.arc`, `q60200004.arc`, `st0100ev155.arc` archive round-trips; `base/etc/itemlist.ipa` export→import byte-for-byte round-trip; `ddon-client-explorer client` reports `02030010`).
- **Targeted unit tests passed:**
  - `cargo test --locked -q -p ddon-client --test it server_catalog`: `21 passed` (0.01s)
  - `cargo test --locked -q -p ddon-cli --test it catalog`: `8 passed` (0.05s)
  - `cargo test --locked -q -p ddon-gui --test window edit::prepare_save_mod_uses_02030010_and_refuses_missing_build`: `1 passed` (0.02s)
- **Audit section 5 table counts match code & arithmetic:** `TABLES.len() == 43` (`crates/ddon-client/src/server_catalog/tables.rs`), `Space::ALL.len() == 10` (`crates/ddon-client/src/names.rs:95-106`), row counts sum to `17,118` (`371 + 17 + 497 + 3 + 11 + 13,500 + 292 + 367 + 704 + 1,356 = 17,118`; `17,119` lines incl. header) (`ruled out by reading`; live `catalog export`, `names export`, `abilityinfo.abl`, `bgm_st0100_ev155.stqr`, and per-entry archive extract/export/import were **not** re-run in this review).
- **Zero provenance leaks in Rust code diff or `docs/`:** `git diff -- crates/ xtask/` matched 0 provenance strings via `rg`; 0 files under `docs/` were modified.
