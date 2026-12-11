Slots: none.

# Brief: plan-MOTION-CODEC-RESEARCH-1: an NPC's motions as glTF animations a user cycles in Blender (037 B46)

Role: researcher, plan-MOTION-CODEC-RESEARCH-1. Time box: 90 minutes. At 85 minutes, write what you have and end.

IDA: none.

Usage: the user, 2026-12-02, on the Leo (n0005) sample: "What about his animations and poses? Are we able to cycle them?" and "I don't want to export anything that doesn't belong to the NPC model."

So an NPC export carries the NPC's own motions, each as a named glTF animation on its rig, so Blender's Action editor cycles them. It carries no scene, lighting or shadows.

Today the explorer reads the motion files' structure but not their keyframes (B46 waits on the keyframe codecs).

## The question

Which codecs do the `.lmt` motion lists (rMotionList) use, and how is each decoded? How is each encoded back, so an unchanged file writes byte-identical? Which motions belong to an NPC? And how does a decoded motion become a glTF animation that plays correctly on the exported rig?

## Do

1. **Which motions belong to Leo, from the files.** Trace the NPC's motion lists:
   - the human base set and any NPC-specific lists;
   - how the game picks them: an NPC's motion or scheduler data, rScheduler, the montage, or its archive.

   Never from memory. Give one tree with counts, in the resolver's terms: a resource id is `type_id<<32 | jamcrc(path)`, and each node has a status (NPC-EXPORT-PREP-1's report).
2. **The codecs.**
   - From the game's code, the order of evidence:
     - the reconstruction's bundle `C:/ddon-dwarf-reconstructor-rust/output_2026-12-01_024_merge900/` (search with `rg PAT output_2026-12-01_024_merge900`; bodies marked proven are facts);
     - DWARF's types for the track and key records;
     - IDA's static `DDOORBIS.elf.c` beside the ELF, as corroboration only.
   - Then prior art for MT Framework `.lmt` (community format notes and tools for Dragon's Dogma and other MT titles), each cited, as leads.
   - For each codec in the client's files: its count by tracks and its key layout (bit widths, quantisation, ranges, the quaternion form). Decode one idle or walk motion of Leo's set with a script under `specs/037-client-explorer/research/scripts/motion-codec-research-1/`.
3. **On the rig.**
   - Add the decoded motion as a glTF animation to a copy of `target/explorer-samples/npc-n0005/n0005_00_combined_game_tinted.gltf`.
   - Joints map by MT joint number. Rest, bind and track spaces must agree: say how.
   - Import it into Blender headless (`C:/Tools/blender-5.3/blender.exe -b --factory-startup --python <script> -- <args>`; probes in `specs/037-client-explorer/research/scripts/npc-sample-1/`; `DDON_ENGINE=BLENDER_EEVEE`).
   - Render a contact sheet of 6 frames.
   - Check that the pose stays plausible: no limb stretching, the feet on the ground plane where the motion stands.
4. **The way back:** an edited animation re-encoded per track in its codec, and what an unchanged file needs to write byte-identical. Is the motion list's round trip in `verify` today?
5. **The cut.** CLI packages in dependency order, each with its first measurable step and its acceptance, including the Blender headless check:
   - the codec decode and encode;
   - `motion export` and `motion import`;
   - the NPC's motion set in `npc export` (B62), all motions as named animations.

   Say what the enemy export (B67) shares.

## Where things stand

- **037 `tasks.md`:**
  - MOTION-1 (done: rDDOModelMontage and rScheduler in binrw);
  - MOD-BYTES-1 (B38: rMotionList's motions after their tables are kept as bytes);
  - B46 MOTION-GLTF-1;
  - B62 NPC-EXPORT-1, with the reports `research/npc-export-prep-1/report.md` and `research/npc-sample-2/report.md`;
  - MODEL-SHADER-RESEARCH-1's report `research/model-shader-research-1/report.md`.
- **The client docs:** `D:/ddon-data-s2/docs/explanation/resources/character-animation.md` and its class pages.
- **The explorer:** `D:/ddon-client-explorer` (main) and its binary `C:/ddon-dwarf-reconstructor-rust/target/explorer/main-release/release/ddon-client-explorer.exe`.
- **The client:** `D:/DDON_02030004/nativePC` (read-only).

## Never

- Never change git state or any code in either repository.
- Never write under `D:/DDON_02030004` or `D:/ddon-data-s2/client/`.
- No model call.
- Outputs go under `target/explorer-samples/npc-n0005/motion/` and are written by your scripts. The Write tool works only under `specs/*/research/`.

## Done

Your handback's first line is `Report: specs/037-client-explorer/research/motion-codec-research-1/report.md`. The report holds:
- the motion tree;
- the codec table with its evidence;
- the decoded motion's contact sheet, with what is right and wrong;
- the way back;
- the cut;
- what you are least sure of.
