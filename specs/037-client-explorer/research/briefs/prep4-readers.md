Slots: none.

# Brief: plan-PREP4-READERS: ready implementer briefs for the explorer's unread classes (037 B21, B86, B87) and TEXTURE-IMPORT-1's handoff (B45)

Role: planner, plan-PREP4-READERS, read-only. Time box: 60 minutes. At 55 minutes, write what you have and end.

IDA: none.

## Why

The user, 2026-12-02: "Before we move on to the GUI side of the explorer we must make sure that we get the CLI aspects working as a solid foundation." The explorer (`D:/ddon-client-explorer`, main f121e24) reads 202 classes; about 95 of the 290 classes with files in the client have no reader, `.ned` and `.edt` among them (B21, high). Never write "every client file round-trips": `verify` counts only the classes the schema reads, so say both numbers.

CRATES-1 (f121e24) renamed `ddon-schema` to `ddon-client`, folded `ddon-container` into `ddon_client::container`, and split `ddon-explorer` into `ddon_client::dti` and `ddon-client-fs`. Every draft written before that names old paths.

## Inputs

- B21's draft: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/explorer-next-2/brief-draft-e3g-redo.md`, and the earlier brief `research/briefs/e3g-classes.md` (branch `e3g-classes` 3dc55a2 is read-only history).
- GUI-EXPORT-RESEARCH-1's report `research/gui-export-research-1/report.md` §3a and §4 (FONT-READ-1, GUI-READ-1 layouts, measured), its scripts `research/scripts/gui-export-research-1/gfd.py` and `gui.py` as references.
- The backlog items: print each with `rg -n '^- \[ \] B(21|45|86|87) ' C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/tasks.md`.
- The explorer's `AGENTS.md` (binding for its implementers) and `tests/conformance/*.rs`.
- The client: `D:/DDON_02030004/nativePC/rom` (read-only), its index `D:/ddon-data-s2/recompilation` (read-only).
- The reconstruction's bundle `C:/ddon-dwarf-reconstructor-rust/output_2026-12-01_024_merge900/` for the classes' DWARF layouts (`rg PAT output_2026-12-01_024_merge900`), and the harness's PC readers `crates/reconstructor-harness/src/pc32/` as facts to copy (never a code dependency).
- TEXTURE-IMPORT-1: its brief `research/briefs/texture-import-1.md`, its branch `texture-import-1` (fa1972c texpresso 2.0, 4c6119b the command) in the kept worktree `D:/ddon-client-explorer-wt/model-vertex-1`, written before CRATES-1.

## Do

1. **The census.** With the explorer's release binary (`C:/ddon-dwarf-reconstructor-rust/target/explorer/main-release/release/ddon-client-explorer.exe`, or a build of main), list every class that has files in the client and no reader: class, extension, file count, total bytes, and whether the bundle has its DWARF layout and a `load`/`save` body. Rank by files, then by what the user asked for (`.ned`, `.edt`, the GUI and font classes, the stage classes B79 needs).
2. **Cut the readers into packages** of 4-6 hours each, grouped by shared mechanism (memory-image pc32 classes, plain serialised classes, containers), each naming its classes, its module paths under `crates/ddon-client/src/` after CRATES-1, its acceptance (`verify` N of N for each class, the case table) and what it shares. FONT-READ-1 (B86) and GUI-READ-1 (B87) are two of them, with the research's layouts quoted.
3. **Write each package's implementer brief draft** in the form of `research/briefs/texture-import-1.md` (first line `Slots: none.`, role, time box, `IDA: none.`, where it works: a new explorer worktree under `D:/ddon-client-explorer-wt/` on a branch from main, `CARGO_TARGET_DIR` under `C:/ddon-dwarf-reconstructor-rust/target/explorer/`; Do; Never; Done). Name which drafts can run side by side (disjoint files) and which must queue.
4. **TEXTURE-IMPORT-1's handoff brief draft:** what its two commits hold, the rebase onto f121e24 with the renamed `use` lines, what of its brief's Do is left (read the diff, not the brief alone), and B45's additions from GUI-EXPORT-RESEARCH-1 (BCX_YCCA_SRGB with font coverage in luma, B8G8R8A8, an unchanged PNG keeping the original `.tex` bytes by a recorded decode hash, checked on the 271 font pages and the GUI atlases). It reuses the kept worktree and its target.

## Never

- Never change git state in either repository, nor any code. Write only under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep4-readers/` and `research/scripts/prep4-readers/`.
- No model call.

## Done

Your handback's first line is `Report: specs/037-client-explorer/research/prep4-readers/report.md`. The report holds the census table (with both numbers: classes read, classes with files and no reader), the package cut in dependency order with which can run together, and the list of brief drafts beside it (`brief-draft-<package>.md`).
