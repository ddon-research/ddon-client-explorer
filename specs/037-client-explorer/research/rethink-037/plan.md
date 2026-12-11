# plan-RETHINK-037: the route to every resource class reading and writing back (037 B2086)

Planner, 2026-12-03, 20:42Z to 21:02Z. Written before reading the backlog, the roadmaps and the earlier briefs. Scripts and outputs: `scripts/plan/` beside this file (`census.py`, `harness_roots.py`, `harness_summary.py`, `unread_shapes.py`, `carried.py`, each with its `.tsv`). No build, no corpus, no explorer run of mine.

The researcher's `report.md` did not exist by 21:01Z and was never read. Its working outputs under `scripts/out/` existed and were read once at 21:01Z: they agree with this plan's census (31 classes, 3,110 files, 205,682,578 bytes) and supply three numbers used below, each marked "researcher's output". The plan was not reconciled with the finished report.

## 1. The goal, made countable

**The finding that shapes the plan.** The gap is port work; the knowledge is in hand. Of the 31 classes with files and no reader, 30 load every PC file and write it back byte for byte in the reconstructor's harness today, 23 through the game's own `save` and 7 through a derived one; only rPawnAIAction (1 file) traps (measured: `harness_summary.py` over `output_2026-12-02_024_merge974.harness.json`). Their saves are short: of the 28 sized, 25 are 12 to 60 lines, rCharParamEnemy 74, rDeformWeightMap 140, rPriorityThink 512 (measured: `unread_shapes.py` over the golden bundle; three sit in other units and were not sized).

