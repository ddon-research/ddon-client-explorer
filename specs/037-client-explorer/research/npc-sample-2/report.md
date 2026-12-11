
Summary (5 lines):
1. I worked out from the files which parts the game draws for look 00 and wrote `n0005_00_combined_game.gltf`. It hides the bare arms, hands, waist, legs and feet, the wear-leg's foot part 117 and the body armour's part 136. It keeps all three hair parts 50, 51 and 52, plus the face, head, ears, neck and torso skin.
2. The clean file never hid anything in Blender. Blender imports nodes no scene lists into an "Orphan Nodes" collection and renders them, so the lower LODs, the shadow proxy, the cracks and the beard were all still drawn (74 meshes imported, not 54). The game file deletes those nodes instead (55 meshes imported, 54 of them the drawn parts).
3. The main cause of the wrong-looking face, neck, hair and body is the normals. The exporter reads MT's `S8N` normal bytes as signed. They are unsigned and biased by 127: on 704 vertices whose raw bytes the sidecars keep, the biased reading has length 0.999 and matches the surface. Every material is also written fully metallic (`metallicFactor` 1.0).
4. `n0005_00_combined_game_fixed.gltf` re-decodes the normals and sets metallic to 0. Normals more than 60 degrees off the surface drop from 47,345 of 49,707 corners to 6,856. The blotchy patch across the face is gone.
5. `n0005_00_combined_game_tinted.gltf` adds the hair colour (palette 2, blond) and skin colour (palette 1), inferred. The rules section below is written for NPC-EXPORT-1's resolver.

# NPC-SAMPLE-2: Leo (n0005) drawn by the game's part rules

## Inputs and evidence
- **Data (PC 02030004, read-only):**
  - `pl_parts.psi`: `character_edit_common` and `game_common` are byte-identical (`cmp`).
  - `equip_parts.epi` (`character_edit_common`).
  - The six montages (`.dmt`) in `target/scratch/npc-n0005/arc/`.
  - The explorer reads the `.dmt` files (`export --to json`, 6 exported, in `target/explorer-samples/npc-n0005/game-parts/json/`). It cannot read `.psi` or `.epi` ("no class the schema reads has `.psi` files"), so `read_parts.py` reads all of them raw using the layouts on the docs' class pages.
- **ModelParts:** checked again in the extractor's `itemlist.ipa.json`: 10120 → 2, 10119 → 2, 10121 → 1, 11061 → 1. This matches NPC-SAMPLE-1.
- **The game's code is a lead, not a fact.** The reconstruction's bundle has these functions only as stubs (`applyParts`, `applyCoreParts`, `uArmor::createArmorModel`, `setParts`). I read them in IDA 9.3's static decompiled export `DDOORBIS.elf.c` (PS4 02020005; no IDA session was run). Per AGENTS.md it only corroborates.
  - `rDDOModelMontage::applyParts` / `applyCoreParts`: 0x65e150 / 0x65e200, `.elf.c` line 3396277.
  - `rPlPartsInfo::setParts`: 0x6cc2xx, line 3466778.
  - `rEquipPartsInfo::setEquipPartsDispFlag`: line 3407852.
  - `cpEquip::applyPrimeFieldParts` / `setPrimeFieldParts`: 0x47d890, lines 3085435-3085870.
  - The `cpEquip` constructor sets `mEquipPartsDisp` to all ones (line 3082382).
  - The slot → epi-list table `qword_1BF3070` = {4,5,0,1,3,2,6}.
  - `getHideInfo` is the reconstruction's recorded body.
- **Scripts and logs:** `specs/037-client-explorer/research/scripts/npc-sample-2/`
  - `read_parts.py` → `read_parts.out.json`
  - `resolve_game.py` → `parts_table.tsv`
  - `render_views.py`, `probe_import.py`, `normals_check.py`, `normals_hypotheses.py`, `normals_bytes.py`
  - `fix_normals.py`, `tint.py`, `material_variant.py`
  - the `*.log` files

