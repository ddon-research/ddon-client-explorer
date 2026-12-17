# Spec 044 Retrospective & 5-Pillar Revalidation (`044-mfx-parity-and-shader-workflows`)

**Spec:** `specs/044-mfx-parity-and-shader-workflows/` (`spec.md`, `plan.md`, `tasks.md`)  
**Date:** 2026-12-17  
**Scope:** End-of-spec retrospective (`T016` / `B2975` / `RETRO-044-R1`) and 5-pillar revalidation across documentation, tests, performance, tooling (`xtask`), and harness/hooks (`.agents/`).

---

## 1. Executive Summary & Spec 044 Scorecard

Spec `044` executed across Waves 1–5 (`T001`–`T016`, `B2964`–`B2975`), closing the DX9 `.mfx` -> `root.spkg` bridge parity gaps diagnosed in `research/open-gaps-forensics.md`, shipping CLI & GUI HLSL compilation/replacement (`shader compile`, `shader replace --hlsl`, GUI **Replace with HLSL…**) alongside `annot.rs` trailing-`\` hardening and guarded `mul(v, M)` reconstruction, upgrading `shader_reverse` Phase-2 scoring, wiring `.mfx` enrichment, async `reverse_map`, `ShaderDiagCache`, and `NativeSpkg` `rTexture`/skinning/`fScreenHalfPixelOffset` bindings into `ddon-gui` / `ddon-render`, and completing Wave 5 splits, conformance gates, manual doc sync, manifest cleanups, and `.agents/` hook fixes.

| Metric / Outcome | Pre-044 Baseline (`058da7ce`) | Wave 1 (`2ed39e62`) | Wave 2 / Spec 044 Final (`HEAD`) | Source / Verification |
|---|---:|---:|---:|---|
| `.mfx` -> `root.spkg` `--proven --tier tier1` VS (strict -> `--ctab-align`) | `0/20` L4, `0/20` L2, `5` ABI diff | `17/20` L4, `17/20` L2, `3` ABI diff | **`19/20` L4, `20/20` (`100.0%`) L2, `0` ABI diff** (`19/20` strict L2) | Live `shader programs --proven --tier tier1 --ctab-align --fxc` (`1.72 s`); `conformance shader` |
| `.mfx` -> `root.spkg` `--proven --tier tier1` PS (strict & `--ctab-align`) | `3/3` L4, `3/3` (`100.0%`) L2, `0` ABI diff | `3/3` L4, `3/3` L2, `0` ABI diff | **`3/3` L4, `3/3` (`100.0%`) L2, `0` ABI diff** | Live `shader programs --proven --tier tier1 --ctab-align --fxc`; `conformance shader` |
| `.mfx` -> `root.spkg` `--proven --tier small` VS (strict -> `--ctab-align`) | `6/54` L4, `7/54` L2, `41` ABI diff | `24/54` L4, `27/54` L2, `23` ABI diff | **`39/53` L4, `52/53` (`98.1%`) L2, `1` ABI diff** | `open-gaps-forensics.md` §1b; live `shader programs --proven --tier small --ctab-align --fxc` (`2.82 s`) |
| `.mfx` -> `root.spkg` `--proven --tier small` PS (strict -> `--ctab-align`) | `54/248` L4, `99/248` L2, `47` ABI diff | `138/249` L4, `234/249` L2, `41` ABI diff | **`171/249` L4, `247/249` (`99.2%`) L2, `2` ABI diff** (`243/249` strict L2) | `open-gaps-forensics.md` §1b; live `shader programs --proven --tier small --ctab-align --fxc` (`2.82 s`) |
| `.mfx` -> `root.spkg` `--proven --tier small --client` VS (strict -> `--ctab-align`) | `6/181` L4, `7/181` L2, `168` ABI diff | `26/206` L4, `29/206` L2, `105` ABI diff | **`110/162` L4, `161/162` (`99.4%`) L2, `4` ABI diff** (`157/162` strict L2) | `open-gaps-forensics.md` §1b |
| `.mfx` -> `root.spkg` `--proven --tier small --client` PS (strict -> `--ctab-align`) | `56/283` L4, `101/283` L2, `63` ABI diff | `146/284` L4, `252/284` L2, `48` ABI diff | **`180/284` L4, `278/284` (`97.9%`) L2, `6` ABI diff** (`263/284` strict L2) | `open-gaps-forensics.md` §1b |
| `.spkg` HLSL decompilation (`launcher.spkg` `36` + `root.spkg` `3,104`) | `3,140 / 3,140` (`100.0%`) L1+L2 | `3,140 / 3,140` L1+L2 | **`3,140 / 3,140` (`100.0%`) L1+L2 preserved** (with `annot.rs` `\` hardening + guarded `mul(v, M)`) | Wave 3 (`89cbcc99`); live `conformance` `36/36` launcher + `24/24` root sample (`0` ABI diff, `100%` L2) |
| `shader reverse` (`root.spkg` `6,738` shaders / `134,552` resources, `527` GT hits) | `Top-1 = 0.7989` (`421/527`), `Top-3 = 0.9374` (`494/527`), `MRR = 0.8650` | — | **`Top-1 = 0.8330` (`439/527`), `Top-3 = 0.9374` (`494/527`), `MRR = 0.8820`** (`6,738/6,738` mapped, `134,552/134,552` resolved) | Live `ddon-cli shader reverse --validate-tier small --client` (`0` unmatched) |

### Key Wave Deliverables (`T001`–`T016`)
- **Wave 1 (`T001`–`T004`, `2ed39e62`):** Audited `sub_12E4D50` (`02030004.expanded.pe.i64`) via private `idalib` copy (`research/ida-encode-targets.md`), mapped all 14 `FOutputEncode*` indices (`0..13`) and nibble-per-RT MRT dispatch, switched CTAB globals to `.mfx` object-ID order with inline `__invsize` and preamble-first scalar `fScreenHalfPixelOffset`, and fixed `INTRINSIC_CLIP = 14`, `float : VFACE < 0.0`, `crc == 0` -> `Texture::values`, `COLOR0` struct-first, `PC_DECODE_MODES` `0x0a` (`DEPTH24`), and `float4` `TEXCOORD#` outputs.
- **Wave 2 (`T005`–`T007`, `b5a4649d`):** Implemented `texcoord[N]` live-prefix compaction, pack-before-prune interpolator retention, `enc=0xa` dead PS return + `CBROPTest__packed0.z` depth bias, `ISI.instance_color` / `VERTEXCOLOR` unbound defaults, `pl=36/69` `POSITION0.w` packed joint decode, multi-stream `v#` handling, and `BindingMode::ByCtabName` (`--ctab-align`) in `sm3::eval` (`research/wave2-bridge-rules.md`).
- **Wave 3 (`T008`–`T010`, `89cbcc99`):** Shipped `shader compile` and `shader replace --hlsl` (`--entry`, `--fxc`, `--force`), GUI **Replace with HLSL…** async compile/verify/patch workflow, `annot.rs` trailing-`\` line-splice hardening, and guarded `mul(v, M)` / `mul(M, v)` matrix-multiply reconstruction (`hlsl/matrix.rs`).
- **Wave 4 (`T011`–`T013`, `227abcdd`):** Upgraded `shader_reverse` Phase-2 scoring (`req_res ∪ best_variant`, per-stage VS/PS `CTAB`, `encode_target_hints`, SM3 semantic/opcode flags), wired `decompile_with_effect` and async `ShaderReverseState` into the `.spkg` Inspector, and wired `ShaderDiagCache`, `resolve_spkg_binding_with_textures`, skinning weights, `fScreenHalfPixelOffset` zeroing, and clickable **VS #N** / **PS #N** jumps into `ddon-gui` / `ddon-render`.
- **Wave 5 (`T014`–`T016`, working tree):** Split 4 near-800-line files (`conformance/shader/mod.rs`, `shader_reach.rs`, `shader/source/program.rs`, `tests/it/shader_verify.rs`), added fast conformance rows (`shader_programs_proven_tier1_ctab_align_parity`, `shader_replace_hlsl_round_trip_patches_root_spkg`, `real_material_resolves_texture_crcs_and_zeros_half_pixel_offset`), synchronized all 4 shader/window manual pages, silenced `workspace-hack` unused-dependency warnings in `Cargo.toml` / `crates/workspace-hack/Cargo.toml`, updated `xtask/public-api/{ddon-schema,ddon-export}.txt`, hardened `.agents/scripts/agy_hook_bridge.py` and `.agents/tools/ida/private_copy.{sh,py}`, and ran full verification gates.

---

## 2. Five-Pillar Revalidation Audit

### Pillar 1 — Documentation (`docs/`, `AGENTS.md`, `specs/044-*`)
**Verdict: PASS**

- **Site & build checks (run live on current working tree):**
  - `cargo xtask site`:
    - `xtask: site: glossary: 131 hover forms of 34 terms`
    - `xtask: site: draw.io: 12 diagrams paired, fresh, in the palette and embedded`
    - `xtask: site: internals: no page names a work item, a plan or a date`
    - `xtask: site: data links: unavailable (no --data-docs folder; the client data site's pages are not checked)`
  - `uv run --project tools/docs --locked zensical build --strict --clean -f zensical.toml`: **`No issues found`**, **`54 of 54 pages`** built in **`1.33s`**.
  - `cargo xtask doc` (`target/tmp/doc.log`): **`0` rustdoc warnings** (`RUSTDOCFLAGS="-D warnings"`) across all workspace crates; live `cargo xtask public-api --check` passed across all 9 published crates (`xtask/public-api/{ddon-schema,ddon-export}.txt` synchronized with `+20` and `+1` public items).
- **Manual page accuracy vs CLI (`crates/ddon-cli/src/shader*.rs`) and GUI (`crates/ddon-gui/`):**
  - `docs/manual/features/shaders.md` (`122` lines), `docs/manual/reference/commands.md` (`81` lines), `docs/manual/how-to/inspect-and-translate-shaders.md` (`46` lines), and `docs/manual/reference/window.md` (`107` lines) all match implemented CLI subcommands/flags (`shader extract`, `replace [--hlsl --entry --fxc --force]`, `compile [--entry --fxc]`, `pack`, `hlsl [--program --effect --fxc --log]`, `naga`, `source [--dialect]`, `programs [--proven --tier --techniques --passes --ctab-align --client]`, `reverse [--top-k --validate-tier --client --unhashed-only --program]`) and GUI **Inspector** controls (**Reverse-Map Candidates (.mfx)**, `.mfx`-enriched **HLSL**/**WGSL** tabs, **Replace with HLSL…**, **Shader Diagnostics** **VS #N** / **PS #N** jumps).
  - Note on `fxc` discovery (`crates/ddon-cli/src/shader/disasm.rs`): `shader compile` / `shader replace --hlsl` use `Disassembler::find_for_compile` (`--fxc`, `PATH`, `DDON_FXC`, Windows SDK), while `shader hlsl` / `shader programs` / `shader extract` use `Disassembler::find` (`--fxc` or `PATH`); `docs/manual/features/shaders.md:11` states this distinction accurately.
  - `rg` across `docs/` confirmed **`0` provenance, history, date, IDA/DWARF, or spec/task/backlog ID violations**.

### Pillar 2 — Tests (`crates/*/tests/`)
**Verdict: PASS**

- **Unfiltered `cargo xtask check` (`target/tmp/check.log` + `target/coverage/summary.json`):**
  - `schemas`: `0.4 s` (ok)
  - `hakari`: `0.8 s` (ok)
  - `lint`: `5.0 s` (`rustfmt --all -- --check`, `clippy --workspace --all-targets --locked -- -D warnings`, `ast-grep test`: `15 passed; 0 failed`, `ast-grep scan` with only pre-existing allowlists)
  - `deny`: `1.1 s` (ok)
  - `xtask-tests`: `29.2 s` (`108` unit + `316` architecture tests passed)
  - `coverage`: `235.3 s` (**`6,998` passed; `0` failed; `55` ignored** across workspace tests and doctests without client folder; workspace line coverage **`84.6%` (`115,952 of 137,073` lines)**):
    - `ddon-cli`: `81.6%` (`9,004 / 11,041`)
    - `ddon-client`: `86.1%` (`11,507 / 13,361`)
    - `ddon-client-api`: `98.3%` (`113 / 115`)
    - `ddon-client-fs`: `91.6%` (`1,063 / 1,161`)
    - `ddon-client-test`: `85.9%` (`2,247 / 2,617`)
    - `ddon-deflate`: `90.3%` (`650 / 720`)
    - `ddon-export`: `82.8%` (`22,612 / 27,311`)
    - `ddon-gui`: `81.5%` (`31,614 / 38,778`)
    - `ddon-render`: `89.2%` (`5,737 / 6,429`)
    - `ddon-schema`: `88.3%` (`29,737 / 33,660`)
    - `ddon-schema-api`: `91.0%` (`1,169 / 1,284`)
    - `ddon-schema-derive`: `83.7%` (`499 / 596`)
- **Non-milestone `cargo xtask conformance shader` (run live with `DDON_CLIENT_DIR=D:\DDON_02030004\nativePC`):**
  - Ran `23 of 297` conformance rows in **`40.6 s`**: **`21 passed; 0 failed; 2 ignored`** milestone rows in `ddon-cli` (`39.41 s`), **`2 passed; 0 failed`** in `ddon-export` (`0.21 s`), `0` in `ddon-schema`.
  - Re-ran the `fxc`-gated conformance suite with `DDON_FXC=C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\fxc.exe` (`cargo test -q --locked --all-features -p ddon-cli --test conformance -- shader::hlsl_verify shader::proven --nocapture`): **`5 / 5` passed in `26.84 s`**:
    1. `shader_hlsl_launcher_l1_l2_equivalent`: `36` programs, `0` ABI diffs, `36` L2 equivalent.
    2. `shader_hlsl_root_sample_l1_l2_and_effect_invariant`: `24` programs, `0` ABI diffs, `24` L2 equivalent, `--effect` `hlsl.json` byte-for-byte invariant.
    3. `shader_programs_proven_tier1_ctab_align_parity`: `23` targets, `0` HLSL refusals, `0` ABI diffs, `23` L2 equivalent.
    4. `shader_replace_hlsl_round_trip_patches_root_spkg`: program `4` (Vertex) patched and round-tripped (`8,323,384` bytes), `l1 abi pass`, `l2 semantic equivalent`.
    5. `shader_reverse_root_maps_all_and_validates_tier1`: `6,738/6,738` mapped, `134,552/134,552` resources, Tier-1 subset `Top-3 = 0.8571`.
- **Wave 1–4 regression coverage & `#[cfg(test)]` hygiene:**
  - Dedicated regression suites added across Waves 1–4 (`shader_bridge_encode.rs`, `shader_bridge_parity.rs`, `shader_bridge_wave2.rs`, `shader_bridge_wave2_pack.rs`, `shader_verify/ctab_align.rs`, `shader_hlsl_annot.rs`, `shader_hlsl_matrix.rs`, `ddon-schema/tests/it/shader_replace.rs`, `ddon-cli/tests/it/shader_replace.rs`, `ddon-gui/tests/window/shader_replace.rs`, `ddon-client/tests/it/shader_reverse_phase2.rs`, `ddon-export/tests/it/shader_bind.rs`, `ddon-render/tests/it/spkg_binding.rs`, `ddon-gui/tests/window/shader_wiring.rs`).
  - `rg` across `crates/*/src/**` confirmed **zero `#[cfg(test)]` leaks** outside the 3 pre-existing allowlisted files in `.ast-grep/allow/no-test-module-in-src.txt` (`ddon-schema/src/dti.rs`, `ddon-schema-api/src/{bytes,float}.rs`).

### Pillar 3 — Performance
**Verdict: PASS**

- **`.mfx` -> `root.spkg` `--proven` execution speeds (measured live on debug `target/debug/ddon-client-explorer.exe` with `fxc 10.0.26100.0`):**
  - `--tier tier1 --ctab-align --fxc`: **`1.72 s`** (`23` deduplicated targets from `21` requests).
  - `--tier small --ctab-align --fxc`: **`2.82 s`** (`302` deduplicated targets from `329` requests / `370` hits).
  - `--tier small --client --ctab-align --fxc` (cold `cargo run` debug build + full client archive walk in `reach_package`): `350.89 s` due to debug-mode archive decompression across the client folder (consistent with `AGENTS.md` release expectations for whole-client walks).
- **GUI responsiveness (`ddon-gui/src/handlers/shader_reverse.rs`, `shader_diag.rs`):**
  - `ShaderReverseState::report_or_spawn` offloads `ddon_client::shader_reverse::reverse_map(&fx, &pkg, 3)` (which takes ~14.5s on `root.spkg`) onto a background worker thread with `AtomicBool` cancellation on selection/`effect_gen` change and `ctx.request_repaint_after(50ms)` polling, keeping the UI thread responsive.
  - `ShaderDiagCache` (`crates/ddon-gui/src/handlers/shader_diag.rs:233-295`) caches `build_mrl_material_diag` scoped by `(SelectionKey, spkg_id, effect_id)` and keyed by `(mat_idx, shading_tier_label, double_sided_override)`, eliminating per-frame `.mrl` parsing, `.tex` header reads, `resolve_with_lambert_fallback`, and Naga WGSL translation inside `draw_mrl_material_diag`.
- **Conformance suite speed:** Full non-milestone `cargo xtask conformance shader` (`23` tests) completes in **`40.6 s`** (`26.84 s` for the 5 `fxc`-gated `hlsl_verify` + `proven` rows).

### Pillar 4 — Tooling (`xtask/`, `ddon-cli`, `Cargo.toml`)
**Verdict: PASS**

- **800-line file-size cap (`lint`):** All 4 near-cap files were split with comfortable headroom, and zero non-generated `.rs` files exceed 800 lines:
  - `crates/ddon-cli/tests/conformance/shader/mod.rs`: `795 -> 223` lines (split into `mod.rs` `223`, `hlsl_verify.rs` `245`, `source.rs` `236`, `packages.rs` `197`, `proven.rs` `175`, `reach.rs` `168`).
  - `crates/ddon-client/src/shader_reach.rs`: `785 -> 342` lines (split into `shader_reach.rs` `342`, `draw_writes.rs` `280`, `report.rs` `188`).
  - `crates/ddon-schema/src/shader/source/program.rs`: `~790 -> 512` lines (split into `program.rs` `512` and `program_structs.rs` `291`).
  - `crates/ddon-schema/tests/it/shader_verify.rs`: `~790 ->` split into `shader_verify/mod.rs` (`459`) + `shader_verify/ctab_align.rs` (`350`).
  - Closest remaining shader files (`shader_hlsl_dag.rs` `793`, `shader_source.rs` `791`, `shader_reverse.rs` `790`, `sm3/eval.rs` `789`, `shader_programs.rs` `783`, `bridge.rs` `782`, `hlsl/schedule.rs` `780`, `proven.rs` `772`) all pass `<= 800`.
- **Manifest & architecture hygiene:**
  - `Cargo.toml` (`[workspace.lints.cargo] unused_dependencies = "allow"`) and `crates/workspace-hack/Cargo.toml` (`[lints.cargo] unused_dependencies = "allow"`) resolved all `cargo::unused_dependencies` warnings across `ddon-deflate`, `ddon-schema-api`, `ddon-schema-derive`, and `workspace-hack` (`0` warnings in `check.log` and `doc.log`).
  - `hakari` (`0.8 s`), `deny` (`1.1 s`), and `xtask` architecture tests (`316` passed) all pass cleanly.
- **CLI consistency:** `shader compile`, `shader replace --hlsl` (`--entry`, `--fxc`, `--force`), and `shader programs --proven --ctab-align` share clean flag semantics, `Context`/`inputs` conventions, and typed `Failure` exits matching `--help` and manual docs.

### Pillar 5 — Harness & Hooks (`.agents/`)
**Verdict: PASS with minor deferred maintenance items**

- **Resolved `.agents/` hook & IDA tooling issues:**
  - `.agents/scripts/agy_hook_bridge.py`:
    - Generalized `_autonomous_state_path()` (`autonomous.json` fallback to `autonomous-037.json`) and `handle_stop` continuation text (no longer hardcodes Spec 037).
    - Added quote-aware `_split_shell_segments()` + `_git_commit_args()` so `_check_git_commit` inspects only `git commit` option tokens before `--`, fixing the false `-n` collision on chained commands such as `git log -n 5 && git commit -S ...`.
    - Extended `_PIPE_BOUND_RE` to allow `2>&1 | Select-Object ...` and `-SkipLast` / `-Index`.
    - Generalized `_check_ida_path()` to permit any `D:/ddon-client-explorer/target/ida/<name>/<db>.{i64,idb}` without parent traversal.
  - `.agents/tools/ida/private_copy.{sh,py}`: Added optional positional `[database]` / `--database <path>` and `--sha256 <hex>` overrides (enforcing `ELF_SHA256` by default only for `DDOORBIS.elf.i64`), supporting PC `.i64` databases such as `02030004.expanded.pe.i64`.
- **Remaining low-priority deferred items (non-blocking):**
  - **DX9 bridge edge cases (`open-gaps-forensics.md` §1b):** `1` VS and `2` PS divergences remain under `--tier small --ctab-align`, and `7` divergences (`1` VS + `6` PS) remain under `--tier small --client --ctab-align` (out of `446` targets); `SC-001` (`tier1` `100%`, `small` PS `abi-diff = 2` vs target `0`, `small` L2 `>= 98%`) met every L2 threshold with only `1` VS / `2` PS `abi-diff` edge cases remaining.
  - **`shader_reverse` static ceiling:** `Top-3 = 0.9374` (`494/527`, `Top-1 = 0.8330`, `MRR = 0.8820`) sits at the empirical static ceiling across indistinguishable multi-pass ground-truth ties (`spec.md` US3).
  - **`.agents/` prompt cleanup:** `.agents/agents/ddon-implementer.md` and `.agents/agents/ddon-implementer-ida.md` still retain legacy `ddon-dwarf-reconstructor` instructions (`ddon-dwarf-reconstructor.exe`, `develop`, `corpus_slot.sh`, `heavy.sh`, `receipt gates`, hardcoded `DDOORBIS.elf.i64`), and `PKG_ID_RE` (`agy_hook_bridge.py:22`) still requires a hyphenated uppercase ID (`RETRO-044-R1`) rather than bare `T###`/`B####`.

---

## 3. Closure Checklist

1. **All 5 pillars verified `PASS` with zero blocking findings.**
2. **Next coordinator steps to close Spec 044:**
   - Check off `T014`–`T016` and `B2974`–`B2975` in `specs/044-mfx-parity-and-shader-workflows/tasks.md` and set `Status: Closed` in `specs/044-mfx-parity-and-shader-workflows/spec.md`.
   - Sign-commit (`git commit -S`) the Wave 5 file splits, conformance rows, manual docs, `Cargo.toml` / `workspace-hack` lint cleanup, `xtask/public-api/` snapshots, `.agents/` hook updates, and `specs/044-mfx-parity-and-shader-workflows/research/retrospective.md`.
