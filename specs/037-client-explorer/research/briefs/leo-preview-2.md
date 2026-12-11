Slots: none.

# Brief: plan-LEO-PREVIEW-2: Leo re-exported at explorer main 062746f, after the alpha rule and the PC normals (037 B120)

Role: researcher, plan-LEO-PREVIEW-2, read-only on both repositories. Backlog B120. Time box: 45 minutes. At 40 minutes, write what you have and end.

IDA: none.

## Why

The user, 2026-12-02, on the NPC n0005 (Leo) sample: the chains and belt had black rectangular backgrounds, the armour is colourless, and Leo must look right. LEO-PREVIEW-1 (report `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/leo-preview-1/report.md`, renders `target/explorer-samples/npc-n0005/rust-export/render/`) found the chains (the accessory ac260000's) and the belt cut out at explorer main 79c2df6, and one defect: materials with an alpha test at ref 0 and a blending state drew opaque, a dark band over Leo's eyes (B114).

Explorer main 062746f (MODEL-EFFECT-PATH-1, pushed) now:
- exports a material whose blend state blends as BLEND, and otherwise MASK at `(ref + 1)/255` for GREATER (B114: 10,732 materials changed, all to BLEND);
- reads the PC client's SCMP3N normals as three bytes (B112: off-triangle corners 46% to 12.3%);
- resolves the client folder from `nativePC` or `rom` and finds the effect file from either (B83).

## Do

1. Build the explorer's release CLI at main 062746f: `cargo build --release --locked -p ddon-cli` in `D:/ddon-client-explorer`, with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/main-release`. Export the same pieces LEO-PREVIEW-1 exported, with the same commands (its report lists them): the armour ab210000, the accessory ac260000, the body, and the head/face if it exported one.
2. Import each into Blender 5.3 headless (`C:/Tools/blender-5.3`, `-b`). Copy LEO-PREVIEW-1's driver from `research/scripts/leo-preview-1/` into `research/scripts/leo-preview-2/`, and render at LEO-PREVIEW-1's cameras: front, back, the chest close-up, and a face close-up for the eye band.
3. Compare with LEO-PREVIEW-1's renders and with the hand-made sample's. Give each check a verdict:
   - the eye band gone;
   - eyebrows, eye shadow and hair cards blended, not opaque;
   - the chains and belt still cut out (no regression from BLEND);
   - no new sorting artefacts, where BLEND surfaces draw in the wrong order;
   - the normals shading smoothly.

   Then list what still differs from the sample: the armour colour is expected colourless until MATERIAL-STATES-1 (B69, running) and MATERIAL-TRANSLATE-1 (B71) land. Name each remaining defect with the material, the piece, and the backlog item that owns it, or "unowned".
4. Write the renders as `target/explorer-samples/npc-n0005/rust-export-2/render/`, a new folder. Add one side-by-side sheet per view: the sample, LEO-PREVIEW-1 and this run. Never overwrite LEO-PREVIEW-1's or the sample's files: they are the baseline (`target/explorer-samples/KEEP.md`).

## Never

- Never change git state or code in either repository. Make no model call.
- Write only under:
  - `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/leo-preview-2/`;
  - `research/scripts/leo-preview-2/`;
  - `target/explorer-samples/npc-n0005/rust-export-2/`.
- Never write under `D:/DDON_02030004` or `D:/ddon-data-s2/client` (read-only).

## Done

Your hand-back's first line is `Report: specs/037-client-explorer/research/leo-preview-2/report.md`. The report holds:
- the commands;
- the renders' paths;
- each check's verdict;
- the defects left, each with its owner;
- the sheet a user should look at first.
