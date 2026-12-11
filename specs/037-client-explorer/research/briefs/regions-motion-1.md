Slots: none.

# Brief: plan-REGIONS-MOTION-1: rMotionList's motions become fields (037 B2094)

Role: implementer, plan-REGIONS-MOTION-1. Backlog B2094 (037). Size M-L. Time box: 3 hours. At 2 hours 45, commit and end with a handoff.

IDA: none.

## Why

**The count:** plan-P6's count, classes framed, goes down by one: from 2 to 1, or from 1 to 0 if REGIONS-MATERIAL-1 merges first. This is the last framed class but one. It moves the lead number (classes read and written back) by 0.

**The plan:** plan-P6 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/rethink-037/plan.md` §4) takes the framed classes one per package. The two left on explorer main are rMaterial (REGIONS-MATERIAL-1 is on it) and rMotionList (`.lmt`, about 1,818 files). rMotionList's document holds its whole file as bytes (share 1.00).

**Where the class stands:** `crates/ddon-client/src/motion_list.rs` reads `MOTION_LIST_HDR` and the `pmotion` table as fields and keeps `pub data: Rest`. Its submodules already decode the bytes for reading:
- `track` (`Motion`), `param`, `curve` and `codec`: the `nMotion::MOTION_INFO`, `MOTION_PARAM`, `SEQUENCE_INFO` and `KEYFRAME_INFO` records and the key frames;
- `relayout`, with `crate::pc32::motion`, which widens the offsets to 8 bytes for the PS4.

The PS4 write already refuses one shape by name: `PS4_AMBIGUOUS`, four zeros the PS4 layout cannot tell from padding.

**How the previous packages did it:** REGIONS-SMALL-1 and REGIONS-MONTAGE-1 took six classes from framed to load-deep. Read their handoffs whole, with their `scripts/`:
- `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/regions-small-1/handoff.md`;
- `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/regions-montage-1/handoff.md`.

Their method was to measure the region's layout over every file first, then model it with the core's `Placed` offsets and `Align`.

## Do

1. **Measure first.**
   - Over every `.lmt` under `D:/DDON_02030004/nativePC/rom` (loose and in archives, as `verify` counts them), write down the region's layout:
     - each motion's records and buffers, and where they sit relative to its offsets;
     - whether two motions or two tracks share a buffer;
     - their order, any gap or alignment and whether its bytes are zero;
     - whether the blocks cover the region to the file's end with no overlap.
   - Rust only: a test or an example in the lane, or the CLI. Commit the output under your research folder.
   - Report it as N of M files.
2. **Model it as fields:**
   - each motion's `MOTION_INFO`, its params, sequences and key frame infos, and the key frame buffers;
   - each placed by its offsets.
   - A buffer shared by several records is modelled once and named by the records that point to it, if the measurement finds any.
   - A key frame buffer the load uses as it is stays a named payload with its length; decoding it is not this package.
   - The writer computes every offset and count from the fields.
   - The PS4 crossing and `PS4_AMBIGUOUS` keep working through the same fields.
   - Move `track`, `param` and `curve` onto the fields, with no change to what they return.
3. **Stop rule:** if the layout over all files is not one rule by 1 hour, model the motions that follow it and keep the rest as named payloads. Then name the files and bytes left, and the shape they share. The class stays framed in that case.
4. **Rows:**
   - the fields of a named file;
   - a record whose offset points outside the motion, refused by name;
   - the PS4 crossing of one named file, read and written back.
5. **`verify`:**
   - every `.lmt` read and written back at level `load-deep`;
   - the lead line's classes framed down by one.
   - The motion conformance family (and `MOTION-GLTF`'s rows, if they read `.lmt` files) still pass.

## Where you work

- **The lane:** the explorer is its own repository. Your code lane is `D:/ddon-client-explorer-wt/font-read-1`, REGIONS-MONTAGE-1's lane, with a warm build.
- **Starting the branch:** wait until `git -C D:/ddon-client-explorer branch --merged main` lists `regions-montage-1`; the coordinator merges it first. Then `git -C D:/ddon-client-explorer-wt/font-read-1 switch -c regions-motion-1 main`.
- **Build and disk:** no `CARGO_TARGET_DIR`. Stop and say so if D has under 30 GB free.
- **Scratch and handoff files:** scratch goes under your agent worktree's `target/scratch/regions-motion-1/`. Anything the handoff cites is committed under `specs/037-client-explorer/research/regions-motion-1/` on your agent worktree's branch.
- **The explorer's `AGENTS.md` binds you**, its Commands and Tests sections as on main:
  - the domain takes bytes and reads no file;
  - a layout cites its source by header or function;
  - comments state what the code is now, with no reference to the reconstructor, task ids or provenance;
  - tests go in `tests/`, as rstest tables, through public entries;
  - no Python, no `unwrap`, no `#[cfg(test)]` in `src/`, and no committed game file.
- **Other lanes:** keep out of these lanes' files.
  - REGIONS-MATERIAL-1 (verify-unread-1): `material.rs` and `material/`;
  - LAST-READERS-3 (montage-1): the rTbl2 generator;
  - FACE-SHAPE-1 (model-vertex-1): npc and model edit.

  The verify ledger's tests (`verify_levels.rs`, `verify_entries.rs`) take rMotionList as their framed class. When it stops being framed, move them to rMaterial while it is still framed. Once neither class is framed, change them to a synthetic framed resource, or drop them and say why. Merge main before you hand back.

## Gates

| Gate | Seconds |
|---|---|
| Your rows (`cargo test -p ddon-client --test …`) | under a minute |
| The xtask's `check` | about 430 to 1,000 |
| `cargo xtask conformance` filtered to the motion family, with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` | about 45 to 160 |
| `verify` from the release CLI | about 140 to 270 |

- Never run the unfiltered `conformance`.
- Commits are signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand.

## Done

- the region's measurement, N of M files;
- the fields;
- `verify` with every `.lmt` at `load-deep`, and classes framed down by one (or, under the stop rule, the bytes left named);
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/regions-motion-1/handoff.md`, with each gate's seconds.
