
RESOLVE-1 (B107) is done and its gate is green. Tip `resolve-1` 97d59c3, already merged with explorer main 408745f (clean, no conflicts). It ran past the box at about 3h30m, which you asked me to wrap up.

**Gate:** the explorer's `cargo xtask check` with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` passed on 4f79a0e, the commit just before that merge: lint, deny, coverage, and conformance in 2,246 s. The merge of 408745f itself was not re-run; it only adds code outside `model*`. Log: `C:/ddon-dwarf-reconstructor-rust/.claude/worktrees/agent-a0bdb156b7b1614af/target/scratch/resolve-1/xtask-check.log`. Every commit is signed (G).

**Also on this branch:**
- **fix-blend-lookup** (7065767): the `material_blend` lint fix you asked for, merged in.
- **EDIT-COLOR-APPLY-1** (e7cfacc): merged, keeping both sides. Its `not_applied` list now marks the material node as not applied. `model_materials` and `character_edit_colors` still pass.
- **Bare `--client` fixed:** on main, `--client` with no folder never parsed (clap refused the empty path). It now takes the folder `DDON_CLIENT_DIR` names, with test rows for it before another flag and as the last flag.

**Done counts:**
- **Step 1, before and after**, over 14,048 models through the index alone:

  | Edge | Before | After |
  |---|---|---|
  | model (own archive) | 14,048 | 14,048 |
  | material (own archive) | 14,048 | 14,048 |
  | effect (the native folder's file) | 14,048 | 14,048 |
  | montage (own archive / another archive) | 1,944 / 9 | 1,944 / 9 |
  | texture, resolved in own archive | 96,298 | 93,903 |
  | texture, run-time only | 0 | 2,395 |

  The "before" column is my first run: the sky cube `scr\sky\DDCube0_CM` counted as resolved, because material tables name it as `rRenderTargetTexture` and the index finds that record. The "after" column applies the rule that any render target is run-time only. It reproduces TEXTURE-RESOLVE-1's 96,298 lookups and 2,395 run-time only. The other 12,095 models have no montage at their path.
- **Absent:** 0 of 14,048 models have an absent or unreadable dependency, and all 14,048 are found in the index.
- **Leo n0005:** all 15 models export with `--client` alone. Every missing line is `scr\sky\DDCube0_CM.rtex` run-time only (10 models), nothing else is missing, and every document passes the `gltf` crate's validation, W·IBM = I and the bind-pose bounds. 12 of the 15 have one not-applied node, their material.

**What it built:**
- **`ddon_client::deps`:** keys (`Path`, `Id`, `File`), the edges `Material`, `Effect`, `Montage` and `Texture { slot }`, and `references()`. A montage counts only where one exists.
- **`ddon_client_fs::Resolver`** in `resolve.rs`: looks up files given on the command line, then loose folders, the native folder, and the index with the model's own archive first. It walks the references into a sorted `Node` tree with `Status` and `Completeness`; a cycle is reported unreadable, `cycle`. `TextureOrigin` and `TextureLookup` moved here as `Origin` and `Lookup`; the CLI re-exports them under the old names.
- **`ArchiveIndex::find_file`** places a model file extracted from the archives.
- **`model export --client`** finds the material file, montage and effect file itself. It prints the `missing`, `not-applied` and `completeness` lines, adds an optional `dependencies` field to the sidecar, and `--strict` / `--strict-applied` exit with `Failure::Findings` as the rulings say.
- **Tests:** `tests/resolve.rs` (24 rows), `ddon-client/tests/deps.rs` (14), and the conformance family `dependencies`.

**Differences from the brief:**
- The new lines go to stdout beside the existing `missing`/`run-time` lines, not stderr, because `run` has no stderr writer.
- None of the CLI test cases produces a not-applied node, so `--strict-applied` is checked against real not-applied counts only through `Completeness::findings` rows.
- The conformance test needed `model_gltf::scene::check` made `pub(crate)`.

**Edge kinds left:** the weapon table's `mpModelRes`, `mpModelRes2`, `mpMontageRes`, `mpEffRes` and `mpSndRes` (the `Id` key is ready for them); the edit palettes' `mPath` (`edt_mod_pal`, `edt_tex_pal`); `EquipModel { slot }`, `Palette { kind }`, `WeaponOffset`, `PartsList`; finding models by resource key; and `rDDOModelMontageEm` (.dme).
