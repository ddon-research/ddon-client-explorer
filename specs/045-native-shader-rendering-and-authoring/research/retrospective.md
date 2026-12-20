# Spec 045 Retrospective: `NativeSpkg` Full 3D Rendering, `.spkg` Authoring & 100% Proven Parity

**Status**: Closed  
**Branch**: `main`  
**Commits**: Waves 1–3 (prior commits before Specs `046`–`049`), Wave 4 `d1f2db98`, Wave 5 closure (this commit)

## Summary

Spec `045` closed the DX9 `.mfx` → `root.spkg` bridge gaps (`TDevelop:0` + `TDDMaterialStdEstObj:1/:2`), added `.spkg` shared-program forking, sentinel-safe `shader add`, and typed `shader mfx` editing, implemented `SHADER::playout` co-packing, engine uniforms, `tMatrixMap` GPU skinning, linear HDR decode, and DDON's lazy 3-stage Light Pre-Pass (`pass=1/2` G-buffer → `deferred_light.wgsl` → `light_accum0` → `pass=0`) with dual-pass GUI diagnostics/jumps, cleaned `.agents/agents/*.md`, updated and polished the 4 manual docs (`zensical --strict`), and verified full workspace coverage (**84.9%**) and `conformance shader` (**27/27** in 45.8 s).

## Waves Executed

1. **Wave 1 (`T001`–`T003`, prior commit)** — `backward_switch` arm isolation, `int4`/`uint4` packed cbuffer declarations (`TDevelop:0`), and paired-VS semantic filtering on PS struct interpolators (`TDDMaterialStdEstObj:1/:2`).
2. **Wave 2 (`T004`–`T006`, prior commit)** — `sub_12E3200` `param_info` audit (`research/spkg-param-layout.md`), pure `.spkg` fork/add/`build_pc_params`/sentinel-safe table upsert APIs, CLI `shader replace --hlsl --fork`, `shader add`, and `shader mfx {inspect, export-json, import-json}`.
3. **Wave 3 (`T007`–`T009`, prior commit)** — `SHADER::playout` `NativeVertexLayout` co-packing, `NativeEngineUniformSlots`/`NativeFrameUniforms`, non-filtering `Rgba32Float` `tMatrixMap` GPU skinning, linear HDR decode (`0x5`/`0x6`/`0x7`), and GUI `DrawState` resolution order.
4. **Wave 4 (`d1f2db98`, `T010`–`T011`)** — Post-Specs `046`–`049` Light Pre-Pass & dual-pass diagnostics:
   - `ddon-render-api`: additive `SamplerRole::DepthMap` and `NativePassKind { Forward, LightPrePass { gbuffer_pass: u8, mrt: bool } }` (0-dep `std`-only).
   - `ddon-export`: split `ConstantAccumulator` non-`def` constants into `vs_floats`/`ps_floats` (closing the Spec `046` carry-over), classified `tDepthMap`, allowed `oC0`+`oC1` only on G-buffer passes (`resolve_gbuffer_pass_binding`), and paired `gbuffer_pass` under `Lighting::Deferred(_)`.
   - `ddon-render`: added lazy `SpkgLppTarget` (1x `gbuffer0`/`gbuffer1` `Rgba8Unorm`, `depth` `Depth32Float`, `light_accum0` `Rgba16Float`), `SpkgDeferredLight` (`src/deferred_light.wgsl`), CPU normal/depth/BRDF helpers (`deferred.rs`), split 1-RT/2-RT G-buffer sub-passes, forced opaque + depth-write G-buffer pipelines, leak-free `SpkgLppTarget`-owned `group1_cache`, `NaN`-safe half-vector specular guard, safe G-buffer failure fallback, and instanced prototype light fallback.
   - `ddon-gui`: recursive `to_native_shader_binding`, `MaterialShaderDiag` G-buffer fields for both scene and `rMaterial` inspector diagnostics, and dual-pass `G-Buffer (pass=N)` / `Shading (pass=0)` `VS #N` / `PS #N` jump rows.
5. **Wave 5 (this commit, `T012`–`T014`)** — Conformance, docs, `.agents/` hygiene & closure:
   - Cleaned stale reconstructor references and obsolete `agy_telemetry.py` subcommands across `.agents/agents/*.md` (8 modified files).
   - Added 3 fast non-milestone conformance rows in `crates/ddon-cli/tests/conformance/shader/`:
     - `shader_replace_hlsl_fork_and_add_round_trip_root_spkg`
     - `shader_programs_proven_tdevelop_parity` (`1.31 s`, `3 targets`, 0 refusals, 0 ABI diffs, 100% L2 equivalent)
     - `native_spkg_playout_light_pre_pass_gpu_draw` (`0.92 s`, `center=[187, 168, 55, 255]`, `non_bg=1060/4096`, `max_luma=454`, closing the Spec `046` nonzero-luminance carry-over)
   - Updated and `ddon-editor`-polished (`DOCS-ED-045`) `docs/manual/features/shaders.md`, `docs/manual/how-to/inspect-and-translate-shaders.md`, `docs/manual/reference/commands.md`, and `docs/manual/reference/window.md`.
   - Updated `xtask/public-api/{ddon-export,ddon-render-api}.txt` (`+10` additive lines, 0 breaking).

## Adversarial Review Catches (`WAVE4-REV-1` → `WAVE4-FIX-1`)

