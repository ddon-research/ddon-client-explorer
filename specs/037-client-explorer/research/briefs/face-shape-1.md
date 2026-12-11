Slots: none.

# Brief: plan-FACE-SHAPE-1: Leo's face shape applied from the character edit's presets and sliders (037 B2131)

Role: implementer (IDA variant), plan-FACE-SHAPE-1. Backlog B2131 (037). Size M-L. Time box: 3 hours. At 2 hours 45, commit and end with a handoff.

## Why

The count: the mod route, cells at "works", of 24. It is **11** on explorer main 93e6a52. **This package moves character step 2 from limit to works: 11 to 12 of 24.**

LEO-LOOK-1 (handoff: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/leo-look-1/handoff.md`; read it whole, §3 most of all) placed the weapons and applied 10 of the 12 look lines. The cell stayed at limit for one reason: Leo's look 00 face differs from the bind face, and the export does not apply that difference. Leo's edit sets eye preset 3, nose preset 1, mouth preset 5, and 53 sliders other than 0.

What the PS4 ELF does (IDA 9.5, `D:/research/DDON-binaries/IDA9.5/PS4_DDON_02020005_2016_12_21/DDOORBIS.elf.i64`):
- `cpCharacterEdit::setupEyePreset`, `setupNosePreset` and `setupMouthPreset` load `eye<n>_fedt_jntpreset` (`RES_ID_FEDT_JNTPRESET`, rFacialEditJointPreset) by `mRequestedNo`.
- `cpCharacterEdit::calcFacialEdit` (0x45f630) does the rest:
  - It sets 65 face constraints `uCnsEdit[69+n]` from the normal face's preset (`RES_ID_FACIAL_NORMAL_JOINT_FEDT_JNTPRESET`): translation, scale, and an XYZ-degree rotation.
  - For each joint in `EyePresetJntTbl`, `NosePresetJntTbl` and `MouthPresetJntTbl`, it adds the chosen preset's difference from the normal face.
  - It adds the sliders: some inline (`mSokutoubu`, `mHitai`, `mMayukaiten`, `mMikentakasa`, `mMikenhaba`), the rest through `calcMemoto`, `calcHoho`, `calcMe`, `calcMimi`, `calcUehoho`, `calcShitahoho`, `calcHana` and `calcKuchi`. Each of those has its own table of factors per joint.
- `uCnsEdit`'s update applies the result to the face joints.

## Do

1. **Read the rule:**
   - read the functions above and `uCnsEdit`'s update;
   - write down, per joint, how the presets and the sliders combine into translation, rotation and scale.
   - Each table of factors is read from the ELF by address, never retyped from a decompiled listing by hand.
2. **Model it in the explorer:**
   - the face edit becomes joint transforms on the body's face joints, computed from the look's preset numbers and sliders and the rFacialEditJointPreset files;
   - the domain takes bytes and computes; the CLI loads the files;
   - each function used is cited by name and address.
3. **Apply it in `npc export`:**
   - Leo's face is posed by those transforms in the glTF, and the edit node's not-applied line for the face shape goes;
   - a look whose sliders are all 0 and whose presets are the normal face's comes out unchanged.
4. **Rows (rstest tables in `tests/`, through public entries):**
   - a single slider moves the joints its table names, by the table's factor;
   - a preset's difference from the normal face;
   - a look at the normal face leaves every joint as it was;
   - a preset number with no file is refused by name.
   - Plant a wrong combination once (for example, the slider's factor skipped), see the row fail, then restore it.
5. **The check in Blender** (`C:/Tools/blender-5.3`, `-b`, EEVEE; LEO-LOOK-1's `blender_npc.py`):
   - render look 00's face front and left, before and after;
   - the face must import with no error.

## Where you work

- **The lane:** the explorer is its own repository. Your code lane is `D:/ddon-client-explorer-wt/model-vertex-1`, LEO-LOOK-1's lane (merged, its build warm). Start the branch there: `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -c face-shape-1 main` (main is 93e6a52 or later).
- **Build and disk:** no `CARGO_TARGET_DIR`. Stop and say so if D has under 30 GB free.
- **IDA:**
  - the MCP server on a private copy under `C:/ddon-dwarf-reconstructor-rust/target/ida/`, never the original;
  - read only: never rename, retype, comment or save.
  - The PC 03040008 database is another build: a lead only.
- **Scratch and handoff files:** scratch goes under your agent worktree's `target/scratch/face-shape-1/`. Anything the handoff cites is committed under `specs/037-client-explorer/research/face-shape-1/` on your agent worktree's branch. Renders stay in scratch.
- **The explorer's `AGENTS.md` binds you**, its Commands and Tests sections as on main:
  - the domain takes bytes and reads no file;
  - a layout or rule cites its source by function and address;
  - comments state what the code is now, with no reference to the reconstructor, task ids or provenance;
  - tests go in `tests/`, as rstest tables, through public entries;
  - no Python, no `unwrap`, no `#[cfg(test)]` in `src/`, and no committed game file.
- **Other lanes:** M-295-1 (lane verify-unread-1), REGIONS-MONTAGE-1 (font-read-1) and LAST-READERS-3 (montage-1) work at the same time. REGIONS-MONTAGE-1 touches the montage readers and `src/model/colors.rs`; keep out of those files. Merge main before you hand back.

## Gates

| Gate | Seconds |
|---|---|
| Your rows (`cargo test -p ddon-cli --test npc --test model_edit`, and the domain's) | under a minute |
| The xtask's `check` | about 400 to 840 |
| `npc export 5`, before and after | about 45 to 230 |
| Blender import and the renders | about 40 |

- Never run the unfiltered `conformance`.
- Commits are signed. Push nothing. Never write into `D:/DDON_02030004`, `D:/research` or `D:/ddon-data-s2`. Never delete files by hand.

## Done

- Leo's face shape applied, with its citations, and the not-applied line gone;
- the mod route's line before and after (11 to 12 of 24), or the wall that stopped it, named;
- the renders' paths;
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/face-shape-1/handoff.md`, with each gate's seconds.
