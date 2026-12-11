Slots: none.

# Brief: plan-DOCS-EXPLORER-EDIT-1: an editor's pass over the explorer docs (037 B2610)

Role: editor, plan-DOCS-EXPLORER-EDIT-1. Backlog B2610. Budget 1 h. At 50 min, commit what is green, write the receipt (`cut short: …`) and end.

IDA: none

No model call.

**Lead:** 037's lead moves 0. The count: explorer docs pages edited, of 25. The user, 2026-12-07: "For ddon-explorer you should have two main audiences and split the documentation structurally accordingly: end users who need a handbook / user manual and developers who want to understand how it works", with "zensical, arc42, Diataxis, draw.io diagrams per page to visualize, glossaries, linking, keeping the audience in mind". The developer guide refers to the data repository (ddon-data-s2) for the formats rather than repeating them.

## Where you work

- **The repository:** `D:/ddon-client-explorer` (public), `main` at 88bc0a6, with the site DOCS-EXPLORER-1 wrote: the user manual, the developer guide, the glossary and the writing contract under `docs/`.
- **Your branch:** a worktree there on `docs-explorer-edit-1` from main, at `D:/ddon-client-explorer-wt/docs-explorer-edit-1`. Read the explorer's `AGENTS.md` first.
- **Pushing:** push nothing; the coordinator merges and pushes.
- **Commits:** signed.
- **Your receipt** goes in your worktree of this repository, on a branch `037-docs-explorer-edit-1`.
- **Waiting:** wait in the foreground. End your turn only when done or blocked.

## What to do

Read the writing contract, then each part as its reader would:

- **The user manual** is for players and modders who run the explorer: every page says what to do and what they will see, in the game's own names, with no library internals.
- **The developer guide** is for programmers using or changing the library: the arc42 pages say why, the references say exactly what, and every format or class detail is a link to ddon-data-s2's page, never a copy.

Fix phrasing, structure, the order of sections, a term not glossed at first use, a missing link (a manual how-to to its command reference; a developer page to the data repository's format page), and text that speaks to the wrong reader. Never change a fact: a fact you doubt goes into the receipt as a finding, with the page and line.

## Done

- The docs check exits 0: `bash tools/docs/check.sh --quick` (about 2 s) and `uv run --project tools/docs --locked zensical build --strict --clean -f zensical.toml` (about 3 s). Name both in the receipt with exit and seconds.
- The receipt names the pages edited and the findings left for a fact check.
