Slots: none.

# Brief: plan-DOCS-EXPLORER-2: the explorer docs' arc42 sections 7, 10 and 11 (037 B2611)

Role: implementer, plan-DOCS-EXPLORER-2. Backlog B2611. Budget 1 h 30. At 1 h 15, commit what is green, write the receipt (`cut short: …`) and end.

IDA: none

No model call.

**Lead:** 037's lead moves 0. The count this package moves: explorer docs pages, 25 -> 28, and diagrams 8 -> 11. The user, 2026-12-07: documentation with "zensical, arc42, Diataxis, draw.io diagrams per page to visualize, glossaries, linking, keeping the audience in mind"; the explorer's developers "want to understand how it works", and the format detail lives in ddon-data-s2, linked rather than repeated.

## Where you work

- **The repository:** `D:/ddon-client-explorer` (public), `main` at 27e0ca2, which holds the site (DOCS-EXPLORER-1 and its editor's pass): `docs/developers/architecture/` has the seven arc42 pages written so far.
- **Your branch:** a worktree there on `docs-explorer-2` from main, at `D:/ddon-client-explorer-wt/docs-explorer-2`. Read the explorer's `AGENTS.md` first.
- **Pushing:** push nothing; the coordinator merges and pushes.
- **Commits:** signed.
- **Your receipt** goes in your worktree of this repository, on a branch `037-docs-explorer-2`.
- **Waiting:** wait in the foreground. End your turn only when done or blocked.

## Read first

- The site's contract `docs/about/writing.md` (or wherever the site keeps it) and its glossary: follow them, and add a glossary row for each new term, then `cargo xtask site --write` so the hover file matches.
- The existing arc42 pages under `docs/developers/architecture/`, for their voice and diagram style.
- arc42 sections 7, 10 and 11 from the local clone `C:/Users/morph/Documents/GitHub/arc42/`.

## What to write

1. **arc42 §7, deployment view:** what runs where: the CLI and the GUI on a player's or modder's machine, the client folder it reads in place, the files it writes (exports, documents, mods), and the build and CI machinery a developer meets. Take it from the code and the workspace; invent nothing.
2. **arc42 §10, quality requirements:** the explorer's quality goals as scenarios (source, stimulus, response, measure): byte-identical round trips, the edit ledger's count, the coverage floor, the public-API snapshots, the whole-client verify. Tie each to the check or test that holds it, or mark it *not yet measured*.
3. **arc42 §11, risks and technical debt:** what is open and why it matters: classes not yet editable and what blocks them, payloads an import still carries (rMotionList's import-only unreferenced bytes, B2612), the render crate's coverage on machines without a GPU, the paused shader line. Each with its consequence and what would settle it.
4. One draw.io diagram per page, with its exported `.svg`, in the palette the site's checks enforce; link each page from the navigation and from the pages that mention its subject.

## Done

- The docs check exits 0: `bash tools/docs/check.sh --quick` and `uv run --project tools/docs --locked zensical build --strict --clean -f zensical.toml`. If a hook refuses the full `check.sh`, run those two and say so.
- The receipt names the pages and diagrams added and the checks' commands, exits and seconds.
- Structure: no new tool or script.
