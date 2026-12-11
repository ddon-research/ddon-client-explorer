
# plan-RETHINK-037, the mod route: where it ends and the fastest way there (037 B2086)

Researcher, 2026-12-03, 21:10Z to 21:40Z by `date -u`. Every measurement ran on the release CLI of explorer main 130723b (`C:/ddon-dwarf-reconstructor-rust/target/explorer/main-release/release/`), with Blender 5.3 headless and the client at `D:/DDON_02030004/nativePC/rom`. Nothing was built. EDIT-COLOR-APPLY-2 and MOTION-IMPORT-NODES-1 merged while I worked (explorer main 2d65f6d, 21:30Z); their effect is taken from their handoffs and marked "handoff".

## The table: four object kinds, six steps of the modder's loop

| Kind | 1 Export by the object's name, client alone | 2 Opens in Blender 5.3 | 3 Edit and write back from Blender | 4 Import | 5 `mod build` | 6 Proof that the result is the edit |
|---|---|---|---|---|---|---|
| **Character (Leo, n0005)** | **limit**: 12 of 12 parts export with `model export --client` (exit 0), but one call per part with paths found by hand; no command takes the NPC id, joins the parts on one skeleton, applies the hide words or attaches the weapons | **limit**: 2 of 2 parts tried import (exit 0); 35 not-applied look lines on 10 of 12 parts | **limit**: Blender's default export is refused twice by name; it needs three export options that the README does not name | **limit**: imports, a 1 cm move comes back as 0.9993 cm; the primitives the view does not draw are dropped with no line (10 of 29 on the body, 1 of 6 on the arm armour) | **works** in three commands (`replace`, `mod diff`, `mod build`): built archive identical to the replaced one, 9 of 9 entries read back, 8 of 8 unchanged entries byte for byte | **missing**: no command compares the import's re-export with the edit |
| **Stage (200)** | **missing**: `stage deps 200` resolves the tree (3,703 resolved, 1 run-time only, 90 not applied) and writes no scene; the sample is a research script's | **missing** | **missing** | **missing** | unavailable (not run) | **missing** |
| **Motion (np400000_co)** | **works**: 213 motions, 8,584 tracks, no joint unmatched | **works**: motion 6 imports (1 action) | **works with a limit**: 30 frames a second only; Blender's default 24 is refused by name (handoff) | at 130723b **broken**: an unedited Blender round trip gives 16 re-encoded, 10 relaid, 7 not-applied of 35 tracks, exit 1. At 2d65f6d **works with limits** (handoff): unedited is identical, three edits apply | **works**: a changed list through the same three commands, built archive identical to the replaced one | **missing** as a command (the package's scratch script did it) |
| **Enemy (goblin em010100)** | **limit**: the model by path exports and re-imports identical; no command takes the enemy id; the `.dme` montage is not an edge, so no part choice | unavailable (not opened here; renders are research scripts') | **limit**: as the character | **limit**: 6 of 57 motions of `em010100_co` are `D_MOTION` sharers, whose edits are refused by name | unavailable (same commands) | **missing** |

At 2d65f6d: 4 of 24 cells work, 9 work with a named limit, 8 are missing, 3 are unavailable.

## Summary

1. **The route's end is this table with no missing cell**: four acceptance tests (Leo, stage 200, one motion, one enemy), each running export, a Blender edit, import, `mod build` and a comparison. Today it is 13 of 24 cells, and the character and motion rows are close.
2. **The notes are a poor meter.** Leo's 35 not-applied lines are all about the look in Blender; none stops an edit. The loop's real gaps emit no note: no command by object name, Blender's default export refused, hidden primitives dropped silently, no proof command.
3. **About eight packages close the table, 27 to 36 agent-hours (estimate).** Two are shared by every kind and come first: the Blender loop for models (2 to 3 h) and `mod build` from glTF with a `mod check` proof (3 to 4 h). Then NPC-EXPORT-1 (B62 with B2058's edges, 5 to 6 h) ends the character row; motion ends with the shared two.
4. **No cell waits for an unread class.** Stage 200's 37 "no reader" lines (`.swm` 30, `.dwm` 4, `.grs` 3) are all plan-P4 classes and go away when it lands. Only material and montage edits through their documents wait, for plan-P6's depth.
5. **6 of 47 open backlog items close a cell; 32 close none** (shader fidelity 9, GUI 7, events 5, leftovers 8, collision way back 2, docs 1); 7 are the readers of the other goal, 2 are process.

**Recommendation:** one lane finishes the character and motion (10 to 15 h), beside the round-trip plan's four lanes. As a fifth lane it costs the round-trip goal nothing; taken from the four, about half a day. Stage follows plan-P4, enemy follows the NPC export. Interleaving all four kinds costs the round-trip goal 1 to 1.5 days; waiting for every class delays the route 2 to 3 days and closes no cell.

**For the coordinator:** B2076 (MOTION-RELAYOUT-2) is checked `[x]` since the commit that created it (41e9cfd061) and never ran; the enemy row needs it. `stage deps --json` prints text lines around its JSON. The explorer's own Blender test lacks `export_tangents`, so it does not cover Leo's layouts.

---

## 1. What "finished" means

**The loop, the same six steps for every kind:**
1. Export by the object's own name (NPC id, stage number, motion list, enemy id) with the client alone, ending in a completeness line.
2. The export opens in Blender 5.3 and is recognisable. Its bar: every not-applied line is gone or is a named permanent limit (a view-dependent map, a run-time render target).
3. An edit in Blender is written back with documented export options.
4. The import applies every change or refuses it by name. Nothing is dropped without a line.
5. `mod build` writes the archive.
6. A command proves the result: the re-export of the built entry equals the edited document within a printed tolerance, the archive's entries read back, the unchanged entries are byte for byte.

**Per kind, the edit a modder would recognise:**
- **Character:** `npc export 5` gives Leo on one skeleton as the game draws look 00. Move a mesh of his armour, repaint one texture, build the mod.
- **Stage:** `stage export 200` gives the placed scenery and objects with collision as layers. Move one placed object, edit one scenery mesh, build the mod.
- **Motion:** export one motion on its model, change a pose at a key, move a key, build the mod.
- **Enemy:** `enemy export 0x010100` gives the model with its montage's parts and its motions. Edit a mesh and one motion, build the mod.

**What stays unproven without the game:**
- that the client loads an archive laid out afresh;
- that a model whose buffers are laid out again draws and skins as edited (Blender splits vertices at seams and renormalises weights);
- that a relaid motion plays as sampled, limbs included;
- every look rule marked inferred.

**What would prove it:** the PC client 02030004 started with the built archive in place of the client's and a capture at the edited object. A weaker proof that runs here: the built entry loaded through the reconstructed `load` in the reconstructor's harness, which already loads the PC files (the rethink plan, section 1). That was not tried: unavailable.

## 2. Where each stands: the measurements

All scripts are in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/mod-route-1/scripts/`, their outputs in `out/`, the exports in `C:/ddon-dwarf-reconstructor-rust/target/scratch/mod-route-1/` (257 MiB).

**Leo, 12 parts** (`run_exports.sh`, `run_imports.sh`):
- 12 of 12 `model export --client` exit 0; the body, hair, beard and makeup with `--edit`.
- Completeness over the 12: 121 resolved, 6 missing (all the run-time cube map), 10 parts with one not-applied node, their material.
- 12 of 12 unedited `model import` give the client's bytes.
- `model import` has no `--client` option: without `DDON_CLIENT_DIR` 12 of 12 imports exit 1, "no effect file".

**Leo through Blender** (`run_blender_model.sh`, `blender_edit_model.py`; arm armour and body, each unedited and with one mesh moved 1 cm):
- With Blender's default export options: 4 of 4 imports refused, "primitive N: no _OCCLUSION attribute, which the input layout needs".
- With `export_attributes` and `export_all_influences` (the options of the explorer's `tests/model_blender.rs`): 4 of 4 refused, "no TANGENT attribute".
- With `export_tangents` added: 4 of 4 import, exit 0.
- The import's log says only "the buffers are laid out again" (and the bounds notes for the arm). The model lost its hidden primitives: body 29 to 19 primitives and 5,141 to 3,997 vertices, arm armour 6 to 5 (`model_counts.py`). The sidecar marks exactly those: 7 `lower_lod` and 3 `not_in_default_pass` on the body, 1 on the arm. Blender imports no mesh that no node names, and `import/buffers.rs` drops a primitive the document lacks.
- The drawn primitives survive: 5 of 5 and 19 of 19. Blender changed the vertex count of 1 of 5 and 7 of 19. Where the count is kept, the positions are equal (0.000000 cm). The moved mesh's bounds came back shifted 0.9994 and 0.9993 cm (`compare_positions.py`).

**The mod commands** (`run_mod_chain.sh`, `run_mod_chain_motion.sh`):
- The moved arm armour: `replace`, `mod diff` (1 document of 9 entries), `mod build` (1 archive), all exit 0. The built archive is identical to the replaced one; `verify` reads 9 of 9 entries; 8 of 8 unchanged entries equal the client's.
- A changed motion list in `npc/npc_co_full.arc` (18 entries): the same, built archive identical.
- A mod holds the model as a JSON document that is mostly base64, never the glTF: the glTF needs `model import` and `replace` first.

**Stage 200** (`stage deps 200`): 3,703 resolved, 1 missing (the sky cube, run-time), 90 not applied.

**One motion** (`run_exports.sh`, `run_blender_motion.sh`):
- `np400000_co`: 213 motions, 8,584 tracks, 0 `D_MOTION`, no joint unmatched; the unedited import keeps 8,584 of 8,584 tracks, identical bytes.
- Motion 6 through Blender unedited at 30 frames a second, on 130723b: 16 re-encoded, 10 relaid, 7 not-applied, exit 1. This equals the "before" column of MOTION-IMPORT-NODES-1's handoff, whose "after" is every track kept.

**The other kinds** (`run_other_kinds.sh`), one file each, export then unedited import:

| Kind | Result |
|---|---|
| Enemy model `em010100.mod` | export exit 0, import identical |
| Enemy motions `em010100_co` | 57 motions, 1,431 tracks, 6 `D_MOTION`, joint 136 unmatched; import identical |
| Texture (`BCX_NM2`) | to PNG and DDS, back from each: identical |
| GUI font (`.gfd`) | BMFont out and back: identical, 9 pages unchanged, 7,326 characters |
| Camera list (`.lcm`) | glTF out and back: identical |
| GUI (`.gui`) | the generic document out and back: identical; there is no `gui export` |
| Collision (`.sbc`) | export only; no import |
| Sound | export only (WAV, FLAC); no import |

### The notes by cause (`notes_by_cause.py`, `sidecar_notes.py`)

| Object | Count | Cause | Where it goes |
|---|---|---|---|
| Leo | 18 not-applied | `tAlbedoBlendMap` read at the view-space normal: depends on the view | permanent: glTF has no place for it |
| Leo | 10 not-applied | `fDetailNormalPower` from `mMuscle` (6) and `mWrinkle` (4): no bake reads it | open |
| Leo | 2 not-applied | the eyes' `fAlbedoColor` under `FAlbedoMapAdd` | open |
| Leo | 2 not-applied | the eyebrow texture with its offset; the `mPartsDisp` bits | applied or recorded by EDIT-COLOR-APPLY-2 (handoff) |
| Leo | 3 not-applied | makeup colour, skin blend colour, makeup and scar textures | baked by EDIT-COLOR-APPLY-2 (handoff) |
| Leo | 15 run-time, 6 missing | the cube map `scr\sky\DDCube0_CM`, a render target | permanent |
| Leo | 0 inferred | no sidecar of 130723b has an `inferred` entry | EDIT-COLOR-APPLY-2 adds 5 statements (handoff) |
| Leo | 0 refused unedited; 2 per file with Blender's defaults | `_OCCLUSION`, then `TANGENT` | section 3, package 1 |
| Leo | no line | 11 hidden primitives dropped at import over the two parts; the face shape values of the `.edt` are not applied and no line says so (read in the body's log; not searched exhaustively) | section 3, packages 1 and 3 |
| Stage 200 | 53 not-applied | NPC records placed, not followed | STAGE-EXPORT-1 places marks |
| Stage 200 | 30 not-applied | `mrSwingModel`, `.swm`, no reader | plan-P4 |
| Stage 200 | 4 not-applied | `mrSoftBody`, `.dwm`, no reader | plan-P4 |
| Stage 200 | 3 not-applied | `mpGrass`, `.grs`, no reader | plan-P4 |
| Stage 200 | 1 missing | `scr\sky\DDCube4_CM`, run-time | permanent |
| Motion | 0 | none on export or unedited import | |

## 3. The shortest path

Sizes are estimates in agent-hours; the explorer's history has commit-to-merge times only.

| # | Package | Closes | Size | Waits for a class |
|---|---|---|---|---|
| 1 | **The Blender loop for models.** A hidden primitive whose mesh the document lacks is kept from the sidecar, or the import is refused by name. Each attribute refusal names the Blender option. The README names the three options and the 30 frames a second. The explorer's Blender test runs on a layout with tangents and hidden primitives. | character 3 and 4, enemy 3, every stage model | 2 to 3 | no |
| 2 | **`mod build` from glTF, and `mod check`.** A mod folder may hold a glTF with its sidecar (model, motion, camera) or a PNG; `mod check` re-exports each built entry and prints its distance from the edited document, exit 1 past the tolerance. | step 6 for character, motion and enemy; step 5 becomes one command | 3 to 4 | no |
| 3 | **NPC-EXPORT-1** (B62 with B2058's NPC edges): `npc export`, one skeleton, the parts by the hide words, weapons attached, each part still importable by its sidecar; the face shape as a not-applied line. | character 1 and 2 | 5 to 6 | no |
| 4 | **Leo's last look lines**: the eye colour bake and the detail normal power (12 lines). | character 2, down to its permanent limits | 2 | no |
| 5 | **ENEMY-EXPORT-1** (B75) on package 3's assembler, with the `.dme` edge. | enemy 1 and 2 | 3 to 4 | no |
| 6 | **MOTION-RELAYOUT-2, the `D_MOTION` half** (B2076). | enemy 4 | 2 to 3 | no |
| 7 | **STAGE-EXPORT-1** (B81): the tree of `stage deps` placed as one scene, each distinct model once, collision as layers. | stage 1 and 2 | 6 to 8 | no; 37 of its 90 not-applied lines end with plan-P4 |
| 8 | **STAGE-IMPORT-1, narrowed**, with LAYOUT-CHECK-1 (B82): a moved placement written to its layout, an edited mesh through package 1; a new object refused by name. | stage 3 to 6 | 4 to 6 | no |

**Per kind:**
- **Motion:** package 2 only (its import is at 2d65f6d).
- **Character:** 1, 2, 3, 4: 12 to 15 hours. The face shape is the unknown: applying it needs its rule from the code, size not estimated.
- **Enemy:** 5 and 6 after the character's: 5 to 7 hours.
- **Stage:** 7 and 8: 10 to 14 hours, best after plan-P4.

**Built once, shared:**
- the resolver (`ddon_client::deps`, `ddon_client_fs::Resolver`): exists, serves `model export` and `stage deps`; packages 3 and 5 add edges only;
- the glTF writer (`crates/ddon-cli/src/gltf_builder.rs`): exists, serves model, motion, camera and collision;
- the material model (`model/materials.rs`): exists; NPC, enemy and stage reach it through the model export;
- an assembler of several model documents into one scene: missing; package 3 builds it, 5 and 7 reuse it;
- the mod loop and its proof: package 2.

**What does wait for the other goal:** editing a material's bindings or a montage's colour sets through their documents. Those documents are mostly bytes today (rMaterial 85.7%, rDDOModelMontage 99.3%, rDDOModelMontageEm 98.3%; the rethink report, section 1), and plan-P6 makes them fields. None of the 24 cells needs it.

## 4. What to drop

Work that closes no cell, by kind, with the open items of that kind (47 open items in `tasks.md` at d7892909cc; `backlog_open.py`):

- **Shader fidelity** (9): B55 the pass map; B2066 the shader pick's run-time capture; B56, B57, B60 the HLSL decompile; B76 infection materials; B73 status modes; B72 the Direct3D 9 renderer; B52 the shader field tables.
- **The GUI line** (7): B39 the GUI shell and viewers; B66 and B1998 `gui export`; B88 `gui deps`; B89 and B1997 the GUI renderer; B84 aggregate views. The `.gui` document already round-trips; none is one of the four kinds.
- **Events** (5): B1983 resolve; B1984 export; B2010 quest events; B2032 stage events; B2015 unit names. A fifth kind that needs the NPC export first.
- **Byte and inference leftovers** (8): B10 the BCX channel sources; B19 and B20 docs-check mechanisms; B22 rEffectList's buffer; B51 the `.gmd` chain order; B116 zlib levels; B54 the joint top bit; B1945 a helper's copy.
- **Collision's way back** (2): B47 with B38. Only a stage mod that changes walkable ground needs it; after package 8.
- **Docs** (1): B85 at the route's end, except the Blender paragraph in package 1.

That is 32 of 47. Seven more are the readers of the round-trip goal and are no part of this route: B21, B97, B2061, B101, B102, B103, B2073. Two are process: B2086, B2089. Six close a cell: B62, B2058, B75, B81, B82 and B61 (an edited model's bounds per joint). B2076 would be the seventh.

## 5. The order against the round-trip goal

**Recommendation: one lane finishes the character and motion first; the other lanes stay on the round-trip plan.**

- **Reason:** two of the character's four packages are the shared ones, so the same 12 to 15 hours end the motion row and take half of the enemy's distance. No package in it waits for a class. It also keeps the rethink plan's second rule: at most one lane outside the unread list.

| Choice | The route | Cost on the round-trip goal (estimate) |
|---|---|---|
| One kind first: character with motion, one lane | Leo and motion at their end in about 1.5 to 2 days of that lane; stage after plan-P4, enemy after the NPC export | none as a fifth lane; about half a day if the lane is one of the plan's four |
| Interleave the four kinds, two lanes | all 27 to 36 hours in about two days | phase 1 on two lanes: 1 to 1.5 days later |
| Wait for every class | starts 2 to 3 days later (phase 1), or 2 to 5 more after depth | none; it buys the stage's 37 lines and document edits of materials, and no cell |

## Not measured or not verified

- The state at explorer main 2d65f6d: no build of it existed and none was allowed. Its rows rest on the two handoffs.
- The conformance suite: unavailable.
- The Blender loop ran on 2 of Leo's 12 parts and 1 motion; the mod commands on 2 archives. No stage file and no enemy file went through Blender.
- The placement edit through a layout's document: unavailable.
- Nothing ran in the game.
- Every size and day count is an estimate.

## Leftovers for the coordinator

- `C:/ddon-dwarf-reconstructor-rust/target/scratch/mod-route-1/`: 257 MiB of exports (game-derived, gitignored); judge and remove.
- The scripts folder is untracked: 17 scripts and 15 outputs under `out/`.
- Nothing was changed in `D:/ddon-client-explorer`, the lanes, the client or the client docs.
