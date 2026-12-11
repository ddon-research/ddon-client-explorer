# DME-COLOR-1 handoff (037 B2142)

`enemy export` now writes the spawn montage's colour set over the model's materials before the bakes. Each record's `specular` goes to `$Globals.fSpecularColor` and its `albedo` to `$Globals.fAlbedoColor`, on the material at the record's `index`.
- The montage's `not-applied RES_ID_MONTAGE the colour set 2 of montage 0 (applyCore's setColor)` line is gone.
- On the goblin, the set changes three materials' specular factors and is printed as a `colours` line.
- **One new look line:** the set's albedo (0.8 grey) lands on `OBJ_EM_High__`, whose `FAlbedo` is `FBurnSimpleAlbedoMapAddBurnMap`. No bake reads that program yet, so the export names it as not applied.
- **Mod route:** main is at 17 of 24 after STAGE-EXPORT-1 (667a841), not the brief's 15. The enemy's step 2 still has this one line, so this package moves it to 18 only if you rule the cell "works" with that line named. Otherwise it stays 17, with the burn-map bake as the step's last wall (see "Left").

Explorer branch `dme-color-1` in `D:/ddon-client-explorer-wt/stage-readers-1`, made from main 3950fb3, with main 667a841 merged:
- `37caf5c`: the mechanism.
- `7b96155`: the not-applied albedo line, the rows and the fixture split.
- `45de7fd`: the merge of main. `crates/ddon-cli/src/enemy.rs`'s imports conflicted and were resolved by hand.
- `795de9a` (the tip): `rDDOModelMontageEm.schema.json` regenerated. The first `check` failed its schemas step after 1.1 s, because the `COLOR_INFO` field docs had changed.
- `git merge-tree --write-tree main HEAD` gives tree `322485b6f0069caf36c98d09c8add7cceadf4615` with no conflict, against main a78819e (ENRICH-3, landed after my merge; not merged in).

## The mechanism

- **`crates/ddon-client/src/montage_em.rs`:** `ColorInfo::material_color` turns a record into a `montage::color::MaterialColor`, with `specular` → `SPECULAR` (`$Globals.fSpecularColor`) and `albedo` → `ALBEDO_COLOR` (`$Globals.fAlbedoColor`). `MontageEm::material_colors(model_color)` returns the whole set. These reuse the rDDOModelMontage types, so there are no new value types. The module and field docs now name the two members.
- **`crates/ddon-cli/src/model/materials.rs`:**
  - `Applied` gets `set: &[MaterialColor]`.
  - `build` runs `write_set` on each material before the edit, the bakes and `specular`. It writes each value of the material's slot over `named.constants`, from the member's start, wherever the material's buffers hold the member.
  - An `fAlbedoColor` that changes under an `FAlbedo` no bake reads goes into the material's `not_applied`. `edit_colors::baked_by` now takes the member rather than an `EditConstant`, so both routes share it (two callers changed).
- **`crates/ddon-cli/src/model.rs`:** a public entry `export_with_set`, and the three existing entries pass `set: &[]`.
- **`crates/ddon-cli/src/model/client.rs`:** `ClientModel` gets `set`, and `export` builds `Applied` once instead of choosing among the three entries.
- **`crates/ddon-cli/src/enemy.rs`:** `colour_set` replaces `colour_line`, and `write_model` passes the set and prints the `colours` line. It has these outcomes:

| Case | Written | Line |
|---|---|---|
| `modelColor` below 0 | nothing | none |
| a set past `color_num` | nothing | `not-applied RES_ID_MONTAGE`, named |
| a record whose material the model lacks | the other records | `not-applied RES_ID_MONTAGE` for that record |
| otherwise | the set | `colours <label> the colour set S of montage M materials [...]` |

- **Hooks outside the brief's files** (one line each, `set: &[]`): `crates/ddon-cli/src/npc.rs` and `crates/ddon-cli/src/stage/export.rs` (STAGE-EXPORT-1's file, merged from main).

## Rows

- **`crates/ddon-cli/tests/model_enemy_colours.rs`** (new), through `export_with_set`, on the colour mask's material with `fAlbedoColor` added to its `$Globals`:

  | Row | Checks |
  |---|---|
  | a set for the material | base colour red = `color_mask` with albedo (0.5, 1, 1); specular factor 0.25 |
  | no set (`modelColor` −1) | the plain export's document and images, byte for byte |
  | a set past `color_num` | the same |
  | a record for a material the model lacks | the same |

- **`crates/ddon-cli/tests/enemy.rs`**, `the_spawn_montage_s_colour_set_is_written_or_named`, through `enemy export` on the fake client:

  | Row | Expected lines |
  |---|---|
  | no set | no colour line |
  | a set written | its `colours` line |
  | past `color_num` | its not-applied line |
  | a record past the model's materials | its not-applied line |

- **The fixture split:** `tests/model_materials.rs` moved its effect, material and export helpers into `tests/colour_fixture/mod.rs`, so both files use them. Its `exported` now takes an `Applied` (own, a montage's colour sets, an enemy set). `colour_effect`'s `$Globals` gained `fAlbedoColor` (white) and `colour_materials` its words, and every existing row still passes.

## The goblin (`enemy export 0x010100`, main 3950fb3's debug CLI against the tip's)

The outputs are in `scripts/`: `enemy-export-010100.before.txt`, `enemy-export-010100.after.txt`, `materials_diff.py` and `materials_diff.out.txt`.

- The spawn montage 0's set is 2 of 10 sets, with 12 records. Slots 5, 6 and 8 carry specular 0.5; slot 0 carries albedo 0.8; every other value is 1.
- **Changed materials** (`materials_diff.out.txt`, 3 of 16), by `KHR_materials_specular`'s `specularColorFactor`:

  | Material | Before | After |
  |---|---|---|
  | `OBJ_EM_High__4` | 1.0 | 0.5 |
  | `OBJ_EM_Low__3` | 0.5 | 1.0 |
  | `OBJ_EM_Low__4` | 0.5 | 1.0 |

  No base colour texture changed: the only albedo that differs from its stored value is slot 0's.
- **Completeness:** 24 resolved, 1 missing, 38 not applied before; 25 resolved, 1 missing, 37 not applied after.
- **Look lines left on the model** (`.after.txt`):
  - 12 `tAlbedoBlendMap with $Globals.fAlbedoBlendColor: read at the view-space normal (FUVViewNormal)`, one per material. These depend on the view, a glTF limit, and were there before.
  - The new `OBJ_EM_High__: $Globals.fAlbedoColor = [0.8, 0.8, 0.8] from the enemy montage's colour set: no bake reads it under FAlbedo FBurnSimpleAlbedoMapAddBurnMap`.
  - `tEnvMap` (run-time only).
  - The 36 `enemy export does not follow it` lines on other resources.
