
**Summary**
- **Verdicts on 33 open items:** 8 next, 19 later, 1 close, 5 paused with the shader line. The next ones are B2123, B22, B66, B2274 with B10, B2389, B85 and B2203. B2484 closes because B2485 supersedes it.
- **Recommended lead: classes editable by field.** A class counts when its document holds every value as a named, typed field, or when its byte strings are a payload with an import route back. A static scan puts it at about **258 of 295 classes** (199,311 of 356,445 files). The 37 classes short are 21 XFS classes, sound (2), effects (3), rGUI, rMaterial, vertex payloads (3) and 6 smaller ones. No command measures it yet, so the meter is package 1.
- **Already at their maximum, so they cannot lead:** files written back byte for byte (356,445 of 356,445), archive entries (319,553 of 319,558) and class doc pages (294 of 297).
- **Top packages:** EDIT-LEDGER-1 (the meter), XFS-READABLE-1 (+21 classes), REGIONS-REST-1 (+6), SOUND-IMPORT-1 (+2 classes, but 109,757 files), GUI-EXPORT-1 (+1), EFFECT-PARAMS-1 (+3).
- **Yours to decide:** the lead (D1); lifting your "Not now" on B2123 and the hold on B2127; publishing (B2161, B2398); whether an edited sound may be re-encoded lossily (D4).

# DEFERRED-REJUDGE-037: 037's deferred and open work judged for continuing 037 itself (B2489)

**Inputs:**
- `specs/037-client-explorer/tasks.md` § Backlog (lines 584–822, read 2026-12-07);
- explorer `D:/ddon-client-explorer` at `afcf049`;
- AUDIT-P7's `verify.txt` and `verify-entries.txt` (explorer f813433, client `D:/DDON_02030004/nativePC/rom`);
- the client docs `D:/ddon-data-s2/docs`;
- the DEFERRED-REJUDGE-SERVER report.

Nothing was built or run against the client, and no git command changed state. One static scan was written and run, beside this report: `scripts/opaque_fields.py` and its output `opaque_fields.tsv`.

## 1. The items

Open items: `awk 'NR>=584 && NR<=822 && /^ *- \[ \]/'` over tasks.md lists 34. Leaving out B2489, that is 33.

