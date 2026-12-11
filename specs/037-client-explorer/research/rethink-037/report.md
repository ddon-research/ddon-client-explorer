
**Summary**

1. **260 of 291 classes with files read and write back byte for byte** (explorer main 130723b, `verify`: 333,367 of 333,367 files, 0 failures). The 31 without a reader hold 3,110 files (0.9% of files, 206 MB); 8 of them hold 90% of those files.
2. **The tail needs no new layout knowledge except rPawnAIAction (1 file).** 28 of the 31 have a reconstructed `load` in `D:/ddon-data-s2/recompilation/src` (18 to 127 lines); 30 of 31 load and round-trip every file in the reconstructor's harness. The explorer's own generator names the stopping statement for 15.
3. **The cheapest cover is three family batches** (scenery 6 classes / 1,653 files; effects and sound 10 / 733; game-data streams 15 / 724), gated by `verify` (85 s measured) rather than the full conformance (65 minutes per the history). Estimate: 16 to 20 agent-hours, about one working day on three lanes.
4. **"Byte for byte" hides the larger gap.** In the generic `export` document, 9 classes (140,284 files) are at least 50% carried bytes. Five of them are structure, not payload: rEffectList 17,181 files (99.8%), rMaterial 14,122 (85.7%), rDDOModelMontage 2,038, rDDOModelMontageEm 336, rArchiveListArray 256. Typed reading needs a levelled count, and rEffectList's parameter buffer is its hard tail.
5. **Reader work stopped at 15:23 +0100 on 12-03.** That day 15 of 36 merges added 58 classes; the 6 merges after 15:23 added none. Also found: `export` refuses 5 classes (334 files) whose extension has an uppercase letter, though `verify` round-trips them.

---

# plan-RETHINK-037 research: every resource class of the season 2 client, read and written back (037 B2086)

Researcher's clock: 2026-12-03 20:42Z to about 21:15Z. Explorer main 130723b; release CLI rebuilt once into `C:/ddon-dwarf-reconstructor-rust/target/explorer/main-release` (8 m 53 s; the old binary was from 12-02). All scripts and outputs are under `specs/037-client-explorer/research/rethink-037/scripts/` (outputs in `out/`).

## 1. Census

**How classes are counted.** One class per row of the explorer's DTI table (`crates/ddon-client/src/dti_table.rs`, generated from the client docs' `versions-and-extensions.md`): 292 rows. 291 have at least one file under `D:/DDON_02030004/nativePC/rom`; rAIConditionTree (`.cdt`) has none. M = 291 below.

**Where "290" comes from.** It is the reconstructor harness's `roots_run`. It counts rArchive as a root, has no rSoundSourceMSADPCM (a PC-only class), and lists the four rAcquirement tables under their inner names.

**Loose versus archived.** The folder is an extraction: entries lie loose beside their `.arc`. The walk (`walk_rom.py`) finds 336,551 files, 297 extensions, 79.43 GB, of which 18,918 are `.arc` (31.65 GB). `verify` inflates 319,556 archive entries; less the 1,995 nested archives that is 317,561, against 317,562 loose class files. The counts agree to 1; the contents were not compared.

**The explorer's own `verify`** (`ddon-client-explorer.exe verify D:/DDON_02030004/nativePC/rom`, 85 s, exit 0; `out/verify.tsv`):
- 333,367 files read and 333,367 written back byte for byte, 0 failures.
- "classes read: 260 with files; classes with files and no reader: 31 (3110 files); extensions with no class: 4 (74 files)". The 4 are txt 57, dds 12, lae 3, tags 2.
- 333,367 + 3,110 + 74 = 336,551.

| Level | Classes (M = 291) | Files |
|---|---|---|
| Carried inside an archive that packs back identically | 291 | 18,918 of 18,918 archives |
| Read and written back byte for byte | **260** (259 resource classes + rArchive) | 333,367 of 336,477 class files |
| No reader | **31** | 3,110 (205,682,578 bytes) |
| Generic document at least 95% typed (sample, below) | 241 of 254 sampled | — |
| Generic document at least 50% carried bytes | 9 of 254 sampled | 140,284 files in those classes |
| Refused by CLI `export` though `verify` reads them | 5 | 334 |

**How the 259 readers were made** (`census_static.py`, `out/census.tsv`, 292 rows with files, bytes, reader, origin, and the harness outcome per class):

| Origin | Classes | Files |
|---|---|---|
| Generated rTbl2 (from `loadData` source text) | 160 | 11,953 |
| Generated framed (from `load` source text) | 21 | 3,779 |
| Generic XFS (one macro line per class) | 21 | 4,681 |
| Hand-written module | 57 | 294,036 |

**Typed or carried** (`typed_sample.py`, `out/typed_sample.tsv`). For each class I exported up to 3 files (smallest, median, largest under 8 MB) to JSON and measured the share of file bytes held as base64 strings. Of 259 classes, 254 exported.

