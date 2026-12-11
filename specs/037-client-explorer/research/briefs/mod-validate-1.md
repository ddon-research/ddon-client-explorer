Slots: none.

# Brief: plan-MOD-VALIDATE-1: unknown keys refused, a JSON Schema per class, and a `check <doc>` command (037 B35)

Role: implementer, plan-MOD-VALIDATE-1. Time box: 2.5 hours. At 2.25 hours, commit and end with a handoff.

IDA: none.

Usage: 037 runs beside 036 by the user's order; the user wants edited JSON/YAML documents to become valid client binaries (modding). MOD-GMD-1 and MOD-REFS-1 (merged) made the writer compute or check derived fields; this package makes a document's mistakes visible before any write.

## Where you work

The kept explorer worktree `D:/ddon-client-explorer-wt/core-1` (its target/ on D is warm), on a new branch from the explorer's main: `git -C D:/ddon-client-explorer-wt/core-1 switch -c mod-validate-1 main` (main 02e6b64: every category, MOD-GMD-1, MOD-REFS-1 and the conformance split merged). Work only there, with absolute paths; never push. Scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/mod-validate-1/`. The explorer's `AGENTS.md` is binding; its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build). Never write into the client folders.

The user's rules, as they stand in that AGENTS.md: comments state what the code is now, with no reference to the reconstructor, task ids or provenance; dev tooling lives in xtask; shared behaviour through traits, generics and macros rather than per-class copies; tests in `tests/` against the public API; every season 2 client file reads and writes back, a version being data and never a reason to refuse.

No other explorer branch is open: this package may touch every schema type. The conformance test is now one module per family (`crates/ddon-cli/tests/conformance/`).

## Why

MOD-WRITE-RESEARCH-1 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/mod-write-research-1/report.md`, §3 and §4 item 3): serde checks types, widths and missing fields, but `deny_unknown_fields` is only on the CLI's `Document`, `TextureData` and `PixelsFile`; none of the schema crate's ~442 Deserialize derives has it, so a misspelled key is silently dropped and the field takes its default or fails elsewhere. There is no JSON Schema for editors, and no way to check a document without writing.

## Do

1. **Unknown keys refused** on every schema type, through the derive or one shared attribute rather than 442 hand edits (the `#[resource]`/`FieldTable` macros are where shared behaviour lives). Optional derived fields (MOD-GMD-1's, MOD-REFS-1's) stay optional; the `Unknown { version, bytes }` variants stay accepted.
2. **A JSON Schema per class** through `schemars` (name the version and licence in the handoff), written by an xtask command into a folder the CLI can ship, and checked current by `cargo xtask check` the way `tbl2 --check` is.
3. **`check <doc>`:** import the document in memory, run the writer's invariant checks (the derived-field and range checks MOD-GMD-1 and MOD-REFS-1 added), write nothing; exit 0 with a one-line summary, or a non-zero exit naming each problem (record, field, why).
4. **A malformed-document table per family** (`tests/`): a misspelled key, a wrong type, a missing field, an out-of-range index, a disagreeing derived value, each with its expected message; and every exported document of the conformance's sample still checks clean.
5. **Conformance:** the export through JSON and YAML still re-imports all 304,226 files with 0 failures (the export must never write a key the import refuses).

## Done

The tip with `cargo xtask check` green, the conformance counts, the schema folder's size and file count, and the malformed table's rows in the handoff. Hand back the tip; the coordinator reviews and merges into the explorer's main.
