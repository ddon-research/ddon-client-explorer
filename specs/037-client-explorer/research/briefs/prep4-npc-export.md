Slots: none.

# Brief: plan-PREP4-NPC-EXPORT: ready implementer briefs for `npc export` and the game's materials (037 B62, B69, B70, B71, B59)

Role: planner, plan-PREP4-NPC-EXPORT, read-only. Time box: 60 minutes. At 55 minutes, write what you have and end.

IDA: none.

## Why

The user, 2026-12-02, on the hand-made NPC n0005 (Leo) sample: exports resolve their own dependency trees with no ad-hoc scripts and warn when incomplete; the chains and belt show black rectangles (the alpha test), the armour is colourless (the colour mask and sets); an NPC export holds only the NPC's own data (no scene lighting, shadows or layout); the explorer grows in Rust, Python and Blender are research only, and acceptance is a Rust conformance check. The research is done; the Rust packages need ready briefs against the explorer as it is now.

## Inputs

- NPC-EXPORT-PREP-1: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/npc-export-prep-1/report.md` and its drafts beside it (`brief-draft-resolve-1.md`, `-parts-display-1.md`, `-npc-export-1.md`, `-itemlist-1.md`, `-edit-data-1.md`; `-model-ibm-1.md` is running as MODEL-IBM-1).
- NPC-SAMPLE-2: `research/npc-sample-2/report.md` (the display rules from the files).
- EQUIP-DISPLAY-EVIDENCE-1: `research/equip-display-evidence-1/report.md`, its "Corrected rules for the resolver" 1-10: the ELF's rules, which replace NPC-SAMPLE-2's where they differ.
- SHADER-APPLY-RESEARCH-1: `research/shader-apply-research-1/report.md` §6 (B69 MATERIAL-STATES-1, B70 MONTAGE-COLOR-1, B71 MATERIAL-TRANSLATE-1).
- The backlog items: `rg -n '^- \[ \] B(45|59|62|63|69|70|71) ' C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/tasks.md`; the rulings D1-D4 are in B62.
- The explorer `D:/ddon-client-explorer` main f121e24 (CRATES-1: `ddon-schema` is `ddon-client`, `ddon-container` is `ddon_client::container`, `ddon-explorer` split into `ddon_client::dti` and `ddon-client-fs`; every draft written before names old paths), its `AGENTS.md`, `tests/conformance/*.rs`.
- MODEL-IBM-1 is running in `D:/ddon-client-explorer-wt/core-1` on branch `model-ibm-1` (brief `research/briefs/model-ibm-1.md`): it owns the model export's IBMs, shadow-only meshes, the S8N normals, metallic 0 and emission. Read its branch's diff (`git -C D:/ddon-client-explorer diff main...model-ibm-1 --stat`) to see the files it holds.
- The hand-made sample `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/npc-n0005/` (README) is the before-picture the Rust export must beat.

## Do

1. **The order.** Lay out the packages with their dependencies and file globs: RESOLVE-1 (the archive index and the resolver's statuses, B59 TEXTURE-RESOLVE-1 inside or beside it), ITEMLIST-1 and EDIT-DATA-1 (the readers NPC export needs), PARTS-DISPLAY-1 (the corrected rules), MATERIAL-STATES-1 (B69), MONTAGE-COLOR-1 (B70), MATERIAL-TRANSLATE-1 (B71: alpha MASK, the colour mask and sets as `KHR_materials_variants`), NPC-EXPORT-1 (B62 P6). Mark which can run beside MODEL-IBM-1 now (files disjoint from its diff) and which wait for its merge.
2. **Refresh each draft into a ready implementer brief draft**: CRATES-1's paths; the ELF's corrected rules quoted where the package uses them (the hair/beard/make-up flag, the scars, GUN, underwear, ColorNo 0-based and type 9, the alpha cutoff `alphatest_ref/255`); its acceptance a Rust check on named files (n0005's pieces first) with counts; Blender only a preview. Each draft says which unproven item of the equip report it checks as data (material order against the `.mrl`, the beard palette's 0, scars past list 10, `hide[]` bounds) and reports as a warning.
3. **The first two to start**: name the two packages that can start soonest beside MODEL-IBM-1, with their worktree and branch from main.

## Never

- Never change git state in either repository, nor any code. Write only under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep4-npc-export/` and `research/scripts/prep4-npc-export/`.
- No model call.

## Done

Your handback's first line is `Report: specs/037-client-explorer/research/prep4-npc-export/report.md`. The report holds the order with dependencies and globs, which runs beside MODEL-IBM-1, the first two to start, and the brief drafts beside it (`brief-draft-<package>.md`).
