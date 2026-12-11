Slots: none.

# Brief: plan-E3E-PS4-CROSS: PC to PS4 to PC for E3C's PC-only classes, and rZone's body (037 B16)

Role: implementer, plan-E3E-PS4-CROSS. Time box: 3 hours. At 2.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

## Where you work

- **Only** in the explorer worktree `D:/ddon-client-explorer-wt/e3e-ps4-cross` (branch `e3e-ps4-cross`, from the explorer's `main` at c552c69). Never modify `C:/ddon-dwarf-reconstructor-rust` (its files are read only for you) or the explorer's main checkout. Never push: the coordinator merges.
- The repository's `AGENTS.md` is the rule set; its gate is `cargo xtask check` (the reconstructor's `target/tools/bin` first on PATH for typos).
- No receipts, trains or corpus. Unit tests plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`.
- E4-DOCS-CHECK is finishing in `crates/ddon-schema/src/catalog.rs` (`field_table` arms) and `crates/ddon-cli/src/{fields,docs_check}*`: keep out of those, and expect to merge main once it lands.

## Why

E3C (c552c69) read nine classes byte for byte, but rMaterial, rScheduler, rDDOModelMontage and rMotionList read the PC layout only (the PS4 one is refused), and rZone's memory header and body (the XFS contents pool) are kept as bytes. The reconstructor's harness already translates these between PC and PS4 widths: `C:/ddon-dwarf-reconstructor-rust/crates/reconstructor-harness/src/pc32/` (material, montage, model, collision and others), checked there against the PS4 load. Port their rules, cited to those files and to DWARF, not by guessing widths.

## The work

1. **PS4 layouts** for rMaterial, rScheduler, rDDOModelMontage and rMotionList on E2's `Layout` convention, with the writer's layout pass: PC → PS4 → PC round-trips every loose file byte for byte. Where pc32 has no translator for a class, derive the PS4 widths from DWARF's member declarations (the reconstruction sources in `D:/ddon-data-s2/recompilation/src/DD_ONLINE/prog`) and cite them.
2. **rZone's body**, if the time box allows: decode the memory header and the XFS contents pool with the existing XFS reader (E2), so rZone's files round-trip through fields rather than bytes.
3. Rows per class and shape; conformance counts per class.

## Done

- The classes now crossing, with their counts; rZone's state; what is still kept as bytes.
- `cargo xtask check` passes, with signed commits.
- Your final message: the counts, any crates added (version and licence), and what is left.
