---
name: ddon-docs-review
description: Audit and review a documentation site (this repository's docs/ or the client docs') after a large addition or before an export that publishes docs - run docs-audit, slice the site into areas, brief one fresh reviewer per area, run the cross-area pass and cut the fix packages.
---

# Review a documentation site

The procedure and its rubric are `docs/how-to/review-the-docs.md`; this skill is the coordinator's order of steps. Run it after a change that adds or rewrites more than about 20 pages, and before an export that publishes docs.

1. **Audit.** `cargo xtask docs-audit --site <SITE> --out target/docs-audit/<site>` (`--site .` for this repository, `--site D:/ddon-data-s2` for the client docs; `--rules <TOML>` when the site declares synonyms or its counts' sources). Read `docs-audit.md`'s table. A check `unavailable` is a decision first: declare what the site lacks, or let the reviewers read that axis. A kind with hundreds of findings is one site-wide backlog item, not per-page rows: open it in `tasks.md` and leave its findings out of the area briefs.
2. **Slice.** From `docs-audit.json`'s `pages` (words, top-level section), cut areas of 30 to 60 pages and at most about 60,000 words, each one reader's task (a nav section, two small ones, or one part of a large one). Keep pages that link each other together. Write each area's paths and its question.
3. **Brief.** One brief per area from `specs/031-hybrid-reconstruction/research/briefs/templates/docs-review-area.md`: the site and commit, the reader, the question, the paths, the neighbouring areas, and the audit's findings on those paths (filtered from the JSON, the site-wide kinds left out). Commit the briefs on develop.
4. **Spawn.** One `ddon-reviewer` per area, each in fresh context, research framing, read-only; they count against the read-only cap. Each returns `research/docs-review/<site>-<area>.md`: its findings table (severity, page, quote, axis, proposed fix), the leads it dismissed, and a summary of at most 300 words.
5. **Cross-area pass.** One more `ddon-reviewer`, fresh, given only the two audit files and the areas' summaries (never the pages): navigation from Home to each area's answer, terms and counts two summaries state differently (with the audit's `claims.inconsistent` and `terms.two-casings`), holes between areas, whether the categories fit. Same table.
6. **Cut the fix packages.** Merge the tables, group the rows by area and axis, and open one backlog item per area (a cross-area row goes to the area of the page it names first) and one per site-wide kind. Each becomes a docs package with its rows as its evidence.
7. **Close.** After the fix packages land, run step 1 again on the same site: the fixed kinds' counts should fall and no new kind appear. Record both runs' counts in the spec's measured evidence.
