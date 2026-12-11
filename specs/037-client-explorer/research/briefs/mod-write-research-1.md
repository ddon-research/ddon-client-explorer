Slots: none.

# Brief: plan-MOD-WRITE-RESEARCH-1: edited JSON/YAML to valid custom binaries, researched ahead for modding (037 B30)

Role: researcher, plan-MOD-WRITE-RESEARCH-1. Time box: 75 minutes. At 70 minutes, write what you have and end.

IDA: none.

Usage: the user, 2026-12-01: "make sure the client explorer can deal with changes to JSON and YAML and produce custom binaries … necessary for modding down the line."

## Never, first

Never change git state in any repository, never edit the explorer's sources; you may build the explorer in your own scratch target (`CARGO_TARGET_DIR` under `C:/ddon-dwarf-reconstructor-rust/target/scratch/mod-write/`) and run its CLI on copies of client files in a scratch folder; never write into `D:/DDON_02030004` or `D:/ddon-data-s2/client/`. No model call; never read Codex's auth or the LLM key.

## Why

Conformance proves only identity round trips (binary → document → the same bytes) over every season 2 file. Modding needs edits: a document changed by hand or by a tool, imported (`ddon-cli import`, `crates/ddon-cli/src/export.rs`, `document.rs`) into a binary the game accepts. The explorer is `D:/ddon-client-explorer` main 20e7ab2 (read with `git -C … show main:<path>`); its design `specs/037-client-explorer/research/explorer-design-1/report.md` (offsets from a layout pass plus `calc`, never stored in the model: §Decisions 2).

## Do

1. **Per class family** (tbl2, text, sound, effect, motion, model, xfs, stage/zone, texture): which document fields are free to edit and which are derived (offsets, counts, sizes, hash tables like rGUIMessage's, CRCs like `calcCRC`, alignment, padding), and whether the writer recomputes each derived field or copies it from the document (a copied derived field breaks an edit silently: that is the main finding to look for).
2. **Probe it:** for one file of each migrated family, edit its document in the ways a mod would (lengthen a string, add and remove an array element, change a count field by hand, change a number), import, read back, and check the binary's own invariants (offsets in range, counts consistent, hashes valid). Record each outcome: valid, refused with a clear message, or silently wrong.
3. **Beyond one file:** archives (repacking an `.arc` with the bit-exact zlib, adding a file), the PC/PS4 layout choice on import, unknown versions (`Unknown { bytes }` variants: editable or opaque), and schema validation of a document before import (types, ranges, enum names).
4. **The gap and a package cut:** what the explorer needs for modding (a `pack` command, document validation, recomputed fields everywhere, a mod format: a folder of edited documents plus a manifest), ordered after the category packages, with the tests that would prove each (edit tables per class, like conformance but for edits).

## Done

Report `specs/037-client-explorer/research/mod-write-research-1/report.md` (your handback's first line `Report: …`): the per-class table (field kinds, recomputed or copied), the probe outcomes, the gap and the package cut, the questions for the user.