- Under 5% carried: 241 classes.
- 5 to 50%: 4 classes (rRigidBody 23%, rSoundDirectionalSet 21%, rGUI 9.5%, rSoundCurveSet 7.6%).
- At least 50%: 9 classes.
  - Payload with its own converter: rSoundSourceMSADPCM (90,483 files), rBrowserFont (2).
  - Typed through glTF but opaque in the document: rModel (14,048 files, 99.7%), rMotionList (1,818, 100%).
  - Structure carried as bytes: rEffectList (17,181, 99.8%), rMaterial (14,122, 85.7%), rDDOModelMontage (2,038, 99.3%), rDDOModelMontageEm (336, 98.3%), rArchiveListArray (256, 84.5%).
- rTexture keeps its pixels in a sidecar file, so its document is typed.

**A defect found on the way.** `export` answers "no class the schema reads has `.oIp` files" for the 5 classes whose extension has an uppercase letter: rOcdImmuneParamRes 315 files, rErosionSmallInfoRes 14, rErosionSuperInfoRes 3, rDamageSpecialAdj 1, rErosionShakeConvert 1. `verify` round-trips all 334. Reproduced on `em015300.oIp`; the other four gave the same message in the sample run.

**The 31 classes not at the goal, largest first.** "Harness" is the reconstructor's golden merge974 (`harness_roots.py`): every file of the class loads and round-trips there unless stated. "Shape" is the explorer generator's own stop reason from its `UNREAD` lists, or "stream" for a `load` that reads values in sequence outside the framed shape.

| Class | ext | Files | Bytes | Harness save | Shape and what is missing |
|---|---|---|---|---|---|
| rDeformWeightMap | dwm | 759 | 70,176,488 | own | stream, 127-line load |
| rGrass | grs | 429 | 57,568,654 | own | stream, vertex buffer plus clusters |
| rkThinkData | pen | 381 | 70,943,032 | own | framed: loop bound `mArrayListNum` not given |
| rSoundReverb | revr | 354 | 1,703,448 | written | whole buffer, header plus records |
| rCharParamEnemy | cpe | 318 | 94,662 | own | framed: member behind a pointer |
| rSwingModel | swm | 206 | 2,946,072 | written | stream, 50-line load |
| rGrassWind | grw | 179 | 39,917 | own | stream, 20-line load |
| rVibration | vib | 165 | 248,832 | own | header plus a parameter buffer the game also only copies |
| rEffect2D | e2d | 92 | 380,032 | own | stream |
| rEffectStrip | efs | 72 | 35,552 | own | stream |
| rOccluder | occ | 46 | 6,857 | own | stream |
| rPlantTree | plt | 34 | 865,216 | own | framed: count is not the read before the loop |
| rSoundSubMixer | smxr | 28 | 16,484 | own | stream |
| rSoundHitInfo | shi | 17 | 32,028 | own | framed: `if (n != 0) {` block |
| rStaminaDecTbl | sdt | 11 | 11,724 | own | framed: `importBinary(reader)` |
| rGUIIconInfo | gii | 3 | 3,811 | own | framed: `r.read(buf, size)` |
| rFreeF32Tbl | f2p | 2 | 1,648 | written | stream |
| rEmoteGroup, rNPCEmoMyRoom, rNPCMotMyRoom, rNPCMotionSet, rPartnerPawnTalk | | 1 each | | own | framed: count is not the read before the loop |
| rNpcLedgerList | nll | 1 | 20,496 | own | framed: counted loop creates no record |
| rAbilityList, rSoundBossBgm | | 1 each | | own | stream |
| rMagicCommandList | mgcc | 1 | 1,900 | own | no `.cpp` under its name; docs page and Java decoder exist |
| rLanguageResIDConverter, rSoundEQ | | 1 each | | written | stream / whole buffer |
| rPriorityThink, rWeatherInfoTbl | | 1 each | | written | rTbl2: `readMtArrayEx` |
| **rPawnAIAction** | paa | 1 | 79,044 | **none: does not load** (trap at `cPawnAIAction::cPawnAIAction()`) | rTbl2: no `cPawnAIActInter::load` body anywhere |

Eight classes (dwm, grs, pen, revr, cpe, swm, grw, vib) hold 2,791 of the 3,110 files.

## 2. What a class costs, and why

**The history has no agent-hours.** What git gives is each branch's first commit to its merge, a lower bound (`merge_durations.sh`, `out/merge_durations.tsv`, 72 merges).

