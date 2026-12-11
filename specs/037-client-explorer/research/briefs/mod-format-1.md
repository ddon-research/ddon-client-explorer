Slots: none.

# Brief: plan-MOD-FORMAT-1: a mod is a folder of edited documents plus a manifest; `mod build` and `mod diff` (037 B37)

Role: implementer, plan-MOD-FORMAT-1. Time box: 2.5 hours. At 2.25 hours, commit and end with a handoff.

IDA: none.

Usage: 037 runs beside 036 by the user's order; the user wants edited JSON/YAML documents to become valid client binaries (modding). MOD-GMD-1, MOD-REFS-1 and MOD-VALIDATE-1 make a document valid; MOD-PACK-1 (merged be98c81) puts files back into archives. This package joins them into one step a modder runs.

## Where you work

The kept explorer worktree `D:/ddon-client-explorer-wt/core-1`, on a new branch: `git -C D:/ddon-client-explorer-wt/core-1 switch -c mod-format-1 main` (main 0d49bfe: MOD-PACK-1 and DOCS-CHECK-XTASK-1 merged). The explorer's `AGENTS.md` is binding; its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build). Comments state what the code is now, with no reference to the reconstructor, task ids or provenance; dev tooling lives in xtask; shared behaviour through traits, generics and macros; tests in `tests/` against the public API; every season 2 client file reads and writes back, a version being data and never a reason to refuse. Never push; never write into the client folders. MODEL-VERTEX-1 runs beside you (rModel's vertex code): stay in the CLI's mod, archive and document code.

## Do

From MOD-WRITE-RESEARCH-1 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/mod-write-research-1/report.md`, §4):

1. **The mod manifest** (`mod.json` or `mod.yaml`, with `deny_unknown_fields` and a JSON Schema written by `cargo xtask schemas` like the classes'): the client build it targets, and for each edited document the archive it goes into, the entry, and the base file's SHA-256.
2. **`mod build <mod dir> --client <rom dir> --out <dir>`:** check each document (MOD-VALIDATE-1's `check`), import it, verify the base archive's entry against the manifest's SHA-256 (refuse by name when the client's file differs), and write each changed archive through MOD-PACK-1's `replace` path into `--out`, never into the client folder. One summary line, or a non-zero exit naming each problem.
3. **`mod diff <edited archive or folder> --base <rom dir> --out <mod dir>`:** export each entry that differs from the base as a document, and write the manifest that rebuilds it.
4. **Tests** (`tests/`): an end-to-end edit table on a fixture archive (a field changed in a JSON document and in a YAML one, a derived field left for the writer, a base hash that does not match, a misspelled manifest key, an entry the archive lacks); `mod diff` then `mod build` reproduces the edited archive byte for byte.
5. **Conformance:** on a sample of real archives named in the handoff, an unedited `mod diff` writes no documents, and a one-field edit round-trips through `mod build`.

## Done

The tip with `cargo xtask check` green, the table's rows, the conformance counts, and the handoff. Hand back the tip; the coordinator reviews and merges.
