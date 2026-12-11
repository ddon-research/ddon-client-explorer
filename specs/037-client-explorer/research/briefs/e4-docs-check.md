Slots: none.

# Brief: plan-E4-DOCS-CHECK: the explorer's field tables against the client docs' class pages, both ways (037 B12, E4)

Role: implementer, plan-E4-DOCS-CHECK. Time box: 3 hours. At 2.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

## Where you work

- **Only** in the explorer worktree `D:/ddon-client-explorer-wt/e4-docs-check` (branch `e4-docs-check`, from the explorer's `main` at 4dcff64). Never modify `C:/ddon-dwarf-reconstructor-rust`, the explorer's main checkout, or anything under `D:/ddon-data-s2` (read only: its docs are another package's to fix). Never push: the coordinator merges.
- The repository's `AGENTS.md` is the rule set; its gate is `cargo xtask check` (the reconstructor's `target/tools/bin` first on PATH if a tool is missing).
- No receipts, trains or corpus. E3C and E3D add classes at the same time: touch no class module.

## Why

037's E4 phase (scope `C:/ddon-dwarf-reconstructor-rust/specs/031-hybrid-reconstruction/research/scripts/explorer-scope-0/scope.md`, section 'The phases', printed with `C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe section <file> '<heading>'`): "The field-table diff against ddon-data-s2's class pages, both ways; the pages name their schema. Done when every disagreement is filed on one side." E3B already found five by hand (037 B12: rMsgSet's read order, rSoundBank's path length and save order, rSoundSourceMSADPCM's trailing chunks, rSoundRequest's absent table, rEffectList's header fields).

## The work

1. **A `fields` command** (its own CLI module): `fields [<class>…] --format json|md` prints each class's field table from the schema (the field-table export E2 set up: name, type, width per layout, order, the source it is cited to).
2. **A `docs-check --docs <dir>` command:** parse the client docs' class pages (`D:/ddon-data-s2/docs`; find their format and where each page lists its fields), and diff them with the schema's field tables both ways: a field on one side only, a different order, a different type or width, a different name. Read the pages' structure, never guess a field from prose: a page whose field list cannot be parsed is reported as unparsed, with the reason.
3. **The report:** run it over every class the schema reads; write the disagreements, grouped by class and kind, to a report the coordinator files (`research/e4/disagreements.md` in the explorer, or the command's output committed there). For each, say which side the sources support (the reconstruction's `load`/`save` and DWARF in `D:/ddon-data-s2/recompilation/src/DD_ONLINE/prog`); that side is right, the other gets the item.
4. **Rows:** synthetic page and schema pairs for each disagreement kind, plus an unparsed page.

## Done

- The two commands; the counts: classes compared, pages parsed and unparsed, disagreements by kind, and how many side with the schema vs the docs.
- `cargo xtask check` passes, with signed commits.
- Your final message: the counts, any crates added (version and licence), and what is left (the docs-side fixes are another package's).