- **3 HIGH**: mixed 1-RT/2-RT validation error in one G-buffer pass (fixed via split sub-passes sharing `depth`); non-opaque `BlendMode` zeroing `gbuffer0.rgb` AND `AlphaBlend` forcing `depth.write = false` (fixed by forcing `BlendMode::Opaque` + `depth.write = true` in `get_or_init_gbuffer`); unbounded `SpkgSurface::group1_cache` leaking dropped `Target` LPP textures (moved onto `SpkgLppTarget`).
- **3 MEDIUM**: `deferred_light.wgsl` `normalize(l + view_dir)` `NaN` on direct backlight (`l == -view_dir`); `needs_lpp` binding black/stale `light_accum0` when G-buffer prep failed (now preps G-buffer first); `encode_spkg_instanced_lpp_passes` dropping prototype lights when frame `lights` was empty.
- **3 LOW**: documented `nv.z == -1.0` singularity in `deferred.rs`; `shader_diag.rs` now checks `NativePassKind::LightPrePass` for `lighting_state`; `attach.rs` derives `mrt` from `gb.ps_writes_mrt`.
- **Wave 5 recovery**: killed runaway `conformance-*` run triggered by full-Cartesian `TDDMaterialStdEstObj:1,2` enumeration without `--client` and `probe_secondary_grid`'s ~2,048-call miss loop; scoped both new conformance rows to run in `2.23 s` combined.

## Final Wave 5 Gate & Coverage Results

- `cargo xtask site --data-docs D:\ddon-data-s2\docs`: **PASS**
- `uv run --project tools/docs --locked --quiet zensical build --strict --clean -f zensical.toml`: **PASS**
- `cargo xtask public-api` & `--check`: **PASS** (`+4` lines in `ddon-export.txt`, `+6` lines in `ddon-render-api.txt`, 0 breaking)
- `cargo hakari verify` & `cargo hakari manage-deps --dry-run`: **PASS**
- `cargo xtask deny`: **PASS** (`advisories ok, bans ok, licenses ok, sources ok`)
- `cargo xtask lint`: **PASS** (`fmt`, `clippy -D warnings`, 16/16 ast-grep tests, scan allowlists unchanged, 800-line pin ok)
- `cargo test --locked -q -p xtask`: **PASS** (`108 + 356 = 464/464`)
- `cargo xtask doc`: **PASS**
- `cargo xtask conformance shader` (`DDON_CLIENT_DIR=D:\DDON_02030004\nativePC`): **PASS** (`27/27` non-ignored rows: `25` in `ddon-cli`, `2` in `ddon-export`, `45.8 s`)
- `RUST_TEST_THREADS=1 cargo xtask check`: **PASS** (`schemas 0.5 s`, `hakari 1.0 s`, `lint 7.7 s`, `deny 2.1 s`, `xtask-tests 14.5 s`, `coverage 326.7 s`; `target/llvm-cov-target` and `target/doc` deleted immediately after)
  - `workspace`: **84.9%** (`123,204 / 145,114` lines)
  - `ddon-cli`: 81.2% (`8,923 / 10,991`)
  - `ddon-client`: 86.3% (`11,702 / 13,553`)
  - `ddon-client-api`: 98.3% (`113 / 115`)
  - `ddon-client-fs`: 87.6% (`1,311 / 1,496`)
  - `ddon-client-test`: 88.9% (`3,306 / 3,718`)
  - `ddon-deflate`: 90.4% (`660 / 730`)
  - `ddon-export`: 83.1% (`24,042 / 28,927`)
  - `ddon-gui`: 82.5% (`31,568 / 38,251`)
  - `ddon-render`: 86.0% (`8,033 / 9,338`)
  - `ddon-render-api`: 94.8% (`201 / 212`)
  - `ddon-schema`: 88.2% (`31,677 / 35,903`)
  - `ddon-schema-api`: 91.0% (`1,169 / 1,284`)
  - `ddon-schema-derive`: 83.7% (`499 / 596`)

## 5-Pillar Revalidation

- **Docs**: All 4 manual docs polished by `ddon-editor` (zero provenance/history/counts, fixed `-o <json>` flag mismatch and duplicate table separator); `cargo xtask site`, `zensical build --strict --clean`, `cargo xtask doc`, and `public-api --check` all pass.
- **Tests**: Workspace coverage stands at **84.9%** (`123,204 / 145,114` lines); `ddon-render` (`312/312`), `ddon-gui` (`757/757`), `ddon-export` (`613/613`), and `conformance shader` (`27/27` in `45.8 s`) all pass.
- **Performance**: Lazy `SpkgLppTarget`/`SpkgDeferredLight` add zero allocation/cost when no `LightPrePass` steps exist; `SpkgLppTarget`-owned `group1_cache` prevents full-screen GPU texture leaks across resizes; Wave 5 conformance rows execute in `2.23 s` combined.
- **Tools**: `hakari`, `deny`, `lint`, `xtask` (`464/464`), and `public-api` all pass; `ddon-render-api` stays 0-dep `std`-only and `ddon-render` stays `serde`-free (direct) and `workspace-hack`-free.
- **Harness**: `.agents/agents/*.md` cleaned of stale reconstructor and obsolete `agy_telemetry.py` instructions; `target/llvm-cov-target`, `target/doc`, and logs removed (`D:` at **127.38 GB free**).
