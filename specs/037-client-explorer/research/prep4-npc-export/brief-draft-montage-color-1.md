Slots: none.

# Brief: plan-MONTAGE-COLOR-1: a montage's colour sets read by name, and the set an item's ColorNo picks (037 B70)

Role: implementer, plan-MONTAGE-COLOR-1. Time box: 2 hours. At 1.75 hours, commit and end with a handoff.

IDA: none. The evidence step is done (B70; EQUIP-DISPLAY-EVIDENCE-1 §4, `specs/037-client-explorer/research/equip-display-evidence-1/report.md`).

Usage: the user, 2026-12-02, on the n0005 sample: the armour is colourless. Its colour is the montage's COLOR_INFO set the item's ColorNo picks, copied into three constant buffers; without it the `.mrl` default (Color1 white on ab210000's material 0) leaves the armour uncoloured (`research/shader-apply-research-1/report.md` §3). MATERIAL-TRANSLATE-1 (B71) bakes these values into the export; this package only reads them.

## Where you work

After PARTS-DISPLAY-1, by reuse, in its worktree `D:/ddon-client-explorer-wt/montage-1`, on a new branch from main once PARTS-DISPLAY-1 has merged: `git switch -c montage-color-1 main` from that worktree's root (or stacked on `parts-display-1` if it has not merged yet; say which in the handoff). `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/montage-1`. Scratch under `C:/ddon-dwarf-reconstructor-rust/target/scratch/montage-color-1/`. Files are disjoint from MODEL-IBM-1's.

The explorer's `AGENTS.md` is binding (domain on bytes, layouts cited by header or function, comments as the code is now, tests in `tests/` as rstest tables, no Python). Gate: `cargo xtask check`, then conformance: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo test --release --locked --workspace -- --nocapture 2>&1 | rg '^conformance:'`. Never push; never write into the client folders.

## The rules you implement (quoted from EQUIP-DISPLAY-EVIDENCE-1 §4 and rule 3)

- `rDDOModelMontage::applyColor` (0x65e660): nothing when the header, model or `color_num` is missing; the set is `color[material_num * (ColorNo % color_num)]` (unsigned), **ColorNo 0-based**, wrapping past `color_num`.
- `uArmor::setColor` (0x87dce0): **ColorNo < 0 applies nothing**; a **modelType-9** montage ignores the item's ColorNo (`compel = 0`) and applies its own: `applyParts` calls `applyColor((u32)(s32)mon.modelColor, compel = 1)`, so a `modelColor` of −1 wraps to `0xFFFFFFFF % color_num`.
- `rDDOModelMontage::applyCoreColor` (0x65e6c0): for k < `material_num`, `idx = color[s*material_num + k].index` is the model's material slot (`uBaseModel::getMaterial`), skipped when `idx >=` the model's material count; specular → `$Globals.fSpecularColor`, reflective → `CBMaterial.fReflectiveColor`, colormask1..3 → `CBColorMask.fColorMaskColor1..3`.
- NPCs take ModelParts and ColorNo from the item's `rProtectorParam` (`uDDOActorModelPl::initEquip` 0x8d35c0, one-off NPC). The player's dye rule (`mColorNo + 7` when `mColorNo >= 3`) is the player's only and is not applied here.

## Do

1. **Measure first** (conformance print over the 2,038 `.dmt`): `color_num` and `material_num` histograms, the files whose `index` words are not `0..material_num` in order, the modelType-9 montages and how many carry `modelColor` −1.
2. **The reader** in a new `crates/ddon-client/src/montage/color.rs` (`montage.rs` gains its `mod` line only): `ColorInfo { index, color_mask: [[f32; 4]; 3], specular, reflective }` from `rDDOModelMontage.h`'s COLOR_INFO (0x60 bytes on the PC; take each member's offset from the header, cited), `colors() -> Vec<Vec<ColorInfo>>` by set, and `color_set(color_no: i32, material_count: usize) -> ColorChoice`, with `ColorChoice` one of `None` (ColorNo < 0 or no sets), `Set { set, values }` and `Own { set, values }` for modelType 9. Each value names its constant-buffer member (`$Globals.fSpecularColor` …) as data. No change to the write.
3. **Data checks reported as warnings** (each a `conformance:` line with its count): **the material order against the `.mrl`**: for every `.dmt` with a `.mod` and `.mrl` of the same path, whether the `.mod`'s material names, in order, are the `.mrl`'s materials in order (COLOR_INFO.index is the model's slot; the `.mrl` match holds only if they agree); **type-9 `modelColor` −1** (the wrap); an `index` at or past the model's material count.
4. **Tests:** rstest table, one row per class: ColorNo −1; 0; the last set; one past `color_num` (wraps); a modelType-9 montage with ColorNo given (ignored) and with `modelColor` −1; an `index` past the material count (skipped); no colour sets.

## Files

New `crates/ddon-client/src/montage/color.rs`, `crates/ddon-client/src/montage.rs` (the `mod` line), new `crates/ddon-client/tests/montage_color.rs`, `crates/ddon-cli/tests/conformance/parts.rs` (PARTS-DISPLAY-1's family module: add the colour checks there) or a new `conformance/montage_color.rs` with its `families!` line.

## Done

- Step 1's counts.
- **n0005's pieces resolve their sets** in a conformance test on named files: `armor/ab210000_00/obj/ab/ab210000/model/ab210000_00.dmt` with ColorNo 20 gives material 0's colormask1 (0.458, 0.550, 0.450), colormask2 0, colormask3 (0.283, 0.257, 0.117), specular (0.94, 0.57, 0.46) (measured: `research/shader-apply-research-1/report.md` §3) and `color_num` 21, `material_num` 4; each other piece of look 00 (aa200000, al230000, wb240000, wl250000, ac260000) resolves a set or `None`, with its ColorNo as a fixed input from the sample until ITEMLIST-1 gives `rProtectorParam::mColorNo`.
- Step 3's warnings with their counts.
- 2,038 `.dmt` still byte for byte.
- `cargo xtask check` green, and the handoff.

Hand back the tip; the coordinator reviews and merges.