**Timeline:**
- 11-30: 0 to about 197 classes in one day (rTbl2 generator 156, XFS 21, two hand batches of 10 and 9 classes covering 204,304 files).
- 12-01: redesign onto binrw and derive; no new classes.
- 12-02: 2 of 12 merges added classes (5 classes).
- 12-03: 15 of 36 merges added 58 classes; the unread ratchet went 87 to 31 between 00:32 and 15:23 +0100. The 6 merges after 15:23 added none.

**Rates on 12-03** (commit to merge, lower bounds):
- Generated: 28 classes in 3 packages, 7.6 h in total, 0.27 h per class. The spread is wide: framed-1 gave 16 classes in 0.9 h, framed-2 gave 5 one-file classes in 4.7 h.
- Hand-written: 28 classes in 12 packages, about 15 h in total, 0.54 h per class (0.2 to 2.9 h per package).

**The gate is the larger cost.** The Status lines record the full conformance at 65 minutes (137 tests), and once stopped unfinished at 45 minutes. `verify`, which is the byte-for-byte proof over every file, took 85 s here.

**Which of the 31 fall under a route already in the code:**
- 15 are named in the generator's `UNREAD` lists with a stopping statement (12 framed, 3 rTbl2): 724 files.
- 16 are stream or whole-buffer loads outside the framed shape: 2,386 files.
- No class is standalone XFS; all 21 XFS classes are registered.

**Which need new knowledge:** only rPawnAIAction. Its record's `load` exists nowhere; the ELF has it (`loadCore` at 0x6caec0 per its docs page).

**What exists for the others:**
- 28 have a `load` body in `recompilation/src` and 24 a `save` (`unread_sources.py`).
- All 31 have a docs page.
- 7 have a Java decoder in ddon-extractor (cpe, sdt, mgcc, nll, sbb, abl, ppt), matched by file name only.
- In the reconstructor these loads are `recorded` or `approximate` text, not proven statement trees: of the 31, one `load` is `rendered` (`loadsave_status.py`).

## 3. Routes

Routes R3 to R8 are ones the explorer does not do today. Costs are estimates.

| # | Route | Proof, and what a false pass looks like | Reach of the 31 | Cost | Risk | Falsifier under an hour |
|---|---|---|---|---|---|---|
| R1 | **Family batches transcribed from the load/save pairs.** One agent per family reads the C++ `load` and its own or written `save` and writes the binrw reader. | `verify` over every file. False pass: a tail swallowed into a `Rest`; the carried-share measure catches it. | 30 classes, 3,109 files | 16 to 20 agent-hours | low | One agent does rGrassWind (179 files, 20-line load) end to end; over 45 minutes means the rate is wrong. |
| R2 | **Extend the load-statement interpreter** (`xtask tbl2`), which already made 181 readers. | The same `verify`; the generator fails closed on unknown statements. | 15 named (724 files); up to 8 more streams if it learns `in.read(&m, sizeof)` | 10 to 15 agent-hours | medium: one idiom often serves one class | Implement "count is not the read before the loop" (6 classes, 39 files); over an hour means stop. |
| R3 | **Levelled support with a universal carried reader.** Every class without a reader becomes bytes in, bytes out; `verify` reports carried, framed and typed with the carried share per class. | Nothing at the carried level: it is a tautology and must be counted apart. Above it, the share is the proof. | 31 of 31 at the carried level; exposes the 9 classes that are mostly bytes | 2 to 3 agent-hours | low; the danger is quoting carried as "read" | Run `typed_sample.py` again: it already yields the column. |
| R4 | **The harness's field dump as a value oracle** (`fields.json`). | Explorer values equal the PS4 object's fields after load; catches a mislabelled field that still round-trips. | 164 roots, 11,844 files dumped; mostly small tables generated from the same sources, so not independent; none of the big classes | 4 to 6 agent-hours | medium (name mapping) | Compare one rStageInfo file's document with its dump record. |
| R5 | **The harness as the implementation**: ship the reconstructed C++ load and derived save behind the explorer. | Its own round trip: 289 of 290 roots, 245,908 of 245,909 files. False pass: 136,347 archive entries (27.3 GB) are raw-filled, and XFS roots put bytes back (rAIFSM 539,488 bytes). | 30 of 31 | 40+ agent-hours | high: WSL and clang host, 2,303 s a run, no edit path, game code in an MIT pure-Rust project | Look for any entry that sets a field before save; I found none but did not search exhaustively. |
| R6 | **Generate readers from the reconstructor's proven statement trees** through a contract. | Byte-for-byte plus the body oracle upstream. | 1 of 31: only rLanguageResIDConverter's load is `rendered`; 14 are `recorded`, 13 approximate | 15 to 25 agent-hours | high | Done: the status table shows it does not reach the tail. |
| R7 | **A schema language with one run-time engine** in place of a compiled reader per class. | The same `verify`. | 0 by itself; it shortens the edit-and-check loop (release build 8 m 53 s here) | 20 to 30 agent-hours | high: a second redesign, and 12-01 already spent a day on one | Time an incremental build and `verify` after a one-reader edit; under 3 minutes means the engine is not the constraint. |
| R8 | **Read traces from the harness** (offset and width of every stream read per file) as a structure oracle or to synthesise schemas. | Explorer cuts each file where the game's reads do. Says nothing for whole-buffer loads. | Stream classes only, about 21 of 31 | 10 to 15 agent-hours | medium; no trace hook exists in `cpp/` | Add one log line to the runtime's stream read and run one root. |
| R9 | **Port ddon-extractor's Java decoders.** | Its JSON for 02030004 as a value check; it has no writers. | 7 of 31, 334 files | 3 to 5 agent-hours | low | Diff one `.cpe` document against its extractor JSON. |

