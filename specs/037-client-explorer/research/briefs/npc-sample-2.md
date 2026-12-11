Slots: none.

# Brief: plan-NPC-SAMPLE-2: Leo (n0005) drawn by the game's part rules: hide bits, part variants, body regions (037 B62)

Role: researcher, plan-NPC-SAMPLE-2. Time box: 60 minutes. At 55 minutes, write what you have and end.

IDA: none.

Usage: the user, 2026-12-02, looking at the cleaned NPC n0005 sample in Blender: "There is still something wrong with the body and hair and neck." Earlier: "Leo is still not recognizable."

## Where things stand

- The sample: `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/npc-n0005/` (README there). Its matrices are fixed (037 B63). `n0005_00_combined_clean.gltf` leaves out the shadow proxy, the Pawn crack parts and the beard, and marks the alpha cards BLEND. Every other part of every model is still drawn: the bare body under the armour, every armour part variant (`ab210000` parts 130-140, `aa200000` 150-153, `al230000` 160-162, `ac260000` 170-171, `wb240000` 100-101, `wl250000` 110 and 117), and all hair parts (`hr101003` 50, 51, 52). The parts number is each mesh's `extras.parts_no`.
- How it was made: NPC-SAMPLE-1's report `specs/037-client-explorer/research/npc-n0005-export.md`. The scripts are in `specs/037-client-explorer/research/scripts/npc-sample-1/`:
  - `clean_combined.py`;
  - `blender_parts.py`, which renders head or full views of part and material subsets, stitched; set `DDON_ENGINE=BLENDER_EEVEE` for transparency;
  - `blender_probe.py`.
- Blender 5.3 runs headless: `C:/Tools/blender-5.3/blender.exe -b --factory-startup --python <script> -- <args>`.
- The explorer is `C:/ddon-dwarf-reconstructor-rust/target/explorer/main-release/release/ddon-client-explorer.exe`; its `--help` lists the extract and JSON commands. The extracted archives are in `target/scratch/npc-n0005/arc/`, the client in `D:/DDON_02030004/nativePC` (read-only), and the extractor JSON in `D:/ddon-data-s2/client/02030004/` (read-only).

## The rules (the client docs, `D:/ddon-data-s2/docs/explanation/resources/equipment-parts.md`, and the class pages it links)

- Each armour archive's rDDOModelMontage holds one hide word: 20 one-bit fields, from the moustache (bit 0) through the hair, face, neck, body, arms, hands and shoulders to the waist, legs and feet (bit 19). `uArmor::createArmorModel` asks `getHideInfo` for it, masked by the file's own value.
- `rPlPartsInfo` (`pl_parts.psi`) lists, for each of 21 body parts, the model part numbers it is made of. `rEquipPartsInfo` (`equip_parts.epi`) does the same for the equipment slots. `rPlPartsInfo::setParts` and `rEquipPartsInfo::setEquipPartsDispFlag` set the model's part bits (`uModel::mPartsDisp`, one bit per part number).
- The item's `mModelParts` (ab210000: 2, aa200000: 2, al230000: 1, per the report) picks the armour's part variant. Find how it maps to part numbers: the docs' pages, the reconstruction's bodies in `C:/ddon-dwarf-reconstructor-rust/output_2026-12-01_024_merge900/` (search with `rg PAT output_2026-12-01_024_merge900`), and the montage's data.
- Hair and beard have their own slots, and the hair parts are 50, 51 and 52. Say which the game draws with this armour and why.

## Do

1. From the files (not from names or looks), decide for each model of look 00 which part numbers the game draws:
   - the montages' hide words;
   - `pl_parts.psi` and `equip_parts.epi`, extracted and read through the explorer;
   - the items' `mModelParts`.

   Make one table: model, part number, drawn or not, the rule and the file value behind it. Mark anything inferred as inferred.
2. Write `n0005_00_combined_game.gltf` beside the clean file, from it, with only the drawn parts in the scene, through a script under `specs/037-client-explorer/research/scripts/npc-sample-2/`.
3. Render it with EEVEE in four views: front, back, side, and a head-and-neck close-up. Check the neck seam, the hair and the torso in particular, and say what still looks wrong and its cause.
4. Optional, if time remains: the hair, skin and armour colour tints. Read the palette values (`mColorHair` 2, `mColorSkin` 1, armour `ColorNo` 20) from the `.edt_color_def` files and the material controller, and apply them as `baseColorFactor` in a second file `..._game_tinted.gltf`. Mark it inferred: the game tints in the shader.
5. Write the rules as a short spec section that NPC-EXPORT-1's resolver can implement: inputs, the bit order, the files, and the edge cases.

## Never

- Never change git state or any code in either repository.
- Never write under `D:/DDON_02030004` or `D:/ddon-data-s2/client/`.
- No model call.
- Your outputs (the glTF files and PNGs) go under `target/explorer-samples/npc-n0005/` and are written by your scripts. The Write tool works only under `specs/*/research/`.

## Done

Your handback's first line is `Report: specs/037-client-explorer/research/npc-sample-2/report.md`. It holds:
- the parts table;
- the four renders' paths, with what is right and what is wrong in each;
- the rules section;
- what you are least sure of.
