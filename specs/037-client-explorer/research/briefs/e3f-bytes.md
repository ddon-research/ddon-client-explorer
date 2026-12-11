Slots: none.

# Brief: plan-E3F-BYTES: E3B's parts kept as bytes decoded from their sources, and rZone's body (037 B13)

Role: implementer, plan-E3F-BYTES. Time box: 3 hours. At 2.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

## Where you work

- **Only** in the explorer worktree `D:/ddon-client-explorer-wt/e3f-bytes` (branch `e3f-bytes`, from the explorer's `main` at 8c55c7a). Never modify `C:/ddon-dwarf-reconstructor-rust` (read only for you) or the explorer's main checkout. Never push: the coordinator merges.
- The repository's `AGENTS.md` is the rule set; its gate is `cargo xtask check` (the reconstructor's `target/tools/bin` first on PATH for typos).
- No receipts, trains or corpus. Unit tests plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`.

## Why

E3B and E3E left these parts as bytes, each round-tripping but not read as fields:
- rEffectList's and rEffectAnim's parameter buffers;
- rSoundBank's element tail; rSoundRequest's element head and tail;
- rCollision's tree nodes and its triangle, vertex, material and leaf records;
- rZone's memory header and body (the XFS contents pool).

Refused for want of a PC file (leave them): rCollision's grids, rSoundRequest's directional curves.

## The work

1. Decode each part from a cited source, in this order of preference: the PS4 load in the reconstruction sources (`D:/ddon-data-s2/recompilation/src/DD_ONLINE/prog`) with DWARF's member declarations; the reconstructor harness's PC translators (`C:/ddon-dwarf-reconstructor-rust/crates/reconstructor-harness/src/pc32/`). Never guess a width.
2. rZone's body with the existing XFS reader (E2), so its files round-trip through fields.
3. Every file keeps its byte-for-byte round trip; rows per part and shape; conformance counts per class before and after (files read whole by fields).
4. The fields reach `docs-check` as the other classes' do; report what it says about the new fields.

## Done

- Each part decoded, or left with its reason; rZone's state; the conformance counts.
- `cargo xtask check` passes, with signed commits.
- Your final message: the counts, any crates added (version and licence), and what is left.
