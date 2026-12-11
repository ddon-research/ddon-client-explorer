Slots: none.

# Brief: plan-SCENE-EXPORT-RESEARCH-1: stages and maps to glTF and back, what it takes (037 B64)

Role: researcher, plan-SCENE-EXPORT-RESEARCH-1. Time box: 75 minutes. At 70 minutes, write what you have and end.

IDA: none.

Usage: the user, 2026-12-02: "What about scene / map exports and reconstructions? Check that next." Their standing rules for the explorer's exports, from the NPC n0005 sample the same night:
- No ad-hoc scripts to discover dependency trees. The explorer resolves an export's whole tree itself (037 B62) and warns about an unclean or incomplete export.
- Every sample is checked in Blender before the user sees it. The NPC export showed only joints in the user's Blender: wrong inverse bind matrices (037 B63), opaque alpha cards, shadow proxies drawn, every part variant drawn.

## The question

What would it take to export a whole stage or map from the season 2 PC client into a scene a modder opens in Blender, and to bring an edited scene back as files the client loads?
- **Export:** terrain and the scenery models placed by their layouts, the collision as its own layer, the zones and navigation as data, the lights and sky where the files hold them.
- **Back:** a moved, added or removed object, and an edited model, packed back with `pack`/`replace` and byte-identical when nothing changed.

## Where things stand (read, don't redo)

- **037 `tasks.md`:**
  - done: plan-STAGE-1 (rLayout 13,648, rStageAdjoinList 297, rZone 3,141 read and round-tripped); MODEL-1a and 1b (rModel, rCollision, rMaterial, rObjCollision); MODEL-VERTEX-1; MODEL-GLTF-1 and MODEL-GLTF-IMPORT-1 (`model export`/`model import`, all 14,048 `.mod` round-trip); MOD-PACK-1 (`pack`, `replace`, `extract`).
  - open: COLLISION-GLTF-1 (B47); GUI-0 and the viewers (B39, its 2D maps); TEXTURE-RESOLVE-1 with TOC-1, the client archive index (B59); MOD-BYTES-1 (B38); B62 NPC-EXPORT-1; B63 MODEL-IBM-1.

  Print one section with `C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe section C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/tasks.md '<heading>'` rather than reading the file whole.
- **The client docs:** `D:/ddon-data-s2/docs/explanation/resources/stage-structure.md`, `stage-layouts.md`, `stage-zones-and-navigation.md`, `models-and-materials.md`, and the class pages they link (`reference/resource-classes/`).
- **The explorer:** `D:/ddon-client-explorer` (main; its `AGENTS.md`), and its release binary `C:/ddon-dwarf-reconstructor-rust/target/explorer/main-release/release/ddon-client-explorer.exe` (`--help`).
- **Prior art:** ddon-extractor (`D:/ddon-extractor`, Java), for what it did with stages and maps.
- **The client:** `D:/DDON_02030004/nativePC` (read-only); its `rom/` holds the stage archives.
- **Blender 5.3 runs headless:** `C:/Tools/blender-5.3/blender.exe -b --factory-startup --python <script> -- <args>`. The probes in `specs/037-client-explorer/research/scripts/npc-sample-1/`:
  - `blender_probe.py` prints mesh bounds against bones and renders;
  - `blender_parts.py` renders subsets; set `DDON_ENGINE=BLENDER_EEVEE` with transparency.
- **The NPC lessons:** `specs/037-client-explorer/research/npc-n0005-export.md` and the sample README `target/explorer-samples/npc-n0005/README.md`.

## Do

1. **The data model of a stage, from the files.** The stage is the White Dragon Temple, the hub city (the user, 2026-12-02: "For example the white dragon temple city should be a suitable example"). Find its stage number from the client's stage list and its names, never from memory. If the whole city is too large to export within the time box, take its central area first and say what the rest adds. Trace from the stage number to every file it needs:
   - the stage and zone records;
   - its layouts and what each places (class, model or prefab, transform, conditions);
   - the terrain and scenery models;
   - the collision (`.sbc` and the obj collisions);
   - the navigation;
   - the lights, sky and fog, if any.

   Put it in one tree with counts, and for each edge the field that makes it. Mark where the explorer reads the file today and where it does not.
2. **A trial export, with today's commands.** Export the stage's models with `model export`. Place them by their layout transforms through one script under `specs/037-client-explorer/research/scripts/scene-export-research-1/`, writing one scene glTF to `target/explorer-samples/scene-<stage>/`. Add the collision as a separate mesh layer if a reader allows it.
   - Import the scene in Blender headless and render a top-down and a perspective view.
   - Check scale and orientation against the collision, and the placement of a few objects against their layout transforms.
   - Record every model or texture the export could not resolve, with why.

   Keep it working: a correct central area beats a broken whole city.
3. **The way back.** What an edit needs to reach the client: a moved object's layout write, an added object, an edited terrain model through `model import`, collision after a mesh edit (MOD-BYTES-1's BVH). Which are byte-identical round trips today?
4. **The cut.** Cut packages by mechanism, in dependency order, each with its first measurable step and an acceptance that includes a Blender headless import of the sample and the completeness report. Candidates:
   - the stage resolver as an extension of B62's dependency resolver;
   - `stage export` and `stage import`;
   - collision to glTF (B47);
   - terrain specifics;
   - the 2D map for the GUI (B39).

   Say what is shared with NPC-EXPORT-1's resolver and with TEXTURE-RESOLVE-1's index. Draft each ready package as `specs/037-client-explorer/research/scene-export-research-1/brief-draft-<name>.md`, in the shape of `specs/037-client-explorer/research/briefs/texture-resolve-1.md`.

## Never

- Never change git state or any code in either repository.
- Never write under `D:/DDON_02030004` or `D:/ddon-data-s2/client/`.
- No model call.
- Outputs go under `target/explorer-samples/scene-<stage>/` and are written by your scripts. Extracted archives go under `target/scratch/scene-export-research-1/`. The Write tool works only under `specs/*/research/`.

## Done

Your handback's first line is `Report: specs/037-client-explorer/research/scene-export-research-1/report.md`. The report holds:
- the stage tree with its counts;
- the trial export's renders, with what is right and what is wrong in each;
- the way back, round trip by round trip;
- the cut, with the drafts;
- what you are least sure of.