## Hide words (getHideInfo(no) = hide[no] masked by modelType)
| Slot | modelType | ModelParts (item) | hide word | Masked | Bits |
|---|---|---|---|---|---|
| wb240000 | 4 (mask 0x8340) | 0 (10122) | 0x200 | 0x200 | 9 arm |
| wl250000 | 5 (0x38000) | 0 (10123) | 0x38000 | 0x38000 | 15 waist, 16 leg, 17 foot |
| ab210000 | 1 (0x3340) | 2 (10120) | 0x1000 | 0x1000 | 12 shoulderPlate |
| aa200000 | 3 (0x4600) | 2 (10119) | 0x4400 | 0x4400 | 10 hand, 14 WBHand |
| al230000 | 2 (0xf8000) | 1 (10121) | 0xa0000 | 0xa0000 | 17 foot, 19 WLFoot |
| ac260000 | 6 (0x1880) | 0 (10124) | 0 | 0 | none |

The union is 0xbd600: bits 9, 10, 12, 14, 15, 16, 17 and 19.

## pl_parts.psi (21 regions = the PL_PARTS enum)

| Region | Name | Part numbers |
|---|---|---|
| 0 | mustacheOut | 65-69 |
| 1 | mustacheIn | 60-64 |
| 2 | hair | 50-59 |
| 3 | face | 1 |
| 4 | head | 2 |
| 5 | ear | 3 |
| 6 | neck | 4 |
| 7 | collar | 140-144 |
| 8 | body | 5, 11 |
| 9 | arm | 6 |
| 10 | hand | 7 |
| 11 | shoulderPad | 145-149 |
| 12 | shoulderPlate | 155-159 |
| 13 | exceptWBHand | 100-104 |
| 14 | WBHand | 105-109 |
| 15 | waist | 8 |
| 16 | leg | 9 |
| 17 | foot | 10 |
| 18 | exceptWLFoot | 110-116 |
| 19 | WLFoot | 117-119 |
| 20 | AA_HAND | 150-154 |

equip_parts.epi has 7 lists:

| List | Slot | Part numbers |
|---|---|---|
| 0 | AH | 120-129 |
| 1 | AB | 130-149 |
| 2 | AL | 160-169 |
| 3 | AA | 150-159 |
| 4 | WB | 100-109 |
| 5 | WL | 110-119 |
| 6 | AC | 170-179 |

The slot → list mapping {4,5,0,1,3,2,6} is the `qword_1BF3070` table; the slot names AH to AC are inferred from the part-number ranges.

## The parts table (look 00)
| Model | Part | Game | Rule and file value |
|---|---|---|---|
| body | 1 face, 2 head, 3 ear, 4 neck | drawn | regions 3-6: no hide bit |
| body | 5 torso | drawn | region 8: no hide bit (no piece of look 00 sets bit 8) |
| body | 6 arm | hidden | region 9: wb240000 hide 0x200 |
| body | 7 hand | hidden | region 10: aa200000 hide 0x4400 |
| body | 8 waist, 9 leg | hidden | regions 15, 16: wl250000 hide 0x38000 |
| body | 10 foot | hidden | region 17: wl250000 and al230000 |
| body | 0 (LOD-14 body, OBJ_Shadow) | not drawn | no list names it; lower LOD and shadow-only *(inferred)* |
| body | 13, 14 OBJ_Crack | left out | no list names them; Pawn-only *(inferred)* |
| hair hr101003 | 50, 51, 52 | drawn | region 2 hair: no piece hides bit 2. All three are drawn: they are one hairstyle in three meshes, not variants |
| beard bd110000 | 60 | left out | region 1 would draw it; mBeard 0 = no beard *(inferred, unverified)* |
| wb240000 | 100, 101 | drawn | montage 0 kind[1], kind[2] = 0, group 0x1; region 13: no hide bit |
| wl250000 | 110 | drawn | montage 0 kind[1] = 0, group 0x1; region 18: no hide bit |
| wl250000 | 117 | hidden | montage draws it; region 19 WLFoot hidden by al230000 (0xa0000) |
| ab210000 | 130-135, 137 | drawn | montage 2 (mindex[2]): kind[1..8] = 0, group 0x1 |
| ab210000 | 136 | hidden | montage 2 kind[6] = 0, group 0x2: bit 0 clear |
| ab210000 | 140 | drawn | montage 2 kind[7] = 0, group 0x1; region 7 collar: no hide bit |
| aa200000 | 150-153 | drawn | montage 2 kind[1..4] = 0, group 0x1; region 20: no GUN rule |
| al230000 | 160, 161, 162 | drawn | montage 1 kind[1], kind[2] = 0, group 0x1 |
| ac260000 | 170, 171 | drawn | montage 0 kind[1], kind[2] = 0, group 0x1 |

