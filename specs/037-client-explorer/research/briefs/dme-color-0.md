Slots: none.

# Brief: plan-DME-COLOR-0: which effect constants the enemy montage's colour set writes (037 B2142)

Role: researcher, plan-DME-COLOR-0. Backlog B2142 (037). Read-only. Time box: 45 minutes.

IDA: read-only, on a private copy under `C:/ddon-dwarf-reconstructor-rust/target/ida/` (this variant's MCP server or scripted idalib); never save a database.

## Why

**The count:** the mod route, cells at "works", of 24. It is 14 on explorer main 20dda89. The enemy's step 2 (opens in Blender) has one look line left that is not permanent:

`not-applied RES_ID_MONTAGE the colour set 2 of montage 0 (applyCore's setColor)`

Applying it moves the route **+1**, and this research is the step before the package that applies it.

- **What is known** (ENEMY-EVIDENCE-1, `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/enemy-evidence-1/report.md`, §1 "setColor", read it):
  - `rDDOModelMontageEm::applyCore` (PS4 ELF 0x65f210-0x65f66b) does the work. Its setColor part (0x65f4ce-0x65f642) clones each material and writes `e.specular` into cbuffer handle `0x7B2C216E` floats [40..42] and `e.albedo` into floats [1..3].
  - It tests against `getVector3F` handles `0x5B828801` and `0x5B801801`.
- **What ENEMY-EXPORT-1 tried** (`research/enemy-export-1/handoff.md`): the handle is not the JAMCRC of `$Globals`, `CBMaterial` or `CBMaterialEx`.
- **What may help:** SHADER-PICK-2's prep has the PC shader package's slot names and handles under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/shader-pick-2-prep/out/` (`pc_slot_handles.tsv`, `pc_slot_names.tsv`, `mfx/`). The explorer's material model is `crates/ddon-cli/src/model/materials.rs` in `D:/ddon-client-explorer` (read-only).

## Do

1. **Name the cbuffer behind handle `0x7B2C216E`:**
   - how the ELF makes such handles (the hash and its input; find the code that builds one from a name, and test it on a handle whose name is known);
   - the cbuffer's name, and its layout, from the shader package or the ELF.
2. **Name the constants at floats [1..3] and [40..42]:** which named constants they are, and which material parameter the explorer's export already maps them to, if any.
3. **The two `getVector3F` handles:** which constants they are.
4. **Say how `.dmt`'s colour sets are applied in the explorer today,** and whether the enemy's `modelColor` set can go the same way: name the function, and the parameter each of the two vectors becomes.

## Rules

- Read-only: no repository change outside `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/dme-color-0/`, and no git change.
- Never rename, retype, comment or save in IDA.
- Never write into `D:/research`, `D:/DDON_02030004`, `D:/ddon-data-s2` or `D:/ddon-client-explorer`. Never delete files by hand.
- No decompiled shader text or game file is committed; names, handles and offsets are fine.
- Say "N of M" with M stated.

## Done

Your final message is the report, which the hook saves as `report.md` in that folder, at most 400 words:
- the cbuffer's name and how the handle was made;
- the constants and their explorer parameters;
- the package that applies the colour set: its files and its size.
