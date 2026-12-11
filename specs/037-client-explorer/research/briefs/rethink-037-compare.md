Slots: none.

# Brief: plan-RETHINK-037 compare: the plan from the goal held against the open backlog, and every item judged (037 B2086)

Role: researcher, plan-RETHINK-037 (its second step). Backlog B2086 (037). Read-only. Time box: 50 minutes.

IDA: none.

## Why

The user, 2026-12-03: "I feel like we are chasing small increments again and got lost in all the small changes each subagent proposes." They asked for a plan made from scratch for the goal "supporting all read/write roundtrips for all resources first in the season 2 client build", and then: "Afterwards hold that against the current planned backlog. How or why do we deviate from that new plan? Devise learnings." and "Critically judge existing items in 037 and optimize them."

The from-scratch step is done, by two agents that did not read the backlog:
- the plan: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/rethink-037/plan.md`;
- the measured report: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/rethink-037/report.md` (its scripts and outputs under `rethink-037/scripts/`).

Read both whole first. They agree on the substance: 31 classes with 3,110 files have no reader; 30 of them already load and write back in the reconstructor's harness, so the gap is port work from the engine's `load` and `save`; `verify` (85 s) is the proof for a reader package where the full conformance (65 minutes) was being run; a ledger with levels (carried, framed, load-deep) is the honest count; reader work stopped on 2026-12-03 at 15:23 +0100 while feature packages went on.

## Do

1. **Reconcile the two** in one short section: where the plan and the report differ (the class count 290 against 291, three family batches against four lanes, 16 to 20 against 47 to 66 agent-hours for the 31 classes, the first package) and which reading you take, with the reason. The result is "the plan" below.
2. **Every open item judged.** For each open item under `## Backlog` in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/tasks.md` (its own item B2086 gets no row), one row in the revalidation contract (`C:/ddon-dwarf-reconstructor-rust/.claude/skills/ddon-backlog-revalidate/SKILL.md`, sections "Verdicts" and "The TSV"; read them), written by a script to `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/rethink-037-compare/verdicts-037.tsv`:
   - `keep` or `reword`: the item is the plan's work. `next` names its plan package and phase. Use `reword` to optimize it: the whole new text says the one mechanism, the files, the count it moves (classes and files, or the ledger's line) and when it is done, in at most four sentences, with no history.
   - `defer`: true work that the goal does not need now (the features on top: export and import, render fidelity, dependency trees, mod tooling, a GUI). A researcher works beside you on that route (`specs/037-client-explorer/research/briefs/mod-route-1.md`) and the coordinator joins its verdicts to yours; write `mod-route` as the first word of `evidence` for these, and still say in `reason` whether the item closes something a modder would notice or is polish.
   - `obsolete`: its premise is gone, it names no work, or it serves neither the goal nor the object route.
   - `duplicate`: with the id that stays.
   Be strict: an item stays open only with a reason you checked today in the code or the reports.
3. **What the plan needs that has no item:** `rethink-037-compare/new-items.tsv` (`section`, `text`), one row per plan package or phase with no open item, each text in the optimized form of step 2.
4. **How and why the backlog deviates.** Count the open items by kind (reader work, depth of an existing reader, feature, render fidelity, tooling and gate speed, documentation). Count by origin: asked for by the user (quote the direction where an item cites one), proposed by a hand-back or receipt, found by a revalidation round, filed by the coordinator. From the done packages' Status lines and the explorer's git log (`git -C D:/ddon-client-explorer log --first-parent --format='%h %ad %s' --date=iso -80`), say when and through which decisions the work left the reader path: name the packages and what each was started for.
5. **Learnings:** three to six, each one sentence of what happened with its evidence and one rule that a hook, a script or a brief line could check. Compare them with the plan's own three rules and say which you would keep.

## Rules

Read-only: you change no `tasks.md`; the coordinator applies your TSV with `apply.py`. Say "N of M" with M stated. Never write into `D:/DDON_02030004`, `D:/ddon-data-s2` or `D:/ddon-client-explorer`. Never delete files by hand.

## Done

`rethink-037-compare/verdicts-037.tsv` and `rethink-037-compare/new-items.tsv` (written by scripts under `rethink-037-compare/scripts/`), all under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/`; your final message is the report (the hook saves it as `rethink-037-compare/report.md`; write nothing into `rethink-037/`): the reconciliation, the verdict counts, the deviation with its counts and its history, the learnings, and the rows you are least sure of. At most 900 words.
