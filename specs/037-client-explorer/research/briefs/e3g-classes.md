Slots: none.

# Brief: plan-E3G-CLASSES: the next E3 batch, the unread classes with the most files first (037 B21)

Role: implementer, plan-E3G-CLASSES. Time box: 3 hours. At 2.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

## Where you work

- **Only** in the explorer worktree `D:/ddon-client-explorer-wt/e3g-classes` (branch `e3g-classes`, from the explorer's `main` at 621bce9). Never modify `C:/ddon-dwarf-reconstructor-rust` (read only for you) or the explorer's main checkout. Never push: the coordinator merges.
- The repository's `AGENTS.md` is the rule set; its gate is `cargo xtask check` (the reconstructor's `target/tools/bin` first on PATH for typos).
- No receipts, trains or corpus. Unit tests plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`.

## Why

E3's goal (the scope, `C:/ddon-dwarf-reconstructor-rust/specs/031-hybrid-reconstruction/research/scripts/explorer-scope-0/scope.md`, "The phases"): every one of the 290 season 2 resource classes read and written byte for byte, every file but the census's game-refused ones, each named. The explorer reads about 195 today (153 rTbl2, 21 XFS, rTexture, E3B's ten, E3C's nine and the rest); the others are still unread.

## The work

1. **The list:** the classes that have files in the client folder and no schema, with their file counts (the client folder's index and DTI table from E1, against `verify`'s per-class lines). Commit it as `docs/research/e3g/unread.md`, ranked by file count, each with its RESOURCE-GRAPH-0 category.
2. **The batch:** read and write the top of that list, as many classes as the time box allows, each byte for byte over every PC file, with facts from the reconstruction sources' `load` and `save` (`D:/ddon-data-s2/recompilation/src/DD_ONLINE/prog`), DWARF's member declarations, and the client docs' class pages (`D:/ddon-data-s2/docs/reference/resource-classes/`); the reconstructor harness's PC translators (`C:/ddon-dwarf-reconstructor-rust/crates/reconstructor-harness/src/pc32/`) where they exist. Use `record::Record` (E3F) and the XFS and rTbl2 frameworks where a class fits them. Never guess a width; a part with no source is kept as bytes and named.
3. Rows per class and shape; conformance counts per class; `export`/`import` covering the new classes.

## Done

- The unread list; the classes now read with their counts; what is kept as bytes or refused, each with its reason.
- `cargo xtask check` passes, with signed commits.
- Your final message: the counts, any crates added (version and licence), and what is left.