| Id | What | Verdict | Why, and the count for "next" |
|---|---|---|---|
| B2337 | RENDER-TEST-SHAPE-1: split ddon-render into a device-free layer and an opt-in pixel suite | later | You ruled it lower priority (2026-12-06). It moves no count. It becomes worth doing when CI or the NanoPi should run the drawing tests (`xtask/src/check.rs` `DRAWING_TESTS` still skips them). |
| B2161 | CI-PUBLISH-1 | later | Waits on your publish decisions (B2398). Moves none. |
| B2203 | external-resources.md: add the PC 02030004 client | **next** | A one-line docs fix in this repository, still missing (`rg -c 02030004 docs/reference/external-resources.md` finds 0). Moves none. A coordinator commit, not a package. |
| B84 | GUI-AGGREGATE-VIEWS-1 / GUI-OBJECTS-1 | later | Moves 0 of the recommended lead. It becomes next if you pick the viewing lead (§2): GUI-PATHWAY-1's package 7, with its prerequisites (packages 4 to 6) merged. |
| B2274 | BCX_YCCA_SRGB drawn pink in the 2D tab | **next** (with B10) | A defect in what the GUI shows, and possibly in PNG export, since the conversion is in ddon_export. A defect, not a proposal. Moves YCCA textures shown wrongly → 0. |
| B10 | BCX channel layouts from `nDraw::Texture::init` | **next** (with B2274) | The same evidence as B2274: one package, TEXTURE-DECODE-1. Moves inferred transforms 4 → 0 (each one cited). |
| B22 | rEffectList's parameter buffer (and rZone's PS4 layout) | **next** (the effect half) | `params` is a base64 blob in the documents of rEffectList (17,181 files), rEffect2D (92) and rEffectStrip (72). That is the largest blob outside sound. The EFL_* structs' layouts are DWARF types the reconstruction holds. Moves the lead by up to 3 classes (17,345 files). The rZone PS4 half stays later: no PS4 zone file. |
| B51 | GMD-CHAIN-ORDER-1 | later | Edited `.gmd` files already write valid. Only byte identity after the derived fields are stripped is missing (119 files). Moves none. |
| B73 | STATUS-MODES-1 | later | Render fidelity. Moves none. |
| B38 | MOD-BYTES-1 rest: collision recompute, stale `.gmd` references | later | Comes after the collision index arrays are typed (REGIONS-REST-1 below). B47 waits on it. |
| B2010 | QUEST-EVENTS-1 | later | Waits on 036's S2C quest readers and captures. Its use is the server's (039). |
| B2015 | UNIT-NAMES-1 | later | Readability of rScheduler documents (0 of 64 unit ids named). Fold it into EVENT-RESOLVE-1 when that runs. Moves none. |
| B2032 | STAGE-EVENTS-1 | later | Research first; it belongs to the event line. |
| B1983 | EVENT-RESOLVE-1 | later | The event line moves 0 of the recommended lead. As a lead of its own it would be "cutscenes exported, 0 of 37". |
| B1984 | EVENT-EXPORT-1 | later | After B1983. Its other prerequisites (B62, B74, CAMERA-LIST-1) have merged. |
| B1998 | GUI-EXPORT-2 | later | After B66. |
| B47 | COLLISION-GLTF-1, the way back | later | After B38's recompute. |
| B55 | SHADER-PASS-MAP-1 | paused with the shader line | It is the SHADER-SLOTS line's pick. |
| B60 | HLSL-NAMES-1 | paused with the shader line | The program writer is part of the paused line. |
| B66 | GUI-EXPORT-1 | **next** | rGUI's document holds 7 base64 sections (values8/32/128, extend_data, strings, vertices, font_filters). Its prerequisites B87, B88 and B89 have merged. The brief predates LIB-SPLIT-2 and needs a refresh against main. Moves +1 class (484 files). |
| B76 | INFECTION-MATERIAL-1 | later | Render fidelity. |
| B85 | EXPORT-DOCS-1 | **next** | Your own trigger has been met: every export package it names (B62, B63, B70–B83, B46) is ticked. The explorer still has no `docs/` (checked at afcf049). The docs come before any first publish. Moves none of the lead. |
| B2123 | XFS-READABLE-1 | **next** (your "Not now" to lift) | XFS property values are `Raw { count, bytes }` in the document (`ddon-schema/src/xfs/values.rs:55`). That makes all 21 XFS classes opaque to an editor: rAIFSM, rQuestList, rStartPos and 18 more. Moves +21 classes (4,681 files): the largest single gain. |
| B2127 | ENRICH-5 | later | You paused it until "after the cut and the GUI". The cut is done; the GUI's objects package is still open. It moves its own count (fields enriched, 170 of 4,970), not a lead. |
| B2172 | RENDER-1 | later | Moves no count. |
| B2177 | STAGE-3 | later | Blender convenience. |
| B2485 | SHADER-ENUM-STREAM-1 | paused with the shader line | |
| B2333 | Next CI cut | later | Only matters if the hosted run stays over 15 minutes (not re-measured). |
| B2389 | SA-LAUNCHER-ENTRIES and LAE-ENTRY-ID | **next** | The explorer's coverage rule calls an unread file a gap. Both halves are still open: `53dec7d3` has 0 matches in the explorer, and `dti_table.rs` has no rLinkageEnemy entry. Moves entries read 319,553 → 319,558 of 319,558 and adds the launcher's class to M. |
| B2393 | DDMrlStdEstScr draw and the writer's VFACE | paused with the shader line | |
| B2398 | Publishing decisions | later | Your decision. |
| B2464 | SHADER-REACH-CMD-1 | paused with the shader line | The branch is parked on the remote. |
| B2484 | Stream the join above 10^12 | **close** | Superseded: B2485 is the same work, filed with the pause. |

**Totals:** next 8 (B2203, B2274, B10, B22, B66, B85, B2123, B2389); later 19; close 1; paused 5.

## 2. 037's next lead

