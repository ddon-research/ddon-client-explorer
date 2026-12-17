# Spec 043 Retrospective & 5-Pillar Revalidation (`043-hlsl-recompilation-accuracy`)

**Spec:** `specs/043-hlsl-recompilation-accuracy/` (`spec.md`, `plan.md`, `tasks.md`)  
**Date:** 2026-12-17  
**Scope:** End-of-spec retrospective (`T015` / `B2962` / `RETRO-043`) and 5-pillar revalidation across documentation, tests, performance, tooling (`xtask`), and harness/hooks (`.agents/`).

---

## 1. Executive Summary & Measured Outcomes

Spec `043` executed across Waves 0–4 (`T001`–`T015`, `B2949`–`B2963`), replacing raw first-mismatch token diffs and blind 24-preset `.mfx` guessing with a 4-layer verification engine (**L1** compile/ABI, **L2** pure-Rust 2×2-quad SM3 semantic equivalence, **L3** section-split canonical multi-diff, **L4** informational token/byte parity), a per-block def-use DAG decompiler, Capcom's 6 DX9 bridge transforms, and CTAB/`SHADER::resources` reverse mapping.

| Metric / Outcome | Baseline (Pre-043 / Wave 1) | Spec 043 Result | Source / Verification |
|---|---:|---:|---|
| `launcher.spkg` L1 Compile + ABI (`36` programs) | `36 / 36` (`100.0%`) | **`36 / 36` (`100.0%`)** | `baseline-forensics.md` §5–§7; `hlsl_verify` (`0` ABI diffs) |
| `launcher.spkg` L2 Semantic Equivalence | `36 / 36` (`100.0%`) | **`36 / 36` (`100.0%`)** | `hlsl_verify` (`shader_hlsl_launcher_l1_l2_equivalent`) |
| `root.spkg` L1 Compile + ABI (`3,104` programs) | `3,104 / 3,104` (`100.0%`) | **`3,104 / 3,104` (`100.0%`)** | `baseline-forensics.md` §7 (`0` ABI diffs) |
| `root.spkg` L2 Semantic Equivalence | `3,020 / 3,104` (`97.3%`, `84` `fxc` miscompiles) | **`3,104 / 3,104` (`100.0%`)** | `baseline-forensics.md` §6–§7 (`0` diverged, `0` eval errors) |
| `root.spkg` L3 Canonical + Def-Layout + Identical | `342 / 3,104` (`11.0%`) | **`873 / 3,104` (`28.1%`)** | `baseline-forensics.md` §7 (`canonical-equivalent`: `39 -> 469`, `12.0x`) |
| `root.spkg` L3 `total-instr-delta` | `+6,167` (Wave 2a) / `+3,955` (Wave 1) | **`+1,165` (`-81.1%` vs Wave 2a)** | `baseline-forensics.md` §7 (`instruction-identical`: `277 -> 329`) |
| `.mfx` → `root.spkg` `--proven --tier small` PS | `2 / 246` L4, `15 / 246` L2, `224` ABI diff | **`54 / 248` L4 (`27.0x`), `99 / 248` L2 (`6.6x`), `47` ABI diff** | `baseline-forensics.md` §9 (`0` compile failures) |
| `.mfx` → `root.spkg` `--proven --tier tier1` PS | `1 / 3` L4, `1 / 3` L2, `1` ABI diff | **`3 / 3` (`100.0%`) L4 & L2 (`0` ABI diff, `0` instr delta)** | `baseline-forensics.md` §9 |
| `shader reverse` (`root.spkg` + `DDOShaderPackage.mfx`) | Unmapped (`0`) | **`6,738 / 6,738` mapped, `134,552 / 134,552` resources** | `Top-1 = 0.7989 (421/527)`, `Top-3 = 0.9374 (494/527)`, `MRR = 0.8650` |

