Slots: none.

# Brief: plan-E3B-CLASSES: the first E3 batch, the classes with the most loose files left unread (037 B6)

Role: implementer, plan-E3B-CLASSES. Time box: 3 hours. At 2.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

## Where you work

- **Only** in the explorer worktree `D:/ddon-client-explorer-wt/e3b-classes` (branch `e3b-classes`, from the explorer's `main` at 35ce18e, which holds E1, E2, E3A and E5). Never modify `C:/ddon-dwarf-reconstructor-rust` or the explorer's main checkout. Never push: the coordinator merges.
- The repository's `AGENTS.md` is the rule set. Its gate is `cargo xtask check`; put `C:/ddon-dwarf-reconstructor-rust/target/tools/bin` first on PATH if `typos`, `cargo-deny` or `cargo-llvm-cov` is missing.
- No receipts, trains or corpus (the user, 2026-11-30). Unit tests plus conformance tests on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`, which report `unavailable` without it. The architecture and engineering practices are the reconstructor's.

## Why

037's E3 phase: every resource class round-trips every file, in batches. E2 set the conventions (`Layout` for PC and PS4, serde, field tables); E3A covered 145 rTbl2 classes, E2 the 21 XFS classes, E5 rTexture. This batch takes the classes that leave the most loose files unread.

## The work

1. **Rank:** run `verify` over the client folder and list the classes it does not read yet, by loose file count. Take the classes from the top of that list that fit the time box (about 6 to 10), and say which you took and why.
2. **Each class** in `ddon-schema` on E2's conventions, with its facts from:
   - the reconstruction's `load` and `save` bodies and DWARF member declarations in `D:/ddon-data-s2/recompilation/src/DD_ONLINE/prog` (cite the file for each class);
   - the client docs' class pages under `D:/ddon-data-s2/docs` (corroboration; where they disagree with the sources, the sources win and the disagreement goes in the handoff for E4).
   - Both widths where the PS4 layout differs (8-byte offsets or pointers), with the writer's layout pass as for XFS and rTexture.
3. **Rows:** one synthetic file per class and per shape (empty, one, many; each optional branch). **Conformance:** every loose file of each class round-trips byte for byte, and PC → PS4 → PC where the widths differ; each class's count goes in the handoff.

Read the sources directly, never by name heuristics: a field the sources do not show is a refusal in the code with its reason, not a guess.

## Done

- The classes covered, each with its file count and round-trip count.
- The classes ranked but not reached, with their counts.
- `cargo xtask check` passes, with signed commits.
- Your final message: the counts, any crates added (version and licence), and what is left.
