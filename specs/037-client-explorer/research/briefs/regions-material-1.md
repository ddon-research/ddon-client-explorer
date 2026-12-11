Slots: none.

# Brief: plan-REGIONS-MATERIAL-1: rMaterial's data region becomes fields (037 B2094)

Role: implementer, plan-REGIONS-MATERIAL-1. Backlog B2094 (037). Size M-L. Time box: 3 hours. At 2 hours 45, commit and end with a handoff.

IDA: none.

## Why

**The count:** this package moves plan-P6's count, classes framed, by one: from 2 to 1 once REGIONS-MONTAGE-1 has merged, or from 3 to 2 before that. It moves the lead number (classes read and written back) by 0.

**The plan:** plan-P6 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/rethink-037/plan.md` §4) takes the framed classes one per package, in order of file count. rMaterial (`.mrl`, about 14,122 files) is the largest. The three framed classes on explorer main 592b9fa are rMaterial, rDDOModelMontage (REGIONS-MONTAGE-1 is on it) and rMotionList. Each keeps `pub data: Rest` (`crates/ddon-client/src/material.rs:125`).

**Where the class stands:** `material.rs` reads the header, the `TEXTURE_INFO` and `MATERIAL_INFO` tables as fields. The rest of the file is kept as bytes in the PC layout: each material's state block (`state_num` `nDraw::Material::STATE`s and their constant buffers) and its animation list. The module's `state.rs` and `named.rs` already decode the states and their names from those bytes for reading. PS4 files cross through `crate::pc32::material`'s rules: a `STATE` is 0xc bytes on the PC and 0x18 on the PS4, and so are the `nDraw::Animation` records.

**How the previous packages did it:** REGIONS-SMALL-1 (handoff `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/regions-small-1/handoff.md`; read it whole, with its `scripts/`) took five classes from framed to load-deep. Its method was:
- measure the region's layout over every file first;
- then model it with the `Placed` offsets and `Align` the core gives.

## Do

1. **Measure first.**
   - Over every `.mrl` under `D:/DDON_02030004/nativePC/rom` (loose and in archives, as `verify` counts them), write down the region's layout:
     - where each material's state block and animation list start, relative to its offsets;
     - their order;
     - any gap or alignment, and whether its bytes are zero;
     - whether the blocks cover the region to the file's end with no overlap.
   - Rust only: a test or an example in the lane, or the CLI. Commit the output under your research folder.
   - Report it as N of M files.
2. **Model it as fields:**
   - the state blocks: the `STATE`s with their constant buffers;
   - the animation lists: the `nDraw::Animation` records with whatever they point to;
   - each placed by its material's offsets.
   - A buffer the load copies whole stays a named payload with its length.
   - The writer computes the offsets and sizes (`state_bufsize`, `state_num`, `animation_bufsize`) from the fields. A file whose stored size differs from the computed one is refused by name, unless the measurement shows files that need it kept.
   - The PS4 crossing keeps working through the same fields, by `pc32`'s rules.
   - Move `state.rs`'s and `named.rs`'s readers onto the fields, with no change to what they return.
3. **Stop rule:** if the animation lists are not modelled by 2 hours 15, land the state blocks as fields and keep only the animation lists as a named payload. Then name the bytes left and how many files hold them. The class stays framed in that case.
4. **Rows:**
   - the fields of a named file with states and an animation list;
   - a file whose stored size disagrees with its fields, refused by name;
   - the PS4 crossing of one named file, read and written back.
5. **`verify`:**
   - every `.mrl` read and written back at level `load-deep`;
   - the lead line's classes framed down by one.
   - The `model_materials` and `montage_color` conformance families still pass. The glTF materials do not change: `npc export 5` writes the same glTF before and after, byte for byte.

## Where you work

- **The lane:** the explorer is its own repository. Your code lane is `D:/ddon-client-explorer-wt/verify-unread-1`, M-295-1's lane (merged, its build warm). Start the branch there: `git -C D:/ddon-client-explorer-wt/verify-unread-1 switch -c regions-material-1 main` (main is 592b9fa or later).
- **Build and disk:** no `CARGO_TARGET_DIR`. D has about 56 GB free: stop and say so under 30 GB.
- **Scratch and handoff files:** scratch goes under your agent worktree's `target/scratch/regions-material-1/`. Anything the handoff cites is committed under `specs/037-client-explorer/research/regions-material-1/` on your agent worktree's branch.
- **The explorer's `AGENTS.md` binds you**, its Commands and Tests sections as on main:
  - the domain takes bytes and reads no file;
  - a layout cites its source by header or function;
  - comments state what the code is now, with no reference to the reconstructor, task ids or provenance;
  - tests go in `tests/`, as rstest tables, through public entries;
  - no Python, no `unwrap`, no `#[cfg(test)]` in `src/`, and no committed game file.
- **Other lanes:** REGIONS-MONTAGE-1 (font-read-1: the montage readers and `src/model/colors.rs`), LAST-READERS-3 (montage-1: the rTbl2 generator) and FACE-SHAPE-1 (model-vertex-1: npc and model edit) work at the same time. Keep out of their files. Merge main before you hand back.

## Gates

| Gate | Seconds |
|---|---|
| Your rows (`cargo test -p ddon-client --test material …`) | under a minute |
| The xtask's `check` | about 400 to 1,000 |
| `cargo xtask conformance model_materials montage_color`, with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` | about 45 to 160 |
| `verify` from the release CLI | about 170 to 270 |
| `npc export 5`, before and after | about 45 to 230 each |

- Never run the unfiltered `conformance`.
- Commits are signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand.

## Done

- the region's measurement, N of M files;
- the fields;
- `verify` with every `.mrl` at `load-deep`, and classes framed down by one (or, under the stop rule, the bytes left named);
- `npc export 5`'s glTF unchanged;
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/regions-material-1/handoff.md`, with each gate's seconds.