### Key Architecture & Research Deliverables
- **Wave 0 (`T001`–`T003`):** `baseline-forensics.md` (compiler speed/flag forensics + `def`-masking proof showing `155/157` `the operands of def` diffs masked real body diffs), `hlsl-decompiler-eval.md` (evaluated `AndresTraks/HlslDecompiler` `.NET 10.0.405` on 5 shaders, adopting `sincos` scale division, `rep + breakc`, and block-scoped DAG while rejecting unbounded output inlining), and `pc-ida-shader-audit.md` (private-copy `idalib` audit of `02030004.expanded.pe.i64` confirming `sShader2::convertToHLSL` stripped and recovering `ReferenceFunction` + deferred pass `12/13/15/17` / `0x4000` rules).
- **Wave 1 (`T004`–`T006`):** `sm3::canonical` (fixing `Instruction::predicated` comparison omission, separating ABI / `def` / body, full multi-diff buckets) + `sm3::eval` (pure-Rust 2×2-quad SM3 VM + analytic mock samplers, immediately uncovering `84` genuine `fxc` miscompilations in `root.spkg`: `79` wind-loop `break_ne -c0.y, -c0.y` bugs and `5` `/Od` `VFACE` `cmp` miscompilations).
- **Wave 2 (`T007`–`T009`):** Eliminated all `84` L2 miscompilations (`100.0%` L1+L2 across `3,140` shaders), built per-basic-block def-use DAG + loop induction + `mova` `round()` + `class == 2` matrix indexing (`hlsl/{dag,dag_emit,induction,annot}.rs`), and added `--effect <mfx>` comment enrichment with verified `hlsl.json` byte invariance.
- **Wave 3 (`T010a`, `T010`–`T012`):** Distilled official HLSL/DX9/FXC rules into `hlsl-spec-notes.md` from `116k+` converted lines under `D:\research\hlsl-docs\`; built `--proven` table-driven `.mfx` → `root.spkg` harness; derived & implemented all 6 Capcom DX9 bridge transforms (`dx9-bridge-transforms.md`, `bridge*.rs`); implemented `ddon_client::shader_reverse` + `Effect::reference_functions` + `MaterialHit::tex_choices`.
- **Wave 4 (`T013`–`T015`):** Added fast non-milestone conformance tests (`crates/ddon-cli/tests/conformance/shader/hlsl_verify.rs`), synchronized `docs/manual/{features/shaders.md,reference/commands.md}`, ran `cargo xtask check`, `cargo xtask doc`, `cargo xtask conformance shader`, `cargo xtask site`, and `zensical build --strict --clean`.

---

## 2. Five-Pillar Revalidation Audit

### Pillar 1 — Documentation (`docs/`, `AGENTS.md`, `specs/043-*`)
**Verdict: PASS with 1 minor sync recommendation**

- **Live checks run:**
  - `cargo xtask site` passed cleanly:
    - `xtask: site: glossary: 131 hover forms of 34 terms`
    - `xtask: site: draw.io: 12 diagrams paired, fresh, in the palette and embedded`
    - `xtask: site: internals: no page names a work item, a plan or a date`
    - `xtask: site: data links: unavailable (no --data-docs folder; the client data site's pages are not checked)`
  - `uv run --project tools/docs --locked zensical build --strict --clean -f zensical.toml` passed cleanly: `No issues found`, **`54 of 54 pages`** built in **`1.24s`**.
  - `cargo xtask doc` (`target/tmp/wave4-doc.log` & `task-668.log`) passed with **`0` rustdoc warnings** (`RUSTDOCFLAGS="-D warnings"`) across all workspace crates and passed `cargo public-api -p <crate> --all-features -sss` for all 9 published crates.
- **Manual page review:**
  - `docs/manual/features/shaders.md` (`119` lines) and `docs/manual/reference/commands.md` (`81` lines) accurately document all 8 `shader` subcommands, L1–L4 verification layers in `hlsl.json`, `--effect`, `--proven`, `shader reverse`, and GUI **Inspector** integration in present tense with zero provenance or history language.
  - **Gap found (`docs/manual/how-to/inspect-and-translate-shaders.md`, lines 17–38):** This companion how-to page was not updated in Wave 4. Line 24 still describes `hlsl.json` as recording only `byte_identical`, `instruction_identical`, `differs`, `compile_failed`, or `refused` (omitting L1–L4, `unavailable`, `--effect <mfx>`, `--program <n>`, `CTAB` `creator`/`flags`), and §2 omits `shader programs --proven` (`proven.json`) and `shader reverse` (`reverse.json`).

### Pillar 2 — Tests (`crates/*/tests/`)
**Verdict: PASS**

- **Unfiltered `cargo xtask check` (`task-668.log`):**
  - `schemas`: `0.5 s` (ok)
  - `hakari`: `1.0 s` (ok)
  - `lint`: `44.5 s` (ok — `rustfmt --check`, `clippy --workspace --all-targets --locked -- -D warnings`, `ast-grep test` `15 passed`, `ast-grep scan` with only pre-existing allowlists)
  - `deny`: `1.6 s` (ok)
  - `xtask-tests`: `4.3 s` (ok — `108` unit + `316` architecture tests)
  - `coverage`: `271.6 s` (ok — **`6,905 passed; 0 failed; 55 ignored`** across workspace tests and doctests without client folder; workspace line coverage **`84.3%` (`111,831 of 132,696` lines)**, well above the 80% floor: `ddon-schema` `87.6%` (`27,749/31,685`), `ddon-client` `85.7%` (`10,831/12,632`), `ddon-cli` `81.8%` (`8,801/10,762`), `ddon-export` `82.6%` (`22,541/27,288`), `ddon-gui` `81.4%` (`30,434/37,411`), `ddon-render` `89.2%` (`5,734/6,425`)).
- **Non-milestone `conformance shader` (`task-668.log` & direct rerun):**
  - `cargo xtask conformance shader` ran `20 of 294` conformance tests in **`32.0 s`** (`19 passed; 0 failed; 2 ignored` milestone rows in `ddon-cli`, `1 passed` in `ddon-export`).
  - Direct re-verification of `cargo test -q --locked -p ddon-cli --test conformance -- shader::hlsl_verify --nocapture` (`DDON_CLIENT_DIR=D:\DDON_02030004\nativePC`, `DDON_FXC=...10.0.26100.0\x64\fxc.exe`) passed **`3 / 3` in `5.69 s`** (`6.05 s` command wall time):
    1. `shader_hlsl_launcher_l1_l2_equivalent`: `36` programs, `0` ABI diffs, `36` L2 equivalent.
    2. `shader_hlsl_root_sample_l1_l2_and_effect_invariant`: `24` programs, `0` ABI diffs, `24` L2 equivalent, `--effect` `hlsl.json` byte-for-byte invariant + `CBSkinning__packed0` / `SSPoint__tMatrixMap` / `// inputs:` comment verified.
    3. `shader_reverse_root_maps_all_and_validates_tier1`: `6,738/6,738` mapped, `134,552/134,552` resources resolved, Tier-1 validation `Top-3 = 0.8571` (`>= 0.80` gate; note `Top-1 = 0.0000`, `MRR = 0.4286` on Tier-1's `TMaterialVelocity`/`TMaterialNull` subset vs `Top-1 = 0.7989`, `Top-3 = 0.9374`, `MRR = 0.8650` across all `527` `small` ground-truth hits).
- **`#[cfg(test)]` in `src/`:** Verified via `rg` — only the 3 pre-existing allowlisted files in `.ast-grep/allow/no-test-module-in-src.txt` (`ddon-schema/src/dti.rs`, `ddon-schema-api/src/{bytes,float}.rs`) remain; `0` new `#[cfg(test)]` blocks added.

### Pillar 3 — Performance
**Verdict: PASS**

- **`D3DCompiler_47` vs `D3DCompiler_43`:** Defaulting to Windows Kits `10.0.26100.0` `D3DCompiler_47` yields a measured **`12.7x` speedup** (`2.08s` vs `26.42s` on the first `20` `root.spkg` programs) with `100%` (`36/36`) `launcher.spkg` and `98.3%` (`59/60`) `root.spkg` instruction parity.
- **Two-level deduplication in `shader programs --proven`:** Measured live on the debug binary against `DDOShaderPackage.mfx` + `root.spkg` (`--tier small`, `302` targets / `651` unique `(stage, program_index, hlsl_sha256)` hashes):
  - Without `--fxc`: **`1.61 s`** (`Measure-Command` in debug build).
  - With `--fxc` (`10.0.26100.0`): **`2.37 s`** (`Measure-Command` in debug build).
- **Conformance & DAG sweep runtimes:**
  - `shader::hlsl_verify` (`3` tests, `60` `fxc` compilations + `6,738` reverse mappings): **`5.69 s`** (`6.05 s` wall time).
  - Full non-milestone `cargo xtask conformance shader` (`20` rows): **`32.0 s`**.
  - Pure-Rust `sm3::eval` + `sm3::canonical` + `hlsl::dag` executes with `0` eval errors across all `3,140` client programs (`STEP_LIMIT = 65_536`).

### Pillar 4 — Tooling (`xtask/`, `crates/ddon-cli/`)
**Verdict: PASS with minor cleanup opportunities**

- **Architecture & API gates:**
  - `xtask/architecture/crates.tsv` & `externals.tsv` (`316` architecture tests in `xtask-tests`) pass with zero boundary violations; all new SM3 evaluator, canonicalizer, DAG, and DX9 bridge code stayed inside pure `ddon-schema` with zero new third-party dependencies.
  - `ast-grep` rules (`no-provenance-in-comments` allowlist empty at `0` files; `no-test-module-in-src` at `3` pre-existing files; `conformance-walk-is-milestone` at `3` pre-existing files) all pass.
  - `cargo xtask doc` (`public-api --check`) passes across all 9 published crates (`xtask/public-api/*.txt`).
- **800-line file-size pin (`lint`):** All Spec `043` `.rs` files pass `<= 800` lines, though 3 files sit close to the cap:
  - `crates/ddon-cli/tests/conformance/shader/mod.rs`: **`795 / 800` lines** (5 lines of headroom — prime candidate to split on next conformance addition).
  - `crates/ddon-schema/tests/it/shader_hlsl_dag.rs`: **`771 / 800` lines**.
  - `crates/ddon-client/src/shader_reach.rs`: **`758 / 800` lines** (plus `hlsl/schedule.rs` `746`, `shader/source/program.rs` `744`).
- **Manifest warnings observed in `task-668.log` & `wave4-doc.log`:**
  - `crates/ddon-deflate/Cargo.toml:18` and `crates/ddon-schema-derive/Cargo.toml:25` emit `warning: unused dependency workspace-hack` during `cargo doc` and `cargo test -p xtask` (and `crates/workspace-hack/Cargo.toml` emits `10` `unused dependency` warnings in single-crate/doc invocations). Removing `workspace-hack` from crates with zero/proc-macro shared deps or suppressing `unused-dependencies` on `workspace-hack` itself would eliminate build-log noise.
- **CLI ergonomics:** `shader hlsl` (`--effect`, `--program`, `--log`), `shader programs` (`--proven`, `--tier`, `--techniques`, `--passes`, `--client`), and `shader reverse` (`--validate-tier`, `--client`, `--top-k`, `--unhashed-only`, `--program`) are cleanly wired and consistent with `--help` and manual docs.

### Pillar 5 — Harness & Hooks (`.agents/`)
**Verdict: PASS with concrete `.agents/` hygiene improvements identified**

- **What Spec 043 execution proved:**
  - Sequential single-implementer waves (`Wave 0` parallel read-only researchers -> `Wave 1–3c` sequential `ddon-implementer` -> adversarial reviewer -> `ddon-editor`) with `Model: "flash"` coordination caught **17+ real bugs** before landing (`84` `fxc` miscompilations surfaced by Wave 1 `sm3::eval`, `6` RAW/induction edge cases in Wave 2b DAG, `7` bridge edge cases in Wave 3b, `3` reverse-mapping/CBuffer exemption fixes in Wave 3c).
  - `DDON_FXC` env override, `SPEC_RETRO_KEYWORDS` / `retrospective.md` close gate (`.agents/scripts/agy_hook_bridge.py:24, 602-621`), and `C:\ddon-dwarf-reconstructor-rust` isolation worked reliably throughout.
- **Observed harness / hook edge cases & stale artifacts:**
  1. **`cargo xtask doc|release-check` redirection rule (`agy_hook_bridge.py:502-506, 870-874`):** `_PIPE_BOUND_RE` requires `| Select-Object -First|-Last` or file redirection (`*> <log>`), and rejects `2>&1` because `&` terminates `[^\s|&;]+`; meanwhile `>` alone misses `xtask` stderr in PowerShell, making `*> <log>` mandatory. Allowing `2>&1` or `2>&1 | Select-Object` in `_PIPE_BOUND_RE` prevents needless retries.
  2. **`-n` collision in `git commit` guard (`agy_hook_bridge.py:536-539`):** `if re.search(r"(?:--no-verify\b|-n\b)", surface):` matches `-n` anywhere in `surface` whenever `git ... commit` is present, falsely rejecting chained commands like `git log -n 5 && git commit -S ...` or commit messages mentioning `-n` (even though line `856` explicitly tells agents to add `-n <N>` to `git log`). Scope the check to `git commit` option tokens before `-m`/`--`/`;`/`&&`.
  3. **Hyphenated `Role` ID regex (`agy_hook_bridge.py:21, 686-688`):** `PKG_ID_RE` (`\b([A-Z][A-Z0-9]{1,}(?:-[A-Z0-9]+)+)\b`) requires a hyphenated uppercase ID (e.g. `RETRO-043`), so spawning a subagent with only `T015` or `B2962` in `Role` is denied. Either allow `\b(?:T\d{3}|B\d{4})\b` or document the `RETRO-043` convention in coordinator rules.
  4. **Stale `ddon-dwarf-reconstructor` / `Spec 037` remnants in `.agents/`:**
     - `agy_hook_bridge.py:19, 789-792` (`handle_stop`) still references `autonomous-037.json` / `[autonomous-037]`.
     - `.agents/agents/ddon-implementer.md` and `.agents/agents/ddon-implementer-ida.md` still carry stale reconstructor instructions (`ddon-dwarf-reconstructor.exe`, `DWARF facts`, `develop`, `corpus_slot.sh`, `heavy.sh`, `receipt gates`, `DDOORBIS.elf.i64`).
     - `.agents/tools/ida/private_copy.sh` and `private_copy.py` hardcode `DDOORBIS.elf.i64` (Season 2 PS4 ELF) instead of accepting an explicit database/SHA target for PC `.i64` databases such as `02030004.expanded.pe.i64`.

---

## 3. Actionable Recommendations

### Before Closing Spec 043
1. **Sync `docs/manual/how-to/inspect-and-translate-shaders.md` (small doc edit, recommended before close):** Update lines 17–38 to reflect L1–L4 `hlsl.json` verdicts, `--effect <mfx>`, `--program <n>`, `shader programs --proven`, and `shader reverse` so all three shader documentation pages agree, then re-run `cargo xtask site` + `zensical build --strict --clean -f zensical.toml`.
2. **Commit Wave 4 artifacts and close Spec 043 (`T013`–`T015`):** Check off `T013`–`T015` / `B2961`–`B2962` in `tasks.md`, set `Status: Closed` in `spec.md`, and sign-commit the Wave 4 conformance tests, manual docs, and `retrospective.md`.

### Deferred / Next-Spec Follow-Up Backlog
- **DX9 Bridge completeness (`root.spkg` L4/L2):** Investigate `CTAB` struct/cbuffer declaration ordering & `row_major` packing diffs (`0140_vs`, `1748_ps`), plus the remaining 7 `encode_targets` indices (`{1, 2, 3, 7, 8, 11, 13}`) and 7 unobserved `PC_DECODE_MODES`.
- **Code & manifest hygiene:** Split `crates/ddon-cli/tests/conformance/shader/mod.rs` (`795/800` lines) before adding more shader conformance tests; clean up `workspace-hack` unused-dependency warnings on `ddon-deflate`, `ddon-schema-derive`, and `workspace-hack`.
- **`.agents/` cleanup:** Update `.agents/agents/ddon-implementer{,-ida}.md` to match `ddon-client-explorer` workflows, remove `autonomous-037` hardcoding from `agy_hook_bridge.py`, fix `-n` / `2>&1` / `PKG_ID_RE` hook edge cases, and generalize `.agents/tools/ida/private_copy.py` for PC `.i64` databases.
