Slots: none.

# Brief: plan-DME-COLOR-1: the enemy montage's colour set applied in `enemy export` (037 B2142)

Role: implementer, plan-DME-COLOR-1. Backlog B2142 (037). Size S. Time box: 2 hours. At 1 hour 45, commit and end with a handoff.

IDA: none.

## Why

**The count:** the mod route, cells at "works", of 24. It is 15 on explorer main 3950fb3. **This package closes the enemy's step 2 (opens in Blender), whose one non-permanent look line is `not-applied RES_ID_MONTAGE the colour set 2 of montage 0 (applyCore's setColor)`: +1, to 16.**

DME-COLOR-0 (report `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/dme-color-0/report.md`, read it) found what the set writes:
- `applyCore`'s setColor writes each colour record's `albedo` to `$Globals.fAlbedoColor` and its `specular` to `$Globals.fSpecularColor`, on the material at the record's `index`.
- The game applies every record. The test before the write compares pointer distances against FLT_EPSILON, so it skips a material only when both distances are exactly 0.
- **The explorer already maps both constants:**
  - `fAlbedoColor` is multiplied into the base colour by `edit_colors::bake`, and read by `colors::constant`;
  - `fSpecularColor` goes through `materials::specular` to `KHR_materials_specular`'s `specularColorFactor`.
- The character edit's route fits it: `edit_colors::write` writes constants over `NamedMaterial.constants`, and the bakes run after it.

## Do

1. **The package the report sizes** (about 150 to 250 lines in 5 files):
   - `crates/ddon-client/src/montage_em.rs`: a colour set's records become material colour overrides, `specular` to `$Globals.fSpecularColor` and `albedo` to `$Globals.fAlbedoColor`;
   - `crates/ddon-cli/src/model/client.rs`: `ClientModel` carries the constant overrides;
   - `crates/ddon-cli/src/model/materials.rs`: `build` writes each override over `named.constants` for the record's slot, before `bake` and `specular`;
   - `crates/ddon-cli/src/enemy.rs`: `write_model` passes the montage's `modelColor` set, and the not-applied line goes.

   A set whose `modelColor` is out of range, or whose record names a material the model lacks, gives a not-applied line by name, as the game skips it.
2. **Rows** (rstest tables in `tests/`, through public entries):
   - an enemy whose base colour and specular factor change with its set;
   - a montage with no colour set: output unchanged;
   - an out-of-range `modelColor`, named.
3. **The goblin:**
   - export `enemy export 0x010100` again;
   - say which materials changed and their factors before and after;
   - import it into Blender 5.3 headless (`C:/Tools/blender-5.3`, `-b`) and render one front view with EEVEE;
   - say that the colour line is gone and which look lines are left.
4. **`npc export 5` unchanged**, against main's build.

## Where you work

- **The lane:** the explorer is its own repository. Your lane is `D:/ddon-client-explorer-wt/stage-readers-1` (SKINNED-BOUNDS-1's, merged). Start with `git -C D:/ddon-client-explorer-wt/stage-readers-1 switch -c dme-color-1 main` (main is 3950fb3 or later).
- **Build:** set `CARGO_TARGET_DIR` on C, in your agent worktree's `target/explorer-target`, for every cargo call in the lane, as before. Stop and say so if C has under 100 GB free.
- **Scratch and handoff files:** scratch goes under your agent worktree's `target/scratch/dme-color-1/`. Anything the handoff cites is committed under `specs/037-client-explorer/research/dme-color-1/` on your agent worktree's branch. No exported game file and no render is committed.
- **The explorer's `AGENTS.md` binds you**, its Commands and Tests sections as on main:
  - the domain takes bytes and reads no file;
  - comments state what the code is now, with no reference to the reconstructor, task ids or provenance;
  - tests go in `tests/`, as rstest tables, through public entries;
  - no Python, no `unwrap`, no `#[cfg(test)]` in `src/`, and no committed game file.
- **Other lanes:** keep out of these lanes' files.
  - STAGE-EXPORT-1 (model-vertex-1): the stage export and the scene assembler. You share `materials.rs` with nothing it should touch, but if it changes the assembler, merge main before you hand back.
  - ENRICH-3 (montage-1): export's enrichment.

  Merge main before you hand back.

## Gates

| Gate | Seconds |
|---|---|
| Your rows | under a minute |
| `cargo xtask conformance model model_gltf enemy`, with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` | about 430 with a rebuild |
| The xtask's `check` | about 530 to 810 |

- Never run the unfiltered `conformance`.
- Commits are signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand.

## Done

- the set applied, with its rows;
- the goblin's changed materials, the render, and the look lines left;
- the mod route's line before and after;
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/dme-color-1/handoff.md`, with each gate's seconds.
