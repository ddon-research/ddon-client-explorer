Slots: none.

# Brief: plan-BODY-EDIT-1: the character edit's body shape applied, the head scale and the neck with it (037 B2135)

Role: implementer (IDA variant), plan-BODY-EDIT-1. Backlog B2135 (037). Size M. Time box: 3 hours. At 2 hours 45, commit and end with a handoff.

## Why

The count: the mod route, cells at "works", of 24. It is **11**. **This package moves character step 2 from limit to works: 11 to 12 of 24.**

FACE-SHAPE-1 (merged to explorer main; its handoff is `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/face-shape-1/handoff.md`; read it whole) applied Leo's face shape: 64 of 65 face joints, from `cpCharacterEdit::calcFacialEdit` (0x45f630) and `adjustFacial` (0x45cc00). One not-applied line remains in `npc export 5`, the body edit's share of the face pose:
- `adjustFacial` multiplies every face joint's scale by `mHeadScale`. `calcBodyEdit` sets that from `mHeadSize` (1.070 for Leo) and the height rate.
- Joint 106 also takes the body constraint `mpCnsEdit[31]`: its `y` comes from `mFat` (`calcBodyEdit`, `mpEditParam[515]`), and its scale from `getMuscle(0x15)`.
- The rest of the body edit is applied nowhere in the export (`mHeight` 189, `mNeckOffset`, `mFat`, …), and the export does not name it.

The coordinator's ruling: the cell stays 11 until the body edit is applied. Leo's look includes his body's shape and his head's scale.

## Do

1. **Read the rule** in the PS4 ELF (IDA 9.5, `D:/research/DDON-binaries/IDA9.5/PS4_DDON_02020005_2016_12_21/DDOORBIS.elf.i64`):
   - read `calcBodyEdit`, `adjustBody`, `getMuscle` and `rCharacterEditMuscle`'s load;
   - write down, per body joint, how height, fat, muscle, neck offset and head size combine into translation, rotation and scale.
   - Every factor is read from the ELF by address, as FACE-SHAPE-1's `face_rule.py` did, never retyped.
2. **Model it** in `ddon_client::character_edit`, beside `face`, each term citing its function and address. The domain takes bytes; the CLI loads the files (`rCharacterEditMuscle` and any other).
3. **Apply it in `npc export`:**
   - the body joints posed;
   - `mHeadScale` on the face joints;
   - joint 106's neck constraint;
   - the not-applied line gone.

   A look at the neutral body comes out unchanged.
4. **Rows (rstest tables in `tests/`, through public entries):**
   - one body slider moves its joints by its factor;
   - the head scale on a face joint;
   - the neck constraint on joint 106;
   - a neutral look leaves every joint as it was.
   - Plant a wrong combination once, see the rows fail, then restore it.
5. **The check in Blender** (`C:/Tools/blender-5.3`, `-b`, EEVEE; FACE-SHAPE-1's `blender_face.py` and LEO-LOOK-1's `blender_npc.py`):
   - render Leo whole, front and left, before and after;
   - the import must finish with no error.

## Where you work

- **The lane:** the explorer is its own repository. Your code lane is `D:/ddon-client-explorer-wt/model-vertex-1` (FACE-SHAPE-1's lane). Start the branch there: `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -c body-edit-1 main`, once main holds face-shape-1.
- **Build:** set `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/.claude/worktrees/<your agent worktree>/target/explorer-target` for every cargo call in the lane, the xtask's `check` included. D is short of space, and C has room. Stop and say so if C has under 100 GB free.
- **IDA:**
  - the MCP server on a private copy under `C:/ddon-dwarf-reconstructor-rust/target/ida/`, never the original;
  - read only: never rename, retype, comment or save.
- **Scratch and handoff files:** scratch goes under your agent worktree's `target/scratch/body-edit-1/`. Anything the handoff cites is committed under `specs/037-client-explorer/research/body-edit-1/` on your agent worktree's branch. Renders stay in scratch.
- **The explorer's `AGENTS.md` binds you**, its Commands and Tests sections as on main:
  - the domain takes bytes and reads no file;
  - a rule cites its source by function and address;
  - comments state what the code is now, with no reference to the reconstructor, task ids or provenance;
  - tests go in `tests/`, as rstest tables, through public entries;
  - no Python, no `unwrap`, no `#[cfg(test)]` in `src/`, and no committed game file.
- **Other lanes:** keep out of these lanes' files.
  - REGIONS-MATERIAL-1: `material.rs`;
  - REGIONS-MOTION-1: `motion_list.rs`;
  - ENRICH-1: the export's enrichment.

  Merge main before you hand back.

## Gates

| Gate | Seconds |
|---|---|
| Your rows | under a minute |
| The xtask's `check` | about 280 to 840 |
| `npc export 5`, before and after | about 45 to 230 |
| Blender import and renders | about 40 |

- Never run the unfiltered `conformance`.
- Commits are signed. Push nothing. Never write into `D:/DDON_02030004`, `D:/research` or `D:/ddon-data-s2`. Never delete files by hand.

## Done

- the body edit applied, with its citations, and the not-applied line gone;
- the mod route's line before and after (11 to 12 of 24), or the wall named;
- the renders' paths;
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/body-edit-1/handoff.md`, with each gate's seconds.