| Candidate | Value now | Source | Judgement |
|---|---|---|---|
| Files read and written back byte for byte | 356,445 of 356,445 | `verify <rom>`, AUDIT-P7 `verify.txt:312` | At its maximum. |
| Archive entries read by class | 319,553 of 319,558 | `verify --entries`, `verify-entries.txt:604-609` | 5 left (B2389): a package, not a lead. |
| Classes with a client-docs page | 294 of 297 schemas | A page named after each class found under `D:/ddon-data-s2/docs`. Missing: rShader2, rShaderPackage, rSoundSourceOggVorbis. | Close to its maximum. |
| `import(export(f)) == f` over every file | Not measured since E5b (96,795 of 96,795 files, 3 families, 2026-11-30) | No conformance row walks every class through its document. | A one-time audit; it goes into package 1. |
| Classes with a dedicated GUI view | 8 (2D: rTexture, rGUIFont, rGUI; 3D: rModel, rCollision; sound: rSoundSourceMSADPCM, rSoundSourceOggVorbis, rSoundBank) | `ddon-gui/src/picture.rs:18`, `model3d.rs:20`, `sound.rs:21-25` | Object views: 0 of 3 (NPC, enemy, stage). The viewing lead. |
| Cutscenes exported | 0 of 37 | B1984 | The export lead. |
| **Classes editable by field** (recommended) | **about 258 of 295** (199,311 of 356,445 files), static | §2.1 | Measures what modding needs now that reading is complete. |

**Recommended:** classes editable by field. A class counts when every value of its document is a named, typed field, or when each byte string is a payload with an interchange import that writes the unedited file back byte for byte. rArchive counts, through extract and pack.

### 2.1 How the value was estimated

**The scan.** `python -X utf8 -I scripts/opaque_fields.py D:/ddon-client-explorer/crates/ddon-cli/schemas scripts/opaque_fields.tsv` walks each of the 297 class schemas. It counts a base64 string (`contentEncoding: base64`, the `crate::bytes` form) or a uint8 array as a byte field. It skips the `Text` fallback and the `Unknown` variant (no file is carried: `verify` reports files carried 0).

**The counts:**
- 42 schemas have a byte field.
- 5 of those have an import route back: rBrowserFont through BMFont; rModel and rMotionList through glTF; rShader2 and rShaderPackage through shader extract and replace. rTexture's pixels go to a sidecar file and come back through `texture --from`.
- That leaves **37 classes with 157,134 files**, counted with an awk join against `verify.txt`:
  - rSoundSourceMSADPCM 90,483
  - rSoundSourceOggVorbis 19,274
  - rEffectList 17,181
  - rMaterial 14,123 (`constants`, animation `keys`)
  - rCollision 3,350 (index arrays)
  - rZone 3,141
  - rDDOModelMontage 2,038
  - the 21 XFS classes, 4,681 together
  - rDeformWeightMap 759
  - rGUI 484
  - rNavigationMesh 438 (`children`, `links`)
  - rGrass 429
  - rDDOModelMontageEm 336
  - rSwingModel 206
  - rEffect2D 92
  - rEffectStrip 72
  - rCnsTinyChain 47 (padding and tail)

**Limits of the estimate:**
- It is static: it reads the schemas, not the files.
- It cannot tell a content field from padding the writer could derive. rMaterial's `fill` and rCnsTinyChain's padding are examples, and the meter needs a rule for them.
- So the 258 is an estimate. The meter package makes it a measured count.

## 3. Ranked packages for this lead

Machines: this PC has the full client and the reconstruction. MorphoServer has IDA 9.5, an iGPU, fxc and the client. The NanoPi has no GPU, 8 GB and the client; one write-heavy task at a time.

