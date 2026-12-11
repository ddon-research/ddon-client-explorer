# Efficiency retrospective: 037-c1

Generated 2026-12-09 19:30 by `ddon-harness-orchestration retro --since 2026-11-30 --until 2026-12-09T23:59:59+01:00 --label "037-c1" --replace` at 1fcc831f (no model turn). Window: 2026-11-30 00:00 +0100 to 2026-12-09 23:59 +0100. Prices: list prices of platform.claude.com/docs/en/about-claude/pricing, read 2026-11-09; cache writes 1.25x (5 min) / 2x (1 h) input. Ledger row replaced in `C:\ddon-dwarf-reconstructor-rust\specs\037-client-explorer\research\c1-efficiency-retro\ledger-037-c1.jsonl`; no previous row.

## Metrics

| group | metric | value | previous | what it measures, or why it is unavailable |
| --- | --- | ---: | ---: | --- |
| cost | `cost.usd_total` | 7,088.3 | — | $ list, every response in the window (sessions and subagents) |
| cost | `cost.usd_subagents` | 5,719.4 | — | $ list of the subagents |
| cost | `cost.coordinator_share` | 0.193 | — | the coordinator's (main sessions') share of the spend |
| cost | `cost.trains` | 424 | — | trains landed (land<N>.json records, hand merges, else golden/<spec>-t<N> tags) |
| cost | `cost.packages_landed` | 457 | — | packages the landed trains carried (named and carried branches) |
| cost | `cost.usd_per_train` | 16.7 | — | $ list per train |
| cost | `cost.usd_per_landed_package` | 15.5 | — | $ list per landed package (all spend) |
| cost | `cost.weekly_pct_per_package` | 0.430 | — | the plan's weekly % per landed package |
| cost | `cost.coordinator_landing_usd_per_train` | 0.000 | — | $ list of the coordinator's landing responses per train (the landing steps `retro` counts) |
| cost | `cost.agent_hours` | 1,098.9 | — | subagent wall hours (first to last record) |
| cost | `cost.agent_hours_per_package` | 2.405 | — | subagent hours per landed package |
| context | `context.subagents` | 847 | — | subagents with a response in the window |
| context | `context.first_request_median` | 30,319.0 | — | subagents' first request, tokens (median) |
| context | `context.peak_median` | 201,907.5 | — | subagents' peak context, tokens (median) |
| context | `context.peak_p90` | 324,510 | — | subagents' peak context, tokens (p90) |
| context | `context.turns` | 92,252 | — | subagent responses |
| context | `context.turns_over_300k` | 5,167 | — | subagent responses above 300k tokens |
| context | `context.turns_over_500k` | 0 | — | subagent responses above 500k tokens |
| context | `context.compactions` | 38 | — | subagent compactions |
| context | `context.coordinator_compactions` | 50 | — | the coordinator's compactions |
| context | `context.coordinator_at_breaks_median` | 324,733.0 | — | the coordinator's context at each landing (median) |
| context | `context.coordinator_at_breaks_max` | 516,853 | — | the coordinator's context at each landing (max) |
| context | `context.coordinator_over_500k` | 591 | — | the coordinator's responses above 500k tokens |
| context | `context.coordinator_landing_responses_per_train` | 0.000 | — | the coordinator's responses whose calls are landing steps, per train (target: 3 or fewer) |
| context | `context.coordinator_write_chars_per_train` | 0.000 | — | characters the coordinator's landing responses sent with Write and Edit, per train |
| context | `context.reread.first_request` | 0.172 | — | share of re-read tokens: the first request |
| context | `context.reread.thinking` | 0.192 | — | share of re-read tokens: thinking kept from earlier turns |
| context | `context.reread.file_reads` | 0.362 | — | share of re-read tokens: files read (Read, sed -n, cat, head, tail) |
| context | `context.reread.write_edit` | 0.068 | — | share of re-read tokens: text sent with Write and Edit |
| context | `context.reread.rest` | 0.205 | — | share of re-read tokens: everything else |
| cache | `cache.first_request_read_median` | 11,435.0 | — | subagents' first request read from cache, tokens (median) |
| cache | `cache.write_to_read` | 0.011 | — | cache-write tokens per cache-read token (all responses) |
| cache | `cache.ttl_1h_share` | 1.000 | — | share of cache-write tokens at the 1-hour TTL (below 1: 5-minute writes, as in usage overage) |
| cache | `cache.rewrites_gap_5_60` | 13 | — | responses that wrote over half a context of 20k+ anew after a 5-60 min gap (0 while the TTL is 1 h) |
| cache | `cache.rewrites_gap_over_60` | 63 | — | the same after a gap of over 60 min (an expired 1-hour cache) |
| cache | `cache.rewrite_usd` | 111.8 | — | $ list those rewrites paid beyond reading their prefix |
| lifecycle | `lifecycle.brief_end_median.implementer` | 180,954 | — | implementers' context at the end of the brief's activation (median; `ddon-harness-orchestration lifecycle`) |
| lifecycle | `lifecycle.brief_end_median.reviewer` | 90,943.5 | — | reviewers' context at the end of the brief's activation (median) |
| lifecycle | `lifecycle.brief_end_median.researcher` | 153,015.5 | — | researchers' context at the end of the brief's activation (median) |
| lifecycle | `lifecycle.activations_per_agent` | 3.475 | — | activations per subagent: the brief, then each prompt that woke it after its turn ended (mean) |
| lifecycle | `lifecycle.revivals_per_agent` | 0.168 | — | coordinator revivals (SendMessage after an ended turn) per subagent (mean) |
| lifecycle | `lifecycle.gap_writes_5_60` | 1,216,256 | — | cache-write tokens of the first response after a 5-60 min gap between activations |
| lifecycle | `lifecycle.gap_writes_over_60` | 9,002,674 | — | the same after a gap of over 60 min |
| waste | `waste.tool_calls` | 105,883 | — | subagent tool calls |
| waste | `waste.refused_pct` | 2.267 | — | refused calls, % of tool calls |
| waste | `waste.refused.isolation_pct` | 0.905 | — | refused by worktree isolation, % |
| waste | `waste.refused.guard_pct` | 0.533 | — | refused by a guard hook (polling aside), % |
| waste | `waste.refused.read_guard_pct` | 0.765 | — | refused once by the read guard, % |
| waste | `waste.probe_responses` | 725 | — | subagent responses whose every call only reads the time, sleeps, lists processes or tails (`retro`'s probes) |
| waste | `waste.probe_usd` | 75.3 | — | $ list of those probe responses |
| waste | `waste.hook_errors` | 7 | — | hook errors that did not block (`hook_non_blocking_error` records, sessions and subagents) |
| waste | `waste.failed_pct` | 2.010 | — | failed tool calls (is_error, refusals aside), % |
| waste | `waste.corpus_attempts_per_package` | 2.325 | — | corpus_slot.sh runs per package that ran one (mean) |
| waste | `waste.stop_hook_feedback` | 0 | — | Stop-hook refusals fed back to subagents |
| waste | `waste.receipt_refusals` | 0 | — | of them, `receipt`'s `receipt refused:` |
| waste | `waste.budget_overruns` | 55 | — | agents past their brief's budget (work time: wall clock less the time parked) |
| waste | `waste.budget_overruns_2x` | 3 | — | agents past twice their budget (work time) |
| waste | `waste.parked_hours` | 422.5 | — | subagent hours parked: an ended turn (a response with no call) until the next user or notification record |
| waste | `waste.waits_on_go` | 0 | — | coordinator messages that grant or defer a "go" |
| pipeline | `pipeline.train_runs` | 103 | — | train runs logged (the last run of each number) |
| pipeline | `pipeline.train_wall_median_s` | 1,708.4 | — | train wall time, s (median) |
| pipeline | `pipeline.ci_since_median_s` | 523.5 | — | the trains' `ci --since develop`, s (median) |
| pipeline | `pipeline.check_since_median_s` | 407.0 | — | agents' `check --since develop`, s (median) |
| pipeline | `pipeline.generate_wall_median_s` | 199.9 | — | corpus `generate` wall, s (median) |
| pipeline | `pipeline.validate_wall_median_s` | 122.6 | — | corpus `validate` wall, s (median) |
| pipeline | `pipeline.harness_wall_median_s` | 442.1 | — | corpus harness wall, s (median) |
| pipeline | `pipeline.harness_build_median_s` | 95.3 | — | the harness build in the trains, s (median) |
| pipeline | `pipeline.flaky_tests` | 0 | — | flaky or retried tests in the trains' ci logs |
| pipeline | `pipeline.counters_accepts_per_train` | 0.000 | — | counters accepts per train corpus |
| pipeline | `pipeline.counters_rebases` | 7 | — | commits that move the counters anchor |
| pipeline | `pipeline.trains_failed` | 94 | — | train runs whose ci or corpus did not pass |
| pipeline | `pipeline.trains_failed_on_tooling` | 4 | — | of them, failed on tooling rather than code |
| instructions | `instructions.always_loaded_tokens` | 15,646.8 | — | AGENTS.md, both CLAUDE.md, MEMORY.md, tokens |
| instructions | `instructions.rules_tokens` | 28,782.8 | — | `.claude/rules/*.md`, tokens |
| instructions | `instructions.roles_tokens` | 37,054.4 | — | `.claude/agents/*.md`, tokens |
| instructions | `instructions.brief_median_tokens` | 1,548.4 | — | the spec's briefs, tokens (median) |

## Outliers

### The 10 costliest agents

| $ list | agent | role | responses | peak context | wall h |
| ---: | --- | --- | ---: | ---: | ---: |
| 45.03 | ddon-implementer · 036 SHADER-DECLS-2: the second hop without its losses, then shader includes | implementer | 680 | 366,513 | 6.4 |
| 37.57 | ddon-implementer · 034 RECORDED-ROOTS-SUBSET-4: sampled cohort harness, last subset wall, first cohort golden | implementer | 599 | 370,343 | 8.3 |
| 35.92 | ddon-implementer · 037 FOUNDATION-1: explorer rules in AGENTS.md, hygiene, mechanical guards | implementer | 494 | 366,199 | 5.6 |
| 33.06 | ddon-implementer · 036 RECORDED-TOOLS-1: recorded-body tools take approximate records, records name their sets | implementer | 496 | 366,304 | 8.6 |
| 31.15 | ddon-implementer · 036 MIRROR-3: the mirror generator's shapes and server element writes | implementer | 454 | 366,487 | 4.4 |
| 30.93 | ddon-implementer · 036 GATE-FIX-2: the gate's last zero metrics | implementer | 517 | 366,533 | 4.4 |
| 30.70 | ddon-scribe · 036 SCRIBE-READS-1b: plain-path handlers calling ReadPacket | scribe | 457 | 365,867 | 2.3 |
| 30.03 | ddon-implementer · 037 DEFLATE-PORT-1: our own port of zlib's level-6 deflate | implementer | 435 | 366,549 | 5.9 |
| 29.71 | ddon-scribe · 036 SCRIBE-READS-1a: plain-path handlers calling ReadPacket | scribe | 445 | 363,246 | 2.5 |
| 27.30 | ddon-implementer · 036 RESOURCE-LAST-1: host-extension classes, rPriorityThink and rShlParamList whole | implementer | 396 | 366,924 | 7.0 |

### The 10 largest tool results

| chars | tool | agent | command or file |
| ---: | --- | --- | --- |
| 95,968 | Read | ddon-researcher · 036 BACKLOG-REVALIDATE … | `C:/ddon-dwarf-reconstructor-rust/specs/036-packet-io/research/scripts/backlog-revalidate- …` |
| 82,951 | Read | ddon-researcher · 036 BACKLOG-REVALIDATE … | `C:/ddon-dwarf-reconstructor-rust/specs/036-packet-io/tasks.md` |
| 69,106 | Read | ddon-researcher · 036 BACKLOG-REVALIDATE … | `C:/ddon-dwarf-reconstructor-rust/specs/036-packet-io/research/scripts/backlog-revalidate- …` |
| 69,106 | Read | ddon-researcher · 036 BACKLOG-REVALIDATE … | `C:/ddon-dwarf-reconstructor-rust/specs/036-packet-io/research/scripts/backlog-revalidate- …` |
| 62,407 | Read | ddon-researcher · 036 BACKLOG-REVALIDATE … | `C:/ddon-dwarf-reconstructor-rust/specs/036-packet-io/research/scripts/backlog-revalidate- …` |
| 61,834 | Read | ddon-researcher · 036 BACKLOG-REVALIDATE … | `C:/ddon-dwarf-reconstructor-rust/specs/036-packet-io/research/scripts/backlog-revalidate- …` |
| 55,486 | Read | ddon-researcher · 036 BACKLOG-REVALIDATE … | `C:/ddon-dwarf-reconstructor-rust/specs/036-packet-io/research/scripts/backlog-revalidate- …` |
| 55,376 | Read | ddon-researcher · 039 SERVER-TDD-1: the … | `C:/ddon-dwarf-reconstructor-rust/specs/036-packet-io/research/server-arch-1/report.md` |
| 55,376 | Read | ddon-researcher · 039 SERVER-TDD-1: the … | `C:/ddon-dwarf-reconstructor-rust/specs/036-packet-io/research/server-arch-1/report.md` |
| 55,376 | Read | ddon-researcher · 039 SERVER-SCOPE-1: … | `C:/ddon-dwarf-reconstructor-rust/specs/036-packet-io/research/server-arch-1/report.md` |

### The most repeated commands

| runs | command |
| ---: | --- |
| 329 | `C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe receipt gates --exact` |
| 284 | `C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe receipt gates --output-change` |
| 193 | `git status --short` |
| 150 | `C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe receipt gates` |
| 104 | `C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe receipt --check 2>&1 \| tail -15` |
| 66 | `C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe receipt --check 2>&1 \| tail -4` |
| 46 | `C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe receipt --check` |
| 45 | `C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe receipt --check 2>&1 \| tail -3` |
| 42 | `git merge -q --no-edit develop` |
| 40 | `git add -A` |
| 27 | `C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe receipt --check 2>&1 \| tail -8` |
| 22 | `git merge develop --no-edit` |
| 22 | `C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe receipt gates --output-change --corpus` |
| 21 | `git -C D:/ddon-client-explorer-wt/model-vertex-1 add -A` |
| 20 | `git log --format='%h %G? %s' -1` |

### Refusal classes

| calls | class | reason | two examples |
| ---: | --- | --- | --- |
| 810 | read_guard | an 'rg … -A N' window over a Rust item ('item' prints it whole) | `rg -n 'StaticDefinition::Uninitialized' crates tools xtask --glob '!*tests*' \| head -30; rg -n 'fn …`<br>`sed -n 55,140p crates/reconstructor-cli/src/recorded/checks.rs; rg -n 'pub\(crate\) struct …` |
| 592 | isolation | is too complex to verify that it stays inside the worktree. | `cat >> crates/reconstructor-cli/src/flows/validate/body/level/tests.rs <<'EOF' /// 036 B2396: an …`<br>`cd D:/ddon-client-explorer-wt/model-vertex-1 && cat > <worktree>/target/scratch/ci-revamp-1/edit.py …` |
| 238 | isolation | names git in a form too complex to verify that it stays inside the worktree. | `gh run view 47585504828 --repo $(git -C D:/ddon-client-explorer-wt/model-vertex-1 remote get-url …`<br>`D=specs/036-packet-io/research/scripts/llm-spend-35; git rm -q -r --cached $D/bodies 2>/dev/null; rm …` |
| 168 | guard | inline code with a doubled backslash, anywhere | `sd -F '\.exe'' '\\.exe'' specs/036-packet-io/research/scripts/board-remote-1/receipt.toml; python -X …`<br>`cat > target/scratch_edit.py <<'EOF' import sys p=sys.argv[1] s=open(p,encoding='utf-8',newline=''). …` |
| 68 | polling | a wait-and-look command again within 60 s | `tail -40 …`<br>`date -u +%H:%M` |
| 57 | guard | every call already starts in your worktree's | `cd <worktree>; L=target/llm/scribe-chain-2; cat $L/stack/inputs-headers.toml; …`<br>`cd <worktree>; rg -n -m3 '^(initializers\|mem_init\|init)\b' resources/recorded-bodies \| head; rg -n - …` |
| 48 | guard | 'grep' as a command. AGENTS.md's Shell tools | `cd D:/ddon-client-explorer && ls -a; ls .github/workflows 2>/dev/null; ls rules 2>/dev/null; wc -l …`<br>`grep -o '"[a-z-]*"' docs/reference/cli.md \| sort -u \| head -50; rg -n '^#+ ' docs/reference/cli.md \| …` |
| 46 | guard | 'sed -i' strips every CR of a | `sed -i '$ d' crates/reconstructor-grade/src/abi/signatures/tests.rs; tail -3 …`<br>`sed -i '1i //@complete uGUIJobMaster' target/scratch/s2c-rest-7/0x2ffb30.cpp; head -3 target/scratch …` |
| 46 | isolation | <tool_use_error>This agent is isolated in the worktree | `{"content":"import os, struct, collections\nROOT = 'D:/DDON_02030004/nativePC/rom'\nSIZES = {1: …`<br>`{"content":"feat(schema): rMaterial and rObjCollision in binrw, versions as variants\n\nrMaterial is …` |
| 41 | guard | 'receipt record''s output piped into 'rg'. A | `sd -F 'pub fn script(' 'fn script(' tools/ddon-harness-orchestration/src/remote/reach.rs; …`<br>`C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe receipt record …` |
| 37 | guard | a probe (the clock, a wait or | `ps -W \| rg -i "cargo\|rustc\|ss5_states" \| head`<br>`cat …` |
| 25 | guard | 'receipt gates''s output piped into 'tail'. A | `C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe receipt gates …`<br>`timeout 60m C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe receipt …` |
| 21 | guard | this commit takes files the ddon-implementer role's | `git -C D:/ddon-client-explorer-wt/model-vertex-1 commit -q -F <worktree>/target/scratch/ci-revamp-1/ …`<br>`git -C D:/ddon-client-explorer-wt/model-vertex-1 commit -q -m "One integration test binary per crate …` |
| 20 | isolation | redirects git to the shared checkout via -C. | `git -C C:/ddon-dwarf-reconstructor-rust worktree list`<br>`ls -d C:/ddon-dwarf-reconstructor-rust/output_* \| head; git -C C:/ddon-dwarf-reconstructor-rust tag …` |
| 17 | guard | a foreground call with a tool 'timeout' | `cd target/llm/scribe-chain-1 && C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-recorded.exe …`<br>`cd C:/ddon-dwarf-reconstructor-rust; timeout 600 python -X utf8 -I …` |
| 13 | guard | the landing's output piped into 'tail'. Read | `C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe land reuse …`<br>`C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe land reuse …` |
| 11 | guard | the key guard cannot read the message | `cat > C:/ddon-dwarf-reconstructor-rust/target/scratch/model-1b/msg.txt <<'EOF' feat(schema): …`<br>`git -C D:/ddon-client-explorer-wt/core-1 commit -q -F …` |
| 11 | guard | the full docs build runs once, on | `cd D:/ddon-s2-server-wt/server-data-shape-1 && S=$(date +%s); timeout 20m bash tools/docs/check.sh > …`<br>`cd D:/ddon-s2-server-wt/server-cli-errors-1 && sd -F '\| 'ddon-s2-server' \| binary \| Configuration …` |
| 10 | guard | 'receipt record''s output piped into 'head'. A | `ls specs/036-packet-io/research/scripts/llm-spend-35/ specs/036-packet-io/research/scripts/ \| head - …`<br>`C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe receipt record 2>&1 …` |
| 10 | guard | Claude Code refuses 'wsl.exe' in an agent's | `wsl.exe -d archlinux -e bash -lc 'command -v cargo rustc; rustc --version; ls ~/.rustup/toolchains 2 …`<br>`wsl.exe -d archlinux -e bash -lc 'ls -la ~/ddon-harness/scopes-143c81c8233c207c/logs_rAbilityList/ 2 …` |
| 111 | the rest | 47 more reasons | |

### Failure classes

(The kinds of a failed result's text.)

| calls | tool | kind | two examples (command, then the error's head) |
| ---: | --- | --- | --- |
| 691 | Edit | edit mismatch | `{"file_path":"D:/ddon-client-explorer-wt/model-vertex-1/xtask/src/coverage.rs","new_string":"pub( …` → <tool_use_error>File has not been read yet. Read it first before writing to it.</tool_use_error><br>`{"file_path":"D:/ddon-client-explorer-wt/model-vertex-1/xtask/src/coverage.rs","new_string":"use std …` → <tool_use_error>File has not been read yet. Read it first before writing to it.</tool_use_error> |
| 598 | Bash | exit code | `gh workflow run ci.yml --repo ddon-research/ddon-client-explorer --ref ci-revamp-1` → Exit code 1 could not create workflow dispatch event: HTTP 422: No ref found for: ci-revamp-1 …<br>`git commit -q -m "docs(037): CI-REVAMP-1 gates ledger" -m "Co-Authored-By: Claude Opus 5.5 <noreply@ …` → Exit code 1 On branch 037-ci-revamp-1 nothing to commit, working tree clean |
| 352 | Bash | no such file | `cargo build -q --release --locked -p reconstructor-cli --bin ddon-dwarf-reconstructor -p …` → Exit code 2 ls: cannot access 'target/release/ddon-recorded.exe': No such file or directory -rwxr-xr-x 2 morph 197609 …<br>`sed -n 1,6p target/scratch/mtmath/judge_b.txt \| cut -c1-300; sed -n 4p target/scratch/mtmath/judge_b …` → Exit code 127 judge: 1.2 s with target/scratch/mtmath/cur.exe; a lead, never a gate shared/MtMath.cpp 0xd738d0 differs: … |
| 124 | Write | edit mismatch | `{"content":"name: CI\n\n# One job on Windows with MSVC: the 'cargo xtask' tasks a local 'cargo xtask …` → <tool_use_error>File has not been read yet. Read it first before writing to it.</tool_use_error><br>`{"content":"#!/usr/bin/env bash\n# run.sh: the branch's diagnostic bundle over every root with the …` → <tool_use_error>File has been modified since read, either by the user or by a linter. Read it again before attempting to … |
| 101 | Bash | permission denied | `powershell.exe -NoProfile -Command "Get-CimInstance Win32_Process \| Where-Object { \$_.CommandLine - …` → Permission for this action was denied by the Claude Code auto mode classifier. Reason: [Undermining Oversight]. If you …<br>`bash C:/ddon-dwarf-reconstructor-rust/tools/orchestration/delete_bundles.sh 2>&1 \| head -5` → Permission for this action was denied by the Claude Code auto mode classifier. Reason: [Destructive or Unwanted Actions] … |
| 67 | Edit | guard hook | `{"file_path":"D:/ddon-data-s2/recompilation/README.md","new_string":" records them ('DD_ONLINE/', …` → PreToolUse:Edit hook error: [command hook 8]: Refused: D:/ddon-data-s2/recompilation/README.md is outside your worktree …<br>`{"file_path":"D:/ddon-data-s2/recompilation/README.md","new_string":"- **Methods:** 61,967 of the 79 …` → PreToolUse:Edit hook error: [command hook 8]: Refused: D:/ddon-data-s2/recompilation/README.md is outside your worktree … |
| 31 | Write | other | `{"content":"# plan-WIRE-REST-PREP (036 B2426): the last wire layouts, recounted and cut\n\nPlanner, …` → <tool_use_error>Subagents should return findings as text, not write report files. Include this content in your final …<br>`{"content":"# READS-PLAN-1 (036 B2400): every S2C read and every wire layout, by wall, cut into …` → <tool_use_error>Subagents should return findings as text, not write report files. Include this content in your final … |
| 26 | mcp__ida__execute_python | other | `{"code":"def jam(s):\n import zlib\n return zlib.crc32(s.encode()) ^ 0xffffffff\ndef summarise(f, n= …` → unknown database instance: b43cdc1a89af<br>`{"code":"import idautils, idc, ida_funcs, ida_ua\ndef scan(fea):\n f=ida_funcs.get_func(fea); out=[] …` → in method 'operands_array___getitem__', argument 2 of type 'size_t' stdout: == 0x13eea90 sub_13EEA90 traceback: … |
| 19 | Read | no such file | `{"file_path":"<worktree>/specs/036-packet-io/research/scripts/gui-font-filters-1/receipt.md"}` → File does not exist. Note: your current working directory is …<br>`{"file_path":"<worktree>/specs/036-packet-io/research/scripts/gui-font-filters-1/receipt.md"}` → File does not exist. Note: your current working directory is … |
| 17 | SubagentHandback | guard hook | `{"message":"Report: (none asked; status for the coordinator, 037)\n\nSummary:\n1. The lead, classes …` → PreToolUse:SubagentHandback hook error: [command hook 7]: report_save: the report would not be saved: "(none asked; …<br>`{"message":"Report: GOLDEN-REGATE-ANCHOR-1 (B2003) is done. I fixed the anchor rebase so the …` → PreToolUse:SubagentHandback hook error: [command hook 7]: report_save: the report would not be saved: … |
| 16 | Bash | worktree refusal | `C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe receipt --check` → Exit code 1 ## Receipt golden-tag-push-1 - branch: 036-golden-tag-push-1 head: 4fd1ba680d01dec8d099c7b882b503dfb95ebc8b …<br>`C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe receipt --check` → Exit code 1 ## Receipt golden-tag-push-1 - branch: 036-golden-tag-push-1 head: 4fd1ba680d01dec8d099c7b882b503dfb95ebc8b … |
| 16 | Bash | timeout | `ssh -o BatchMode=yes -o ConnectTimeout=10 nanopi 'uname -a; date -u; date; timedatectl 2>/dev/null \| …` → Exit code 255 Connection timed out during banner exchange Connection to 192.168.178.85 port 22 timed out<br>`ssh -o BatchMode=yes -o ConnectTimeout=10 nanopi 'uname -a; date -u; date; timedatectl 2>/dev/null \| …` → Exit code 255 Connection timed out during banner exchange Connection to 192.168.178.85 port 22 timed out |
| 13 | Bash | other | `mkdir -p target/scratch/pr4; CARGO_BUILD_JOBS=8 bash …` → The user doesn't want to proceed with this tool use. The tool use was rejected (eg. if it was a file edit, the …<br>`git fetch -q origin 2>/dev/null; git show develop:specs/036-packet-io/research/briefs/scribe-paths-1 …` → The user doesn't want to proceed with this tool use. The tool use was rejected (eg. if it was a file edit, the … |
| 11 | Edit | permission denied | `{"file_path":"D:/ddon-client-explorer-wt/publish-ready-1/Cargo.toml","new_string":"# The oldest Rust …` → The server-side auto mode classifier gave no verdict for Edit: another call in this response was changed after auto mode …<br>`{"file_path":"<worktree>/crates/reconstructor-contracts/tests/producers.rs","new_string":" let …` → The server-side auto mode classifier gave no verdict for Edit: another call in this response was changed after auto mode … |
| 11 | Edit | other | `{"file_path":"<worktree>/tools/ddon-harness-orchestration/tests/hooks/heavy_stop.rs","new_string":" …` → <tool_use_error>Found 2 matches of the string to replace, but replace_all is false. To replace all occurrences, set …<br>`{"file_path":"<worktree>/tools/ddon-harness-orchestration/src/land/classify/tests.rs","new_string":" …` → <tool_use_error>Found 2 matches of the string to replace, but replace_all is false. To replace all occurrences, set … |
| 8 | Edit | no such file | `{"file_path":"<worktree>\\xtask\\src\\sweep.rs","new_string":"//! is to decide.\n//!\n//! **The …` → <tool_use_error>String to replace not found in file. String: //! is to decide. use std::collections::BTreeMap; use std:: …<br>`{"file_path":"<worktree>\\xtask\\src\\sweep.rs","new_string":"//! is to decide.\n//!\n//! **The …` → <tool_use_error>String to replace not found in file. String: //! is to decide. use std::collections::BTreeMap; use std:: … |
| 8 | Read | other | `{"file_path":"C:/ddon-dwarf-reconstructor-rust/specs/036-packet-io/tasks.md","limit":171,"offset": …` → File content (35578 tokens) exceeds maximum allowed tokens (25000). Use offset and limit parameters to read specific …<br>`{"file_path":"C:/ddon-dwarf-reconstructor-rust/specs/036-packet-io/tasks.md","limit":113,"offset": …` → File content (26769 tokens) exceeds maximum allowed tokens (25000). Use offset and limit parameters to read specific … |
| 6 | Write | guard hook | `{"content":"# NPC n0005 (Leo), look 00, from the Rust 'model export' (LEO-PREVIEW-1, …` → PreToolUse:Write hook error: [command hook 8]: Refused: your role edits only specs/*/research/*; target/explorer-samples …<br>`{"content":"\"\"\"Decode n0005's .ned files and map each equip item id to its model tag and archive. …` → PreToolUse:Write hook error: [command hook 8]: Refused: your role edits only specs/*/research/*; … |
| 5 | Bash | guard hook | `rg -n "seed_game_sv_connection_on_packet_change" crates/reconstructor-testkit -l; rg -n "macro_rules …` → PreToolUse:Bash hook error: [command hook 2]: failed; blocking because onFailure is "block" Error occurred while …<br>`cat C:/ddon-dwarf-reconstructor-rust/specs/036-packet-io/research/briefs/backlog-revalidate-036-13b. …` → Exit code 2 Slots: none. # Brief: plan-BACKLOG-REVALIDATE-036-13b: open backlog items revalidated and evaluated, slice b … |
| 2 | TaskStop | other | `{"task_id":"bhtv5gczn"}` → <tool_use_error>Task bhtv5gczn is not running (status: completed)</tool_use_error><br>`{"task_id":"bl35n5fx9"}` → <tool_use_error>Task bl35n5fx9 is not running (status: completed)</tool_use_error> |

### Files read, by re-read weight

(tokens × the responses after the read; `Read` and `sed -n`, `cat`, `head`, `tail` in Bash.)

| share | reads | k chars | file |
| ---: | ---: | ---: | --- |
| 0.8% | 108 | 851 | `.claude/skills/ddon-recorded-bodies/SKILL.md` |
| 0.6% | 67 | 746 | `crates/reconstructor-cli/src/flows/wire_layout/walk.rs` |
| 0.6% | 99 | 650 | `AGENTS.md` |
| 0.5% | 66 | 469 | `crates/reconstructor-grade/src/inline/called/structor.rs` |
| 0.4% | 18 | 346 | `.claude/rules/harness.md` |
| 0.4% | 31 | 248 | `crates/reconstructor-harness/src/packets/classes.rs` |
| 0.4% | 161 | 449 | `tools/orchestration/heavy.sh` |
| 0.4% | 72 | 457 | `crates/reconstructor-cli/src/flows/wire_layout/fields.rs` |
| 0.4% | 50 | 356 | `crates/reconstructor-cli/src/flows/wire_layout.rs` |
| 0.4% | 92 | 409 | `Cargo.toml` |

### Budgets

55 of 725 agents with a budget ran past it in work time (first to last record, less the time parked after an ended turn):

- 2.5× — ddon-reviewer · 036 REGION-JOINS-1: false Equivalent in merged-tail walk (reviewer, 1.3 h of work, 1.3 h of wall)
- 2.3× — ddon-implementer · 037 REGIONS-MONTAGE-1: rDDOModelMontage's byte region becomes fields (implementer, 4.7 h of work, 5.9 h of wall)
- 2.0× — ddon-implementer · 034 FLAKE-CRATES-WALK-1: the structure test's crates walk fails when a test plants a dir (implementer, 2.0 h of work, 2.9 h of wall)
- 2.0× — ddon-implementer · 036 ACCESSOR-STAGE-1: lanes' stage defines accessors (implementer, 2.0 h of work, 2.4 h of wall)
- 2.0× — ddon-implementer · 036 LAND-FINISH-206-1: land finish 935's too-long command line (implementer, 2.0 h of work, 2.4 h of wall)
- 1.9× — ddon-implementer · 036 THREE-BODIES-1: B2199's three client methods (implementer, 1.9 h of work, 2.3 h of wall)
- 1.9× — ddon-implementer · 036 SHADER-DECLS-2: the second hop without its losses, then shader includes (implementer, 5.8 h of work, 6.4 h of wall)
- 1.9× — ddon-implementer · 036 FANOUT-SLOT-2: slot waits to the caller's deadline, tickets keep a heartbeat (B1805) (implementer, 2.4 h of work, 3.1 h of wall)
- 1.9× — ddon-implementer · 036 READER-STACKS-1: the S2C readers' walls measured at develop (implementer, 2.9 h of work, 4.9 h of wall)
- 1.8× — ddon-implementer · 037 EDIT-MODEL-1: rModel editable, joint table derived (implementer, 3.6 h of work, 3.7 h of wall)

### Corpus attempts by package

- 034 RECORDED-ROOTS-SUBSET-4: 15
- 034 INDEX-CAST-1: 9
- 034 HARNESS-SMALL-2: 7
- 034 SPEED-REVIEW-1: 7
- 036 RECORDED-TOOLS-3B: 7
- 036 WIRE-LAYOUT-SCHEDULE-1: 7
- 036 SIGNED-SWAP-UB-1b: 5
- 034 RECORDED-ROOTS-SUBSET-3: 4
- 036 BUILT-SET-RENDERED-1: 4
- 036 MILESTONE-824-1: 4
- : 3
- 034 LLM-SPEND-15: 3
- 036 BACKLOG-REVALIDATE-036-2c: 3
- 036 EARLY-GATES-SCOPE-1: 3
- 036 FLAGS-STORED-MEASURE-1: 3

### Lifecycles by role

(`ddon-harness-orchestration lifecycle --since <date>` gives each agent's activations.)

| role | agents | context at the end of the brief (median) | coordinator revivals |
| --- | ---: | ---: | ---: |
| ? | 87 | 149.2k | 9 |
| editor | 3 | 110.1k | 0 |
| implementer | 505 | 181.0k | 131 |
| planner | 31 | 180.5k | 0 |
| researcher | 174 | 153.0k | 1 |
| reviewer | 26 | 90.9k | 0 |
| scribe | 18 | 268.1k | 1 |
| web-fetch | 3 | 34.7k | 0 |

### The coordinator at each landing

| train | landed | context |
| ---: | --- | ---: |
| 759 | 11-30 00:35 | 198,021 |
| 760 | 11-30 00:38 | 201,952 |
| 761 | 11-30 00:53 | 233,319 |
| 762 | 11-30 01:03 | 237,390 |
| 763 | 11-30 01:06 | 250,383 |
| 764 | 11-30 01:19 | 260,978 |
| 765 | 11-30 01:30 | 272,656 |
| 766 | 11-30 01:51 | 284,846 |
| 767 | 11-30 02:57 | 338,440 |
| 768 | 11-30 02:57 | 338,440 |
| 769 | 11-30 03:04 | 352,209 |
| 770 | 11-30 03:09 | 362,059 |
| 771 | 11-30 03:15 | 371,447 |
| 772 | 11-30 03:19 | 381,639 |
| 773 | 11-30 03:29 | 394,331 |
| 774 | 11-30 03:30 | 399,743 |
| 775 | 11-30 04:55 | 417,204 |
| 776 | 11-30 05:13 | 430,481 |
| 777 | 11-30 05:40 | 456,591 |
| 778 | 11-30 05:41 | 459,161 |
| 779 | 11-30 06:14 | 480,658 |
| 780 | 11-30 06:17 | 492,171 |
| 782 | 11-30 06:47 | 512,082 |
| 783 | 11-30 06:57 | 87,451 |
| 786 | 11-30 07:56 | 178,874 |
| 788 | 11-30 08:27 | 284,004 |
| 789 | 11-30 08:54 | 322,270 |
| 790 | 11-30 08:56 | 332,808 |
| 792 | 11-30 09:15 | 360,849 |
| 793 | 11-30 09:40 | 412,404 |
| 795 | 11-30 09:42 | 436,332 |
| 796 | 11-30 09:43 | 441,551 |
| 797 | 11-30 09:45 | 442,996 |
| 798 | 11-30 09:46 | 444,613 |
| 799 | 11-30 09:56 | 460,073 |
| 800 | 11-30 10:48 | 99,401 |
| 801 | 11-30 10:57 | 129,252 |
| 802 | 11-30 10:58 | 129,252 |
| 803 | 11-30 11:02 | 146,750 |
| 805 | 11-30 11:08 | 168,028 |
| 806 | 11-30 11:13 | 176,040 |
| 807 | 11-30 11:16 | 190,039 |
| 808 | 11-30 11:18 | 191,743 |
| 809 | 11-30 11:25 | 202,697 |
| 810 | 11-30 11:38 | 222,692 |
| 811 | 11-30 11:40 | 233,796 |
| 812 | 11-30 11:58 | 252,721 |
| 813 | 11-30 12:59 | 373,337 |
| 814 | 11-30 13:00 | 386,878 |
| 816 | 11-30 14:02 | 516,399 |
| 818 | 11-30 14:47 | 163,519 |
| 819 | 11-30 15:15 | 184,971 |
| 820 | 11-30 15:43 | 222,023 |
| 822 | 11-30 17:03 | 301,240 |
| 823 | 11-30 17:04 | 304,446 |
| 826 | 11-30 18:33 | 459,832 |
| 827 | 11-30 18:54 | 481,345 |
| 828 | 11-30 19:37 | 111,855 |
| 830 | 11-30 19:49 | 129,819 |
| 831 | 11-30 20:16 | 155,802 |
| 832 | 11-30 20:22 | 177,518 |
| 833 | 11-30 20:25 | 187,351 |
| 834 | 11-30 20:34 | 206,814 |
| 835 | 11-30 22:00 | 273,238 |
| 837 | 11-30 22:02 | 277,910 |
| 838 | 11-30 22:05 | 301,539 |
| 839 | 11-30 23:21 | 378,204 |
| 841 | 11-30 23:43 | 464,724 |
| 842 | 12-01 00:00 | 473,469 |
| 843 | 12-01 00:05 | 480,043 |
| 844 | 12-01 00:28 | 123,336 |
| 845 | 12-01 00:34 | 134,554 |
| 846 | 12-01 00:40 | 153,874 |
| 840 | 12-01 00:45 | 181,873 |
| 848 | 12-01 00:54 | 231,031 |
| 849 | 12-01 01:16 | 266,534 |
| 850 | 12-01 01:21 | 279,474 |
| 851 | 12-01 01:51 | 303,232 |
| 854 | 12-01 02:38 | 346,199 |
| 855 | 12-01 02:45 | 376,501 |
| 856 | 12-01 03:27 | 437,748 |
| 857 | 12-01 03:54 | 475,786 |
| 858 | 12-01 03:56 | 477,430 |
| 859 | 12-01 04:07 | 492,977 |
| 861 | 12-01 04:11 | 508,301 |
| 862 | 12-01 04:33 | 96,505 |
| 863 | 12-01 04:37 | 121,830 |
| 864 | 12-01 04:50 | 160,667 |
| 865 | 12-01 04:54 | 172,439 |
| 866 | 12-01 04:57 | 193,921 |
| 867 | 12-01 05:06 | 204,121 |
| 868 | 12-01 05:26 | 224,717 |
| 869 | 12-01 06:17 | 261,548 |
| 870 | 12-01 06:48 | 285,958 |
| 872 | 12-01 07:06 | 291,824 |
| 873 | 12-01 08:22 | 416,268 |
| 875 | 12-01 08:34 | 460,155 |
| 876 | 12-01 09:26 | 308,039 |
| 877 | 12-01 09:43 | 348,968 |
| 879 | 12-01 10:02 | 389,993 |
| 880 | 12-01 10:24 | 443,301 |
| 882 | 12-01 11:35 | 104,229 |
| 883 | 12-01 12:08 | 175,600 |
| 884 | 12-01 12:43 | 235,344 |
| 885 | 12-01 12:57 | 273,226 |
| 886 | 12-01 13:05 | 298,864 |
| 888 | 12-01 13:13 | 311,167 |
| 889 | 12-01 13:20 | 330,898 |
| 890 | 12-01 13:43 | 370,080 |
| 891 | 12-01 13:48 | 371,980 |
| 892 | 12-01 14:09 | 396,478 |
| 893 | 12-01 14:19 | 411,848 |
| 894 | 12-01 14:23 | 411,848 |
| 895 | 12-01 15:01 | 448,992 |
| 896 | 12-01 15:27 | 461,590 |
| 897 | 12-01 15:29 | 476,808 |
| 899 | 12-01 16:59 | 110,425 |
| 901 | 12-01 17:18 | 152,899 |
| 902 | 12-01 17:21 | 159,804 |
| 903 | 12-01 17:29 | 194,858 |
| 904 | 12-01 17:46 | 220,361 |
| 905 | 12-01 17:55 | 248,606 |
| 906 | 12-01 18:04 | 274,157 |
| 907 | 12-01 18:09 | 287,523 |
| 908 | 12-01 18:22 | 314,311 |
| 909 | 12-01 18:24 | 317,244 |
| 910 | 12-01 19:14 | 345,952 |
| 911 | 12-01 21:00 | 430,484 |
| 913 | 12-01 21:08 | 447,886 |
| 914 | 12-01 21:13 | 471,448 |
| 915 | 12-01 21:19 | 484,505 |
| 916 | 12-01 21:37 | 514,058 |
| 917 | 12-01 22:05 | 189,525 |
| 918 | 12-01 22:14 | 203,367 |
| 919 | 12-01 22:16 | 209,459 |
| 920 | 12-01 22:37 | 257,042 |
| 921 | 12-01 23:07 | 403,283 |
| 922 | 12-01 23:37 | 445,575 |
| 923 | 12-02 00:56 | 158,396 |
| 924 | 12-02 01:12 | 274,736 |
| 926 | 12-02 02:18 | 115,270 |
| 928 | 12-02 02:22 | 166,665 |
| 929 | 12-02 03:13 | 374,293 |
| 930 | 12-02 03:40 | 427,132 |
| 932 | 12-02 04:07 | 499,742 |
| 933 | 12-02 05:34 | 335,942 |
| 935 | 12-02 07:12 | 505,473 |
| 937 | 12-02 07:19 | 512,508 |
| 938 | 12-02 07:22 | 512,508 |
| 939 | 12-02 08:47 | 264,642 |
| 941 | 12-02 08:48 | 285,830 |
| 942 | 12-02 08:56 | 323,378 |
| 943 | 12-02 08:59 | 345,247 |
| 944 | 12-02 09:01 | 354,265 |
| 945 | 12-02 09:22 | 413,628 |
| 947 | 12-02 11:22 | 511,218 |
| 949 | 12-02 11:27 | 515,552 |
| 950 | 12-02 12:01 | 156,303 |
| 951 | 12-02 12:06 | 183,224 |
| 952 | 12-02 12:23 | 261,251 |
| 954 | 12-02 12:55 | 418,450 |
| 956 | 12-02 13:44 | 477,385 |
| 957 | 12-02 14:38 | 515,430 |
| 959 | 12-02 15:14 | 168,095 |
| 960 | 12-02 15:26 | 183,412 |
| 961 | 12-02 15:53 | 301,429 |
| 963 | 12-02 15:56 | 330,373 |
| 964 | 12-02 16:01 | 364,985 |
| 966 | 12-02 18:05 | 455,027 |
| 967 | 12-02 18:26 | 463,534 |
| 969 | 12-02 18:49 | 225,963 |
| 970 | 12-02 18:58 | 277,276 |
| 971 | 12-02 19:06 | 347,313 |
| 972 | 12-02 19:38 | 408,497 |
| 973 | 12-02 19:43 | 421,681 |
| 975 | 12-02 20:25 | 447,897 |
| 974 | 12-02 21:21 | 173,344 |
| 976 | 12-02 21:25 | 184,932 |
| 978 | 12-02 21:40 | 298,756 |
| 979 | 12-02 21:45 | 298,756 |
| 980 | 12-03 00:20 | 173,017 |
| 982 | 12-03 00:38 | 226,116 |
| 983 | 12-03 00:42 | 246,403 |
| 984 | 12-03 01:35 | 336,913 |
| 986 | 12-03 03:23 | 402,315 |
| 987 | 12-03 05:26 | 183,415 |
| 989 | 12-03 05:32 | 218,487 |
| 990 | 12-03 06:00 | 252,159 |
| 991 | 12-03 06:56 | 327,368 |
| 992 | 12-03 08:24 | 456,756 |
| 994 | 12-03 08:38 | 468,033 |
| 995 | 12-03 10:06 | 150,883 |
| 997 | 12-03 10:43 | 212,511 |
| 998 | 12-03 10:58 | 235,888 |
| 999 | 12-03 11:30 | 274,849 |
| 1000 | 12-03 11:51 | 332,094 |
| 1002 | 12-03 11:57 | 343,952 |
| 1003 | 12-03 13:21 | 474,962 |
| 1005 | 12-03 13:50 | 107,490 |
| 1006 | 12-03 15:42 | 239,287 |
| 1008 | 12-03 16:04 | 278,114 |
| 1009 | 12-03 16:13 | 291,250 |
| 1010 | 12-03 18:55 | 512,582 |
| 1012 | 12-03 20:16 | 258,334 |
| 1014 | 12-03 20:33 | 308,585 |
| 1015 | 12-03 20:37 | 328,823 |
| 1016 | 12-03 21:40 | 422,921 |
| 1017 | 12-03 21:46 | 438,852 |
| 1018 | 12-03 22:33 | 216,149 |
| 1020 | 12-03 23:41 | 429,596 |
| 1022 | 12-03 23:49 | 469,691 |
| 1023 | 12-04 01:12 | 500,587 |
| 1025 | 12-04 01:39 | 144,429 |
| 1026 | 12-04 07:35 | 294,438 |
| 1027 | 12-04 08:15 | 381,930 |
| 1028 | 12-04 08:51 | 450,932 |
| 1030 | 12-04 08:58 | 472,845 |
| 1031 | 12-04 10:59 | 206,056 |
| 1033 | 12-04 11:18 | 240,338 |
| 1034 | 12-04 11:21 | 252,840 |
| 1035 | 12-04 12:42 | 311,390 |
| 1036 | 12-04 14:12 | 486,663 |
| 1038 | 12-04 15:45 | 216,756 |
| 1040 | 12-04 16:06 | 268,184 |
| 1041 | 12-04 17:57 | 405,533 |
| 1043 | 12-04 17:58 | 407,826 |
| 1044 | 12-04 19:53 | 160,855 |
| 1045 | 12-04 20:22 | 225,222 |
| 1047 | 12-04 20:51 | 293,006 |
| 1048 | 12-04 21:10 | 336,871 |
| 1049 | 12-04 22:21 | 393,309 |
| 1050 | 12-04 22:25 | 400,230 |
| 1051 | 12-04 23:12 | 454,894 |
| 1053 | 12-04 23:24 | 101,421 |
| 1054 | 12-04 23:47 | 197,235 |
| 1055 | 12-05 01:04 | 247,067 |
| 1056 | 12-05 01:19 | 400,129 |
| 1057 | 12-05 01:24 | 301,337 |
| 1058 | 12-05 01:25 | 308,490 |
| 1059 | 12-05 01:26 | 434,551 |
| 1060 | 12-05 01:33 | 325,266 |
| 1061 | 12-05 02:29 | 388,110 |
| 1062 | 12-05 02:31 | 391,577 |
| 1064 | 12-05 02:33 | 399,801 |
| 1065 | 12-05 03:49 | 469,383 |
| 1067 | 12-05 03:54 | 478,400 |
| 1068 | 12-05 04:29 | 497,350 |
| 1069 | 12-05 04:46 | 507,154 |
| 1070 | 12-05 04:51 | 516,853 |
| 1072 | 12-05 05:49 | 183,610 |
| 1073 | 12-05 06:07 | 206,117 |
| 1075 | 12-05 06:52 | 276,595 |
| 1076 | 12-05 07:01 | 302,907 |
| 1077 | 12-05 07:06 | 313,629 |
| 1079 | 12-05 08:21 | 423,413 |
| 1081 | 12-05 08:23 | 426,040 |
| 1082 | 12-05 08:52 | 472,634 |
| 1083 | 12-05 08:53 | 475,870 |
| 1084 | 12-05 09:11 | 504,828 |
| 1085 | 12-05 09:24 | 118,182 |
| 1086 | 12-05 10:11 | 178,291 |
| 1087 | 12-05 10:30 | 206,959 |
| 1088 | 12-05 10:45 | 243,265 |
| 1090 | 12-05 10:50 | 266,884 |
| 1091 | 12-05 11:17 | 284,589 |
| 1092 | 12-05 11:33 | 302,062 |
| 1093 | 12-05 11:53 | 322,813 |
| 1094 | 12-05 12:13 | 352,461 |
| 1095 | 12-05 13:27 | 382,040 |
| 1097 | 12-05 13:51 | 410,167 |
| 1098 | 12-05 13:59 | 436,103 |
| 1099 | 12-05 14:08 | 445,259 |
| 1100 | 12-05 14:17 | 452,896 |
| 1101 | 12-05 14:36 | 491,675 |
| 1102 | 12-05 15:06 | 505,715 |
| 1103 | 12-05 16:32 | 230,910 |
| 1105 | 12-05 16:39 | 239,226 |
| 1106 | 12-05 16:42 | 243,534 |
| 1107 | 12-05 16:43 | 248,408 |
| 1108 | 12-05 17:00 | 281,187 |
| 1109 | 12-05 18:09 | 335,057 |
| 1111 | 12-05 18:54 | 352,823 |
| 1112 | 12-05 19:05 | 362,455 |
| 1113 | 12-05 19:17 | 375,461 |
| 1115 | 12-05 19:23 | 385,733 |
| 1116 | 12-05 19:40 | 416,248 |
| 1117 | 12-05 19:43 | 420,369 |
| 1118 | 12-05 19:45 | 431,996 |
| 1119 | 12-05 20:59 | 487,591 |
| 1121 | 12-05 21:03 | 503,481 |
| 1122 | 12-05 22:07 | 148,134 |
| 1123 | 12-05 22:19 | 164,799 |
| 1125 | 12-05 22:21 | 179,863 |
| 1126 | 12-05 22:39 | 205,000 |
| 1127 | 12-05 22:53 | 243,725 |
| 1128 | 12-05 23:22 | 264,327 |
| 1129 | 12-05 23:25 | 280,051 |
| 1130 | 12-05 23:45 | 335,684 |
| 1131 | 12-06 00:21 | 353,424 |
| 1132 | 12-06 01:16 | 381,251 |
| 1135 | 12-06 07:02 | 324,680 |
| 1137 | 12-06 07:17 | 378,849 |
| 1138 | 12-06 07:33 | 390,625 |
| 1139 | 12-06 07:55 | 398,396 |
| 1140 | 12-06 08:17 | 410,153 |
| 1141 | 12-06 08:48 | 431,642 |
| 1142 | 12-06 09:30 | 445,288 |
| 1144 | 12-06 09:42 | 465,040 |
| 1145 | 12-06 09:56 | 479,833 |
| 1146 | 12-06 10:35 | 502,999 |
| 1148 | 12-06 12:32 | 160,187 |
| 1150 | 12-06 13:17 | 240,145 |
| 1152 | 12-06 14:57 | 410,767 |
| 1154 | 12-06 15:02 | 437,061 |
| 1156 | 12-06 15:07 | 470,037 |
| 1151 | 12-06 15:10 | 486,518 |
| 1157 | 12-06 15:13 | 499,959 |
| 1159 | 12-06 15:15 | 501,284 |
| 1160 | 12-06 15:17 | 501,284 |
| 1161 | 12-06 15:19 | 70,731 |
| 1162 | 12-06 15:30 | 516,505 |
| 1163 | 12-06 15:35 | 92,936 |
| 1164 | 12-06 16:08 | 151,449 |
| 1165 | 12-06 16:15 | 163,067 |
| 1166 | 12-06 16:17 | 167,365 |
| 1167 | 12-06 16:27 | 203,550 |
| 1168 | 12-06 16:35 | 216,697 |
| 1169 | 12-06 16:40 | 237,262 |
| 1171 | 12-06 16:51 | 155,217 |
| 1172 | 12-06 17:06 | 175,642 |
| 1173 | 12-06 17:42 | 341,236 |
| 1174 | 12-06 17:48 | 351,417 |
| 1176 | 12-06 18:00 | 383,072 |
| 1177 | 12-06 18:19 | 243,904 |
| 1179 | 12-06 18:35 | 445,589 |
| 1180 | 12-06 18:36 | 448,360 |
| 1181 | 12-06 18:37 | 454,839 |
| 1182 | 12-06 18:42 | 481,163 |
| 1183 | 12-06 19:03 | 500,706 |
| 1184 | 12-06 19:18 | 94,849 |
| 1186 | 12-06 19:50 | 204,966 |
| 1188 | 12-06 20:23 | 299,239 |
| 1191 | 12-06 20:52 | 408,310 |
| 1192 | 12-06 21:13 | 451,052 |
| 1193 | 12-06 21:20 | 465,994 |
| 1194 | 12-06 21:28 | 476,517 |
| 1195 | 12-06 22:03 | 516,515 |
| 1197 | 12-06 22:21 | 141,853 |
| 1198 | 12-06 22:46 | 172,444 |
| 1199 | 12-06 22:47 | 177,340 |
| 1200 | 12-06 22:53 | 200,314 |
| 1201 | 12-06 23:40 | 296,537 |
| 1203 | 12-06 23:57 | 352,635 |
| 1204 | 12-07 00:04 | 388,773 |
| 1205 | 12-07 00:11 | 405,510 |
| 1206 | 12-07 00:32 | 515,714 |
| 1207 | 12-07 00:44 | 139,729 |
| 1208 | 12-07 01:07 | 234,014 |
| 1209 | 12-07 01:15 | 254,786 |
| 1210 | 12-07 02:11 | 373,779 |
| 1212 | 12-07 03:00 | 471,610 |
| 1214 | 12-07 03:01 | 471,610 |
| 1215 | 12-07 03:03 | 473,476 |
| 1216 | 12-07 03:55 | 513,122 |
| 1217 | 12-07 04:04 | 76,627 |
| 1218 | 12-07 04:48 | 152,650 |
| 1220 | 12-07 05:39 | 205,174 |
| 1222 | 12-07 06:51 | 255,567 |
| 1224 | 12-07 07:45 | 301,753 |
| 1225 | 12-07 08:37 | 433,340 |
| 1227 | 12-07 09:13 | 474,127 |
| 1229 | 12-07 09:14 | 481,118 |
| 1230 | 12-07 09:48 | 509,790 |
| 1231 | 12-07 10:21 | 139,879 |
| 1233 | 12-07 10:38 | 191,417 |
| 1234 | 12-07 10:52 | 197,309 |
| 1236 | 12-07 11:25 | 235,985 |
| 1237 | 12-07 11:50 | 278,007 |
| 1238 | 12-07 13:18 | 311,084 |
| 1240 | 12-07 13:20 | 315,981 |
| 1241 | 12-07 13:37 | 335,643 |
| 1242 | 12-07 13:40 | 352,878 |
| 1243 | 12-07 14:05 | 375,672 |
| 1244 | 12-07 14:42 | 401,347 |
| 1245 | 12-07 15:14 | 433,511 |
| 1247 | 12-07 15:51 | 476,642 |
| 1248 | 12-07 16:06 | 486,109 |
| 1250 | 12-07 16:33 | 511,016 |
| 1251 | 12-07 16:58 | 85,732 |
| 1253 | 12-07 16:59 | 96,226 |
| 1254 | 12-07 17:00 | 105,018 |
| 1255 | 12-07 17:10 | 114,178 |
| 1256 | 12-07 17:18 | 127,420 |
| 1258 | 12-07 17:27 | 180,803 |
| 1259 | 12-07 17:42 | 210,140 |
| 1260 | 12-07 18:00 | 240,057 |
| 1261 | 12-07 18:21 | 302,854 |
| 1263 | 12-07 18:50 | 396,722 |
| 1264 | 12-07 19:05 | 440,218 |
| 1265 | 12-07 19:14 | 484,162 |
| 1266 | 12-07 19:22 | 508,186 |
| 1267 | 12-07 19:39 | 130,200 |
| 1268 | 12-07 19:45 | 172,098 |
| 1269 | 12-07 19:54 | 209,392 |
| 1270 | 12-07 19:58 | 222,485 |
| 1271 | 12-07 20:08 | 249,552 |
| 1272 | 12-07 20:12 | 261,982 |
| 1274 | 12-07 20:25 | 304,463 |
| 1275 | 12-07 20:29 | 319,862 |
| 1276 | 12-07 20:33 | 324,786 |
| 1277 | 12-07 21:11 | 365,195 |
| 1278 | 12-07 21:16 | 384,244 |
| 1279 | 12-07 21:21 | 391,124 |
| 1280 | 12-07 21:26 | 395,848 |
| 1281 | 12-07 21:40 | 405,735 |
| 1282 | 12-07 21:58 | 413,743 |
| 1284 | 12-07 22:52 | 451,592 |
| 1285 | 12-08 00:06 | 501,318 |
| 1287 | 12-08 00:38 | 507,179 |
| 1289 | 12-08 01:38 | 183,564 |
| 1291 | 12-08 01:56 | 206,815 |
| 1293 | 12-08 02:32 | 217,809 |

### Landed packages

034 CHECK-PROFILE-1, 034 CI-PARALLEL-1, 034 COHORT-FIDELITY-1, 034 COHORT-SMALL-1, 034 CORPUS-SLOT-1, 034 DEMANGLE-06-1, 034 DOCS-034, 034 EXPORT-034, 034 FLAKE-CRATES-WALK-1, 034 GATE-SELECT-3, 034 GATE-SELECT-4, 034 HARNESS-SMALL-1, 034 HARNESS-SMALL-2, 034 HOOKS-SMALL-1, 034 INDEX-CAST-1, 034 LAND-SMALL-10, 034 LAND-SMALL-11, 034 LAND-SMALL-2, 034 LAND-SMALL-3, 034 LAND-SMALL-4, 034 LAND-SMALL-5, 034 LAND-SMALL-6, 034 LAND-SMALL-7, 034 LAND-SMALL-8, 034 LAND-SMALL-9, 034 LLM-SPEND-13, 034 LLM-SPEND-14, 034 LLM-SPEND-15, 034 M3, 034 M4, 034 M5, 034 M7-2, 034 M8-FOLLOW-1, 034 PINS-RETIRE-1, 034 PREFETCH-CHECK-1, 034 PROF-ATTRIB-1, 034 PROF-ATTRIB-2, 034 PROF-ATTRIB-3, 034 PROF-ATTRIB-4, 034 PROF-ATTRIB-5, 034 RECORDED-ROOTS-SUBSET-2, 034 RECORDED-ROOTS-SUBSET-3, 034 RECORDED-ROOTS-SUBSET-4, 034 SPECS-PRUNE-1, 034 SPECS-STORE-1, 034 TESTS-FLAKE-1, 034 TIDY-1, 034 TIER-PIN-RETIRE, 034 TOOLS-SMALL-1, 034 TOOLS-SMALL-2, 034 TWINS-1, 034 TWINS-2, 034 TWINS-3, 034 TWINS-4, 036 ACCESSOR-ADMIT-1, 036 ACCESSOR-STAGE-1, 036 ADDRESSED-LOCAL-1, 036 ADDRESSED-LOCAL-CTOR-1, 036 ALIAS-GETTER-1, 036 ATOMIC-CAST-1, 036 ATOMIC-SDK-1, 036 BOARD-HELD-1, 036 BOARD-LIVE-WINS-1, 036 BOARD-REMOTE-1, 036 BOARD-REMOTE-2, 036 BOARD-STOPPED-1, 036 BOARD-WAITING-1, 036 BUILT-SET-RENDERED-1, 036 CALL-RESULT-NARROW-1, 036 CALL-RESULT-REFERENCE-1, 036 CALLEE-IMPLICIT-ASSIGN-1, 036 CALLEE-IMPLICIT-ASSIGN-1B, 036 CALLEE-IMPLICIT-ASSIGN-1C, 036 CALLEE-OWNERS-ALLOC-1, 036 CALLER-SHAPE-1, 036 CAPTURE-AGREE-1B, 036 CAPTURE-READER-1, 036 CARRIED-OUTPUT-1, 036 CBC-PRIMARY-1, 036 CHECK-UNDER-LOAD-1, 036 CIPHER-RECORDED-1, 036 CLASSIFY-COMPOSED-1, 036 CLASSIFY-COMPOSED-2, 036 CLASSIFY-MOVES-1, 036 CLASSIFY-REPLACED-1, 036 CLASSIFY-TIER-1, 036 CLEANUP-LIVE-TARGET-1, 036 CLEANUP-WHOLE-1, 036 CLIENT-DOCS-TOOLS-1, 036 CLIENT-DOCS-TOOLS-2, 036 CLOSURE-LOCALS-1, 036 CLOSURE-LOCALS-1B, 036 CLOSURE-ORDER-1, 036 CLOSURE-ORDER-1B, 036 CODEC-CALLEES-1, 036 CONSTRUCT-LOCAL-4, 036 CONSTRUCT-LOCAL-5, 036 CONSTRUCT-LOCAL-6, 036 COORD-RECORDS-1, 036 COPIES-ROW-1, 036 CORPUS-STAGES-SPEED-1, 036 COVERAGE-SHARE-1, 036 CTOR-COPIES-1, 036 CTOR-INLINED-1, 036 CTOR-INLINED-1B, 036 CTORS-DTI-WRITERS-1, 036 DERIVED-SAVE-PT-1, 036 DESTRUCTOR-RESET-1, 036 DESTRUCTOR-RESET-2, 036 DIFFERS-840-1, 036 DRIVER-PARAMS-1, 036 DRIVER-RECORDS-1, 036 DRIVER-RECORDS-2, 036 DROPPED-ARGS-STUB-1, 036 EARLY-GATES-HANG-1, 036 EARLY-GATES-SCOPE-1, 036 EARLY-GATES-SLOT-WAIT-1, 036 EARLY-ROOTS-1, 036 ELEMENT-SPEC-1, 036 ELEMENT-SPEC-2, 036 ELEMENT-WRITES-1, 036 EMPTY-BODY-A1-COST-1, 036 EMPTY-BODY-COST-1, 036 EMPTY-BODY-KEEP-1, 036 EMPTY-BODY-MILESTONE-1, 036 EMPTY-BODY-REUSE-2, 036 EMPTY-BODY-SIGNAL-1, 036 ENTRY-BOARD-PROOF-1, 036 ERASE-GENERIC-FIX-1, 036 ERASE-SHIFT-1, 036 EXPORT-LIBROOTS-1, 036 FANOUT-SLOT-2, 036 FANOUT-SLOT-ENFORCE-1, 036 FLAGS-STORED-MEASURE-1, 036 FOLD-VIEW-MEMO-1, 036 FORMS-NOTE-2, 036 GATE-1004-1, 036 GATE-1037-FIX-1, 036 GATE-1202-MEM-1, 036 GATE-853-1, 036 GATE-860-1, 036 GATE-874-1, 036 GATE-881-1, 036 GATE-898-1, 036 GATE-900-1, 036 GATE-BISECT-1, 036 GATE-BISECT-FIX-1, 036 GATE-CORPUS-SPEED-1, 036 GATE-EMPTY-CTOR-1, 036 GATE-FIX-1074, 036 GATE-FIX-1089, 036 GATE-FIX-1134, 036 GATE-FIX-1136, 036 GATE-FIX-1147, 036 GATE-FIX-2, 036 GATE-FIX-3, 036 GATE-FIX-4, 036 GATE-FIX-5, 036 GATE-HYGIENE-1, 036 GATE-STARVE-1, 036 GATE-TARGET-TRIM-1, 036 GATE-TARGET-TRIM-2, 036 GENERATE-MEMORY-1, 036 GENERIC-PROOF-ROUTE-1, 036 GOLDEN-REGATE-ANCHOR-1, 036 GOLDEN-TAG-PUSH-1, 036 GRADE-MEMORY-2, 036 GUARD-WEB-FETCH-1, 036 GUI-FONT-FILTERS-1, 036 GUI-FONT-FILTERS-2, 036 HANDLER-CONTEXT-A, 036 HANDLER-READS-1, 036 HANDLER-READS-2, 036 HANDLER-RESPELL-1, 036 HANDLER-SHAPES-1, 036 HARNESS-ATOMIC-EXCHANGE-1, 036 HARNESS-PROPERTY-OPERATOR-1, 036 HARNESS-SPEED-1, 036 HARNESS-SPEED-2, 036 HARNESS-TRAP-1, 036 HEADER-CTOR-1, 036 HEAP-CTOR-FOLD-1, 036 HELD-RECORDS-1, 036 HELD-SELECT-1, 036 HELD-SELECT-2, 036 HOOK-LLM-SHARED-1, 036 HOST-LINT-1, 036 INLINE-GETTERS-SINGLE-EXIT-1, 036 INLINE-HEADER-NAMES-1, 036 INLINE-MEM-INIT-1, 036 INLINE-NOFRAME-1, 036 INLINE-RECHECK-O3, 036 INLINED-CASES-1, 036 INTERLEAVED-MEMBER-COPY-1, 036 INTERLEAVED-MEMBER-COPY-2, 036 JUDGE-BASELINE-1, 036 JUNCTION-GUARD-1, 036 KEPT-ENTRIES-1153, 036 L2C-AND-SLOT-1, 036 L2C-ERROR-LIST-1, 036 LAND-FINISH-206-1, 036 LAND-HOOKS-1, 036 LAND-NUMBER-RACE-1, 036 LAND-PIN-1, 036 LAND-RACE-1, 036 LAND-SMALL-12, 036 LAND-TICK-DONE-1, 036 LEAD-CLIENT-1, 036 LICENCE-MIT-1, 036 LIFT-MEMORY-1, 036 LIMITS-CLOCK-1, 036 LLM-SPEND-16, 036 LLM-SPEND-17, 036 LLM-SPEND-18, 036 LLM-SPEND-19, 036 LLM-SPEND-20, 036 LLM-SPEND-21, 036 LLM-SPEND-22, 036 LLM-SPEND-23, 036 LLM-SPEND-24, 036 LLM-SPEND-25, 036 LLM-SPEND-26, 036 LLM-SPEND-27, 036 LLM-SPEND-28, 036 LLM-SPEND-29, 036 LLM-SPEND-30, 036 LLM-SPEND-31, 036 LLM-SPEND-32, 036 LLM-SPEND-32B, 036 LLM-SPEND-33, 036 LLM-SPEND-34, 036 LLM-SPEND-35, 036 LLM-SPEND-36, 036 LLM-SPEND-37, 036 LLM-SPEND-AGY-1, 036 LLM-SPEND-AGY-10, 036 LLM-SPEND-AGY-11, 036 LLM-SPEND-AGY-2, 036 LLM-SPEND-AGY-3, 036 LLM-SPEND-AGY-4, 036 LLM-SPEND-AGY-5, 036 LLM-SPEND-AGY-6, 036 LLM-SPEND-AGY-7, 036 LLM-SPEND-AGY-8, 036 LLM-SPEND-AGY-9, 036 LOAD-ORDER-1, 036 LOADS-NESTED-CALL-1, 036 LOOP-COUNTER-WIDEN-1, 036 MANAGER-TEMP-1, 036 MILESTONE-824-1, 036 MIRROR-1, 036 MIRROR-2, 036 MIRROR-3, 036 MIRROR-4, 036 MTARRAY-CTOR-1, 036 MTARRAY-DTOR-1, 036 MTARRAY-DTOR-2, 036 ORPHAN-STOP-1, 036 ORPHAN-STOP-2, 036 ORPHAN-STOP-2B, 036 ORPHAN-STOP-3, 036 ORPHAN-STOP-LIVE-1, 036 PACKET-ARRAY-LOOP-1, 036 PACKET-CTOR-1, 036 PACKET-CTOR-2, 036 PACKET-CTORS-1, 036 PACKET-CTORS-2, 036 PACKET-FRAME-HOME-1, 036 PACKET-HARNESS-0, 036 PACKET-HARNESS-1, 036 PACKET-HARNESS-CORPUS-1, 036 PACKET-ID-TABLE-1, 036 PACKET-PRIMS-1, 036 PACKET-ROOTS-0, 036 PACKET-SCHEMA-1, 036 PACKET-SCHEMA-2, 036 PACKET-SCHEMA-3, 036 PACKET-SCHEMA-4, 036 PACKET-SCHEMA-5, 036 PACKET-SCHEMA-5B, 036 PACKET-TEMPLATE-SPECIAL-1, 036 PACKET-TEMPLATE-SPELL-1, 036 PACKET-WIRE-LAYOUT-1, 036 PHASE4-BODIES-1, 036 PLACE-CONTEXT-FAMILY-1, 036 PLACE-ELEMENTS-1, 036 PLACE-HELD-CONTEXT-1, 036 PLACE-READS-1, 036 PLACE-READS-2, 036 PLACE-READS-3, 036 PLACE-READS-4, 036 PLACE-READS-4B, 036 PLACE-READS-5, 036 PLACE-READS-6, 036 PLACE-SCRIBE-4, 036 PLACE-SCRIBE-5, 036 PLACED-LOCAL-2, 036 PLANS-ONCE-1, 036 PROGRESS-PACKETS-2, 036 PROGRESS-SPECS-1, 036 QUEST-NOTICE-1, 036 QUICK-CLOSE-1, 036 READ-BOOL-FOLD-1, 036 READ-BOOL-LOOP-KEYS-1, 036 READ-T-FRAME-1, 036 READ-T-FRAME-2, 036 READ-T-FRAME-3, 036 READ-T-FRAME-3B, 036 READ-T-JOIN-VALUE-1, 036 READER-STACKS-1, 036 READPACKET-EXIT-2, 036 READPACKET-EXIT-3, 036 READPACKET-EXIT-4, 036 READPACKET-EXIT-5, 036 READPACKET-EXIT-6, 036 READPACKET-EXIT-7, 036 READPACKET-INLINE-CTOR-1, 036 READPACKET-INLINE-CTOR-2, 036 REBUILT-STATE-1, 036 RECEIPT-INPUTS-1, 036 RECORD-SINF-1, 036 RECORDED-TOOLS-1, 036 RECORDED-TOOLS-2, 036 RECORDED-TOOLS-3, 036 RECORDED-TOOLS-3B, 036 RECORDS-THEN-SCRIBE-1, 036 RED-958-STORE-TEST-1, 036 REGATE-ACCEPTS-FILE-1, 036 REGION-JOINS-1, 036 RESOURCE-LAST-1, 036 RESTACK-KEPT-1, 036 REVALIDATE-DUE-1, 036 ROUTE-PROOF-0, 036 S2C-REST-7, 036 SAMPLE-HOST-1, 036 SCRIBE-CHAIN-1, 036 SCRIBE-CHAIN-2B, 036 SCRIBE-CHAIN-3, 036 SCRIBE-CLAUDE-1, 036 SCRIBE-CLAUDE-2, 036 SCRIBE-CLAUDE-3, 036 SCRIBE-CLAUDE-4A, 036 SCRIBE-CLAUDE-4B, 036 SCRIBE-CLAUDE-5, 036 SCRIBE-CLAUDE-6, 036 SCRIBE-CONTEXT-FAMILY-1, 036 SCRIBE-PATHS-1, 036 SCRIBE-PRINT-TIMEOUT-1, 036 SCRIBE-READS-1A, 036 SCRIBE-READS-1B, 036 SCRIBE-READS-2, 036 SCRIBE-READS-3, 036 SCRIBE-READS-4, 036 SCRIBE-READS-5, 036 SCRIBE-READS-6, 036 SCRIPTS-TOOLS-2, 036 SEAL-INIT-1, 036 SENDER-PAIRS-2, 036 SENDER-PAIRS-3, 036 SERVER-STUBS-1, 036 SHADER-DECLS-1, 036 SHADER-DECLS-2, 036 SHADER-DECLS-3, 036 SIGNED-SWAP-UB-1, 036 SIGNED-SWAP-UB-1B, 036 SPLIT-LOAD-1, 036 STATIC-INIT-MTMATH-1, 036 STATIC-INIT-MTMATH-2, 036 STORE-CHECK-SPEED-1, 036 STORE-OVERWRITE-1, 036 TAIL-COPY-JOIN-1, 036 TAILS-WALK-NARROW-1, 036 TEARDOWN-SPEED-1, 036 TESTS-SMALL-1, 036 THREE-BODIES-1, 036 TOOL-FRICTIONS-1, 036 TOOL-FRICTIONS-2, 036 TREE-CLEAN-1, 036 TWINS-EVERY-TIME-1, 036 TWINS-PLACE-1, 036 TWINS-PLACE-2, 036 U1-COUNT-1, 036 UNIT-OPT-KEY-1, 036 UNIT-STATICS-1, 036 VALIDATE-LEVEL-CU-1, 036 VALIDATE-LEVEL-CU-2, 036 VECTOR-TRANSFER-1, 036 VOID-ALLOC-1, 036 WAKE-GATE-2, 036 WIRE-ARRAY-LENGTH-1, 036 WIRE-BLOB-1, 036 WIRE-FIXED-ARRAY-1, 036 WIRE-GAPS-1, 036 WIRE-GAPS-2, 036 WIRE-LAYOUT-HANDLERS-1, 036 WIRE-LAYOUT-HEAP-ANCHOR-1, 036 WIRE-LAYOUT-OUTPUT-PATH-1, 036 WIRE-LAYOUT-PATHS-1, 036 WIRE-LAYOUT-SCHEDULE-1, 036 WIRE-LENGTH-1, 036 WIRE-LOGIN-1, 036 WIRE-LOOP-BOUND-1, 036 WIRE-PARAMS-1, 036 WIRE-REST-1, 036 WRITE-SIZE-CUT-1, 036 WRITE-SIZE-CUT-2, 036 WRITER-CALL-HELD-1, 036 WRITER-ELEMENT-1, 036 WRITER-LOOP-VALUE-1, 037 AUDIT-P7, 037 CI-REVAMP-1, 037 DOCS-EXPLORER-1, 037 DOCS-EXPLORER-2, 037 DOCS-EXPLORER-EDIT-1, 037 E2D-EDIT-1, 037 EDIT-SPKG-1, 037 EFL-EDIT-1, 037 EFL-EDIT-2, 037 EFL-REACH-1, 037 PUBLISH-READY-1, 037 SHADER-ENUM-SMALL-1, 037 SHADER-SLOTS-5, 037 TEST-BINARIES-1, 039 ADMISSION-OBSERVE-1, 039 CHALLENGE-ECHO-1, 039 CHANNEL-FETCH-1, 039 CHANNEL-MOVE-IN-1, 039 CHARACTER-CREATE-1, 039 CLIENT-DRIVER-2, 039 CLIENT-DRIVER-3, 039 CLIENT-ERROR-CODES-1, 039 CLIENT-FLOW-DOCS-1, 039 DL-VERSIONS-1, 039 DOCS-DATA-FACTS-1, 039 DOCS-DATA-FACTS-2, 039 DOCS-SERVER-1, 039 DOCS-SERVER-2, 039 DOCS-SERVER-EDIT-1, 039 ENTRY-CHANNELS-1, 039 ENTRY-LOGIN-1, 039 GAMEDATA-CATALOG-1, 039 HOOK-PC23-1, 039 JOB-NAMES-1, 039 LOG-STRUCTURED-1, 039 LOGIN-SLICE-1, 039 OTEL-1, 039 PARTY-AREA-1, 039 REAL-CLIENT-LEAD-1, 039 SERVE-LIFECYCLE-1, 039 SERVE-LOAD-1, 039 SERVE-PRESENCE-1, 039 SERVER-CLI-ERRORS-1, 039 SERVER-DATA-SHAPE-1, 039 SERVER-GATE-STALE-1, 039 WEB-DL-1, 039 WIRE-GEN-1, 039 WIRE-GEN-2

