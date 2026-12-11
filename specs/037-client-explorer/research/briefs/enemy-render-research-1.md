Slots: none.

# Brief: plan-ENEMY-RENDER-RESEARCH-1: an infected goblin and a dragon boss exported and rendered (037 B67)

Role: researcher, plan-ENEMY-RENDER-RESEARCH-1. Time box: 75 minutes. At 70 minutes, write what you have and end.

IDA: none.

Usage: the user, 2026-12-02: research "rendering an enemy like an infected goblin and a boss like a dragon". The standing rules for 037:
- The CLI comes before the GUI.
- Exports resolve their own dependency trees and warn when incomplete (B62).
- Every sample is checked in Blender headless before the user sees it.

The NPC export (Leo, n0005) had four faults the user saw at once:
- wrong inverse bind matrices (B63; fix them in your sample with `specs/037-client-explorer/research/scripts/npc-sample-1/ibm_fix.py` until B63 lands);
- opaque alpha cards;
- shadow proxies drawn;
- every part variant drawn.

Check each of these on the enemies.

## The question

What does it take to export a regular enemy in its infected state, and a dragon boss, as models a user opens in Blender and that look like the game? That covers their skeletons, parts, materials and the infection's look, and a pose from their motions if one can be had.

## Do

1. **Find the two, from the files, never from memory.**
   - The goblin: its enemy id and model archive, through the enemy tables (`D:/ddon-data-s2/docs/explanation/resources/enemy-tables.md`, `D:/ddon-data-s2/docs/explanation/features/enemies.md` and their class pages). In the docs, "infected" may be the erosion or corruption state: `D:/ddon-data-s2/docs/explanation/resources/erosion.md`, and the material controller's status modes in `equipment-parts.md`. Say what the game changes for an infected enemy: model, parts, material mode, effects.
   - The dragon: pick one season 2 dragon boss, say which, and why it is a good test (size, parts, rig).
   - For each, trace one tree with counts: model, materials, textures, montage or parts, collision, effects, motions.
2. **Export with today's commands.**
   - Run `model export` for each model, with the inverse bind matrices fixed as above.
   - Import into Blender headless (`C:/Tools/blender-5.3/blender.exe -b --factory-startup --python <script> -- <args>`; probes `blender_probe.py` and `blender_parts.py` in `specs/037-client-explorer/research/scripts/npc-sample-1/`; `DDON_ENGINE=BLENDER_EEVEE` for transparency).
   - Render front and side views. Say what is right and wrong: the bounds against the bones, the parts, alpha, proxies, the scale.
   - Apply the infection's look if the files allow it (a material mode, a texture swap, an effect), marked inferred where it is.
3. **A pose.** The motion export (B46, MOTION-GLTF-1) is not built. Say what it would take to pose the dragon in one frame of an idle motion from its `.lmt`, through the explorer's motion reader (`motion` and `export` JSON), and do it if it fits the time box.
4. **The cut.** CLI packages in dependency order, each with its first measurable step and its acceptance:
   - `enemy export <id> [--state infected]`, joining B62's resolver;
   - the infection material mode, shared with the shader research B65;
   - the motion export B46;
   - the enemy-specific parts.

## Where things stand

- **The explorer:** `D:/ddon-client-explorer` (main) and its binary `C:/ddon-dwarf-reconstructor-rust/target/explorer/main-release/release/ddon-client-explorer.exe`.
- **037 `tasks.md`:**
  - B46 MOTION-GLTF-1;
  - B62 NPC-EXPORT-1, with NPC-EXPORT-PREP-1's report `research/npc-export-prep-1/report.md` (the resolver's design: a resource id is `type_id<<32 | jamcrc(path)`);
  - B63 MODEL-IBM-1.
- **The client:** `D:/DDON_02030004/nativePC` (read-only); enemies are under `rom/EM` and `rom/em*`.

## Never

- Never change git state or any code in either repository.
- Never write under `D:/DDON_02030004` or `D:/ddon-data-s2/client/`.
- No model call.
- Outputs go under `target/explorer-samples/enemy-render/` and are written by your scripts. The Write tool works only under `specs/*/research/`.

## Done

Your handback's first line is `Report: specs/037-client-explorer/research/enemy-render-research-1/report.md`. The report holds:
- the two trees;
- the renders, with what is right and wrong;
- the infection's mechanism;
- the pose's verdict;
- the cut;
- what you are least sure of.
