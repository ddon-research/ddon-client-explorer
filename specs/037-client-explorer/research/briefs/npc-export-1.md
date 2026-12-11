Slots: none.

# Brief: plan-NPC-EXPORT-1: `npc export <id>` gives one NPC on one skeleton, as the game draws it (037 B62; the mod route's package 3)

Role: implementer, plan-NPC-EXPORT-1. Backlog B62 (037). Size L, in turns of 3 hours: at 2 hours 45, commit and end with a handoff; the next turn goes on from it.

IDA: none.

## Why

The mod route is a table of four object kinds by six steps of a modder's loop (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/mod-route-1/report.md`; read sections 1 to 3). Its number: cells that work without a limit, **10 of 24** since MOD-CHECK-1. **This package moves it by 2, to 12:** the character's export and Blender cells (character steps 1 and 2). It moves no class of the round-trip count (285 of 291).

**Today Leo (n0005) takes 12 calls of `model export --client`.**
- Every call needs a path found by hand.
- No command:
  - takes the NPC id;
  - joins the parts on one skeleton;
  - applies the hide words;
  - attaches the weapons.

**What is built:**
- The resolver: `ddon_client::deps`, `ddon_client_fs::Resolver`.
- RESOLVE-2's NPC edges (B2058, done):
  - the weapon table's model, montage, effect and sound resources;
  - the edit palettes' paths;
  - `EquipModel{slot}`, `Palette{kind}`, `WeaponOffset`, `PartsList`;
  - finding a model by resource key.
- The glTF writer: `crates/ddon-cli/src/gltf_builder.rs`.
- The material model: `model/materials.rs`.

**What is missing:** an assembler of several model documents into one scene. You build it here, once, so that ENEMY-EXPORT-1 and STAGE-EXPORT-1 reuse it.

## Do

1. **`npc export <id> [--look N] --out <dir>`**, from the client alone:
   - resolves the NPC's parts through the NPC's own dependency edges;
   - chooses the parts by the hide words, as the game draws look 00 by default;
   - joins them on one skeleton;
   - attaches the weapons at their `WeaponOffset`;
   - writes one glTF, each part still importable by its own sidecar.
   - The face shape is a not-applied line, unless its rule is in the code and quick to read.
   - The command ends with a completeness line, from the same `Completeness` the model export prints.
2. **The assembler:** the scene of several model documents, in its own module in the CLI's export layer, with no NPC knowledge in it.
3. **Rows**, through the command's public entry with synthetic documents:
   - one part;
   - two parts on one skeleton;
   - a part hidden by a hide word;
   - a weapon attached;
   - an unknown NPC id, refused by name;
   - a part whose resource is missing, refused by name with its path.
4. **The measured check:** `npc export 5` on the client (`D:/DDON_02030004/nativePC/rom`), imported in Blender 5.3 headless (`C:/Tools/blender-5.3`, `-b`). Give:
   - the import's exit;
   - the parts and joints Blender sees;
   - one render with EEVEE, at look 00, under your scratch.
   - BLENDER-LOOP-1's `specs/037-client-explorer/research/blender-loop-1/` has the import options.
5. **The README:** the command in the modder's loop.

## Where you work

- **The lane:** the explorer is its own repository. Your code lane is `D:/ddon-client-explorer-wt/model-vertex-1` (idle, clean, merged; MOD-CHECK-1's lane). Start the branch there: `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -c npc-export-1 main` (main is 80b83c7 or later).
- **Builds on C:**
  - add `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/model-vertex-1` to every cargo call;
  - run the xtask as `cargo run --target-dir C:/ddon-dwarf-reconstructor-rust/target/explorer/model-vertex-1/xtask --locked -p xtask -- <task>`;
  - MOD-CHECK-1's release build there predates the merge of main, so the next `cargo build --release` completes it.
- **Scratch and handoff files:** scratch goes under your agent worktree's `target/scratch/npc-export-1/`. Anything the handoff cites is committed under `specs/037-client-explorer/research/npc-export-1/` on your agent worktree's branch.
- **The explorer's `AGENTS.md` binds you**, its Commands and Tests sections as on main:
  - comments state what the code is now, with no reference to the reconstructor, task ids or provenance;
  - development tooling stays out of the product crates;
  - tests go in `tests/`, as rstest tables, through public entries;
  - no Python in the product, no `unwrap`, no `#[cfg(test)]` in `src/`, and no committed game file.
  - An implementer's commit that takes `AGENTS.md` is refused: leave a change to it uncommitted in the lane and name it in the handoff.
- **Facts, all read only:**
  - the NPC tables' loads in `D:/ddon-data-s2/recompilation/src/`;
  - the class pages under `D:/ddon-data-s2/docs/reference/resource-classes/`.
- **Other lanes:** LAST-READERS-2 (lane montage-1) and REGIONS-SMALL-1 (lane font-read-1) work at the same time in `ddon-client`. Merge main before you hand back.

## Gates (each with its seconds; say yours in the handoff)

| Gate | Seconds |
|---|---|
| The xtask's `check` | 146 warm, about 310 cold |
| Your rows | seconds |
| The measured check of step 4 | a few minutes |
| The xtask's `conformance <family>` | only for a family whose row you changed |

- Never run the unfiltered `conformance`.
- Commits are signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand. Commit after each step and keep the handoff current.

## Done

- `npc export` and the assembler, with their rows;
- the README's lines;
- Blender's import of `npc export 5`, with its exit, parts, joints and the render's path;
- the two cells, each "works" or still "limit" with what is left;
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/npc-export-1/handoff.md`, with each gate's seconds;
- no proposal that names no cell or class it moves.