- **Blender 5.3** (`-b --factory-startup`, EEVEE), with ENEMY-EXPORT-1's `blender_enemy.py` unchanged (`scripts/blender.out.txt`):
  - `IMPORT {'FINISHED'}`, 12 meshes (11 skinned), 140 actions;
  - front, back and left views rendered in 38 s;
  - the front view shows the goblin whole, its mace and armour, with the skin textured. The render is not committed.
- **`npc export 5`:** main's CLI and the tip's wrote the same files byte for byte (`diff -r` of both folders) and the same output once the folder names are replaced.

## Gates

| Gate | Result | Seconds |
|---|---|---|
| rows: `cargo test -p ddon-cli --test enemy --test model_enemy_colours --test model_materials --test npc` | 10, 4, 45, 14 pass | under 1 each (run) |
| clippy `-p ddon-cli -p ddon-client --all-targets -D warnings`, fmt | clean | about 60 |
| `cargo xtask conformance model model_gltf enemy` on `45de7fd` | 9 pass, 4 milestone rows wait for the unfiltered run; rModel 14048 of 14048 byte for byte | 311 by xtask (635 by the wall clock, with the rebuild after the merge) |
| `cargo xtask check` on `795de9a` | ok; coverage ddon-cli 84.5%, ddon-client 91.0%, ddon-client-derive 83.5%, ddon-client-fs 93.2%, workspace 88.1% | 527 (coverage step 477.6); a first run on `45de7fd` failed in schemas after 6 s, fixed by `795de9a` |

## Left

- **The burn-map program's albedo:** `FBurnSimpleAlbedoMapAddBurnMap` has no bake, so `fAlbedoColor` on it is named rather than shown. It is the goblin's high-detail body material. The bake needs the program's formula, from the shader package's disassembly (`shader` command), like `FEditSimpleAlbedoMapAlphaMap`'s. It moves the enemy's step 2 to works if the coordinator does not rule the named line acceptable: +1 on the mod route.
