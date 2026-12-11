Slots: none.

# Brief: plan-MOD-GMD-1: rGUIMessage's writer computes its hashes, buckets and links from the names (037 B33)

Role: implementer, plan-MOD-GMD-1. Time box: 2.5 hours. At 2.25 hours, commit and end with a handoff.

IDA: none.

Usage: 037 runs beside 036 by the user's order; the user wants edited JSON/YAML documents to become valid client binaries (modding), and this is its first package.

## Where you work

The kept explorer worktree `D:/ddon-client-explorer-wt/core-1` (its target/ on D is warm), on a new branch: `git -C D:/ddon-client-explorer-wt/core-1 switch -c mod-gmd-1 main` (main is at 49a917b, STAGE-1 merged). Work only there, with absolute paths; never push. Scratch and copies only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/mod-gmd-1/`. The explorer's `AGENTS.md` (Architecture, Writing, Tests, Coverage, Never) is binding; its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build). Never write into the client folders.

The user's rules, as they stand in that AGENTS.md: comments state what the code is now, with no reference to the reconstructor, task ids or provenance; dev tooling lives in xtask, never a product crate; shared behaviour through traits, generics and macros rather than per-class copies; tests in `tests/` against the public API; every season 2 client file reads and writes back, a version being data and never a reason to refuse.

MOTION-1 (sound-1 worktree) and SHADER-1 (shader-1) are open beside you. Stay in the text module (`.gmd`, rGUIMessage) and its tests; if `crates/ddon-cli/tests/conformance.rs` must change, keep the change to your class's lines (every category branch edits that file; B50 splits it next).

## Why

MOD-WRITE-RESEARCH-1 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/mod-write-research-1/report.md`, §1 and §4 item 1): today an edited `.gmd` document carries hashA, hashB, the bucket table, the chain links and `isSameHashDiffName` as plain fields, so renaming, adding or removing a key gives a file the client's lookup cannot find. The research pinned the rule on all 21,067 keys: hashA = jamcrc(name twice), hashB = jamcrc(name three times), bucket = jamcrc(name) & 0xff.

## The coordinator's ruling on the document's shape (the research's question 1)

The derived fields stay in the document as **optional**: absent, the writer computes them; present, the writer checks them against the computed value and refuses a mismatch with a message naming the key and the field. An exported document keeps them (so identity conformance is unchanged and old documents still import); an editor may delete them. A key's `index` must be below the message count, refused otherwise.

## Do

1. **Measure first:** the order of keys within a bucket's chain on the 6,840 PC `.gmd` files (insertion order, index order, name order or hash order). Write the result to the handoff. If no single rule reproduces every file, keep the stored order when the derived fields are present and use the rule that covers most files when they are absent, and name the counts.
2. **The writer:** compute hashA, hashB, the buckets, the links and `isSameHashDiffName` from the names when absent; check them when present. Use a maintained CRC crate for jamcrc (`crc` with `CRC_32_JAMCRC`, or `crc32fast` with the final xor, named in the handoff with version and licence) rather than a hand-written table.
3. **The edit table** (`tests/`, one case table): rename a key, add a key, remove a key, remove a message (indices shift), a key whose `index` is past the message count (refused), a present hash that disagrees (refused), a document with the derived fields removed that writes byte-identical to the original. The check is independent of the writer: read the written file back and verify every key is found by the lookup rule.
4. **Conformance:** identity on all 6,840 `.gmd` stays byte-identical; also run it with the derived fields stripped from each exported document, and report how many write byte-identical (step 1's order rule decides this).

## Done

The branch's tip with `cargo xtask check` green and the conformance counts; the handoff names step 1's order rule and its counts, the crate used, the edit table's rows, and anything left. Hand back the tip; the coordinator reviews and merges into the explorer's main.
