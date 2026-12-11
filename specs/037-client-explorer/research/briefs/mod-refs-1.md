Slots: none.

# Brief: plan-MOD-REFS-1: sound and model ranges and indices computed or range-checked on write (037 B34)

Role: implementer, plan-MOD-REFS-1. Time box: 2.5 hours. At 2.25 hours, commit and end with a handoff.

IDA: none.

Usage: 037 runs beside 036 by the user's order; the user wants edited JSON/YAML documents to become valid client binaries (modding). MOD-GMD-1 (the .gmd hashes) is the first such package; this is the second.

## Where you work

The kept explorer worktree `D:/ddon-client-explorer-wt/core-1` (its target/ on D is warm), on a new branch from the explorer's main: `git -C D:/ddon-client-explorer-wt/core-1 switch -c mod-refs-1 main` (main has MOD-GMD-1 merged; check `git -C D:/ddon-client-explorer log -1 main`). Work only there, with absolute paths; never push. Scratch and copies only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/mod-refs-1/`. The explorer's `AGENTS.md` (Architecture, Writing, Tests, Coverage, Never) is binding; its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build). Never write into the client folders.

The user's rules, as they stand in that AGENTS.md: comments state what the code is now, with no reference to the reconstructor, task ids or provenance; dev tooling lives in xtask, never a product crate; shared behaviour through traits, generics and macros rather than per-class copies; tests in `tests/` against the public API; every season 2 client file reads and writes back, a version being data and never a reason to refuse.

SHADER-1 (worktree shader-1) is open beside you, porting rShader2 and rShaderPackage to binrw: stay out of the shader files. In `crates/ddon-cli/tests/conformance.rs` keep your change to your classes' lines (every category branch edits that file; B50 splits it next).

## Why

MOD-WRITE-RESEARCH-1 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/mod-write-research-1/report.md`, §1's table and §4 item 2) found ranges and indices the writer copies from the document unchecked, so an edit that adds or removes an element writes a file the client mis-reads:

- **rSoundBank `.sbkr`:** a program's `first_element` and `element_num`, a range into the flat element list.
- **rSoundRequest `.srqr`, rSoundStreamRequest `.stqr`:** `mBankFileNameTableIndex`, `mSpeakerSetIndex`, a speaker set's first speaker plus `mSpeakerNum`, the curve links.
- **rCollision `.sbc`:** `LeafNum` and each part's ranges into the flat arrays (`NodeNum` is already checked).
- **rModel `.mod`:** the header's `vertex_num`, `polygon_num`, `texture_num`, copied (whether they are sums of the parts is not established).

## The rule (the coordinator's, the same shape as MOD-GMD-1's)

A derived value the writer can compute exactly becomes optional in the document: absent, the writer computes it; present, the writer checks it and refuses a mismatch with an error naming the record, the field and why. An index into another table is range-checked on write. Measure before computing: a value is "derived" only when every PC file shows it equal to the computation (count the files that agree, in the handoff); otherwise it stays copied and range-checked.

## Do

1. **Measure** on every PC file of the five classes: does each candidate equal its computation (rSoundBank's ranges contiguous and in program order; rModel's header totals the sums of the primitives'; rCollision's `LeafNum` and part ranges from the arrays)? A table of class × field × files that agree.
2. **rSoundBank:** compute `first_element` from the order of programs and their `element_num` when absent; check when present; refuse a range past the element list. Model the nesting only if it keeps the document readable.
3. **rSoundRequest and rSoundStreamRequest:** range-check every index on write (bank path, speaker set, speaker range, curve).
4. **rCollision:** compute `LeafNum` and each part's ranges when absent; check when present.
5. **rModel:** the header totals computed when step 1 shows them derived on every file; otherwise range-checked against the parts, and the counts named in the handoff.
6. **The edit tables** (`tests/`, one case table per class): add or remove an element, a program, a speaker set, a part; an index one past the end (refused); a present value that disagrees (refused); a document with the derived fields removed that writes byte-identical. Read each written file back and check the ranges with a lookup independent of the writer.
7. **Conformance:** identity unchanged on every file of the five classes; a stripped-document run (derived fields removed) with its byte-identical count.

## Done

The branch's tip with `cargo xtask check` green and the conformance counts; the handoff holds step 1's table, the edit tables' rows, and anything left. Hand back the tip; the coordinator reviews and merges into the explorer's main.