**Ranking for the goal as stated:** R1, then R3, then R2 only for idioms serving three or more classes, then R9 and R4 as corroboration. R8, R7, R6 and R5 are not worth their cost for 31 classes.

## 4. What holds the most

**The covering set is R3 plus R1, with one R2 idiom and one ELF read.**

1. **R3 first (2 to 3 h).** The count becomes three honest levels, and the ratchet becomes carried bytes rather than unread classes. Fix the uppercase-extension `export` defect in the same package.
2. **R1 in three parallel lanes**, gated by `verify` plus the ratchet:
   - Scenery and model: dwm 759, grs 429, swm 206, grw 179, occ 46, plt 34. 6 classes, 1,653 files.
   - Effects and sound: revr 354, vib 165, e2d 92, efs 72, smxr 28, shi 17, f2p 2, equr, sbb, lrc. 10 classes, 733 files.
   - Game-data streams: pen 381, cpe 318, sdt 11, gii 3, and 11 one-file classes. 15 classes, 724 files. The six "count is not the read before the loop" classes go through the generator if R2's falsifier passes.
3. **rPawnAIAction** from the ELF (`cPawnAIActInter::load`), in an `-ida` variant. Until then it stays at the carried level.

**Order by files:** the scenery lane first (53% of unread files), then pen, revr and cpe.

**Dependencies:** I did not measure which unread classes other readers or the stage and model trees name.

**The hard tail:**
- For byte-for-byte: rPawnAIAction only (1 file).
- For typed reading:
  - rEffectList's parameter buffer: 17,181 files, about 75 `EFL_*` structs chosen by run-time code; the game's own load copies it whole.
  - rVibration's buffer: the same kind.
  - rMaterial's records (14,122 files).
  - rDDOModelMontage and rDDOModelMontageEm bodies (2,374 files).
  - rArchiveListArray (256 files).
  - rModel and rMotionList are typed only through their glTF routes.

## 5. What does not move the goal

None of these adds a class to the round trip or unblocks one:
- glTF export and import (model, motion, camera, collision).
- Shader extract, HLSL and pick.
- BMFont export.
- Material translation, blend and states; montage colours, part display rules, edit colours.
- The event list; stage dependencies and the resolver.
- Texture import.
- Typed accessors on classes already read.
- The PS4 crossing each reader package also proves (the goal is the PC client).
- Running the full conformance for a reader package, where `verify` is the proof.

On 12-03 these were 21 of 36 merges, and all 6 after 15:23 +0100.

## Not measured or not verified

- **The conformance suite did not run: unavailable.** Only `verify` ran.
- **The unread guard was read, not run.** Its constant is 31, and `verify` prints 31.
- **Unknown-version files** (files of known classes kept as bytes) across the client: unavailable. The sample met none.
- **The typed share** is a sample of at most 3 files per class with a shape heuristic for base64; treat it as an upper bound on carried bytes per class.
- **Loose files equal archive entries by count only** (within 1).
- **`verify` reads classes only from loose files**: read in `verify.rs`, not tested on an archive-only folder.
- **Agent-hours** are absent from the history; the per-class rates are commit-to-merge lower bounds, and every route cost is an estimate.
- **The 65-minute conformance figure** is from a Status line.
- **ddon-extractor coverage** is by file name.
- **Files beside `rom`** (movie, sound/stream, system, usershader) were not counted.

## Leftovers for the coordinator

- `C:/ddon-dwarf-reconstructor-rust/target/rethink-037/` holds 525 MB of exported sample documents (game-derived, gitignored); judge and remove.
- The scripts folder is untracked: 8 scripts, and under `out/` the files `census.tsv`, `census_totals.txt`, `verify.tsv`, `typed_sample.tsv`, `harness_roots.tsv`, `harness_put_back.tsv`, `loadsave_status.tsv`, `unread_sources.tsv`, `merge_durations.tsv`, `loose_by_ext.tsv`.
- The report file itself was not written: Claude Code refused the Write, so this handback is the report.
- Nothing was changed in `D:/ddon-client-explorer`, the lanes, the client or the client docs.
