Slots: none.

# Brief: plan-MODEL-IMPORT-FOLLOWUPS-1: an edited model's bounds, RCN data and vector encoding (037 B61, with B54's rounding rule)

Role: implementer, plan-MODEL-IMPORT-FOLLOWUPS-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: models to common formats and back, for modding. MODEL-GLTF-IMPORT-1 (5112e79) round-trips 14,048 of 14,048 PC models byte for byte. It does so by keeping stored values an edit should recompute:
- the per-joint primitive boundaries and the part spheres keep their stored values, and import only grows the model's box and sphere (`grow_bounds`, `model/import.rs`);
- a count change on a model with recalculated-normal (RCN) data is refused by name;
- 13,263,336 of 106,239,974 vertices (12.5%) keep their stored normal or tangent bytes in the sidecar, because several integer vectors decode to the same unit vector.

B54 adds the question whether an edit should truncate, as the game's own write does, or round, as the encoder does (`model/vertex/format.rs:258`).

## Where you work

**After CRATES-1 has merged**, in the kept explorer worktree `D:/ddon-client-explorer-wt/model-vertex-1`, on a new branch: `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -c model-import-followups-1 main`, with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/model-vertex-1`. Scratch goes under `C:/ddon-dwarf-reconstructor-rust/target/scratch/model-import-followups-1/`.

The explorer's `AGENTS.md` is binding, and its gate is `cargo xtask check` plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build). Comments state what the code is now, with no reference to the reconstructor, task ids or provenance. A rule that writes a value cites the function that defines it, where one exists. A rule found by measuring every file is stated as the rule the files follow, never as the game's. Tests drive public entries. Never push; never write into the client folders.

## Do

1. **Measure first: the normal and tangent encoder rule.** For each candidate rule, count the vertices whose stored bytes the rule gives back from the decoded unit vector, per vertex format, against 13,263,336 kept today. The candidates:
   - round to nearest;
   - truncate toward zero (B54);
   - the longest-first search, the best of the two orders measured;
   - round, then the nearest of the neighbours whose length is closest to one.

   Take the rule that leaves the fewest. The sidecar keeps only the vertices that rule misses, so the round trip stays byte for byte. If one rule leaves none, the sidecar's `replaced` normals go.
2. **Boundaries and part spheres:**
   - Recompute each primitive's per-joint boundaries (`BOUNDARY_INFO`, 0x90 bytes) and each part's sphere from the vertices the joints weight. Count how many unedited models the recomputation gives back exactly.
   - If all of them, import always recomputes. If not, import recomputes only where an edit moved a position past the stored value, and the count of models that differ goes in the handoff.
   - The model's box and sphere follow the same rule, in place of grow-only.
3. **RCN data rebuilt:**
   - Rebuild the recalculated-normal data (the triangle count and per-primitive tables after `rcn_data`) from the indices. Count the unedited models with RCN whose data the rebuild gives back exactly.
   - A count change then rebuilds instead of refusing. It still refuses by name if the rebuild does not reproduce the unedited data.
4. **B54:** say which of truncate and round an edit's encoder uses (step 1's count decides), and what the joint's top bit 0x8000 is, if a source says so. If no source does, the top bit stays a note in the handoff.
5. **Tests** (`tests/model_import.rs`, rstest tables):
   - a moved vertex inside the bounds, one moved past them, and a skinned one;
   - an added triangle on a model with RCN data;
   - the encoder rule, one row per vertex format;
   - an unedited model still byte for byte.

## Files

`crates/ddon-cli/src/model/{import,invert,sidecar}.rs`, `crates/ddon-cli/src/model/import/buffers.rs`, `crates/ddon-client/src/model/vertex.rs`, `crates/ddon-client/src/model/vertex/format.rs`, `crates/ddon-client/src/model/records.rs` (only if `Boundary`, `Part` or `Rcn` need a constructor), `crates/ddon-cli/tests/model_import.rs`, `crates/ddon-cli/tests/conformance/model_gltf.rs`. The paths are as they stand after CRATES-1.

## Done

- 14,048 of 14,048 models still round-trip through glTF byte for byte.
- The kept normal and tangent count falls from 13,263,336, by the rule named.
- The boundary, sphere and RCN recomputation counts.
- An edited fixture imports with every invariant held.
- `cargo xtask check` green, and the handoff.

Hand back the tip; the coordinator reviews and merges.
