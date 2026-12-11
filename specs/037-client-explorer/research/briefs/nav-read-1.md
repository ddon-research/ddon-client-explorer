Slots: none.

# Brief: plan-NAV-READ-1: rNavigationMesh (`.nav`, 438 files) read and written back, with the mesh as values (037 B79, split from STAGE-READERS-1)

Role: implementer, plan-NAV-READ-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

Usage: a stage scene carries its navigation as its own layer (the user's B64). SCENE-EXPORT-RESEARCH-1 drew stage 200's from ddon-extractor's JSON (`lb000_nav`: 3,817 vertices, 5,370 polygons; the top-down render matches the collision; measured: `research/scene-export-research-1/report.md` §1, §2). The explorer has no reader: 438 files, 91,616,023 bytes (measured: `research/prep4-readers/census.md`).

## Where you work

A new explorer worktree, disjoint from every running package: `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/nav-read-1 -b nav-read-1 main`. `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/nav-read-1`. Scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/nav-read-1/`. Work only in your worktree; never push; never write into `D:/DDON_02030004` or `D:/ddon-data-s2`.

The explorer's `AGENTS.md` is binding (domain on bytes; layouts cited by function, `rNavigationMesh::load`; comments as the code is now; tests in `tests/` as rstest tables; no Python). Gate: `cargo xtask check`, then conformance: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo test --release --locked -p ddon-cli --test conformance -- --nocapture 2>&1 | rg '^conformance:'`. Facts: `D:/ddon-data-s2/docs/reference/resource-classes/stage-and-map/rNavigationMesh.md` (version 33, the read order), the reconstruction sources `D:/ddon-data-s2/recompilation/src`, DWARF in `C:/ddon-dwarf-reconstructor-rust/output_2026-12-01_024_merge900/`. A part with no source stays bytes and is named.

## Do

1. **Measure first:** 438 `.nav` (measured: `research/scripts/prep4-scene/counts.sh`), their versions and sizes; 0 read today.
2. **The reader** (`ddon_client::navigation`, new `navigation.rs` and `navigation/`): vertices, nodes (polygons with their links and attributes), the quad tree and the path base, each from the load, binrw. The PS4 route from DWARF's widths (`Same` when none differs, else name the crossing).
3. **Accessors** for the export: `vertices() -> &[[f32; 3]]`, `polygons()` as vertex index lists with each node's attributes.
4. **Data checks reported as warnings:** each polygon's vertex indices inside the vertex count; each link naming an existing node.
5. **Tests:** rstest: no node, one, many; a link to itself; an unknown version; a truncated file, refused by name.

## Files

New `crates/ddon-client/src/navigation.rs` (and `navigation/`), `lib.rs` and `catalog.rs` (lines), new `crates/ddon-client/tests/navigation.rs`, `crates/ddon-cli/tests/conformance/stage.rs` (its class line).

## Done

- 438 of 438 byte for byte, crossed where the route says so (or the files left named with the reason).
- **Stage 200 in the conformance test:** `lb000_nav.nav` gives 3,817 vertices and 5,370 polygons (the research's numbers through ddon-extractor; a difference is reported with the field that decides it), every vertex inside stage 200's collision bounds in metres x −154.8 to 185.0, y −271.2 to 182.0, z 24.8 to 237.6 (measured: scene research §2, in its glTF frame).
- Step 4's warnings with counts.
- `cargo xtask check` green, and the handoff.

Hand back the tip; the coordinator reviews and merges.
