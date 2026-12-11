Slots: none.

# Brief: plan-PREP9-037-READY: the next three explorer packages' briefs, refreshed onto explorer main 4b2c5c0 (037 B122)

Role: planner, plan-PREP9-037-READY, read-only. Backlog B122 (037). Time box: 45 minutes. At 40 minutes, write what you have and end.

IDA: none.

Usage: the PREP wave after revalidation round 036-4 (slice c's report: `C:/ddon-dwarf-reconstructor-rust/specs/036-packet-io/research/backlog-revalidate-036-4/report-c.md`, its ranked ready list). The four implementer places are full now; these briefs must be ready to spawn the moment one frees. The user's direction for 037: exports resolve their own dependency trees and warn when incomplete; the CLI is the foundation; Rust only (Python and Blender research only); an NPC export holds only the NPC's data.

## Never

- Never write into `D:/ddon-client-explorer` or its worktrees (`D:/ddon-client-explorer-wt/*`: one runs MOTION-POSE-1), `D:/DDON_02030004` or `D:/ddon-data-s2`; read only. Build nothing in the explorer's worktrees; if a measurement needs a build, name it as the brief's step 1 instead.
- Never change git state or a `tasks.md`. Write only the three drafts and your notes under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep9-037-ready/`.

## Do

For each, read the item in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/tasks.md` (`rg -n '^- \[ \] B59 '` etc.), the existing brief or draft, and the explorer at main 4b2c5c0 (`git -C D:/ddon-client-explorer show main:<path>`, `git -C D:/ddon-client-explorer log --oneline main`), and write a draft brief in the shape of `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/briefs/material-translate-1.md` (Slots, Role with Backlog, IDA, Usage, Where you work, What exists (files and functions on main, with paths), Do with measurable steps, Files, Never, Done):

1. **B59 TEXTURE-RESOLVE-1** (ranked first: frees B107, then B62 Leo's NPC export, B80, B88). Start from `research/briefs/texture-resolve-1.md` and fold in the amendments A1/A2 of `research/prep4-npc-export/brief-draft-texture-resolve-1.md`, which the committed brief lacks. Its premise: `model export` finds a texture only as a loose file under `--tex-root` (`crates/ddon-cli/src/model.rs` near lines 1-12 and 411 on main); since ARC-MANIFEST-1 (22abefd) and MODEL-IBM-1 (79c2df6) merged, say what the archive index offers for resolving a texture path to its `.arc` and entry. Name the samples it must resolve (Leo n0005's textures in other archives) and the warning when a texture stays missing.
2. **B105 EDIT-DATA-1** (second: Leo's hair, skin and brow colours, B120's leftovers; frees B106 then B62). Start from `research/prep4-npc-export/brief-draft-edit-data-1.md`; refresh it onto main (MODEL-IBM-1 has merged; `rNpcEditData` appears only in `dti_table.rs`), and name how the colours reach `model export` (`--color`, MATERIAL-TRANSLATE-1's colour sets on main).
3. **B119 CHECK-CLIENT-RELEASE-1** (S; speeds every explorer gate): `xtask/src/coverage.rs` lines 41-56 on main run `cargo llvm-cov --workspace` over every test, the conformance suites included; with `DDON_CLIENT_DIR` set a dozen tests ran past 60 s each and the process ended with exit 143. Draft the change: coverage over the unit tests, the conformance suites in release beside it (as the explorer's AGENTS.md gate already names: `cargo xtask check`, then conformance in release). Measure nothing by running the client suites; read the code and the item's log path.

For each draft: its worktree from `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/worktrees.md` (core-1 is free since MATERIAL-TRANSLATE-1 merged; montage-1 is free; model-vertex-1 runs MOTION-POSE-1), its files, and any overlap with MOTION-POSE-1's files (`crates/ddon-client/src/pose*`, `crates/ddon-client/Cargo.toml`, `Cargo.toml`, `Cargo.lock`, `crates/ddon-cli/tests/conformance/`).

## Done

Three drafts `brief-draft-texture-resolve-1.md`, `brief-draft-edit-data-1.md`, `brief-draft-check-client-release-1.md` in `research/prep9-037-ready/`, and your handback: per draft, what changed against the old draft, the overlaps, and what you could not settle from the code.
