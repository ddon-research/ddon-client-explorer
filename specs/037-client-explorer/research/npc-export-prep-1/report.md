
# NPC-EXPORT-PREP-1: NPC-EXPORT-1 cut into packages, with one dependency resolver for every export (037 B62)

The Write tool refused the report file, so this message is the report: please save it at the path above. The six brief drafts are written beside it. I also folded in your mid-task message:
- B63's fixes, the alpha mode (a) and the shadow proxy (b), are plan-P1.
- The crack parts (c) are plan-P5.
- Dropping the lower-LOD meshes from the merge is in plan-P6's acceptance.
- Every export package's acceptance includes the headless Blender run of `blender_probe.py`.

## 0. New facts the plan rests on

1. **The `.edt` reader has a proven source, and it is not `cNetSerializer`.** The sample report was wrong on this.
   - `rCharacterEdit::load` (0x651fc0) hands an `MtDataReader` to `cEditParam::load` (0x94f20). The bundle renders it at `output_2026-12-01_024_merge900/shared/cEditParam.cpp:421`, marked "Proven from the ELF: the body oracle checks this body".
   - Read order: `mVersion`, `mUnitType`, `mFlag` (`u32`), `mBodyType` (`u8`), then 20 `s32` (`mHair` to `mColorMakeup`), then 63 `cEditValue` records (three f32 and an s16 each).
   - That is 8 + 93 + 63×14 = 983 bytes, and all 610 `.edt` files are 983 bytes (measured with `fd -e edt` and their sizes). The sample's "32 sliders" is wrong: there are 63.
2. **A resource id is the class's DTI id in the high word and jamcrc of the path in the low word.**
   - Measured on wepResTable row Mtag 1: `ModelResId` 0x58a15856_b3022ec9 is rModel's id with jamcrc(`obj\aa\aa200000\model\aa200000_00`). `DdomodelMontageResId` 0x2de19f3e_b3022ec9 is rDDOModelMontage's id with the same path.
   - So the table's `mpModelRes`, `mpModelRes2`, `mpMontageRes`, `mpEffRes` and `mpSndRes` (explorer `tbl2/classes.rs` around line 7260) resolve through the index by id, with no `ArcTag` or folder guessing. The palettes' `mPath` has the same form.
3. **A montage selects its parts one byte per part type.** DWARF types the 32 bytes of `MONTAGE::kind` as `u32[8]`, but they behave as one byte per `PARTS.type`:
   - a byte v selects the PARTS row of that type with `group == 1<<v`; 0xff means none;
   - 40 of 40 montages in the sample's 13 `.dmt` files fit (`montage_probe.py`). The last two bytes are always 0, and one byte (in `al230000_00`, montage 1) names no row;
   - if `ModelParts` is the montage id, Leo's pieces are:

     | Piece | Montage | Parts shown | Hide word |
     |---|---|---|---|
     | ab210000 | 2 | 130-135, 137, 140 (not 136) | 0x1000 |
     | aa200000 | 2 | 150-153 | 0x4400 |
     | al230000 | 1 | 160, 161 | 0xa0000 |
     | wb | 0 | 100, 101 | 0x200 |
     | wl | 0 | 117 (not 110) | 0x38000 |

   - Neither the byte reading nor "ModelParts is the montage id" is confirmed. Both conflict with or go beyond DWARF, and only the ELF's `uArmor::setParts` and `uWeapon::setParts` can decide them; both are stubs in the bundle.
4. **The body-part lists decode, but the hide-bit mapping is missing.**
   - `pl_parts.psi` holds 21 lists and `equip_parts.epi` 7. On the PC the table offset is a `u32` at 0xc, not 0x10 as the docs give.
   - The enum in `rPlPartsInfo.h:33` names lists 13 and 14 `PARTS_ARISEN_SCAR` and `PARTS_PAWN_SCAR`.
   - Body parts 13 and 14 (the crack parts) are in no list.
   - Which hide bit drives which list is in the callers of `rPlPartsInfo::setParts` (bundle: a stub). That evidence is missing.
5. **Weapon attachment has a data source:** rWeaponOffset, `Human/obj/pl/pl000000/param/weapon_offset/{primary,secondary,other}.wpn_ofs`.
   - The explorer already reads it (`tbl2/classes.rs:7241`).
   - Each record gives a joint, rotation, offset and fat value for four poses. Primary record 1 has `mJntNo` 13 and `mJntNoHold` 150.
   - `uWeapon::updateOffset` is a stub. Neither the record index (the weapon category?) nor the pose an idle NPC uses is proven.
6. **Body and sex: a hypothesis.** `mBodyType` probably picks the body (`pl000000_00` or `_01`) and the table's `_00`/`_01` row. n0005 has 0 and is male; n1013 has 1.
7. **n1013** wears only ArmorBody 9170 and holds no weapon. Its hair is 52, beard 18, makeup 2, eye preset 19.

## 1. The resolver