The full table with each mesh's materials is `scripts/npc-sample-2/parts_table.tsv`.

Look 01 (computed from the same files, not exported):
- aa200000 with ModelParts 1 draws 150 and 152 and hides 151 and 153 (montage 1 kind = [_,0,255,0,255]).
- Its hide[1] is 0, so the bare hands (part 7) show in look 01.
- wb240010 and ac260007 were not computed.

## Renders
All are EEVEE, in `target/explorer-samples/npc-n0005/game-parts/render/`.
- **`game-front.png`, `game-back.png`, `game-side.png`, `game-head.png`, `game-head-side.png`: the parts-only file.**
  - Right: the armour silhouette, the collar (ab 140) closing the neck, the boots over the wear-leg (117 gone), no bare arms or legs, the hair complete.
  - Wrong: a blotchy dark band across the cheeks, nose and mouth, and stripe-shaded hair and armour. The cause is the exported normals (below), not the parts.
  - Seen from outside, the parts-only file looks the same as the clean file (`clean-as-blender-imports-*.png`): every hidden part lies under armour. The difference shows in Blender's viewport and in overlaps.
- **`fixed-*.png`: the parts plus re-decoded normals and metallic 0.**
  - The face is clean.
  - Neck: the jaw meets a black high inner collar. That is the clothing's dark collar over the drawn neck (part 4), not a gap. The neck seam itself is covered.
  - The torso reads correctly.
  - Hair: the shape is right, but it is the untinted grey map.
- **`tinted-*.png`: the fixed file plus the hair and skin palettes (inferred).** Leo reads blond.
  - The armour is still untinted grey: ColorNo 20 works through the montage's COLOR_INFO and the `_CMM` colour-mask maps, which I did not apply.
  - The eyebrows (mColorEyebrow 23) are untinted.
  - The face sliders and presets are still missing.

The cause of the normals, measured:
- `normals_check.py`, file normals against Blender's normals computed from the triangles: 95% of 49,707 corners are more than 60 degrees off, and 0% within 25 degrees.
- No axis permutation or sign fits (`normals_hypotheses.py`), and the TANGENT attribute doesn't either.
- `normals_bytes.py` on the raw bytes the sidecars keep (538 + 67 + 99 vertices, from the body, ab210000 and hr101003):

| Reading | Length | \|cos\| to the surface normal | Share above 0.9 |
|---|---|---|---|
| Signed (what the exporter does) | 1.11 / 1.02 / 0.91 | 0.42 / 0.50 / 0.68 | 6 / 16 / 36% |
| Unsigned biased, (b - 127) / 127 | 0.999 | 0.94 / 0.86 / 0.87 | 81 / 75 / 65% |

  The glTF's normals equal the signed reading exactly.
- The explorer's decoder: `D:/ddon-client-explorer/crates/ddon-schema/src/model/vertex/format.rs:146`, `Self::S8N => signed8(word) * 1/127`. The tangents are presumably decoded the same way.
- The IBM fix did not touch the normals: the body `.bin` differs only in accessor 0, the 132 inverse bind matrices.

## Files written
All under `target/explorer-samples/npc-n0005/`:
- `n0005_00_combined_game.gltf`: the drawn parts only. Mesh nodes not drawn are deleted, with node indices renumbered.
- `n0005_00_combined_game_fixed.gltf` plus `n0005_00_combined_game_fixed_normals.bin`: normals recovered from the exported floats (for each vertex, the integer byte vector whose biased decode is nearest unit length). TANGENT is dropped; metallicFactor is 0.
- `n0005_00_combined_game_tinted.gltf` plus `game-parts/tint_*.png`: hair map × (2.6, 2.1495, 1.8315), skin maps × (1.0956, 1.0476, 0.9867), in linear space, clamped.
- `game-parts/json/*.dmt.json`: the explorer's montage exports.

I left the README unchanged (the Write tool cannot reach target/). It should point at `_game_tinted.gltf` and say the clean file's "left out" parts still render in Blender.

## Rules for NPC-EXPORT-1's resolver
**Inputs:**
- Each armour slot's item: `ModelParts` = partsPatern, `ColorNo`.
- The slot's archive montage (`.dmt`): modelType, parts[], mindex[], montages[], hide[].
- `pl_parts.psi` and `equip_parts.epi` (rom/character_edit_common/obj/pl/pl000000/param/etc/).
- The edit file's mHair and mBeard.
- The weapon category of each held weapon.
- Each model's meshes by `parts_no`.