| # | Package | Lead moved | Files it touches | IDA / GPU / remote |
|---|---|---|---|---|
| 1 | **EDIT-LEDGER-1** (new): `verify` prints each class's byte fields and their import route, and the line "classes editable N of M"; plus a one-time `import(export(f)) == f` over every file | Measures the lead (about 258) | `ddon-client-fs/src/verify.rs`, `ddon-cli/src/lib.rs` (Verify), a schema walk in `ddon-schema-api` or `xtask` | No IDA or GPU. Fits the NanoPi. |
| 2 | **XFS-READABLE-1** (B2123): typed property values from the file's own type table; today's documents still import | +21 (4,681 files) | `ddon-schema/src/xfs.rs`, `xfs/values.rs`, `xfs/database.rs`, `ddon-schema/src/document.rs`, the 21 XFS schemas | None. Any machine. |
| 3 | **REGIONS-REST-1** (new): the small byte fields typed: rDDOModelMontage and Em (`se`, `body`, `expression`, `kind`), rNavigationMesh `children` and `links`, rCollision's index arrays, rZone `raw`, rCnsTinyChain | +6 (9,350 files) | `montage.rs`, `navigation/records.rs`, `collision.rs`, `zone` module, `cns_tiny_chain` module | DWARF types from the reconstruction (this PC). No IDA or GPU. |
| 4 | **SOUND-IMPORT-1** (new): `sound --from wav\|flac --like`. An unchanged input keeps the stored bytes; MSADPCM is encoded by a crate or the published algorithm; for Ogg Vorbis the user's own `.ogg` is wrapped and obfuscated with the file's key (no re-encoding) | +2 (109,757 files: by files, the largest) | `ddon-export/src/sound/**`, `ddon-cli/src/sound.rs`, `ddon-schema/src/wave.rs`, `sound_source_ogg.rs` | None. Any machine. |
| 5 | **GUI-EXPORT-1** (B66, brief refreshed first) | +1 (484 files) | `ddon-schema/src/gui/**`, `ddon-export/src/gui_raster/**`, `ddon-cli/src/gui/**` | The `--preview` needs a GPU (this PC or MorphoServer). |
| 6 | **EFFECT-PARAMS-1** (B22, its effect half): EFL_* layouts from DWARF, research cut first | +3 (17,345 files) | `effect_list.rs`, `effect_2d.rs`, `effect_strip.rs` | The reconstruction's DWARF (this PC); IDA on MorphoServer to corroborate. |
| 7 | **MATERIAL-PARAMS-1** (new): constant-buffer words typed through the effect file's declared CB layouts, which rShader2 already reads (not the paused request line); animation keys typed | +1 (14,123 files) | `material/state.rs`, `material/animation.rs` | No GPU. |
| 8 | **VERTEX-PAYLOADS-1** (new): rGrass, rSwingModel and rDeformWeightMap vertices through the effect file's input layouts, as MODEL-VERTEX-1 did | +3 (1,394 files) | `grass.rs`, `swing_model.rs`, `deform_weight_map.rs` | None. |

**Beside the lead (defects, coverage, docs), not ranked by it:**
- TEXTURE-DECODE-1 (B2274 with B10): `ddon-export/src/texture/format.rs`. IDA on MorphoServer, or the reconstruction; the GPU for the 2D tab check.
- ENTRY-GAPS-1 (B2389): `ddon-schema/src/dti_table.rs`, plus a new class for `02358e1a`. Needs IDA on the launcher binary, which is MorphoServer's (whether a launcher database exists there was not checked).
- EXPORT-DOCS-1 (B85): the explorer's `docs/` and `D:/ddon-data-s2/docs`.
- B2203: a docs line in this repository.

**By files instead of classes,** sound (4) leads, then effects (6), materials (7) and XFS (2).

## 4. Yours to decide

- **D1, the lead:** classes editable by field (recommended); or object views in the GUI (B84, 0 of 3); or cutscenes exported (0 of 37).
- **D2:** lift your 2026-12-04 "Not now" on XFS-READABLE-1 (B2123), which is package 2.
- **D3:** whether ENRICH-5's hold ("after the cut and the GUI") ends now or after GUI-OBJECTS-1.
- **D4:** whether an edited WAV may be re-encoded to MSADPCM lossily (an unchanged one keeps its bytes, as textures do).
- **D5:** publishing: the first publish, the crate owners and the secret (B2161, B2398).

## Measurements

- **Open items:** the awk count above: 34 lines, 33 without B2489.
- **Verify values:** AUDIT-P7 `verify.txt` (312 lines) and `verify-entries.txt` (609 lines), at f813433. AUDIT-P7's receipt says no class changed status at f813433, and the later merges up to afcf049 are shader, check and publish work.
- **Byte fields:** `scripts/opaque_fields.py` reports 297 schemas, 42 with a byte field. The 37-class and 157,134-file figures come from an awk join with `verify.txt`.
- **Doc pages:** `fd -e md` names under `D:/ddon-data-s2/docs` compared with the class rows of `verify.txt`: 294 of 297 match.
- **GUI views:** the `CLASSES` constants in `ddon-gui/src/{picture,model3d,sound}.rs`.
- **Explorer docs:** `ls D:/ddon-client-explorer/docs` finds no folder.

## Not verified

- **The class total.** The brief says 293 of 293; AUDIT-P7's `verify` on this PC's 74 GB rom says 295 of 295. The 293 is MorphoServer's 35 GB copy. Which one the lead's denominator should use is not settled.
- Whether rEffect2D's and rEffectStrip's `params` use the same EFL structs as rEffectList's.
- That rTexture's and rModel's unchanged imports still hold on all files at afcf049. The last counts are 81,927 (TEXTURE-IMPORT-1) and 14,048 (MODEL-GLTF-IMPORT-1).
- Which of the 42 byte fields are padding the writer could derive rather than content.
- Whether a launcher database exists for B2389's class.
- The hosted CI time (B2333).
