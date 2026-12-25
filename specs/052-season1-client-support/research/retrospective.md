# Spec 052 Retrospective — Season 1 Client Support (`01010004` / `01020003`)

**Closed:** 2026-12-25 · **Branch:** `main` · **Waves:** 1 → 5 (`T001`–`T013`, `B3011`–`B3022`)

## Summary

Spec 052 added end-to-end, build-aware support for the Dragon's Dogma Online Season 1 PC client (`01010004`..=`01020003`) while keeping `0.2.0` public API compatibility strictly additive across every library crate. On live `D:\DDON_01010004\nativePC`:

- `verify --entries`: `EXIT=0`, `0` findings, `17,988 / 17,988` loose files, `153,778 / 153,778` archive entries, `258 / 258` classes read and writing back, `0` carried, `257 / 257` classes editable.
- `names export`: `EXIT=0`, `9 of 10` spaces (`lands` absent because `land_list.lai` does not exist in Season 1).
- `catalog export` / `--check`: `EXIT=0`, `39 of 43` tables, `0 differences` (3 absent in Season 1: `land_info`, `field_area_list`, `map_spot_data`; 1 explicitly refused under `manifest.json`: `warp_location` v304 lacks Season 2's `mId` key field).
- Representative `export` → `import` round-trips matched byte-for-byte (SHA-256) across 7 Season 1 document classes, `model`, `motion`, `collision` v105, `sound`, `font`, `gui`, `shader mfx` V33 (`2905/2905` objects), and `shader spkg` V36; `texture --to dds` converted and `map export` v4 produced PNG.

## 5-Pillar Revalidation

### 1. Documentation
- Synced 5 documentation pages for Season 1 (`01010004`–`01020003`) + Season 2 (`02030004`–`02030010`) scope, `server_catalog::{SEASON1_BUILDS, read_all_in}`, `DDON_CLIENT_S1_DIR`, `client_01010004`, and `season1`:
  - `docs/developers/architecture/context.md`
  - `docs/developers/architecture/runtime-catalogue.md`
  - `docs/developers/how-to/server-catalogue.md`
  - `docs/developers/how-to/build-and-test.md`
  - `docs/manual/reference/commands.md`
- Polished with `ddon-editor` (`DOCS-052`); split a dense sentence in `runtime-catalogue.md` and qualified Rust paths in `server-catalogue.md`.
- `cargo xtask site --data-docs D:\ddon-data-s2\docs` exited `0`: `131` glossary hover forms (`34` terms), `12` draw.io diagrams paired/fresh/embedded, `148` data-site links valid, zero provenance findings.
- `uv run --project tools/docs --locked --quiet zensical build --strict --clean -f zensical.toml` exited `0` (`54 of 54` pages, `16.13s`, no issues). `tools/docs/site/` is clean (not untracked).

### 2. Tests & Verification
- `cargo xtask schemas --check`: `304` files current.
- `cargo xtask public-api --check`: passed; Wave 4 added 3 strictly additive items in `xtask/public-api/ddon-client.txt` (`SEASON1_BUILDS`, `read_all_in`, `read_table_in`).
- `cargo xtask doc`: passed with every feature at `-D warnings`.
- `cargo xtask check` (full unfiltered gate, `EXIT=0`): workspace line coverage **`84.8%`** (`125,928 / 148,528` lines), every crate ≥ `80.5%`:
  - `ddon-cli` `80.5%`, `ddon-client` `85.9%`, `ddon-client-api` `98.3%`, `ddon-client-fs` `88.1%`, `ddon-client-test` `88.7%`, `ddon-deflate` `90.4%`, `ddon-export` `83.1%`, `ddon-gui` `82.5%`, `ddon-render` `85.8%`, `ddon-render-api` `94.8%`, `ddon-schema` `88.1%`, `ddon-schema-api` `91.1%`, `ddon-schema-derive` `83.7%`.
- `cargo test --locked -q -p ddon-client --test it server_catalog`: `28 passed` (`0.01s`), covering Season 1/2 build boundaries and synthetic `AreaInfo::V2S1` / `ItemList::V47` reads.
- `DDON_CLIENT_S1_DIR`-gated conformance (zero `walked()` calls):
  - With `DDON_CLIENT_S1_DIR` unset (direct `cargo test`): `client_01010004` (`5/5`) and `season1` (`2/2`) printed `unavailable` and exited `0` (`0.00s`).
  - With `DDON_CLIENT_DIR` + `DDON_CLIENT_S1_DIR` set (`cargo xtask conformance client_01010004 season1`): `client_01010004` (`5/5`, `7.05s`) and `season1` (`2/2`, `0.12s`) passed.

### 3. Performance
- Full `cargo xtask check` completed cleanly under low-load caps (`CARGO_BUILD_JOBS=2`, `RAYON_NUM_THREADS=2`); coverage step took `1288.0s`.
- Named Season 1 conformance suites are fast in debug builds (`0.12s` for `ddon-schema` `season1`, `7.05s` for `ddon-cli` `client_01010004` once compiled).
- Release `catalog export` + `--check` over the full `01010004` archive tree completed cleanly with `--no-cache`.

### 4. Tools (`xtask`)
- `xtask/src/tbl2/season1.rs` enabled clean generation of Season 1 `rTbl2` layout variants (`rAreaMasterSpotDetailData` v3, `rHumanEnemyParam` v9, `rJobBaseParam` v262, `rPawnAIAction` v52, `rPriorityThink` v40).
- `xtask/src/main.rs` (`ClientEnv::Remove`) now strips `DDON_CLIENT_S1_DIR` alongside `DDON_CLIENT_DIR` and `DDON_CLIENT_02030010_DIR` during `check`, `coverage`, and `test`.
- **Follow-up candidate:** `cargo xtask conformance <filter>` gates execution on `DDON_CLIENT_DIR` even when filtering only `client_01010004` or `season1` (which read `DDON_CLIENT_S1_DIR`). Allowing `DDON_CLIENT_S1_DIR`-only runs in `xtask` would let developers run Season 1 conformance without pointing `DDON_CLIENT_DIR` at a Season 2 install.

### 5. Harness & Hooks (`.agents/`)
- The wave-end adversarial review cadence (`WAVE2A`–`WAVE4-REV-052`) caught real defects before commit. In Wave 4, `WAVE4-REV-052` caught two false-positive conformance assertions (`client` command path substring vs build detection, and `"lands"` matching unconditional `space\tlands` lines), both fixed and re-verified before committing `f34f6cd1`.
- Pure-crate `clippy.toml` guards caught direct `std::env::var_os` / `std::fs::read` inside `ddon-schema/tests/conformance/season1.rs`, prompting clean reuse of `ddon_client_test::conformance::{CLIENT_S1_VAR, native_from_env, read}`.
- `target/ida/s1_deep/` retains 3 locked database files (`DDO_v1.1.0_unpacked.exe.{id0,id1,nam}`) held by an idle IDA MCP worker; retry deletion after closing the IDA MCP process.
- Deferred non-blocking follow-ups recorded outside Spec 052 scope:
  - `ddon-gui` (`WAVE4-REV-052` Route #3): `State::sync_build_from_name` updates `records.set_build(parsed)` and invalidates text cache, but leaves an already-loaded `self.game.catalogue` until reopen (`state.rs` is at `784/800` lines and `sync_build_from_name` is called directly from `ux/views.rs:35`).
  - Optional `ddon-gui` display arms for Season 1 variants (`StageInfo::V74`, `FieldMapData::V9`, `EffectProvider::V16`, `CharParamEnemy::V3` — split `objects/files.rs` before growing it past 800 lines).
  - `rWarpLocation` v304 `field_04` / `field_08` semantics if Season 1 `server_catalog` support for `warp_location` is ever needed.