**Bit order:** the hide word's bit i = PL_PARTS i = pl_parts list i, for i in 0..19:
- 0 mustacheOut, 1 mustacheIn, 2 hair, 3 face, 4 head, 5 ear, 6 neck, 7 collar, 8 body, 9 arm;
- 10 hand, 11 shoulderPad, 12 shoulderPlate, 13 exceptWBHand, 14 WBHand, 15 waist, 16 leg, 17 foot, 18 exceptWLFoot, 19 WLFoot.

List 20 (AA_HAND) has no hide bit.

**Steps:**
1. **Start state:** every part of every model is drawn, and `equipDisp[0..511]` = 1.
2. **Montage, per armour slot:**
   - `n = no % montage_max`; `mon = mindex[n] != 0 ? mindex[n] : mindex[0]`.
   - Then for each PARTS {no, type, group} in file order, skipping `type == 0` and any part number this pass already hid:
     - `k = ((u8*)mon.kind)[type]` (kind is 32 bytes, indexed by type);
     - `k == 255` → hide the part and remember it;
     - otherwise draw it iff `(group >> k) & 1`.
   - Write the same bit to `equipDisp[no]`.
   - (modelType 9 also applies the montage's colour.)
3. **Hide word, per armour slot:** `hide[ModelParts]` (indexed by the raw number, not through mindex), masked by modelType:
   - 0 → 0xff
   - 1 → 0x3340
   - 2 → 0xf8000
   - 3 → 0x4600
   - 4 → 0x8340
   - 5 → 0x38000
   - 6 → 0x1880
   - 7 and 9 → 0x3877f
   - Any other type → 0 *(inferred: the switch's default)*.
   - OR the slots together into H.
4. **Regions:** for i in 0..20, `flag = !(H >> i & 1)`. On the body, each armour model, the hair, the beard and the make-up model: each part p in pl_parts list i is drawn iff `flag && equipDisp[p]`. A part in no list keeps step 2's result (armour) or step 1's (body).
5. **GUN rule:** when a held weapon's category is 8 (GUN), these lists are hidden:
   - list 20 on the AA model;
   - list 14 on the WB model;
   - list 10 on the body.
   The field is identified by its offset only *(inferred)*.
6. **Separately:**
   - Draw LOD 0 only (`lod & 1`).
   - OBJ_Shadow is shadow-only.
   - OBJ_Crack parts 13 and 14 are Pawn-only *(inferred)*.
   - No beard model when mBeard is 0 *(inferred)*.

**Edge cases:**
- A ModelParts past montage_max wraps (`%`), and an empty mindex slot falls back to montage 0. `hide[]` has no such guard.
- A part number listed twice keeps a "hidden by 255" decision.
- A part number can be in a pl_parts list and an armour's montage (100, 101, 110, 117, 140, 150-153). Then both must allow it.
- One body part number can belong to two lists: 5 and 11 are both in list 8.
- In the glTF output, delete the nodes that are not drawn. Leaving them out of the scene is not enough for Blender.

## Least sure of
- The code rules come from IDA's decompiled text, not from DWARF or a recorded body; only `getHideInfo` and `applyMontage` are recorded bodies. The data is consistent with them: the kind bytes are 0/1/255, ab's group 0x2 marks the montage-1 variant, and the hide words fit their modelType masks.
- That `mEquipPartsDisp` stays all ones except for the montages' writes. The only `setEquipPartsDispFlag` call I found passes 1, and I searched only the decompiled text.
- The order of montage and region passes. Step 4 copies `equipDisp`, so the result is the same either way for these files.
- What `v40` is (assumed: a held weapon of category GUN), and whether NPCs run `applyPrimeFieldParts` at all. That is the player path; Leo is an NPC (`np` montage type 9 exists).
- That mBeard 0 means no beard, and that the cracks are Pawn-only.
- The tint: 0-based palette indices and a plain multiply are assumptions; the armour ColorNo is not applied.
- The normal fix rebuilds the bytes from normalised floats. 14% of corners are still more than 60 degrees off Blender's smooth normals, some of them double-sided cards and hard edges. The exporter should decode the bytes biased (`(b - 127) / 127`), probably for tangents too, which is a separate explorer bug (037 backlog).