**Owner: TEXTURE-RESOLVE-1 plus two amendments, then a package after it (plan-P2 RESOLVE-1).** Folding the resolver in would double a 3-hour package that starts with a corpus measurement. The amendments go into TEXTURE-RESOLVE-1's brief, in its Do 3 and 4; I did not edit that brief:
- **A1:** the index is keyed by `(path, type id)` and also by resource id `type_id<<32 | jamcrc(path)`, from the same table read, with a collision count and every holder of a key named.
- **A2:** the texture lookup returns a typed outcome:
  - `Loose`, `OwnArchive` or `Indexed`, each with its archive record;
  - `RunTimeOnly`, decided by the holder's type id (rRenderTargetTexture), never by its name;
  - `Absent { tried }`.

**Where the code lives:**

| Layer | Item | What it is |
|---|---|---|
| Domain, `ddon_client::deps` | `ResourceKey` | `Path{path, type_id}` or `Id(u64)` |
| | `Edge` | Material, Effect, Texture{slot}, Montage, EquipModel{slot}, Palette, Preset, WeaponOffset, PartsList |
| | `references(class, bytes, layout)` | A resource's outgoing references, pure over bytes |
| Adapter, `ddon_client_fs::resolve` | `Resolver` | Walks the references through the index |
| | `DependencyTree{ root: Node }` | The result |
| | `Node` | `{ key, edge, status, children }`, children sorted; a cycle is Missing |
| | `Status` | One of the three below |

The three statuses:
- **Resolved:** a loose path, or an archive record.
- **Missing:** one of
  - `RunTimeOnly{holder}`;
  - `Absent{tried}`;
  - `Unreadable`.
- **NotApplied:** what an export read but did not use, set by that export:
  - a palette tint;
  - a face preset;
  - the sliders;
  - a part variant;
  - the hide bits.

The CLI only prints. MEDIA-1 (B39) can later share the tree with the GUI.

## 2. The completeness report