| Quantity | Today | Label |
|---|---|---|
| Classes with loose files under `rom` (M), rArchive apart | 290 | measured (`census.py`, 336,551 loose files against the explorer's DTI table) |
| Classes read | 259 of 290 | measured (same; the conformance pin `UNREAD_CLASSES = 31` agrees) |
| Classes that write back every file | 259 of 290 | the conformance suite asserts it for every read class; not run by me |
| Classes left | 31, with 3,110 files (1.0% of the classed files), 205.7 MB | measured (`census.py`) |
| Files kept whole as bytes (`Unknown { version, bytes }`) | 0 of 215,849 files in 238 classes; 27 classes not checked (the 21 XFS classes, rCollision, the two shader classes, rAIPawnAutoMotionTbl, the two sound sources) | measured (`carried.py`: each file's magic and version against the variants in the explorer's sources; static) |
| Classes that keep a region to the file's end as bytes | 8: rMaterial, rDDOModelMontage, rDDOModelMontageEm, rMotionList, the two sound sets, rArchiveListArray, rRigidBody | measured (`rg 'pub \w+: Rest'` over `crates/ddon-client/src`) |
| Share of a file its document holds as bytes | 234 of 259 classes at 0, 12 under 5%, 13 at 5% or more: rMotionList 1.00, rEffectList 1.00, rDDOModelMontage 0.99, rDDOModelMontageEm 0.98, rMaterial 0.86, rArchiveListArray 0.85 among them | sampled (up to 3 files a class; researcher's output `typed_sample.tsv`, an upper bound by its own header) |
| Classes whose `export` failed in that sample | 5, the five with a mixed-case extension (334 files); unexplained | sampled (same) |
| Archive entries against the loose trees | missing | `verify` inflates the 18,918 archives' entries and reads no entry by class |
| Files with no class | 74 (`txt` 57, `dds` 12, `lae` 3, `tags` 2) | measured (`census.py`) |

**What counts.** A class counts when every one of its files reads into named fields and writes back byte for byte. Three levels, each a column of `verify`:

- **Carried** (the file kept whole under `Unknown`): never counts.
- **Framed** (header and tables as fields, a region to the file's end kept as bytes): counts as "writes back", and stays listed until it is gone.
- **Load-deep** (every byte the class's own `load` interprets is a field; a buffer the load copies whole, such as vertices, samples, texels or a parameter block, is a named payload with its length): the last level. Decoding a payload is feature work.

**Goal A:** 290 of 290 classes read and write back, 0 files carried. **Goal B:** 290 of 290 load-deep. M is restated once if the entry census differs from the loose trees.

## 2. Strategies

Agent-hours are estimates. "Today" says whether the explorer follows the strategy now.

| # | Mechanism | Today | Proof, and its false pass | Reach | Cost | Risk | The experiment that kills it |
|---|---|---|---|---|---|---|---|
| S1 | **Port the save.** One module per class, written from the engine's `save` (a straight line of writes), checked against its `load` | Partly: hand modules, read from `load` | Every file byte for byte in conformance. False pass: a blob field | 31 of 31 | 47 to 66 h | rPawnAIAction has no executed load | One fresh agent ports rOccluder (12-line save, 46 files); past 90 minutes, the estimate doubles |
| S2 | **Extend the source generator** (`xtask tbl2`, which writes 184 of the 265 readers) by statement kind | Yes | Same, plus `--check` | 15 of 31 | 3 to 4 h a kind | A regex reader of C++ lines | Done here: one refusal reason covers 6 classes (39 files), one covers 2, every other covers 1 (measured: the `UNREAD` lists against `census.tsv`). Killed past those two |
| S3 | **The engine as value oracle.** The harness runs the game's `load`; its field dump is compared with the explorer's document, value by value | No | Catches what bytes cannot: a blob, a float read as an integer. False pass: a member the dump omits | 290 roots load there; the dump compares 164 table roots today | 15 to 25 h in the reconstructor | A second repository, a WSL host | `harness --fields` on rSoundReverb: no value for a non-table root makes S3 an audit after the goal |
| S4 | **Schemas as data.** A class is a schema file; one prebuilt binary proves it on every file; Rust is generated from the proven file | No | Same as S1 | 31 of 31 and every later class | 12 to 20 h before the first class | A second representation beside binrw | Done by the researcher: `verify` over the whole `rom` takes 85 s (researcher's output `verify.time.txt`). The loop is already short: killed |
| S5 | **Embed the engine.** Link the reconstructed `load` and `save` into the explorer | No | The harness's own round trip | 30 of 31 at once | 20 to 40 h | No document, a C++ toolchain, the 32-bit translation | Killed on reading `AGENTS.md`: pure Rust, Windows first, every class a document |
| S6 | **Carry first.** Every class gets the whole-file reader, then depth by a ledger | Partly: the variant exists, the ledger does not | The byte round trip, which carried bytes pass by construction | 31 of 31 in a day | 4 h | It is the false pass itself | `pack` and `mod build` already move unread entries as bytes: the level buys nothing. Killed as a milestone; its ledger is kept |
| S7 | **Scribe fan-out.** One prompt per class (the save, the header, a sibling module); a cheap model drafts, conformance decides | Not seen in the explorer | Same as S1 | The classes with a short save, 25 of 28 sized | 1 h a class plus review | A draft that passes with a blob: the ledger refuses it | Draft rSoundEQ from rSoundReverb's merged module; no pass in two tries ends it |

## 3. The route

**S1 in four lanes, S2 for the two reasons that cover more than one class, S6's ledger as the meter, S7 as a drafting aid where a lane wants it.** The engine's saves are the specification and they are short, so a second mechanism (S4) or a second repository (S3) costs more than the 31 ports it would speed up. S3 becomes phase 3's audit. S5 and S6 fail the explorer's own rules.

The pace is known: two packages on 2026-12-03 closed 11 classes, 8 and 3 (measured: `git show --stat 59cdb9d 84820ae` in the explorer). Of the 11 packages merged that day after 13:00, 1 added readers (sampled: `git log -n 40`). The route is a matter of where the lanes go.

| Phase | What | Milestone | Size |
|---|---|---|---|
| 0 | The meter and the lanes: `verify` prints the three levels per class, entries are read by class, the lanes' collision points go | Section 1's table with no `missing` row; M confirmed or restated | 5 to 8 h, one lane, beside phase 1 |
| 1 | Breadth: the 31 classes, by shape | **290 of 290 read, 290 of 290 write back**, 3,110 files more, the unread list empty | 47 to 66 h, four lanes, two to three days |
| 2 | Depth: each end-of-file region, largest file count first; carried files stay 0 | **290 of 290 load-deep** | 8 classes at 4 to 10 h each; cut again after phase 0 |
| 3 | The audit: `verify` over every entry, and the engine's values on a sample of each class | The receipt both goals rest on | 6 to 10 h |

**Order.** Phase 0 changes the meter's files and phase 1 adds modules, so they run together; phase 2 needs phase 0's numbers. The generator's files are one lane's: its two packages run in sequence.

**Lanes.** Class packages collide today in three places, and P0 removes each before the lanes merge: the pin `UNREAD_CLASSES` (a number every package lowers), `lib.rs`'s one-line module list, and the schemas, whose `$defs` are numbered across classes (`List53`), so that the commit adding 3 classes rewrote 27 other classes' schema files (measured: `git show --stat 84820ae`, 27 of 39 files). After P0 a package adds its modules, its tests, its schema files and one registry line.

| Lane | Packages | Files it owns |
|---|---|---|
| A | P1, then P2 | `xtask/src/tbl2/**`, the generated `tbl2/classes.rs` and `framed/classes.rs`, new modules for P2's classes |
| B | P3 | 8 new modules and their tests |
| C | P4 | 5 new modules and their tests |
| D | P0, then P5 | `crates/ddon-cli/src/verify.rs`, `tests/conformance/main.rs`, `lib.rs`'s list, the schema writer, then 6 new modules |

## 4. The first packages

Each class is proven the same way: every file byte for byte in conformance, 0 files carried and no end-of-file region in the ledger, and its field table against its header (`docs-check`).

| Package | Mechanism | Classes (files) | Count it moves | Stop rule | Size | Depends on |
|---|---|---|---|---|---|---|
| plan-P0 | The ledger in `verify`; entries read by class; the three collision points removed (the unread list as a file, the module list one per line, schema `$defs` named by their type); the 5 failed exports explained | none | Unread stays 31; the `missing` rows get numbers | Entry census past 2 h: land the rest and give the census its own package | 5 to 8 h | none |
| plan-P1 | The generator reads a counted loop whose count is an earlier read | rEmoteGroup, rNPCEmoMyRoom, rNPCMotMyRoom, rNPCMotionSet, rPartnerPawnTalk, rPlantTree (39) | 31 to 25 | Fewer than 4 of 6 generated after 3 h: the rest become modules from their saves | 4 to 6 h | none |
| plan-P2 | Typed-stream modules from the game's `save` | rkThinkData (381), rCharParamEnemy (318), rSoundHitInfo (17), rStaminaDecTbl (11), rGUIIconInfo (3), rNpcLedgerList (1) | 25 to 19, 731 files | A class past 3 h moves to P5 | 9 to 12 h | P1 (same lane) |
| plan-P3 | A header record and counted fixed records in one buffer | rSoundReverb (354), rVibration (165), rEffect2D (92), rEffectStrip (72), rOccluder (46), rFreeF32Tbl (2), rSoundEQ (1), rLanguageResIDConverter (1) | 8 classes, 733 files | rOccluder first, as S1's experiment; a class past 3 h moves to P5 | 10 to 14 h | none |
| plan-P4 | Raw stream fields with sized payload buffers | rDeformWeightMap (759), rGrass (429), rSwingModel (206), rGrassWind (179), rSoundSubMixer (28) | 5 classes, 1,601 files | A payload that must be decoded to round-trip stops the class, the differing bytes named | 12 to 16 h | none |
| plan-P5 | The single files | rAbilityList, rSoundBossBgm, rMagicCommandList, rWeatherInfoTbl, rPriorityThink, rPawnAIAction (6) | The last 6 classes | rPawnAIAction past 4 h: a handoff naming the source that would decide its layout (D3) | 12 to 18 h | P0; P2 for classes moved here |
| plan-P6 | Depth, one class per package, in the ledger's order | The 8 framed classes; rMaterial (14,122 files) first by file count | Framed classes 8 to 0; carried files stay 0 | Cut again when P0's numbers are in | 32 to 80 h | P0 |
| plan-P7 | The audit | all | The receipt | A file that differs reopens its class | 6 to 10 h | P1 to P6 |

**The measurement this cut depends on.** Breadth and carried files exist (`census.py`, `harness_summary.py`, `unread_shapes.py`, `carried.py`); depth exists as a sample (researcher's `typed_sample.tsv`). The regions' bytes over every file and the entry census are missing: P0 is that measurement, and phase 2 is cut after it.

## 5. What waits

Kinds of work the goal does not need:

- export and import through interchange formats (glTF, BMFont, DDS and PNG, WAV and FLAC, HLSL);
- render fidelity: materials, shader picking, colour variants, checks in Blender;
- dependency trees, completeness lines and the strict modes;
- mod tooling beyond the byte round trip;
- the PS4 layout for the new classes: `Same` where every read has a fixed width, refused by name otherwise;
- document polish beyond the field table of a class being ported;
- gate speed, unless the gate is what limits a lane;
- a GUI.

Cheaper once the goal is reached, since every part of the object already reads and writes back: stage and scene export (the "found and not applied" nodes end); model export with its swing, deform and vibration data; effect export (rEffectList with rEffect2D and rEffectStrip); the sound graph (reverb, equalizer, sub-mixer, hit information); motion and material editing, once phase 2 has made their regions fields; enemy and pawn AI tables as documents.

## 6. Three rules against drifting

1. **One number leads.** Every status and every brief opens with `verify`'s line: classes read of M, classes writing back of M, files carried, classes framed. A brief names the count its package moves, and the landing records before and after. Check: a landing that moved none of the four while the unread list is not empty is a finding.
2. **The ledger orders the queue.** While goal A is open, the next package is the largest remaining line of the unread list, by files; while goal B is open, of the ledger. A subagent's proposal becomes a backlog line, never the next package. Check: the queue's order equals the list's, and at most one lane holds a package outside it.
3. **A time box, never a tool.** A package past twice its estimate ends with a handoff, and its class moves to the single-file lane; it grows no helper, generator kind or research step first. Check: the brief states the hours, the landing the hours used.

## Decisions for the user

- **D1.** Whether features resume at goal A or at goal B. This plan recommends A, with B continuing in two lanes.
- **D2.** Whether new classes may land with the PS4 layout refused by name until after the goal.
- **D3.** rPawnAIAction: which source may decide its layout when no reconstructed code runs it.
- **D4.** Whether the files beside `rom` (`sound`, `system`, `usershader`) and the 74 files with no class belong to M.

## The three largest unknowns

1. **Depth.** Phase 2 may be larger than phase 1: the 8 framed classes include rMaterial (14,122 files) and rMotionList (1,818), their shares are a 3-file sample, and which of those bytes the class's own `load` walks is not measured.
2. **The population.** M is counted on the loose trees; the archives' entries were not read by class, 27 classes were not checked for carried files, and 5 classes failed `export` in the sample.
3. **rPawnAIAction and the gate.** One class has no executed engine code. `verify` takes 85 s and the median of 72 merges ran 0.9 h from first commit to merge (researcher's output `merge_durations.tsv`), but the explorer's whole gate per package was not timed; phase 1's two to three days assume it stays under an hour.
