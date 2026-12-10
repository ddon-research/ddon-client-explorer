Slots: none.

# Brief: plan-BACKLOG-REVALIDATE-{ROUND}{SLICE}: open backlog items revalidated and evaluated, slice {SLICE} ({SLICE_TITLE}) ({SPEC} {ITEM_ID})

Role: researcher, plan-BACKLOG-REVALIDATE-{ROUND}{SLICE}, read-only. Time box: 45 minutes. At 40 minutes, write what you have and end.

Output, all under `{SCRIPTS_DIR}` (the active spec's `research/scripts/backlog-revalidate-{ROUND}/`):
- **The verdicts:** `verdicts-{SLICE}.tsv`, in the contract below, one row per open item of your slice and no other row.
- **The headings:** `headings-{SLICE}.tsv` (`spec	heading	status	text`), one row per `### plan-…` heading of your slice's items whose `**Status:` line is stale.
- **Your scripts and their outputs**, beside them, named `{SLICE}_<topic>.py` and `.out.txt`.
- **The report:** your handback, whose first line is `Report: {REPORT_PATH}`. The hook saves it.

IDA: none.

Usage: {WHY_NOW}.

## Never, first

- Never read Codex's auth file, `~/.codex` (not even a stat), the LLM key or the LLM tool's configuration, and make no model call.
- Never change git state or a `tasks.md`; the coordinator applies the verdicts with `.agents/skills/ddon-backlog-revalidate/apply.py`.
- Build nothing: `rg`, `git log`, `ddon-harness-orchestration item` and `section`, and the sidecars only.

## Why

Round {ROUND}: the periodic revalidation (`.agents/skills/ddon-backlog-revalidate/SKILL.md`). Since the last round's apply commit `{LAST_APPLY}`, develop took landings {FIRST_LANDING} to {LAST_LANDING} (`git log --merges --first-parent --oneline {LAST_APPLY}..develop`). A landing can finish an item without ticking it, or tick an item its branch did not do. A receipt's proposal can be filed a second time as a new item. A `running` marker or a plan heading's Status can outlive its package. {OTHER_SLICES} researchers take the other slices in parallel.

## Your slice

{SLICE_HEADINGS} in `{TASKS_PATHS}`: {OPEN_COUNT} open items at `{BASE_COMMIT}`. List the headings with `C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe section <tasks.md> --list`.

{LIGHT_PASS_OR_EMPTY}
<!-- For a Deferred slice, write: "Light pass: these items were judged before. Look only for done, obsolete, duplicate and promote (036's focus now needs the item, or a landing made it cheap and ready: name which). Every other item is `keep`, with the reason exactly `deferred, unchanged` and an empty `next`." -->

## Do

1. **Check each open item's claim against develop today.** Use `git log --oneline` on develop, the landings in the range above, and each landed package's `receipt.toml` (`done` and proposals) under `specs/*/research/scripts/<package>/`. Also check the ticks those landings made: an item ticked whose branch did not do it is a finding for the report. Where a claim is about output, check it against the goldens: {GOLDENS} (each with its bundle; landings after {GOLDEN_LAST_LANDING} are not in them, so take "unchanged since" from their receipts and say so). Never use the item's own old numbers.
2. **One verdict each:** `done` (name the landing, commit or receipt), `obsolete` (which premise is gone), `duplicate` (the id that stays goes in `destination`, from anywhere in the active specs), `stale-marker` (the marker names an ended package: give the whole new text), `keep` (a current, checked reason), `reword` (the text is wrong now: give the whole new text), `defer` (true, but off the focus and not cheap), `promote` (light pass only), or `excluded` (a running package owns it: name it). Be strict: an item stays only with a current, checked reason.
3. **`next` for every item that stays** (keep, reword, stale-marker, promote): `ready S: <first measurable step>` (S, M or L; name its files), `research: <the one question, and where to look>`, or `blocked: <on what>`. Rank the ready items by what they free for {FOCUS}.
4. **Duplicates across slices:** when the other item of a pair lies outside your slice, name it in `destination` and in the report. Never write a row for it.

## The TSV contract (fixed; `apply.py` refuses anything else)

UTF-8, tab-separated, no quoting, exactly this header:

```
spec	id	verdict	destination	next	new_text	reason	evidence
```

- `verdict`: `done`, `obsolete`, `duplicate`, `stale-marker`, `keep`, `reword`, `defer`, `promote` or `excluded`.
- `destination`: the id that stays (duplicate), the target heading's exact text (promote), else empty.
- `next`: `ready S|M|L: …`, `research: …` or `blocked: …` for keep, reword, stale-marker and promote; empty otherwise (and for a light-pass `deferred, unchanged` keep).
- `new_text`: for reword and stale-marker only, the item's **whole new text** as it should read after its id and priority tag: no checkbox, no id, no priority tag, no surrounding quotes, no tab or newline, and no "replace X with Y" or "drop (3)" instruction. Write the sentence the item should say.
- `reason`: one or two sentences; the first is copied into a closed item's note. `evidence`: commands, commits, paths and counts.

## Done

The report must have:
- the counts per verdict;
- every keep, reword and stale marker, with its reason and its `next`;
- the ready items, ranked;
- every duplicate pair, with the id that stays;
- the false ticks found;
- the headings TSV's rows;
- the items you are least sure of, with why, and every claim you took from a receipt or an older golden instead of re-measuring;
- the TSVs' paths.