- **On stderr:** `missing\t<edge path>\t<key>\t<why>` (compatible with today's `missing` lines), `not-applied\t<edge path>\t<what>`, and a summary `completeness\t<n> resolved, <m> missing (<r> run-time only), <k> not applied`.
- **In the sidecar:** an optional `dependencies` tree, `#[serde(default)]` because `Sidecar` is `deny_unknown_fields`.
- **`--strict`:** exits with Findings on any Missing that is not RunTimeOnly, and on any NotApplied. This is the brief's rule as written; see D3.
- **First users:** only `model export` takes it now (`texture` has no dependencies). `npc export` takes it when it is built (P6).

## 3. The readers

| Class | Status | What it needs | Check |
|---|---|---|---|
| `.ned` | new | binrw from `load` 0x6aa5a0 and `save` 0x6aa680 | 585 files, byte for byte |
| `.edt` | new | binrw from `cEditParam::load` (fact 1) | 610 files, byte for byte |
| rItemList `.ipa` | **none in the explorer** | the reader: v58, six pools, from `load` 0x68ca10 and `save` 0x68ce50, plus an item id → equipment accessor | 1 of 1, and the PS4 cross |
| The palettes, rFacialEditJointPreset, rWeaponOffset, rWeaponResTable | already tbl2 readers | only `mPath` typed as a resource id | none needed |
| rDDOModelMontage | tables kept as bytes | read accessors over them; no change to the write | none needed |
| `.psi` / `.epi` | new | readers with a derived write | byte for byte |

## 4. `npc export`

Its steps:
1. Read the `.ned` (by variant) and the `.edt` (`_00`).
2. Pick the body by `mBodyType`.
3. For each slot: the item, then the table row by `(Mtag, Sex)`, then its ids, then the index. For hair and beard: the palette row, then its id.
4. One rig, the body's: joints matched by MT joint number, each matrix checked within 1e-3.
5. LOD0 by removing every primitive whose lod lacks bit 0 from the meshes, not only from the scene roots.
6. The montage parts, the hide bits, and the body's default display without the crack parts.
7. Weapons as child nodes of their joint, placed by rWeaponOffset.
8. Scale 0.01 on the root node, to metres.
9. The tints, presets and sliders reported as NotApplied.

**Acceptance for n0005 (both variants) and n1013:**
- the Khronos validator is clean;
- `blender_probe.py`: the mesh bounds lie inside the bone-head extent, and the height is 1.5 to 2.1 m;
- only the named not-applied classes are reported.

## 5. The cut

| # | Package | After | First measurable step | Acceptance |
|---|---|---|---|---|
| P1 | MODEL-IBM-1 (B63 and your faults a, b) | CRATES-1 | Counts over 14,048 models: the IBM rule, materials with `alphatest`/blend set, and the data field that marks the shadow proxy (lod 255, or the material's technique or draw mode), chosen by count | IBM = inv(W) and W·IBM = I; import rebuilds MT's matrices, so 14,048 stay byte for byte; alphaMode MASK/BLEND from `alphatest`/blend; the proxy is kept out of the scene; the 15 sample models import in Blender inside their boxes; the validator is clean; the cause of the dark render is named |
| — | TEXTURE-RESOLVE-1 with A1 and A2 | CRATES-1, ARC-MANIFEST-1 | as briefed | as briefed |
| P2 | RESOLVE-1 | TEXTURE-RESOLVE-1 | Each node's status over 14,048 models, through the index alone | `model export --client` needs no `--mrl`, `--effect` or `--tex-root`; the sample's only missing line is the run-time-only DDCube0_CM; 3 models import in Blender |
| P3 | ITEMLIST-1 | CRATES-1 | Read the 1 file | Byte for byte and crossed; the accessor checked against the weapon table rows |
| P4 | EDIT-DATA-1 | CRATES-1 | Read 585 and 610 files; the `mBodyType` histogram | Byte for byte and crossed |
| P5 | PARTS-DISPLAY-1 | CRATES-1, M1-M3 | First a read-only researcher reads the ELF (scripted IDA); then the implementation | Montage accessors, `.psi`/`.epi` readers, and a `display()` function; Leo's look 00 as computed; the crack parts off |
| P6 | NPC-EXPORT-1 | P1-P5, D1-D3 | Each NPC's slots resolved, with no merge | §4's acceptance |

**Lanes:**
- **Model lane** (the `model-vertex-1` worktree): P1, then B61 MODEL-IMPORT-FOLLOWUPS-1.
- **Core lane** (`core-1`): CRATES-1, ARC-MANIFEST-1, TEXTURE-RESOLVE-1 with A1 and A2, P2, P6.
- **Readers lane** (a new worktree): P3, P4, P5.
- P5's evidence step can start now.

**Coupling:**
- **P1 and B61:** both edit `model/{import,invert}.rs`. Run them in sequence in the model lane. B61 must keep W·IBM = I.
- **P1 and TEXTURE-RESOLVE-1:** P1 stays out of `model.rs`, `model/textures.rs` and `tests/models.rs`, and uses a new `tests/model_skin.rs`.
- **P2 and TEXTURE-RESOLVE-1, P2 and P1:** P2 edits the files they edit, so it runs after both, in sequence.
- **P5 and B38 MOD-BYTES-1:** both concern the montage's data bytes. Whichever goes second keeps the other's API.
- **P3, P4 and P5:** each adds only a module line to `lib.rs` and a registry line, which are trivial conflicts.

## 6. The measurements the cut depends on

| # | Measurement | Status |
|---|---|---|
| M0 | The sample's montages, part lists and edit data | **Exists.** `python -X utf8 -I specs/037-client-explorer/research/scripts/npc-export-prep-1/montage_probe.py C:/ddon-dwarf-reconstructor-rust/target/scratch/npc-n0005/arc D:/DDON_02030004/nativePC/rom`; `edit_probe.py <files>` (this run) |
| M1 | The montage byte rule and ModelParts as the montage id, over 2,038 files, plus the ELF code | **Missing**: P5 (a) and (b) step 1 |
| M2 | The hide bit → list mapping and the body's default part display | **Missing**: P5 (a) |
| M3 | The weapon offset record index and pose | **Missing**: P5 (a) and P6 step 1 |
| M4 | `mBodyType` → sex and body | **Missing**: P4's histogram plus the code |
| M5 | The shadow proxy's data marker | **Missing**: P1 step 1 |

P5 and P6 are to be cut again after M1-M3.

## 7. Decisions for the user

- **D1:** Should an NPC's weapons default to sheathed (`mJntNo`) or in hand (`mJntNoHold`)? Proposed: `--weapons sheathed|held`, default sheathed.
- **D2:** Should face presets (`fedt_jntpreset`: a translation, rotation and scale per joint, all in data) be applied before the code that composes them is read? My default is to report them as NotApplied.
- **D3:** As the brief's rule stands, `--strict` fails on NotApplied, so every NPC fails until tints and presets are applied. The alternative is that `--strict` covers Missing only, with a separate flag for NotApplied.
- **D4:** Fact 3's byte reading contradicts DWARF's `u32[8]`. My proposal is that it enters the explorer only once the ELF confirms it (M1).

## 8. What I am least sure of

1. The hide-bit mapping and the body's default display (no evidence yet).
2. ModelParts as the montage id (it fits the sample only).
3. The weapon offset's record index and pose.
4. `mBodyType` as sex.
5. Whether the shadow proxy is marked by data the explorer reads today.
6. The id collision count of the index (A1 must measure it).

## Files

- The report, to save from this message: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/npc-export-prep-1/report.md`
- The drafts:
  - `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/npc-export-prep-1/brief-draft-model-ibm-1.md` (P1, ready)
  - `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/npc-export-prep-1/brief-draft-resolve-1.md` (P2, ready after TEXTURE-RESOLVE-1 with A1 and A2)
  - `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/npc-export-prep-1/brief-draft-itemlist-1.md` (P3, ready)
  - `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/npc-export-prep-1/brief-draft-edit-data-1.md` (P4, ready)
  - `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/npc-export-prep-1/brief-draft-parts-display-1.md` (P5, its evidence step ready)
  - `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/npc-export-prep-1/brief-draft-npc-export-1.md` (P6, marked NOT READY)
- The scripts:
  - `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/npc-export-prep-1/montage_probe.py`
  - `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/npc-export-prep-1/edit_probe.py`

No git state, tasks.md or code changed. Nothing was written under D:/DDON_02030004 or D:/ddon-data-s2. No model call was made.
