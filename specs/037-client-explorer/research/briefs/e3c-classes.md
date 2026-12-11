Slots: none.

# Brief: plan-E3C-CLASSES: the second E3 batch, from E3B's not-reached list (037 B11)

Role: implementer, plan-E3C-CLASSES. Time box: 3 hours. At 2.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

## Where you work

- **Only** in the explorer worktree `D:/ddon-client-explorer-wt/e3c-classes` (branch `e3c-classes`, from the explorer's `main` at cfb293d, which holds E1, E2, E3A, E3B, E5 and E5B). Never modify `C:/ddon-dwarf-reconstructor-rust` or the explorer's main checkout. Never push: the coordinator merges.
- The repository's `AGENTS.md` is the rule set; its gate is `cargo xtask check` (the reconstructor's `target/tools/bin` first on PATH if a tool is missing).
- No receipts, trains or corpus. Unit tests plus conformance tests on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`.
- E5C-SOUND works on the audio classes and `catalog.rs`'s wave entry at the same time: take no audio class, and expect a small merge in `catalog.rs`.

## The work

E3B (cfb293d) ranked the classes the catalog does not read by loose file count and took ten. Its not-reached list, by files: rMaterial .mrl 14,122; rModel .mod 14,048; rLayout .lot 13,648; rZone .zon 3,141; rScheduler .sdl 2,476; rLayoutGroupParamList .gpl 2,054 (no reconstruction source found); rDDOModelMontage .dmt 2,038; rEffectProvider .epv 1,882; rMotionList .lmt 1,818; rObjCollision .col 1,383.

1. Take rMaterial, rModel and rLayout first (the GUI's 2D maps and models need them: rStageInfo → rScheduler → rModel → rMaterial → rTexture), then as many of the rest as fit. Say which you took.
2. Each class on E2's and E3B's conventions: `Layout` for PC and PS4, serde with `crate::float`/`crate::float::array` on every f32 and `crate::bytes` for opaque buffers, field tables. Facts from the reconstruction's `load` and `save` bodies and DWARF member declarations in `D:/ddon-data-s2/recompilation/src/DD_ONLINE/prog` (cite the file per class); the client docs' class pages under `D:/ddon-data-s2/docs` corroborate, and each disagreement goes in the handoff for E4.
   - A part you cannot decode from a source in the time box stays bytes (as E3B did for rCollision's records), never a guessed field; list each.
3. **Rows** per class and shape; **conformance:** every loose file round-trips byte for byte, PC → PS4 → PC where the widths differ, and `import(export(f)) == f` in JSON and YAML (the existing conformance run covers a class once the catalog reads it).

## Done

- The classes covered with their file and round-trip counts; the parts kept as bytes; the classes ranked but not reached.
- `cargo xtask check` passes, with signed commits.
- Your final message: the counts, any crates added (version and licence), the docs disagreements, and what is left.
