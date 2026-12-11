
**Summary**

1. The backlog already holds the plan's reader path: six open items name all 31 unread classes (31 of 31, none twice). Four are tagged low, one sits under Deferred, and no lane has held one since 15:23 +0100.
2. 48 rows (49 open, B2086 apart): 7 reword, 1 keep, 35 defer, 1 duplicate, 2 obsolete, 2 excluded. `apply.py --dry` accepts them.
3. 30 of 48 open items are features or render fidelity. 40 of 48 were proposed by agents: 20 by a hand-back, 20 by a research or PREP report.
4. The work left the reader path in one commit: 755cd7c852 (12-03 15:28 +0100) recorded the last reader merge and gave its lane to CONFORMANCE-SPEED-2.
5. I keep the plan's rules 1 and 2, amend rule 3, and add three.

# plan-RETHINK-037 compare (037 B2086)

Clock 21:10Z to 21:27Z, explorer main 130723b. No build and no explorer run.

## 1. Reconciliation: "the plan"

- **M = 291.** The plan's 290 is the same census with rArchive apart (259 + 31). `verify` prints 260 + 31, and rule 1 makes that line the lead number.
- **The cut is the plan's P0 to P7 in four lanes by shape.** Its collision points are measured (84820ae rewrote 27 of 39 schema files), and each package has one mechanism. Against the existing briefs, 8 of 31 classes change package.
- **Order and gate come from the report.** plan-P4 starts first (1,601 of 3,110 files, 51%). A package proves itself with `verify` (85 s), never the full check.
- **Hours.** The report's 16 to 20 h is 31 classes at 0.54 h, a commit-to-merge lower bound without the gate. I take the plan's 47 to 66 h as time boxes and the report's rate as the pace check. FRAMED-2 took 4.7 h for 5 one-file classes, and the 31 are what earlier packages left.
- **First.** plan-P0, plan-P3 and plan-P4 start together. rGrassWind opens P4 and rOccluder opens P3, each inside 90 minutes.

## 2. Verdicts (M = 48)

| Verdict | Rows | Items |
|---|---|---|
| reword | 7 | B21 (goal A), B97 (P1), B102 (P2), B101 (P3), B103 (P4), B2073 (P5), B38 (split) |
| keep | 1 | B2089, filed at 21:23Z during this round |
| duplicate | 1 | B2061 into B103 |
| obsolete | 2 | B1945, B52 |
| excluded | 2 | B2031, B2075 |
| defer | 35 | 23 from Backlog, 12 already under Deferred |

- **Sums.** `build_verdicts.py` checks the packages against the census: 39, 731, 733, 1,601 and 6 files, 3,110 in all.
- **New items (5).** plan-P0, plan-P6, plan-P7, the rulings D1 to D4, and LEAD-NUMBER-1.
- **B2079 gets no row.** It is ticked `[x]` while its heading says running. Its part (3), the package mode, is B2089's step 2, and parts (1) and (2) wait. The paused core-1 lane holds uncommitted edits of `xtask/src/check.rs`, `main.rs`, `tests/check.rs` and `conformance/archive.rs`.

## 3. The deviation

**By kind (48):**

| Kind | Items |
|---|---|
| Feature | 22 |
| Render fidelity | 8 |
| Reader | 7 |
| Depth | 4 |
| Tooling and gate | 4 |
| Documentation | 3 |

Six feature items are tagged high. Of the reader items, the umbrella is high, 2 are medium and 4 are low.

**By origin (48):**

| Origin | Items |
|---|---|
| Hand-back, handoff or receipt | 20 |
| Research or PREP report | 20 |
| Cites the user | 7 (B21, B62, B66, B85, B84, B60, B2089) |
| Revalidation round | 1 (B2073) |
| Coordinator alone | 0 |

The user's quotes ask for exports (B62 "I would expect that to be a built in behavior", B66 "Reconstructing and exporting a GUI element or a whole GUI window") and, in B21, for honest round-trip counts.

**History:**
- **12-02 02:38 +0100** (f93435dfe8): PREP4-READERS cut the 95 unread classes into packages and tagged the tail low (B101 to B103).
- **12-03 00:32 to 15:23:** 15 reader merges took the ratchet from 87 to 31.
- **15:28** (755cd7c852): "dwm left as B2061; CONFORMANCE-SPEED-2 … starts in stage-readers-1".
- **After:** 6 merges and 0 classes.
  - collision-gltf-1 and stage-resolve-1 were for the stage export.
  - shader-pick-1 and shader-pick-2a were for one NPC's makeup program.
  - motion-relayout-1 was for edited motions.
  - conformance-speed-2 was for the gate ("the suite was not faster").

**Why:**
- The backlog's own rule of 12-02 turns every research finding into a Rust package.
- Each thread's next package was named by the previous hand-back.
- The reader tail's tags sat below the features'.

## 4. Learnings

1. **Tags contradicted the goal.** The 31 classes were briefed, yet tagged low or deferred. Rule: an item naming a class on the unread list carries the top tag and sits in Backlog, checked by `apply.py` against P0's unread file.
2. **A freed reader lane took a speed package** (755cd7c852). Rule: the plan's rule 2 as a spawn check, with at most one lane outside the list's order.
3. **Hand-backs chained.** SHADER-PICK-1, its PREP and 2a ended at "the three programs compute the same albedo and alpha"; CONFORMANCE-SPEED ran 1, 2, 3. Rule: `backlog add` files a hand-back's proposal under Deferred unless it names the lead number it moves.
4. **The proof was overpaid 48 times** (4,116 s against 85 s), and two speed packages did not shorten it. Rule: a brief states its gate command and seconds, and a class package's gate over 10 minutes is a finding (B2089).
5. **The count overstated twice.** First "every file round-trips", then "byte for byte" over 8 end-of-file regions. Rule: the plan's rule 1 with levels.
6. **Items carry history.** The median open item is 612 characters and B62 is 7,835. Rule: `apply.py` refuses a `new_text` past 800 characters.

**The plan's rules.** Keep 1 and 2; LEAD-NUMBER-1 scripts them. Amend 3 to "no tool inside a class package": P1's generator kind and B2089 are tools the plan itself needs.

## 5. Least sure, and apply notes

- **B1945, B52** (obsolete): defer instead if hygiene items are kept.
- **B2061 into B103:** rDeformWeightMap (759 files, 127-line load) may deserve its own package.
- **B22** (defer): rests on the plan's level rule that a buffer the load copies whole is a payload.
- **B2089** (keep): excluded if its researcher already runs.
- **B38:** its byte half became the new plan-P6 item.
- **B2073:** a reword keeps its section, so it needs a move to Backlog.
- **Tags:** rewords keep their old tags, so B101, B102, B103 and B2073 stay low until raised by hand.
- **Already deferred:** 12 defer rows would be moved again and get a note; drop them if unwanted.
- **Briefs:** the five reader briefs need the re-cut.

**Not verified:**
- The defer rows were judged from their texts and the plan's section 5, except where `evidence` names a command.
- B19's and B20's counts date from 11-30.
- The `export` defect was read at `export.rs:128`, not run.

**Files** (under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/rethink-037-compare/`):
- verdicts-037.tsv
- new-items.tsv
- scripts/open_items.py
- scripts/build_verdicts.py
- scripts/classification.tsv
- scripts/build_verdicts.out.txt
