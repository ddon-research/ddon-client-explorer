# Spec 037 C1 Efficiency Retrospective

Generated 2026-12-09 (read-only). Covers Spec 037 (`ddon-client-explorer`, `2026-11-28..2026-12-09`) across `C:\ddon-dwarf-reconstructor-rust` (`1fcc831f`) and `D:\ddon-client-explorer` (`7aaaab2`).

**Supporting outputs (in this directory):**
- [retro-037-c1.md](file:///C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/c1-efficiency-retro/retro-037-c1.md) — `ddon-harness-orchestration retro` report (`2026-11-30..2026-12-09`, 76/76 metrics)
- [ledger-037-c1.jsonl](file:///C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/c1-efficiency-retro/ledger-037-c1.jsonl) — isolated ledger row (repository `specs/efficiency-ledger.jsonl` left untouched)
- [audit-037.txt](file:///C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/c1-efficiency-retro/audit-037.txt) — `retro audit --since 2026-11-30` breakdown (125,868 rows, 763 agents)
- [measure_inventory.py](file:///C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/c1-efficiency-retro/measure_inventory.py) & [inventory.txt](file:///C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/c1-efficiency-retro/inventory.txt) — Python script audit and Spec 037 `research/` file census

---

## 1. Executive Summary

1. **Dual-harness spend:** On Claude Code (`2026-11-30..2026-12-09`), Spec 037 subagents accounted for **211 of 763** audited agents, **269.3 h** wall time (`98.8 h` / **36.7%** mechanical), and **$1,693.78** list (`$140.29` mechanical) out of **$7,088.3** total window spend (`retro-037-c1.md`). On Antigravity (`agy_telemetry.py --markdown`), priced spend totals **$520.73** across `529` sessions (`29,364` turns, `94.1%` cached), with **$130.55** attributed to `037` (`37` sessions, `7,389` turns) and **$324.38** (`454` sessions) unattributed — plus **18,528 turns / 2.31 B tokens** unpriced as `model = "unknown"`.
2. **Disk & target-directory hygiene became a critical blocker:** Unbounded per-worktree `CARGO_TARGET_DIR` folders (`12–46 GB`) and `cargo-llvm-cov` `llvm-cov-target` caches (`25–65 GB`) filled `D:` (`98%` full, `18 GB` free on `12-02`), `F:` on MorphoServer (`1.2 GB` free on `12-07`), and `C:` (`0 GB` free during parallel waves). Fixed target slots (`target-slot-1`/`2`), `llvm-cov-target` purging, and `agy_hook_bridge.py` disk-floor hooks (`60/30/25 GB` on `C:`, `25/15 GB` on `D:`) stabilized `C:` (`253.2 GB` free) and `D:` (`51.6 GB` free).
3. **Output/token hygiene & context discipline:** Coordinator context reached `324.7k` median / `516.9k` max at landings (`591` coordinator responses `> 500k`; `5,167` subagent turns `> 300k`; `691` `Edit` `"File has not been read yet"` failures). Landed `ddon-token-efficiency` hooks in `agy_hook_bridge.py` (`pre-efficiency-command`, `pre-efficiency-read`, `pre-efficiency-poll`, `PreInvocation` context watch) and `coverage.rs -- --quiet` (`332c05f`) closed bare 7k-line dumps, though two hook gaps remain (`pre-read` and `pre-call-mcp-tool` ignore `guard_read`/`guard_ida` exit codes).
4. **Remote SSH `agy` delegation & milestone gates:** NanoPi (`7.7 GiB` RAM, aarch64) and MorphoServer (Ryzen 4-thread, archives-only `F:\DDON_02030004`) unlocked autonomous Wave 2 throughput (`26/29` autonomous workstreams done, `832` commits / `349` merges in `ddon-client-explorer`, `297/297` editable classes), after solving non-login `PATH`, CRLF stripping, NanoPi build-job OOM limits, and keeping `conformance` on Local PC. Final milestone runs caught 4 stale conformance floors (`xfs.rs`, `xfs_readability.rs`, `gui_deps.rs`) and `release-check` caught an MSRV `1.89` `let`-chain incompatibility plus the yanked `serde 1.0.229`.
5. **Python tooling & Spec 037 cleanup:** `agy_hook_bridge.py` (`898` lines, runs on every tool call/turn) and `agy_telemetry.py` (`1,072` lines, outgrown script) are the two clear Rust port candidates for `tools/ddon-harness-orchestration`. At `spec close 037`, **~7,642+** ephemeral files (~85–90 MiB, including `6,281` `.hlsl`/`.vso`/`.pso` shader dumps) under `research/scripts/**`, `research/<topic>/scripts/**`, and `87` stray scripts outside `scripts/` can be deleted cleanly via `git rm --pathspec-from-file` with zero broken doc/tool links.

---

## 2. Measured Baseline (`retro`, `retro audit`, `agy_telemetry`, Explorer Git)

### 2.1 CLI Invocation Note (`ddon-harness-orchestration retro`)
- `main.rs:10` reads `args().nth(1)` as the hook/subcommand name (`--repo ... retro` falls through to `stdin().read_to_end(&mut input)` and hangs). The subcommand MUST come first (`ddon-harness-orchestration.exe retro --repo ...`), and `retro` accepts `-h` rather than `--help`.
- Running `retro --since 2026-11-30 --until 2026-12-09T23:59:59+01:00 --label "037-c1" --spec 037 --repo C:\ddon-dwarf-reconstructor-rust --out ...\retro-037-c1.md --ledger ...\ledger-037-c1.jsonl --replace` completed in **1m32s** (`76/76` metrics, `0` unavailable). `retro audit --since 2026-11-30` completed in **10s**.

### 2.2 Claude Code Window Metrics (`2026-11-30..2026-12-09`)
Note: `retro` and `retro audit` read Claude Code transcripts across all specs active in the window (`034`, `036`, `037`, `039`). Spec `037` rows are isolated via `audit-037.txt` (`" 037 "` descriptions).

| Scope / Metric | Measured Value | Source |
| --- | ---: | --- |
| Window total spend (all specs) | **$7,088.3** (`$5,719.4` subagents, `19.3%` coordinator) | `retro-037-c1.md` |
| Window subagents / turns / agent-hours | `847` agents / `92,252` turns / `1,098.9 h` | `retro-037-c1.md` |
| Window context (subagent first / peak p50 / p90) | `30.3k` / `201.9k` / `324.5k` (`5,167` turns `> 300k`) | `retro-037-c1.md` |
| Coordinator context at breaks (p50 / max / `>500k` turns) | `324.7k` / `516.9k` / `591` turns (`50` compactions) | `retro-037-c1.md` |
| Subagent waste (`refused_pct` / `failed_pct` / probes) | `2.267%` / `2.010%` / `725` probes (`$75.3`) | `retro-037-c1.md` |
| Re-read share (`file_reads` / `rest` / `thinking` / `first_req` / `write`) | `36.2%` / `20.5%` / `19.2%` / `17.2%` / `6.8%` | `retro-037-c1.md` |
| **Spec 037 Claude Code subagents (audited)** | **211 agents** (`133` impl, `11` impl-ida, `36` res, `19` res-ida, `10` plan, `1` plan-ida, `1` editor) | `audit-037.txt` (`inventory.txt`) |
| **Spec 037 Claude Code wall / mechanical / cost** | **269.3 h** wall, **98.8 h** mechanical (**36.7%**), **$1,693.78** list (`$140.29` mech) | `audit-037.txt` (`inventory.txt`) |
| Explorer repo (`D:\ddon-client-explorer`, `>= 2026-11-28`) | **832 commits** (`349` merges); `174/184` `### plan-*` done; `297/297` editable | `git log`, `tasks.md` |

Top Claude Code `037` cost/mechanical outliers (`retro-037-c1.md`, `audit-037.txt`):
- `037 FOUNDATION-1`: `$35.92`, `494` responses, `366.2k` peak, `5.6 h` wall
- `037 DEFLATE-PORT-1`: `$30.03`, `435` responses, `366.5k` peak, `5.9 h` wall (`88` min mechanical / `34%`)
- `037 REGIONS-MONTAGE-1`: `$25.22`, `5.9 h` wall (`2.3×` budget overrun, `4.7 h` work), `110` min mechanical
- `037 GUI-RESOLVE-1`: `189` min mechanical of `208` min wall (**91%** mechanical, `$6.55`)
- `037 CONFORMANCE-SPEED-2`: `121` min of `141` min (**86%**); `037 M-295-1`: `90` min of `105` min (**86%**)

### 2.3 Antigravity Telemetry & Autonomous Wave State
From `python -X utf8 -I .agents/scripts/agy_telemetry.py --markdown` and `target/orchestration/*.json`:

| Spec / Host | Theoretical USD | Sessions | Turns | Input Tokens | Cache Reads | Output Tokens | Cached % |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `037` | **$130.55** | 37 | 7,389 | 71,010,131 | 1,161,478,199 | 5,771,895 | 94.2% |
| `035` / `036` / `039` | `$20.79` / `$23.84` / `$21.17` | 13 / 16 / 9 | 561 / 597 / 462 | 18.77 M | 261.68 M | 1.66 M | 92.7–93.8% |
| `unattributed` | **$324.38** | 454 | 20,355 | 162,697,616 | 2,568,838,582 | 21,075,571 | 94.0% |
| **All priced** | **$520.73** | **529** | **29,364** | **252,480,817** | **3,991,992,777** | **28,509,525** | **94.1%** |
| **Unpriced (`unknown`, `local`)** | unpriced | — | **18,528** | \multicolumn{3}{c}{`2,311,438,957` total tokens omitted per `route_prices.toml`} | — |

Model/host breakdown (priced):
- `local`: `gemini-4-hydrogen-high` (`$327.33`, 7,902 turns), `gemini-4-neon-high` (`$172.02`, 2,400 turns), `gemini-4-argon-high` (`$10.55`, 216 turns), `gemini-3.8-flash-high` (`$1.11`, 122 turns).
- `MorphoServer`: `gemini-4-neon-high` (`$5.10`, 103 turns), `gemini-4-hydrogen-high` (`$1.54`, 18 turns).
- `nanopi`: `gemini-4-neon-high` (`$3.09`, 75 turns).

Autonomous orchestration state (`autonomous-037.json`, `agy-sessions.json`, `agy-remotes.json`, `agy-remote-usage.json`):
- `autonomous-037.json` (`enabled: false`, `milestone_verified: true`, `lead: "297 of 297"`): `29` workstreams (`26` `done`, `3` `implementing`: `c1-review-fixes-1` local, `spec037-worthwhile-1` MorphoServer, `docs-c1-1` nanopi).
- `agy-sessions.json`: `27` tracked local sessions, all attributed `037`.
- **Telemetry staleness observed:** `agy-remote-usage.json` was last synced `2026-12-08T23:08:16+01:00` (only `4` remote sessions), because `--board-merge` calls `compute_agy_spend(sync_remotes=False)`. `agy-remotes.json` still lists `PERF-MEDIA-EXPORT-1` and `DEPS-COVERAGE-1` as `"status": "working"` despite both merging (`4fe0987`, `66af61a`) and showing `"done"` in `autonomous-037.json`.

---

## 3. Antigravity Hooks & Guard Audit (`.agents/hooks.json`, `agy_hook_bridge.py`)

`.agents/hooks.json` configures two hook groups routed through `.agents/scripts/agy_hook_bridge.py` (`898` lines):
1. `ddon-orchestration-guards`: delegates `run_command` (`guard_bash`, `guard_role_commit`, `seed_worktree`), `edit_file|write_file` (protects `tools/orchestration/*.sh` and coordinator files in worktrees), `read_file` (`guard_read` on `.md`), `invoke_subagent` (`guard_agent` + `C: < 30 GB` disk check + `pending:*` tracking), `call_mcp_tool` / `.*open_database` / `.*save_database|.*close_database` (`guard_ida`), `SessionStart` (`session_state start`), `Stop` (`audit_hook stop` + autonomous continuation check).
2. `ddon-token-efficiency`:
   - `pre-efficiency-command`: enforces `C: >= 25 GB` / `D: >= 15 GB` for `cargo`/`rustc`/`git worktree add`; blocks unbounded `rg` (needs `-m`/`-l`/`-c`/pipe cap), recursive `fd`/`Get-ChildItem` (needs `-Depth 0|1`/`--max-results`), unbounded `git log` (needs `-n`/range), verbose `cargo test` (needs `-q`/`-- --quiet`/redirect), and unredirected `cargo xtask release-check|doc`.
   - `pre-efficiency-read`: caps reads of `.system_generated/steps/*/output.txt`, `.system_generated/tasks/*.log`, and `> 20 KB` `.log`/`.jsonl` files to `<= 250` lines.
   - `pre-efficiency-poll`: enforces 60 s cooldown on `manage_task(Action="status")`.
   - `pre-invocation-context` (`PreInvocation`): checks disk every invocation (`C: < 60 GB` / `D: < 25 GB` warning, throttled per 5 invocations) and context tokens every 5 invocations (`>= 180k`, `>= 260k`, `>= 350k` buckets + post-compaction `< 140k` autonomous reminder).

### Silent Hook Bugs Found by Inspection
1. **`handle_pre_read` ignores `guard_read` refusal (`agy_hook_bridge.py:409-410`):** Calls `res = run_orch(["guard_read"], payload)` and immediately calls `allow()` without checking `res.returncode` (unlike `handle_pre_run_command` and `handle_pre_invoke_subagent`). Whole `.md` reads inside worktrees are therefore not blocked via the bridge.
2. **`handle_pre_call_mcp_tool` ignores `guard_ida` refusal (`agy_hook_bridge.py:306-307`):** For `open_database` via `call_mcp_tool`, it runs `guard_ida` and calls `allow()` unconditionally without checking `res.returncode != 0` (currently mitigated only if the direct `.*open_database` matcher fires first).

---

## 4. Python Script Audit (`tools/` and `.agents/scripts/`)

Per `ddon-coordinate/SKILL.md` §A spec's end and `specs/efficiency-retrospectives/research/python-or-rust.md`, every authored Python file outside `tools/llm/` (`6,252` src lines / `56` files; `9,471` test lines / `91` files) and third-party `tools/documentation/node_modules/katex/` (`5` files, `633` lines) was audited:

| Script | Lines | Cadence | Verdict | Rationale |
| --- | ---: | --- | --- | --- |
| `.agents/scripts/agy_hook_bridge.py` | **898** | **Every tool call, PreInvocation, SessionStart, Stop** | **Port to Rust** (`tools/ddon-harness-orchestration`) | Hot-path per-call Python startup + JSON parse + subprocess chain (`python` -> `ddon-harness-orchestration.exe`), plus duplicated disk/efficiency/session logic and two silent exit-code bugs. |
| `.agents/scripts/agy_telemetry.py` | **1,072** | **Every `DDON Board` refresh & `ddon-progress` call** | **Port to Rust** (`tools/ddon-harness-orchestration`) | Outgrown a script; duplicates TOML price parsing, session merging, and board JSON schemas already in Rust `usage/` and `board/`. |
| `.agents/skills/ddon-backlog-revalidate/apply.py` | 257 | Per revalidation round (~8 h) | **Keep Python (low-priority port)** | Infrequent execution, self-contained TSV contract + retry lock; port only if revalidation moves into `backlog` subcommands. |
| `.agents/scripts/sync_explorer_agents.py` | 38 | Manual sync after `.agents` edits | **Keep Python** | 38-line directory mirror; negligible runtime and maintenance cost. |
| `tools/documentation/abbreviations.py` (+ test) | 261 + 202 | `zensical` docs build / `docs-check` | **Keep Python** | Python-Markdown `AbbrExtension` plugin loaded in-process by `zensical`. |
| `tools/documentation/source_links.py` (+ test) | 598 + 186 | `zensical` docs build / `docs-check` | **Keep Python** | Python-Markdown `Treeprocessor` extension loaded in-process by `zensical`. |
| `tools/ida/export.py` | 133 | Manual/rare ELF IDA export | **Keep Python** | Requires IDA 9.5 `idalib` Python bindings (`idapro`, `ida_*`). |
| `tools/ida/private_copy.py` (+ test) | 115 + 86 | Per `-ida` agent database setup | **Keep Python** | Requires `idalib` (`idapro.open_database` / `ida_nalt`) to verify ELF SHA-256 without touching original `.i64`. |
| `tools/unpack-pc/ida_report.py` | 61 | One-off unpacked PC `.i64` build | **Keep Python** | Requires `idalib` (`ida_auto.auto_wait()`). |
| `tools/unpack-pc/unpack_pc.py` | 830 | Paused (`unpack-topic-paused`) | **Keep Python** | Windows WOW64 `ctypes` PE dumper/builder; inactive and off any turn/gate path. |
| `tools/llm/src/**` & `tests/**` | 6,252 + 9,471 | `ddon-llm` batches (Spec 036) | **Keep Python** | Official Anthropic Python SDK (`SKILL.md`, `python-or-rust.md`). |

---

## 5. Ranked Operational Lessons & Efficiency Findings

### Rank 1 — Disk Exhaustion from Unbounded `target-*` & `llvm-cov-target` Directories (Critical)
- **What happened:** Explorer worktrees on `D:` and `C:` accumulated `12–46 GB` `CARGO_TARGET_DIR` directories (`target-<pkg>`) alongside `25–65 GB` instrumented `llvm-cov-target` builds. `D:` dropped to `26 GB` free on `2026-12-01` (`98%` full) and `18 GB` on `12-02` (`worktrees.md`); MorphoServer `F:` hit `1.2 GB` free on `12-07` (`roadmap.md`); `C:` hit `0 GB` free during parallel waves (`B2591`).
- **Already landed:**
  - Reusable fixed target slots (`C:\ddon-client-explorer-wt\target-slot-1`, `target-slot-2`) + mandatory paired `target-*` deletion on `git worktree remove` + `llvm-cov-target` deletion after `check` passes (`.agents/rules/harness.md:42`, `ddon-coordinate/SKILL.md:122`).
  - Hard mechanical guards in `agy_hook_bridge.py`: `PreInvocation` warns at `C: < 60 GB` / `D: < 25 GB` (`l.785`), `pre-invoke-subagent` blocks spawns at `C: < 30 GB` (`l.431`), `pre-efficiency-command` blocks `cargo`/`rustc`/`git worktree add` at `C: < 25 GB` / `D: < 15 GB` (`l.613-616`).
  - Current headroom: `C: 253.2 GB` free, `D: 51.6 GB` free.
- **Remaining gap:** No automated `PreToolUse` check runs `df -h` before dispatching remote SSH `agy -p` builds on `MorphoServer` (`F:`) or `nanopi` (`~` NVMe vs 26 GB eMMC root).

### Rank 2 — Context Bloat, Output Hygiene & `File has not been read yet` Churn (High)
- **What happened:** Unbounded `cargo test`, `cargo xtask doc|release-check`, `rg`/`fd`, and spilled `steps/*/output.txt` reads flooded coordinator and subagent contexts (`324.7k` median / `516.9k` max coordinator context at landings; `591` coordinator responses `> 500k`; `5,167` subagent turns `> 300k`; `691` `Edit` `"File has not been read yet"` failures — `292` in `D:` explorer worktrees on `12-06` retro alone after reading via Bash `cat`/`sed`).
- **Already landed:**
  - `agy_hook_bridge.py` `ddon-token-efficiency` hooks (`pre-efficiency-command`, `pre-efficiency-read`, `pre-efficiency-poll`) enforcing `-q`, `-m`, `-Depth 1`, `--max-results`, redirected `release-check|doc`, `<= 250`-line log windows, and `60 s` `manage_task` cooldown.
  - `ddon-client-explorer` commit `332c05f` (`xtask/src/coverage.rs:62`): passes `-- --quiet` to `cargo llvm-cov` to suppress per-test `ok` lines.
  - `ddon-coordinate/SKILL.md` / `harness.md`: delegate bulky log inspection or redirect to scratch files; compact/hand off cleanly.
- **Remaining gap:** `Edit` after Bash `cat`/`sed` (`691` failures) and `read_guard` `rg -A N` refusals (`810` calls in `retro-037-c1.md`) remain top waste drivers on the Claude Code side; in Antigravity, `read_file` should be mandated in explorer briefs before every `edit_file` (`M3` from `12-06` retro).

### Rank 3 — Model Strategy (`Neon <-> Hydrogen`) Cache Penalties & AGY Telemetry Blind Spots (High)
- **What happened:** Running complex reverse-engineering (`SHADER2-EDIT-2`, `EFL-EDIT-3`) on `gemini-pro-orchestrator-neon` (`$3.00 / $0.15 / $15.00`) vs routine typing/fixes on `gemini-4-hydrogen-high` (`$1.50 / $0.075 / $7.50`) cuts list rate 2× while preserving `94.2%` cache hits on `037`. However, switching `Neon <-> Hydrogen` mid-conversation once context is `>= 180k` rebuilds the prompt cache cold (30% penalty; `agy_hook_bridge.py:844`, `SKILL.md:181`), and `agy_telemetry.py` loses attribution/pricing on most local AGY sessions (`$324.38` unattributed, `18,528` turns `unknown`).
- **Already landed:**
  - `PreInvocation` `[context-watch]` thresholds at `180k`, `260k`, `350k` warning against `Neon <-> Hydrogen` handbacks.
  - `SKILL.md:127-130` tiered model rules (`Neon` for complex RE, `Hydrogen` for routine, `flash`/`medium` for read-only triage; avoid `Carbon` / Claude Opus/Sonnet).
- **Remaining gap:**
  1. `agy_telemetry.py` fails to infer spec (`037` vs `036`/`039`) for `454/529` sessions (`$324.38`) and marks `18,528` turns as `model = "unknown"` (likely transcripts where `model` lives on another event record or header rather than `PLANNER_RESPONSE`).
  2. `agy-remotes.json` is updated manually and drifted stale (`PERF-MEDIA-EXPORT-1`, `DEPS-COVERAGE-1` still `"working"`), and `agy-remote-usage.json` isn't refreshed by `--board-merge`.

### Rank 4 — Remote SSH `agy` Delegation Quirks & Asymmetric Machine Capabilities (Medium-High)
- **What happened (`distributed-pitfalls-1` + Wave 1–2):**
  - **NanoPi R6C (Linux aarch64, `7.7 GiB` RAM + `3.9 GiB` zram):** Non-login SSH lacks `~/.local/bin` on `PATH` (requires `/home/sehkah/.local/bin/agy -p` or `bash -lc`); CRLF `\r` in piped bash scripts fails on Linux; default `CARGO_BUILD_JOBS=8` caused OOM/power resets; headless (no GPU -> `coverage --no-gpu`); `ddon-gui` had `cfg(windows)` clippy lints off Windows; lacked `ast-grep`, `cargo-deny`, `cargo-llvm-cov`, `cargo-public-api`, `fd`.
  - **MorphoServer (Windows, 4-thread Ryzen, Vega iGPU, `F:\DDON_02030004`):** Client folder holds only the `16,923` `.arc` archives (`31.7 GB`), missing all `319,628` loose extracted files (`47.8 GB`) — `118 of 126` conformance path literals failed there until conformance was pinned to Local PC. Fast x86_64 `check` / `coverage` offloading once `MorphoServer` got worktrees/disk hygiene.
  - **Linear history & signing:** Remotes have no GPG signing key; local integrator fetches `+refs/heads/<b>:refs/remotes/<host>/<b>`, re-signs (`git rebase -S` / `sign-chain.sh`), and merges `--no-ff -S`.
- **Already landed:** `SKILL.md` §Remote devices (`jobs = 4`, `--test-threads 4`, `coverage --no-gpu`, `/home/sehkah/.local/bin/agy -p`, self-contained briefs, `conformance` local-only), `B2455 CHECK-DOC-MILESTONE-1` (`afcf049` moved `doc`/`public-api` out of `check` into milestones & `release-check`, saving ~160 s/check and avoiding cross-platform `public-api`/doc churn on NanoPi), `B2320 TEST-BINARIES-1` (`192 -> 21` test executables).
- **Remaining gap:** Remote SSH script calls lack an automatic `\r`-strip helper and pre-dispatch remote `df -h` / `agy-remotes.json` auto-clear at merge.

### Rank 5 — Stale Milestone Assertions & `release-check` MSRV/Yank Catch at Final Gate (Medium)
- **What happened at final milestone (`2026-12-09`):**
  1. **Stale milestone conformance assertions (`5f7bc3f`, `7aaaab2`):** Because `#[ignore = "milestone: ..."]` rows are excluded from per-package `cargo xtask conformance <family>`, earlier packages graduated `rStartPos` (`STARTPOS-READ-1`, `8a716d0`) out of generic XFS and expanded GUI deps (`DEPS-GUI-CONTEXT-1`, `f1a868d`) without failing local gates. The final milestone run tripped four hard-coded floors:
     - `crates/ddon-cli/tests/conformance/xfs.rs:102`: `classes.len() >= 22` -> `21`
     - `crates/ddon-cli/tests/conformance/xfs_readability.rs:94`: `classes.len() >= 21` -> `20`
     - `crates/ddon-schema/tests/conformance/xfs.rs:7`: `least: Some(("XFS", 21))` -> `20`
     - `crates/ddon-cli/tests/conformance/gui_deps.rs:273`: added `("other", "own archive", 18)`
  2. **MSRV `1.89` & yanked `serde` (`a912145`, `bd90ae4`):** `cargo xtask check` runs on dated nightly, which accepted a nested `let`-chain inside a `match` guard (`Err(error) if ... && let Some(...)` in `crates/ddon-client-fs/src/source.rs:93-98`). `cargo xtask release-check` caught both this MSRV `1.89` failure and upstream `serde 1.0.229` yank (`Cargo.toml`/`Cargo.lock` bumped to `1.0.230`).
- **Remaining gap:** `release-check` and `milestone` conformance only run at the end; a class graduation package (`xfs` / `gui_deps`) should explicitly include a Done item to verify or grep affected `#[ignore = "milestone: ..."]` assertions in the same family.

---

## 6. Spec 037 Research & Script Inventory (`spec close 037` Cleanup Plan)

Measured over `C:\ddon-dwarf-reconstructor-rust\specs\037-client-explorer\research\` (excluding `c1-efficiency-retro/`): **8,454 files (94.12 MiB)**.
Cross-repo reference scan (`docs/`, `tools/`, `.agents/` in both repos) found **only** `.agents/skills/ddon-coordinate/SKILL.md:48` citing `specs/037-client-explorer/research/rethink-037-compare/report.md` (which stays).

| Bucket | Files | Size | Disposition at `spec close 037` |
| --- | ---: | ---: | --- |
| `research/<topic>/*.md`, `*.patch` (reports, briefs, rulings, handoffs) | 538 | 3.37 MiB | **KEEP** (permanent spec record per `SKILL.md` §A spec's end) |
| `research/<topic>/` evidence outputs (`.txt`, `.json`, `.tsv`, `.png`, `.toml`) | 227 + 47 other | 24.53 MiB | **KEEP** cited report tables/`.tsv`/`.json` where referenced by a report; **DELETE** bulk scratch blobs (`.pixels`, `.gz`, `.log`, `.out`) |
| `research/scripts/**` (74 subdirs + `explorer-merge.sh`, `sign-chain.sh`) | 7,003 | 48.64 MiB | **DELETE** (`git rm --pathspec-from-file`); **evaluate** moving `explorer-merge.sh` & `sign-chain.sh` to `tools/orchestration/` if Spec 039 / explorer maintenance still uses them |
| `research/<topic>/scripts/**` (55 topic script subdirs) | 552 | 16.86 MiB | **DELETE** (`git rm --pathspec-from-file`) |
| Stray `.py`/`.sh`/`.rs` directly under `research/<topic>/` (outside `scripts/`) | 87 | 0.73 MiB | **DELETE** (`46 .py`, `21 .sh`, `20 .rs` — e.g., `shader-slots-*`, `shader-tree-*`, `lib-split-*`, `face-shape-1`, `versions-1`) |

Note on `research/scripts/**` volume: `6,281` of `7,003` files are raw shader dumps/assemblies (`3,141 .hlsl`, `1,704 .vso`, `1,436 .pso`) from `shader-tree-*` / `shader-slots-*`. Removing the script/probe buckets drops `research/` by **~7,642+ files (~85–90 MiB)**.

---

## 7. Concrete Recommendations (Ranked)

| Priority | Action | Target | Expected Effect |
| --- | --- | --- | --- |
| **P0** | Fix the two silent `allow()` bugs in `agy_hook_bridge.py` (`handle_pre_read` ignoring `guard_read` exit code; `handle_pre_call_mcp_tool` ignoring `guard_ida` exit code). | `.agents/scripts/agy_hook_bridge.py:306,409` | Restores fail-closed `.md` read-guard and `open_database` protection in Antigravity. |
| **P1** | Port `agy_hook_bridge.py` (`898` lines) and `agy_telemetry.py` (`1,072` lines) into `tools/ddon-harness-orchestration`. | `tools/ddon-harness-orchestration/src/` | Eliminates per-tool-call Python startup overhead and consolidates board/usage/price logic in Rust. |
| **P1** | Fix `agy_telemetry.py` (or its Rust port) model-field parsing for `unknown` turns (`18,528` turns / `2.31 B` tokens) and session spec attribution (`454` unattributed sessions / `$324.38`), and auto-clear `agy-remotes.json` on remote merge. | `.agents/scripts/agy_telemetry.py`, `agy-remotes.json` | Eliminates `62%` blind spot in AGY spend and stale remote board cards. |
| **P2** | Add `df -h` pre-flight check to remote SSH dispatch briefs/helpers and strip `\r` automatically when piping scripts to `nanopi`. | `ddon-coordinate/SKILL.md`, remote wrapper | Prevents remote disk exhaustion (`F: 1.2 GB` incident) and Linux CRLF script failures. |
| **P2** | Require packages that graduate a class or expand resolver coverage to check/update `#[ignore = "milestone: ..."]` count assertions in the same family, and run `cargo xtask release-check` at least once per wave (not only at C1). | `ddon-client-explorer` brief template / `AGENTS.md` | Catches MSRV `1.89` syntax drift, yanked lockfile crates, and stale milestone assertions early. |
| **P3** | At `spec close 037`, move `explorer-merge.sh` / `sign-chain.sh` to `tools/orchestration/` if still needed, and `git rm --pathspec-from-file` all `~7,642` script/probe/dump files under `specs/037-client-explorer/research/`. | `specs/037-client-explorer/research/` | Leaves git clean with only reports, briefs, rulings, `.patch` records, and this retrospective. |

---

## 8. Claims Not Verified Directly in This Session
- Whether `cargo public-api` on `nanopi` (`aarch64`) produced specific SIMD/arch signature diffs vs `x86_64-pc-windows-msvc` (no direct `aarch64` `public-api` diff log was inspected; we verified from `tasks.md:1061` and `distributed-pitfalls-1` that `B2455` moved `doc`/`public-api` out of `check` and `ddon-gui` had `cfg(windows)` lint differences off Windows).
- Exact wall-clock savings per call of porting `agy_hook_bridge.py` to Rust (not benchmarked in a quiet A/B window; `python-or-rust.md` measured ~33 ms interpreter + ~90 ms script load on Windows Python hooks).
- Whether `18,528` `unknown` AGY turns reflect a transcript schema field difference (`model` absent on older/non-`PLANNER_RESPONSE` rows) — inferred from `agy_telemetry.py:222,231`.
