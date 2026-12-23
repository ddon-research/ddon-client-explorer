---
name: ddon-coordinate
description: Coordinator workflow for active Spec Kit specs in ddon-client-explorer — starting/extending specs on main, briefing the 6-agent roster, landing waves, keeping context lean, and closing with the 5-pillar retrospective.
---

# Coordinating Specs in `ddon-client-explorer`

Work directly on `main` (signed commits via `git commit -S`, never `--no-verify`, no `Co-Authored-By:` trailer). Obey `AGENTS.md` and `.agents/rules/speckit.md`.

## 1. Spec Lifecycle
1. Keep `.specify/active-specs.json` pointing to active spec numbers (e.g. `["051"]`, reset to `[]` on close).
2. Draft or extend specs strictly as `specs/NNN-slug/{spec.md,plan.md,tasks.md}` using `.agents/skills/speckit-{specify,plan,tasks}/SKILL.md`. Keep research reports under `specs/NNN-slug/research/` (markdown/scripts only; no game files, dumps, binaries, or scratch `.rs`).
3. Maintain `## Backlog` (`Bxxxx`) items and strict `- [ ] Tnnn [USn] ...` tasks before launching workers.
4. Every spec ends with `specs/NNN-slug/research/retrospective.md` covering the 5 pillars (**docs, tests, performance, `xtask` tools, `.agents/` harness/hooks**) before setting `Status: Closed` in `spec.md`.

## 2. Briefing Subagents (6-Agent Roster)
Include spec and package ID in every `Role` (e.g. `reviewer · 051 DOCS-REV-051: …`).
- `ddon-implementer`: scoped code/test implementation + fast gates.
- `ddon-reviewer`: adversarial time-boxed review of one wave/diff; returns reproduced findings only.
- `ddon-editor`: polish `docs/` and `README.md` against `.agents/rules/docs.md` without changing facts.
- `ddon-planner`: read-only slicing of backlog/format gaps into non-overlapping packages.
- `ddon-researcher`: read-only codebase/client/telemetry measurements into `specs/*/research/`.
- `ddon-researcher-ida`: read-only IDA Pro lookups on private copies (`PC` or `PS4`).

When the user asks for low CPU/RAM load, run builds, tests, and subagents sequentially with:
```powershell
$env:CARGO_BUILD_JOBS="2"; $env:RUST_TEST_THREADS="1"; $env:RAYON_NUM_THREADS="2"
```

## 3. Landing & Gates
- Use `ddon-wave-close` for every wave's verification, artifact cleanup, and signed commit.
- Never run a full `cargo xtask conformance` or `verify` on every wave — reserve milestone walks for `main` milestones.
- Run `ddon-docs-sync` whenever CLI flags, formats, shaders, or risks change.

## 4. Context & `/compact` Hygiene
- Keep outputs bounded (`-q`, `-m`, `-d 1`, `--max-results`, redirected `doc`/`release-check` logs) and read log windows (`<= 250` lines) when files exceed 8 KB.
- When `agy_hook_bridge.py` reports `[context-watch]` at `260k` / `350k`, finish the current atomic step, avoid unnecessary plan↔execute handbacks, and recommend `/compact` at the next milestone commit.
