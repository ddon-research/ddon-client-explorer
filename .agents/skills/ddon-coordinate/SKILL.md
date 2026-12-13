---
name: ddon-coordinate
description: The coordinator's procedures for the active specs, for the main session only - resuming, briefing and spawning role agents, landing (land merge, the accumulated gate, milestones, records, push, progress block), a wave's and a spec's end, and the usage gate. Use at session start and whenever a role agent reports.
---

# Coordinating the active spec

The protocol is `specs/orchestration.md` (protocol v2); this skill is its checklist. Role agents (`.agents/agents/`) do one package each; everything here is the coordinator's. The integration branch is `develop`.

## Resume

1. `.specify/active-specs.json` lists the specs with work (`.specify/feature.json` names the content spec Spec Kit works on). Each one's `roadmap.md` → *Resume here* says what is next, and `tasks.md` holds each package's status. The spec order is AGENTS.md's Planning; the cross-spec rulings R1–R15 are `specs/replan-2026-10-10/interfaces.md`.
2. Check the running agents before starting anything.
3. After a pause, and at 00, 06, 12 and 18 local when a landing merged since the last round, revalidate the backlog with the `ddon-backlog-revalidate` skill before filling places (orchestration §11).

## Keep going

- Work through packages and phases until blocked on the user or on a protected action. A report never ends the turn: put status notes in the same message as the next action, and start the next package or train in the turn that lands the last one (2026-10-11: the user had to ask "why did you stop?").
- **A finished spec stays finished.** New work that uses its tool or its results is a package of the active spec, and the finished spec's heading says "moved to" (2026-10-23: the LLM runs on 026's goldens, added as 030 plan-P8, reopened 030 at 33/34 in `/progress`; they are 026 plan-P20).
- **Spec Kit compliance for every new spec or spec extension (`.agents/rules/speckit.md`):** Before briefing or launching workers on a new spec or extension phase, run `speckit-specify` -> `speckit-plan` -> `speckit-tasks` in strict `.specify/templates/{spec,plan,tasks}-template.md` format (`spec.md` with `US1..USn`, `plan.md`, and `tasks.md` with `[ID] [P?] [Story]` `Tnnn` items + numbered `Bxxxx` backlog items). Never invent ad-hoc root markdown files (`extension-plan.md`, etc.).
- **The coordinator's own code** (tools, hooks, scripts that gate) runs its tests before its commit: `cargo xtask check --since develop` for its paths (2026-10-23: a commit to the LLM tool's kinds failed its check on develop).
- **A ruling that adds a `body.inferred` kind or an admission route gets a cheap attempt to disprove it before a build** (M1's P5, the user, 2026-11-06): plant the wrong value at unit level and see whether the proposed check refuses it.
- Leniency and strictness rulings and new inference kinds are yours (constitution 2.11.0): working C++ beats exactness, inferences stay marked and counted, and the comparator stays fail-closed. The user decides system-level changes, deleting evidence and changes to the goal; a new dependency or pinned tool needs no approval (AGENTS.md "Use libraries").
- **Parallelism** (the user, 2026-10-16 and -17): run packages in disjoint globs side by side, but land tooling that every later agent depends on before spawning more agents. The one exception to running side by side is a timed window: a package asks before its idle rounds, and no CPU-heavy work starts until it reports back.
- **The start rule and the board** (the user, 2026-11-06; 031 plan-T29; orchestration §1, §11):
  - **Start** a package that needs slots only while the queue is under 2; `guard_agent` refuses one whose brief's first line says `Slots: needed` otherwise, with the numbers. Don't add a package because a place is free: ask whether it would run or queue.
  - **What counts:** corpora and trains. A package that only runs diagnostics takes no slot, nor do reviewers, researchers, planners and tool packages.
  - **How many:** about 4 slot-using agents for scribe-heavy mixes and 6 for comparator mixes, as a starting point the log corrects.
  - **On the heartbeat,** read `target/tools/bin/cargo xtask / agy_telemetry.py board` rather than transcripts. Act on its flags, and read what a wait is before messaging: a queued run isn't a stuck agent, and a message can stop a run.
- **Other Claude sessions on the machine are load too** (the user, 2026-10-17). Before a timed window (an A B A, a profile, a package's idle rounds), message each peer coordinator (`list_sessions`; by its `local_…` id, never its name, and never its linked sessions) "quiet window: start" with the length and what to hold, ask it to reply with `send_message` to this session's id, and start timing only once each has confirmed (`list_events` when no reply comes). Sample `Get-Counter '\Process(*)\% Processor Time'` for load outside any session. Open the window with `land quiet start <why>` and close it with `land quiet over`, then message "quiet window: over".
- **The machine's own hold** (LAND-SMALL-2, train 757): open a timed window with `cargo xtask / agy_telemetry.py land quiet start <why>`, which holds every gate and `land merge`'s gate start while its marker exists, and end it with `land quiet over`, which starts a gate that fell due. A timed claim is one A run, then one B run; A B A or A B A B only when the pair detects no effect (`.agents/rules/performance.md`).
- **Lean (the user, 2026-10-17; 029 C-19):**
  - **Budgets:** every brief has one (implementer 2 h by default and 3 h at most, reviewer 30 min, research 45 min). At the budget, send a wrap-up.
  - **Reviews:** only for code where a bug would pass silently or destroy something: oracles, provenance and dumps, comparator and verdict code, deletion and locks, scripts that gate or delete, and code that starts detached or long-lived processes (the 2026-11-29 console storm: `research/postmortems/2026-11-29-console-storm.md`). Each is 30 minutes on that one risk. A wave or a spec's end gets one 45-minute review. Speedups that `--exact` proves, docs, research and plain tooling get none.
  - **Gates by situation:** an implementer's five gates come from its role file. Develop's gate runs `ci` and the cohort corpus on the accumulated merges, and documentation checks run at C1 (D11).
- **Pauses:** a pause message says "end your turn; my resume wakes you", never "wait": a waiting agent polls, and P28's 430 polls cost $55 (2026-10-17).
- **Audits:** an agent past its work-time budget or past 300k context gets `cargo xtask / agy_telemetry.py retro audit` over its transcript at its landing (waits, repeated commands, refusals, context size, cost); the progress block's efficiency line covers the rest. Turn confirmed waste into a hook, a script or a brief change.
- **The coordinator writes no code** (the user, 2026-10-23).
  - Every change to code, tests or tooling, however small, goes to a role agent with a short brief: an implementer in a worktree, with a 30–60 min budget for a small one. It lands with `land merge`.
  - Why: each coordinator turn re-reads the whole context (at 400k, about $0.08 a call), and the work's diffs and test output then stay in it for every later turn. On 2026-10-23, the per-spec API lines took about 25 such calls.
  - The coordinator keeps briefs, rulings, judgements and records under `specs/`, starting and finishing trains, and reading a few lines to decide.
  - **One exception:** a fix of a few lines, with its test, that unblocks a landing already under way (a step `land` refuses). Anything larger is a package even then.
- Use subagents for broad searches and for reviews where a bug would pass silently. A fact that a few tool calls can find needs no subagent.
- Never `cd` into a worktree: it moves this session's working directory. Use `git -C <path>` and absolute paths.
- Keep no state only in the scratchpad: copy the ledger (`research/ledger.md`) and scripts (`research/scripts/`) into the spec before a restart; pending briefs are copied by the PreCompact hook (the hooks' executable's `session_state`, 029 P45), so write briefs into `research/briefs/` directly.

## The lead number and the queue (the user, 2026-12-03)

The user: "I feel like we are chasing small increments again and got lost in all the small changes each subagent proposes." Two plans made from the goal, held against the backlogs, showed how: 036's count stood at 196 for 91 landings, and 037's reader work stopped while six feature merges added no class (`specs/036-packet-io/research/rethink-036-compare-a/report.md`, `specs/037-client-explorer/research/rethink-037-compare/report.md`).

- **One number leads each spec** and stands in its roadmap's first lines: 036, client packet methods with code at a done tier, of 1,261; 037, classes editable by field, of the client's classes (the user, 2026-12-07; about 258 of 295 by a static scan until EDIT-LEDGER-1 measures it); shader requests reached (506 of 7,860) is paused with the whole shader line until a season 2 server exists. Every implementer brief states the change it expects in it, and every landing or merge records what it moved. A package that reached "the next wall" moved 0; two at 0 in one lane send the lane back to the plan.
- **The queue comes from the plan and its census, never from a hand-back.** A hand-back's proposal is filed under Deferred unless it names the lead number it moves. A free place is not a reason to start a package: this outranks the stop hook's reminder until 036 B2110 changes the hook.
- **An experiment that decides a route runs before any further package of that route** (036 B1863 waited 67 landings behind the route it would have replaced).
- **A count the work cannot move is fixed first** (036's inline-only column stood at 0 whatever was rendered; 037's "byte for byte" counted carried bytes).
- **A check is questioned before it is tuned.** A brief states its gate as a command with its seconds. A package gate past about 5 minutes, or a run over the whole client or corpus, leaves the package and becomes a milestone run; it is not made faster (037 B2089: 256 runs, 72 wall-hours in four days, three speed packages).
- **A tool or speed item names the seconds a planned package pays for it each day,** or it is not filed.
- **A backlog item is at most 800 characters:** the mechanism, the files, the count it moves, when it is done. No history.
- **When the lead number has not moved in a day of landings, plan again from the goal** without waiting for the user to notice: one researcher and one planner who have not read the backlog (`specs/036-packet-io/research/briefs/rethink-036-research.md` and `rethink-036-plan.md` are the pattern), a comparison that judges every open item against the plan (`rethink-036-compare-a.md`, `-b.md`), the coordinator's rulings, then `apply.py`. On 2026-12-03 this closed 152 of 036's 178 judged items in about 80 minutes.

## The usage & concurrency gate

- Antigravity runs without Claude's `get_usage` / `ddon-board` / `SubagentHandback` tools: monitor active subagents via `manage_subagents(Action="list")` and `target/tools/bin/cargo xtask / agy_telemetry.py board`.
- **agy llm-tool switch** (`ddon-llm agy status --json`): exit 3 means batch `ddon-llm` agy variation runs are off; never flip `ddon-llm agy|codex on|off` without the user's instruction.
- **Git commits:** omit any `Co-Authored-By:` trailer for Antigravity-produced commits (signed with the user's global git identity only).

## Drive Spec Kit (the user, 2026-11-28)

A spec's start and end go through `cargo xtask / agy_telemetry.py spec open <NNN-name>` and `spec close <NNN>` (LAND-SMALL-2): `close` refuses while an agent of the spec runs, moves its open items to the next active spec, commits and fast-forwards `main`.

The coordinator runs Spec Kit's skills itself, in the user's place: `speckit-specify`, `-clarify`, `-plan`, `-tasks`, `-analyze`, `-checklist`, `-converge`, `-implement` and `-constitution`, each the steps that add value (AGENTS.md, Planning). They are listed by name only (`skillOverrides` `name-only`, for context). A clarify question that only the user can answer goes to the user; everything else the coordinator answers from the evidence and the rulings.

## Open and close a spec

A spec's records come from a tool, not from hand (the user, 2026-11-29; B1462). Use `cargo xtask / agy_telemetry.py spec open <NNN-name>` and `spec close <NNN>` once they exist. `spec open` scaffolds spec.md's Status, tasks.md's `## Backlog`, roadmap.md's *Resume here* (with its `- **Golden:**` and `- **Last landed:**` lines) and the golden index, seeded from the previous spec's last golden, plus `.specify/feature.json`. `spec close` sets Status closed, moves the open items through a revalidation, fast-forwards main and moves feature.json. Until then, do those steps by hand at a spec's start and end: 034's first landing (741) failed three times on a roadmap without them.

## Adopt a spec (031 plan-T9)

Before a spec's Status line turns `adopted`, two read-only `ddon-researcher` runs of 30 minutes each read it in fresh context. They get only `spec.md` and the files it cites, and no brief beyond the paths:

- **The paraphrase,** written to `research/reviews/draft-paraphrase.md`: what the draft proposes, and how the existing system works, per the draft alone. Compare it with the intent, and fix the draft where they differ.
- **The claims ledger,** written to `research/reviews/draft-claims.md`. Every number and causal claim is labelled `measured (command, input)`, `estimate (source)` or `inferred`. Each measured one that takes under 5 minutes is re-run from the sidecars. A claim it cannot confirm counts as refuted.

Adopt once both are committed and their findings are applied. `land` refuses an adoption without them, at `start` on the candidate and at `finish` before the push. The user gives intent and guidance and is never asked to review or read a spec (memory `intent-not-review`). The Status line's waiver (`the user` with a quotation holding `waive`) is only for the user's own choice, never the normal route.

## Spawn a package

- **One call writes a package's records** (036 COORD-RECORDS-1): write the brief (orchestration.md §4: `Slots:` first, `# Brief: plan-<ID>: <title> (Bnn, Bnn)`, an `IDA:` line) anywhere, then `cargo xtask / agy_telemetry.py package open <spec> <ID> --brief <file> --backlog Bnn[,Bnn] --title <text> --status-note <text>`. It refuses a taken id (a `### plan-<ID>` heading, another brief at `research/briefs/<id>.md`; R10's S2 and T38 each reused an older id, 2026-11-08 and -09), a brief the spawn guard would refuse, and a backlog id not open or running for another package. Otherwise it puts the brief at `research/briefs/<id>.md`, marks the items `plan-<ID> (brief …, running)`, writes the heading with its `**Status: running**` line, and commits both on develop, signed, under the develop lock: spawn at once. File every new package cut from research/planning first with `backlog add --spec <NNN> --section "<heading>" --text "<text>"` BEFORE spawning implementers (including autonomous explorer waves) so the reservation ledger and DDON Board `Backlog` column stay accurate. A read-only package that does not land (a researcher's) ends with `package close <spec> <ID> --report <path> --verdict <text>`. Read the queue with `backlog queue [--spec NNN]`, never tasks.md whole.
- A review brief goes in `research/briefs/<package>-review.md`; never write over another package's brief (2026-10-23: 030 A1's brief overwrote `p5.md`).
- **Files first, and the whole stack first** (2026-10-25, while the priority is load/save): a lifting package's brief names the harness roots and files it should free. Its step 1 lifts each wall in turn with diagnostic plants, until those files load in the harness or three walls have passed. Below three walls it builds; otherwise it stops and reports the stacks. Estimates from first walls alone missed the walls behind them in P84, P86 and P91; measuring the stacks first is what found P90's 1,288 files and P92's 11,125.
  - **Before the stack, the format** (2026-10-26): a root not in `resources/format-census.txt` is only unclassified, not known to match. Before a package targets a root, a byte check compares what the PS4 load reads (field widths, table strides, offsets) with a sample of the PC files. A root that differs goes into the census. rTexture's 81,927 files ranked first in plan-allroots4 until plan-P102 found their 4-byte offset tables, which the PS4 load reads as 8-byte. P100b, P101 and part of P102 had gone into that root.
- The `guard_agent` hook refuses a spawn that breaks these rules, naming the fix (the user, 2026-10-23: `/usage` listed only the implementers by name):
  - `TypeName` is one of the project's roles (`.agents/agents/<role>.md`), never a built-in type (`self`, `research`, `browser`) or a fork (those carry about 20k more tokens a turn and no write guard, 029 F13);
  - its description is its task title, `<role> · <spec> <package>: <what it does>`, which `/usage` and `cargo xtask / agy_telemetry.py usage` attribute by its spec;
  - a brief its prompt names is committed;
  - a brief whose first line says `Slots: needed` waits while the slot queue is 2 or more. Write `Slots: needed` or `Slots: none` in every package's first line; with no marker or no slot log, the spawn passes.
  - **IDA work takes the `-ida` variant** (031 plan-Zg3; 2026-11-14: Zh1), never a plain role pointed to scripted idalib; a brief whose IDA words are not IDA work says `IDA: none` on a line of its own;
  - **quota-bound work ends at exhaustion** (031 plan-Zg3): a brief that names agy or another quota-bound loop carries a `## At exhaustion` section: the agent commits its work, its queue and a handoff, and ends. At the reset, spawn a fresh agent with that handoff; never let an agent wait for a window (2026-11-13: Zr10 waited a day in sleep loops, re-billing its context past the cache's hour and holding a slot).
- A review brief says what to test and what would show the risk, in the research framing (C-24), never as an attack. It doesn't set block or route in advance: the reviewer judges each finding, and you rule on it at landing (M1's P6a: S45's brief said "findings go into a follow-up", and two of them would have been blocks). A role agent whose reply a safety classifier stopped (its final message says so) ends with nothing: respawn it with the lead it left and the brief reworded (2026-10-23: P4a2's first reviewer, stopped twice under a brief headed "Attack").
- The brief's Done carries the structure item (orchestration §4); a replacement package names what it replaces and adds its `architecture_test/frozen.rs` entry at its landing.
- A brief quotes what the agent needs from a spec document, or cites its section as `D:/ddon-client-explorer/.agents/scripts/agy_telemetry.py section <file> '<heading>'`; never "read X in tasks.md" or "see orchestration §N" (2026-10-17: agents read the 112 KB file whole and kept it in context; the `guard_read` hook now refuses that in a worktree; `research/context-cost.md`).
- A brief names no shell recipe that the role file or AGENTS.md already covers (2026-10-17: a stale "if `SSH_AUTH_SOCK` is set" line in three briefs led agents to echo the variable beside git, which a worktree refuses).
- **Reuse before you spawn** (the user, 2026-11-16: "if an agent has not yet reached / is not close to 300k tokens context, we should reuse them, that increases cache efficiency and the speed at which they can pick up the follow-up work"). When an agent finishes, give it the next package instead of spawning a fresh one when all three hold:
  - its context is under 100k tokens (REUSE-CUT-1, 2026-12-06, `specs/efficiency-retrospectives/research/reuse-cut-1/report.md`: past about 100k a reuse costs more than a fresh start's 32k context and 11 orientation turns; 120 of 159 reuses since 11-26 were past 116k, about $100 a week): the audit's context figure or the idle hook's reusable list (B324);
  - the next package is in its area: the same files, crate or tool, or a continuation of its branch;
  - it can start within about 55 minutes of the agent's last turn, while its cache is warm.

  Size the package to the room left: an agent at 35-40% takes an S or M package, never an L (2026-12-05: MTARRAY-DTOR-1 ran out of context after one experiment).

  Commit the new brief as for a spawn, then `send_message` the agent with:
  - the brief's path;
  - its new branch, which it makes with `git switch -C <spec>-<package> <base>` in its own worktree;
  - a word that its previous package's receipt stays where it is.

  Its warm `target/` is the main gain: a fresh worktree rebuilds the workspace before its first gate. Record each hand-over with `cargo xtask / agy_telemetry.py land reuse <agent> <new branch>`, so `land finish` keeps that worktree and its `target/`. It refuses an agent whose last response is more than 55 minutes old (the prompt cache's hour), and it prints the worktree and the `git switch -C <branch> develop` line for the brief. If an agent fails any of the three conditions, spawn fresh. Count the reuses in the retrospective.
- **Worktrees are a pool, never thrown away** (the user, 2026-11-29: "Why are you removing the worktrees? … This is inefficient … You can also do things like git clean or reset in a worktree. Then you avoid having to reclone the git history"). A worktree's warm `target/` (12 to 34 GB, minutes to rebuild) and its checkout outlive the agent that made it.
  - **Pause:** `manage_subagents` the agent, or have it commit and end its turn, and keep its worktree. Record the agent id and worktree path in *Resume here*.
  - **Resume:** `send_message` to that agent id resumes a stopped or ended agent in its own worktree with its context. This is the subagent form of `agy --resume <conversation-id>`. Past the cache's hour the resume re-bills its context once. That still beats a fresh agent while the context is under about 40% of its window.
  - **A fresh agent cannot take over a kept worktree.** Claude Code pins a worktree subagent to its own worktree, so its `EnterWorktree` to another one is refused ("would not give this agent write access there", TEST-SPEED-1b, 2026-11-29). The routes that work:
    1. **Resume the same agent** with `send_message`. Before its landing, `land reuse <agent> <next branch>` keeps its worktree, and the agent runs it itself before each of its own item-by-item `land merge` calls (land 706 emptied a live worktree that skipped it).
    2. **For a fresh agent, move the warm build:** right after the spawn, move the kept worktree's `target/` into the new agent's `.claude/worktrees/agent-<id>/target`, a rename on the same disk, before its first build. Registry crates are reused; the workspace's own crates rebuild, because their path changed.
  - **Landing:** a landed package's worktree goes back to the pool, detached at develop, not removed (B1375 makes `land` do it). Until then, a `land merge` teardown of a worktree whose area has a next package is refused by hand: hand the worktree over first.
  - **Removal** only for a worktree whose area has no next package, or when disk forces it (keep the least recently used out first). Copy its scratch out first. Never remove one while its agent could still be resumed: with the folder gone, its git falls through to the main checkout.
  - **Target dir cleanup & disk monitoring (local `C:` / `D:` and remotes):** Every time a worktree is removed, immediately delete its matching `CARGO_TARGET_DIR` (`C:\ddon-client-explorer-wt\target-*`). Reuse fixed target slots (`target-slot-1`, `target-slot-2`) instead of accumulating unbounded `target-<pkg>` folders, delete `llvm-cov-target` after gates pass when not reusing immediately, check `Get-PSDrive C,D` before local builds/spawns (`PreInvocation`/`PreToolUse` enforce `60 GB` warn / `30 GB` spawn / `25 GB` cargo floors), and monitor `df -h` on remotes.
- **Resume or respawn** (`research/context-sharing.md`): resume an agent (`send_message`) for a follow-up within its package while it is below about 300k tokens and within 55 minutes of its last turn; past either limit, spawn a fresh one with a handoff (its receipt, what is left, the files): a resume past the cache's hour rewrites the whole context (030's retrospective F1: $30 over 14 such resumes). An agent that will wait longer than that (a batch, a window, a decision) commits, writes its receipt `cut short: <what is left>` and ends; a fresh agent takes the handoff. A worktree with no commit is removed when its agent stops, and the agent then cannot be resumed. So an agent that stops to ask for a ruling commits first (its notes or plants under `research/scripts/<package>/`), and its brief says so (2026-11-08: Q2's and Q2c's first agents were lost that way). Never fork a research or review agent into an implementer, nor the coordinator: a fork re-reads its parent's whole context on every turn.
- **A message waits for the agent's next tool round** (the user, 2026-11-14). When `send_message` answers "queued for delivery", the `delivery_report` hook reads the agent's transcript and, when it sits in a foreground call, adds a `Delivery:` note: the call, its start, its `timeout`, the minutes before the message can arrive and the processes under it. Act on it in the same turn: when the message must arrive now (a wrap-up, a correction) or the note says the call is past its own timeout, stop the tree it names (`taskkill /PID <pid> /T /F`) and say why in the message. No note means the agent is between calls and reads it at its next one.
- Spawn the role agent (`ddon-implementer`, `ddon-planner`, `ddon-reviewer`, `ddon-editor`, `ddon-researcher` or `ddon-scribe`) via `invoke_subagent` (with `Workspace: "branch"` for worktree roles); research of any kind goes to `ddon-researcher`. Each role has a `maxTurns` cap of about three times its median (F15).
- **A new agent gets the coordinator's loaded copy of `AGENTS.md`,** not the files on disk: after an edit to it, agents spawned before the coordinator's next compaction or restart got the old text. After such an edit, quote the changed rule in the brief of every agent spawned before the next compaction. Rule files and skills are read from disk when they load.
- **Tiered Gemini model strategy (Hydrogen & Neon only; avoid Carbon and Claude Opus/Sonnet):** all `.agents/agents/*.md` use `model: inherit`:
  - **Complex reverse-engineering / multi-step implementation** (e.g. `SHADER2-EDIT-2`, `EFL-EDIT-3`): `--model gemini-pro-orchestrator-neon` on remote SSH `agy -p`; `inherit` (Hydrogen) or `pro` (Neon) via local `invoke_subagent`.
  - **Routine implementation / mechanical typing / small fixes**: `--model gemini-4-hydrogen-high` on remotes; `inherit` via local `invoke_subagent`.
  - **Read-only research / backlog triage / broad scans**: `--model gemini-4-hydrogen-medium` (or `gemini-4-hydrogen-low`) on remotes; `flash` via local `invoke_subagent`.

## Land a package (orchestration.md §6–§7)

**Merge at once, gate later** (the user, 2026-11-28; B1275; memory `merge-at-once-gate-later`). `land start`, `land run` and `resume` no longer exist: `land` takes `merge`, `gate`, `quiet`, `milestone`, `regate`, `finish`, `apply-proposed`, `status`, `logs`, `abandon`, `reuse` and `sweep`.

1. **Land:** `D:/ddon-client-explorer/.agents/scripts/agy_telemetry.py land merge <branch> [--carried <branch>]`, in seconds, under the branch's `### plan-<ID>` heading. Agents land their own items. Before each of its own `land merge`, an agent with work left runs `land reuse <agent> <next branch>`.
   - It trusts the branch's `receipt.md`, which must be ok at its tip. `--carried` trusts the branch's own passing check: use it when a stale golden reddened only the corpus row of a branch that changes no output. An output change with no corpus of its own lands as it is: the gate classifies the window against its golden directly, and the milestone checks the rest (B2192).
   - Read its output whole: no `tail` or filter, which `guard_bash` refuses.
   - While a merge or a finish holds `target/orchestration/develop.lock`, develop takes no commit: wait for the lock to go.
2. **The gate runs on develop's accumulated merges:** it is due after a quiet spell (no merge for 30 min). `land gate --force` runs it now.
   - It runs ci and the cohort corpus, and tags the golden (GATE-TIER-1, B1382). The full corpus runs only at milestones (memory `e2e-only-at-milestones`).
   - A red gate bisects to the merge that brought the failure, and that merge's fix goes first (B1363: a failure no single merge reproduces is the gate's own).
3. **Finish:** `land finish <N>` needs no judgement file. Statuses default from each receipt and the branch's commits; pass `--judgement` only to override one.
   - It ticks the packages' backlog items and those their briefs carry, and files each unfiled proposal as a new item, unless an open item already cites that package's receipt or proposal.
   - It rewrites *Resume here*'s train line (`- **Last landed:**`) and moves the ended agents' `target/` folders to `target/orchestration/trash/` for a detached `land sweep <N>`. A `target/` that a process or a gate uses stays.
   - `land apply-proposed <package>` applies a landed receipt's `[[proposed]]` replacements (each `file`, `old` and `new`, the old text found exactly once) in one signed commit.
   - It makes no golden tag, `usage.md` or golden-index edit when no output changed.
   - It does the merge, records, push, teardown and the progress block.
   - A package with work left gets a new backlog item for the rest (its receipt's `state` line).
4. **After a landing that changes `tools/cargo xtask / agy_telemetry.py/`, `tools/ddon-recorded-tools/` or the hooks,** run `cargo xtask hooks-install`: `target/tools/bin` keeps the old build until then.
5. **Report,** then spawn the next package in the same turn.

Reviews, where a brief asks for one: a `ddon-reviewer` hands back its report with a `Report: <path>` first line, which the `report_save` hook writes; commit it on develop. Contested findings cite evidence; settled ones stay in `tasks.md`'s `## Settled findings`.

- **Names:** a package's branch is `<spec>-<package>`, and it lands under its `### plan-<package>` heading, which `guard_agent` writes at the spawn from the brief's title line.
- `guard_bash` refuses a push of anything but `main`, develop and tags, a forced push and a deleting one. Never type a recursive delete of a variable path; `land` calls `teardown.sh`.
- **Disk:** each worktree's `target/` holds 12 to 34 GB. The pool (above, "Worktrees are a pool") keeps one warm worktree per active area. Trim it only when `df` says so: under 150 GB free, remove the least recently used worktree whose area has no queued package. `land finish` moves the ended agents' ones to `target/orchestration/trash/`, and its detached `land sweep <N>` deletes them (run it by hand when the trash is not empty); `cargo xtask / agy_telemetry.py cleanup --finished-targets --yes` does it by hand. For everything else, run `bash tools/orchestration/cleanup.sh --repo D:/ddon-client-explorer --report …` (a dry run), read it, then run it with `--apply`. Before deleting a bundle, check that no running package uses it (`target/orchestration/keep-bundles.txt`).

## Remote devices: pushes and pulls (the user, 2026-12-06)

Work goes to MorphoServer (Windows, `ssh morph@MorphoServer`, repo `/f/ddon-client-explorer`) and the NanoPi R6C (Linux aarch64, `ssh sehkah@nanopi`, repo `~/src/ddon-client-explorer`). This PC (`D:/ddon-client-explorer` and `D:/ddon-client-explorer`) is the only integrator.

- **Delegating via SSH headless `agy -p`:** Antigravity's `invoke_subagent` is local-only, so remote delegation runs headless `agy` over SSH (with `--model <tier>`, `--output-format stream-json --dangerously-skip-permissions`, and `--resume <conversation-id>` for follow-ups; see the tiered Gemini strategy above):
  - **NanoPi:** non-login SSH lacks `~/.local/bin` on `PATH` — invoke `/home/sehkah/.local/bin/agy -p ...` (or `bash -lc "agy -p ..."`).
  - **MorphoServer:** invoke `agy -p ...` inside `/f/ddon-client-explorer` (or its active worktree), launching long jobs detached with logs under `F:/scratch/<package>/` and `-o BatchMode=yes -o ConnectTimeout=10` on SSH.
- **One direction each way.** A remote session never pushes, to GitHub or anywhere: it commits on its package branch and reports the branch and head. This session fetches that branch over SSH (`git -C <local checkout> fetch <ssh host>:<remote repo path> +refs/heads/<b>:refs/remotes/<host>/<b>`: a remote-tracking ref, forced, so a re-fetch after the remote amends works; MorphoServer takes `/f/…` or `F:/…`), and the remote pulls only from `origin`.
- **Signed here.** Remote commits are not signed with the user's key, which stays on this PC. Before merging, re-sign them onto the base: `git rebase -S <base>` on a local copy of the fetched branch, author kept. Then merge with a signed merge commit, check `git log --format='%G?'` reads `G` for each, and push `main` from here.
- **Before every package handed out:** over SSH, the remote checkout is clean, on its default branch, and at origin's head (`git fetch origin && git status --porcelain && git rev-parse HEAD origin/main`). Never hand out a package against a stale base (and preserve any active dirty worktree unless explicitly instructed to continue or clean it).
- **After every merge here:** tell each remote session that works on that repository to `git pull --ff-only` its `main` before its next package.
- **One writer per repository per device.** At most one package per repository on a remote, and the NanoPi runs at most one write-heavy task at all (`jobs = 4`, `--test-threads 4`, `coverage --no-gpu`).
- **Identity and history.** Remote history is linear (no merges; rebase onto `origin/main`). After landing, the remote runs `git switch main && git pull --ff-only && git branch -D <b>`.
- **Briefs are self-contained.** A remote session has none of this PC's hooks, skills, global rules or receipts. Each brief says: never push; write only in the clone/worktree and on `F:` (MorphoServer) or under `~` on the NVMe (NanoPi); double-quote the client path (`Dragon's Dogma Online`); enforce output hygiene (`cargo test -q`, bounded `rg -m`/`fd --max-results`/IDA output, redirect huge gate logs to scratch + tail only); reply with branch, head, commands and counts. The coordinator writes the receipt from that reply.
- Record each remote assignment with `remote assign <spec> <ID> --host H --session S --backlog Bnn [--lane DIR] [--prompt research/briefs/<id>.prompt.md]` and end it with `remote done` or `remote park`.
- Also update `D:/ddon-client-explorer/target/orchestration/agy-remotes.json` when launching or landing remote SSH `agy` lanes (`{pkg_id: {spec, item, title, host, conv_id, model, status, started_at}}`) so `DDON Board` (`--board-merge`) shows live remote runs alongside local sessions.
- The full pitfall table and open questions: `specs/efficiency-retrospectives/research/distributed-pitfalls-1/report.md`.

## The context check (the user, 2026-10-24)

The automatic compaction runs at 550k (`autoCompactWindow` in Antigravity compaction settings). Never ask the user to run `/compact`, and never hint at it: a manual one throws away the cache that the automatic one would have used (the user, 2026-10-24).

- **Execution & context discipline (Orchestrator mode):** Avoid unnecessary `Neon <-> Hydrogen` handbacks once context reaches `>= 180k` (switching models rebuilds prompt cache cold), never poll `manage_task status` inside 60 s (wait reactively), and keep long local gate logs redirected to scratch files (or delegated to a short-lived `flash`/`hydrogen` subagent) instead of streaming thousands of lines into coordinator context.

- Your only job is to keep nothing that lives only in the context. Commit and push the records, *Resume here* (the running agents and trains with their ids), the briefs and the decisions at each break. From about 450k, do this before the next long step, so the automatic compaction can fire at any call.
- Agents keep running through a compaction, and their notifications arrive after it, except a bare `waiting:` line, which the wake gate stops (orchestration.md section 9).

## Restart

A restart of Antigravity kills every subagent and every background command this session runs (trains, corpus runs, dumps, harness runs): nothing works through it. Only what is on disk survives: branches, worktrees, receipts, handoffs, develop. When the user wants one, or a change needs one (renamed agent types):

1. **Pick the point** where nothing long is cut off: just after the running train lands (a killed train reruns whole).
2. **Ask every running agent** to stop at the end of its current step, commit, write its handoff (done, left, the exact next command) and end its turn.
3. **Checkpoint *Resume here*:** every agent, its branch and handoff, and the exact next commands; commit and push them.
4. **Check the machine, not only the logs:** the processes (`Get-CimInstance Win32_Process` for reconstructor, WSL, cargo, clang, python) and each agent's newest transcript time. Stopping a background task wakes its agent, which may start new work. `restart-check` (to come, B1344) will print `safe` or what still runs.
5. **Say "safe to restart"** only when no train, corpus, build or agent runs.
6. **After the restart,** start fresh agents from the handoffs.

## A wave's end

- Run the end gates:
  - the A B A timing against the anchor (D13, about 12 min), escalated only past its thresholds;
  - one 45-minute wave review by a `ddon-reviewer`.

  Confirmed findings become tasks before the next wave. At a spec's end, run `aba.sh` once with the anchor and once with the spec's first golden as A (two `spec` rows in the performance ledger; a cumulative ratio past +10% goes to the user), and `buildtime`. A performance spec's last golden, after its dependency train, becomes the next anchor: its executable kept in `target/ab/<tag>/`, `resources/counters-anchor.json` replaced by its counters, and one bridging row of three pairs against the old anchor, so the next spec's steps stay comparable.
- Run `D:/ddon-client-explorer/.agents/scripts/agy_telemetry.py structure delta --base <the wave's first golden> --head <its last>` and put its output in the wave review's brief. A confirmed `structure` finding at orchestration §8's trigger (a guard dodged, a third copy, a replaced mechanism grown, a function the next wave extends at 7 parameters) becomes a fix package before that lane's next content package; one below it goes into the brief of the next package that touches its files.
- **The light retrospective** (`specs/efficiency-retrospectives/plan.md`): `D:/ddon-client-explorer/.agents/scripts/agy_telemetry.py retro --since <the wave's first golden> --label "<spec> W<n>"` writes the ledger row; a metric past its threshold against the previous row is a finding for the wave review.
- Dispatch the hosted CI on integration (`gh workflow run ci.yml --ref <integration>`) and read its result.
- Start the report with the progress block.

## A spec's end (C1)

**Mandatory default end-of-spec gate for every spec (enforced by `.agents/scripts/agy_hook_bridge.py`):**

Before closing `spec.md` (`Status: Closed`) or clearing `.specify/active-specs.json`, execute and record:
1. Write `specs/NNN-*/research/retrospective.md` covering completed scope, spend/efficiency metrics, bottlenecks, and concrete follow-ups.
2. Revalidate, check, and improve all five engineering pillars at spec end at the latest:
   - **Docs:** audit feature/how-to/reference pages against code, run `cargo xtask site --write --data-docs D:\ddon-data-s2\docs` + `zensical build --strict --clean`, and polish with `ddon-editor`.
   - **Tests:** close black-box unit (`crates/*/tests/it/`) and conformance (`tests/conformance/`) gaps, check delta/full `cargo xtask check` + `cargo xtask doc` + `cargo xtask conformance`.
   - **Performance:** profile hot paths touched by the spec, remove accidental O(N²) or redundant I/O, and clean stale target/worktree artifacts.
   - **Tools (`xtask`):** verify and improve workspace automation, delta checks, schemas, and `cargo xtask` developer workflows.
   - **Harness & Hooks (`.agents/`):** audit `agy_hook_bridge.py`, `agy_telemetry.py`, skills, rules, and templates; apply improvements before closing `spec.md`.

Run `cargo xtask ci --docs` on integration, and fix what the documentation steps find before the spec's review (029 D11). Run `cargo xtask / agy_telemetry.py flakes` there too: each test it names failed and then passed on the same tree or train commit, and becomes a backlog item or a `research/test-flake-*.md` row (035 CLOSE-REST-3, N4).

**The export at a spec's end, and after major progress** (the user, 2026-10-30): export the spec's last golden with `cargo xtask export --golden golden/<spec>-tNNN --publish D:/ddon-data-s2` (031 plan-EXPORT-PUBLISH-1, `docs/how-to/export-the-recompilation-project.md`): it builds the CLI from the tag, checks the ELF's hash, exports into a staging tree, verifies the five routes with the canary load, prints the published diff and commits in the data repository. Then push it there yourself (`git -C D:/ddon-data-s2 push -q origin main`, after `%G?` reads `G`). That folder is a git repository, so its history keeps the earlier exports: keep no copies beside it. Between spec ends, do the same at a landing whenever the progress block's rendered methods have grown by 1,000 or more since the last export: the golden named in the folder's `export.json`.

The review of the whole spec tests every guard the spec added or widened with new spellings (`.agents/rules/guards.md`). Briefs, prompts and messages describe the work in research terms and say what to do (030 C-24).

The documentation is refreshed as the spec's last package (029 plan-P43, the user, 2026-10-17):

- a read-only audit of every page in `docs/` against the code, the architecture and performance first, with a diagram inventory;
- then the fixes, after the last code train;
- `ci --docs` as its gate.

**The efficiency retrospective** (the user, 2026-10-17; `specs/efficiency-retrospectives/plan.md`) runs before C1 closes: `cargo xtask / agy_telemetry.py retro` over the spec's window, one `ddon-researcher` (60 min) on its report, its ranked outliers, the instructions and the agent harness's settings, then the rulings: mechanical fixes at once, larger ones as packages, instruction text replaced rather than added. The orchestration, the subagents' transcripts, the instructions, the agent harness and the deserialization harness are all in scope.

**The retrospective also lists the Python worth moving to the Rust tooling** (the user, 2026-10-23).

- The ruling of 2026-10-23: the hooks (`tools/cargo xtask / agy_telemetry.py`) and the orchestration (`cargo xtask …`, 026 P22) are Rust; the LLM tool and research scripts stay Python.
- At each spec's end and each light retrospective, check `tools/` for a Python tool that runs on every call, turn or landing, or that has grown past a script. Each one becomes a port package, or a stated reason to keep it.
- A port moves every behaviour its Python has at the port's base, through its tests (026 P22's contract). A Python file whose replacement has landed is deleted, not kept beside it.

**After the retrospective, the spec keeps no scripts** (the user, 2026-10-23; 026 P26): git is the history.

- A script or data file that live code reads moves beside its reader.
- One that a skill, rule, doc or workflow names as a procedure moves into `tools/`, with every reference updated.
- A comment citing where a case came from stays as it is.
- Then `git rm --pathspec-from-file` deletes everything else under the spec's `research/scripts/`, `research/review-scripts/` and `probe/` folders, and its other code files. The spec's documents, ledgers and `.patch` records stay. The census is `specs/026-lifting-engine/research/scripts/p26/inventory.py`.

Fast-forward `main` to integration and push it: `git fetch . <integration>:main && git push origin main`. If `main` diverged, merge with `--no-ff` in a temporary worktree.
