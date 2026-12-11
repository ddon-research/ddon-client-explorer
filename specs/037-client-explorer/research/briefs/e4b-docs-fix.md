Slots: none.

# Brief: plan-E4B-DOCS-FIX: the client docs' class pages fixed where E4 found them wrong (037 B17)

Role: implementer, plan-E4B-DOCS-FIX. Time box: 3 hours. At 2.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

## Where you work

- **Only** in the ddon-data-s2 docs worktree `D:/ddon-data-s2-wt/e4b-docs-fix` (branch `e4b-docs-fix`, from ddon-data-s2's `main` at c81532c0a, sparse: no `client/`). Never write `D:/ddon-data-s2/client/` or the main checkout (its `.vscode/settings.json` is the user's dirty work); sample files are read from `D:/ddon-data-s2/client/` read only. Never push: the coordinator merges.
- Read only: the explorer at `D:/ddon-client-explorer` (main 36f3b18) and the reconstruction sources `D:/ddon-data-s2/recompilation/src/DD_ONLINE/prog`.
- No receipts, trains or corpus. The repository's own docs conventions apply (its AGENTS.md or contributing notes, and the client docs rules: memory of this project's coordinator, summarised: c* data layer under every r* page, readable prose, no reconstructor internals, the date once on Home).

## Why

E4-DOCS-CHECK compared the explorer's field tables with the class pages both ways: 202 disagreements; in 95 the sources (the reconstruction's `load`/`save` and DWARF) side with the explorer's schema, so the page is wrong. The report, with each finding, its kind and its source: `D:/ddon-client-explorer/docs/research/e4/disagreements.md` (both the command's rows and the 94 resolved by hand). Kinds on the docs side: order (50), page only (17 schema-right), record missing (5), no page (2), plus the hand-filed ones (21) and E3C's prose findings (PC record sizes beside DWARF's PS4 sizes, rMaterial's LUT texture entries, the rLayout read columns, rEffectProvider's save and load widths, rZone's load count).

## The work

1. Fix each docs-side finding on its page: the member order as the load reads it, a missing record or member added, a wrong row removed, the PC sizes beside the PS4 sizes, each with its source as the page cites sources today. A finding that turns out schema-side on a closer read goes into the handoff for B18, not into the page.
2. If the pages are generated (find the generator: a page that a generator writes is fixed in the generator, never by hand), fix the generator and regenerate.
3. Check: build the explorer at `D:/ddon-client-explorer` (read only; `cargo run --release -p ddon-cli -- docs-check --docs D:/ddon-data-s2-wt/e4b-docs-fix/docs --format md`) and report how many of the 95 it no longer reports; run the docs site's own check if it has one.

## Done

- Each docs-side finding fixed or moved to B18 with its reason; `docs-check`'s counts before and after.
- Signed commits on `e4b-docs-fix`.
- Your final message: the counts and what is left.
