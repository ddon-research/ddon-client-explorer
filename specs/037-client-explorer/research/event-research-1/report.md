
Summary:
- A season 2 event is an archive `rom/event/stNNNN/stNNNNevMMM.arc` (239 archives, 13,408 entries). Its timeline is an rScheduler `.sdl`: all 538 event `.sdl` files decode with the PC layout, 0 failures. Of the 239 archives, 37 are cutscenes with an authored camera (uOfsMotionCamera keying an rCameraList `.lcm`), and 12 play a pre-rendered `.wmv` through uMovie. The other ~190 are talk and gameplay events: rAIFSM graphs, rCameraParamList, messages, and day/night light timelines.
- Quest events are in 1,380 archives `rom/quest/qNNNNNNNN.arc` (7,135 entries): `.qst` rQuestList, `.fsm` NPC talk graphs, `.gmd`/`.mss` text, `.qtd`, and three unread classes (`.qmi`, `.fmi`, `.pqt`).
- The explorer (main 1b85930) has a reader for 20 of the 29 extensions in the event archives (`.arc` counts among the 9 unread; the explorer opens archives itself) and for 6 of the 9 in the quest archives. The gaps on events are rCameraList, rVibration, rDDOModelMontageEm, rNpcEditData, rCharacterEdit, rDeformWeightMap, rGrassWind, rEffect2D and rGUI. Every one of them is already cut under B21 (B96, B101, B74, B105, B100, B103, B87). rScheduler is read, but its keys and values stay an opaque byte block. Decoding them as typed tracks is the one new reader the event export needs.
- An export a user can open is one glTF per cutscene, with these parts:
  - the camera, from rCameraList, whose CAMERA_INFO holds `nMotion::MOTION_PARAM` position, target and quaternion plus a `CURVE_PARAM` field of view (DWARF, `shared/rCameraList.h`);
  - the actors, as `model export` and `motion export` output placed by the timeline;
  - the lights, as KHR_lights_punctual;
  - a timeline JSON of every track;
  - WebVTT subtitles from uGUITelop's MessageResource/MessageIndex keys over the event's `.gmd`;
  - the audio cues from uSoundStream's `.stqr`.
- The cut is SCHEDULER-VALUES-1, then CAMERA-LIST-1, EVENT-RESOLVE-1 and EVENT-EXPORT-1, with QUEST-EVENT-RESEARCH-1 on the side and EVENT-IMPORT-1 not ready. The canary is `st0120ev045`: the smallest event with a camera, subtitles and actors (8,130,173 bytes, 80 files).

# EVENT-RESEARCH-1: the client's events (cutscenes, scripted events, quest events) (037 B1978)

Inputs:
- the client index `D:/ddon-data-s2/client/02030004.csv` (319,556 rows);
- the extracted PC tree beside the archives, `D:/DDON_02030004/nativePC/rom/{event,quest}` and `nativePC/movie` (read-only);
- explorer `D:/ddon-client-explorer` at main 1b85930 (source only, nothing built);
- gate 965's bundle `output_2026-12-02_024_merge965`;
- the IDA 9.3 `DDOORBIS.elf.h`, for names only.

Scripts and outputs, all under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/event-research-1/scripts/`:
- `event_census.py` → `event_census.txt`;
- `event_sdl_survey.py` → `event_sdl_survey.txt` (it imports `research/scripts/scene-export-research-1/sdl_probe.py`);
- `event_canary.py` → `event_canary.txt`.

Run each with `python -X utf8 -I <script> > <out>`.

## 1. The resources

**How events are stored.** There are two archive families:
- `rom/event/**.arc`: 239 archives in 64 stage folders, every one extracted beside itself.
- `rom/quest/q*.arc`: 1,380 archives.

Beside them:
- `nativePC/movie` holds 11 `.wmv` files (for example `st0100ev065.wmv`, `st0200ev015.wmv`), the pre-rendered cutscenes.
- `effect_event.arc` holds the event effect lists (`effect\efl\fsm\st0880ev020\…`).
- The menu and title archives also carry copies of event `.gmd` files (`ui\00_message\event\st0101\ev070.gmd`).

**Entries of the event archives** (client index; the class comes from the index, "read" means the explorer has a reader at 1b85930):

| Ext | Class | Entries | Bytes | Explorer |
|---|---|---:|---:|---|
| tex | rTexture | 4,045 | 1,171,195,796 | read |
| fsm | rAIFSM | 1,520 | 15,358,463 | read (XFS) |
| arc | rArchive (nested, 47 bytes each on average) | 1,164 | 54,384 | archive layer, not a Resource |
| mrl | rMaterial | 876 | 2,786,520 | read |
| mod | rModel | 874 | 118,501,712 | read |
| efl | rEffectList | 775 | 5,302,352 | read |
| sdl | rScheduler | 538 | 2,949,145 | read; values are a byte block |
| lmt | rMotionList | 429 | 55,427,016 | read; glTF via MOTION-GLTF-1 |
| fedt_jntpreset | rFacialEditJointPreset | 372 | 204,776 | read |
| ean | rEffectAnim | 362 | 388,680 | read |
| stqr | rSoundStreamRequest | 359 | 717,948 | read |
| xsew | rSoundSourceMSADPCM | 322 | 23,322,628 | read |
| dmt | rDDOModelMontage | 318 | 1,207,051 | read |
| gmd | rGUIMessage | 217 | 139,782 | read |
| mss | rMsgSet | 216 | 135,802 | read |
| dwm | rDeformWeightMap | 189 | 21,625,220 | NO (B100 SCENERY-READ-1) |
| ned | rNpcEditData | 170 | 13,600 | NO (B105 EDIT-DATA-1) |
| edt | rCharacterEdit | 163 | 160,229 | NO (B105 EDIT-DATA-1) |
| cpl | rCameraParamList | 116 | 1,141,953 | read (XFS) |
| sbkr | rSoundBank | 111 | 103,078 | read |
| srqr | rSoundRequest | 102 | 76,240 | read |
| rtex | rRenderTargetTexture | 61 | 976 | read |
| lcm | rCameraList | 37 | 721,231 | NO (B96 PC32-TABLES-1: table image, the rest as bytes) |
| vib | rVibration | 33 | 15,840 | NO (B101 FX-SOUND-1) |
| dme | rDDOModelMontageEm | 20 | 44,688 | NO (B74 ENEMY-MONTAGE-1) |
| epv | rEffectProvider | 10 | 15,380 | read |
| grw | rGrassWind | 7 | 1,561 | NO (B103 SCENERY-IMAGE-1) |
| gui | rGUI | 1 | 15,824 | NO (B87 GUI-READ-1) |
| e2d | rEffect2D | 1 | 1,088 | NO (B101 FX-SOUND-1) |

The event archives total 13,408 entries and 1,421,628,963 bytes.

**Entries of the quest archives:**

| Ext | Class | Entries | Bytes | Explorer |
|---|---|---:|---:|---|
| gmd | rGUIMessage | 2,739 | 3,754,902 | read |
| mss | rMsgSet | 1,375 | 602,380 | read |
| qtd | rQuestTextData | 1,355 | 70,788 | read |
| qmi | rQuestMarkerInfo | 660 | 41,400 | NO (B94 FRAMED-1) |
| qst | rQuestList | 479 | 1,327,799 | read (XFS v117) |
| fsm | rAIFSM | 249 | 1,831,223 | read (XFS) |
| fmi | rFieldAreaMarkerInfo | 175 | 13,984 | NO (B94) |
| pqt | rPawnQuestTalk | 57 | 3,876 | NO (B94) |
| stqr | rSoundStreamRequest | 46 | 91,510 | read |

The quest archives total 7,135 entries and 7,737,862 bytes. A quest archive's own listing (`q00000001.arc.txt`) shows the shape: per-NPC FSMs `quest\00000001\npc\n0005.fsm`, a `.qst` per stage, `stNNNN_marker_npc.qmi`, the quest's `.gmd`/`.mss`, examine messages, `quest_info` `.gmd`, `quest_text` `.qtd`, and dialogue streams `sound\stream\quest\di\jp\…\.stqr`.

**Single event tables over the whole client** (each one file; in the season 2 roots):

| Class | Ext | Explorer |
|---|---|---|
| rEventParam | evp | read |
| rScenario | sce (232 files) | read |
| rQuestSequenceList | qsq | read |
| rQuestHistoryData | qhd | read |
| rCameraQuakeList | cql | read |
| rLargeCameraParam | lcp | read |
| rNpcMeetingPlace | nmp | read |
| rReplaceWardGmdList | repgmdlist | read |
| rSituationMsgCtrl | smc (577 files) | NO (B94) |
| rTutorialDialogMessage | tdm (174 files) | NO (B94) |
| rCycleQuestInfo | cqi | NO (B94) |
| rTutorialList | tlt | NO (B94) |
| rTutorialQuestGroup | tqg | NO (B94) |
| rJobTutorialQuestList | jtq | NO (B94) |
| rNpcLedgerList | nll | NO (B102) |
| rNPCMotionSet | nms | NO (B97) |
| rPartnerPawnTalk | ppt | NO (no census row found; check B21's table) |

rMovie is a DWARF class with no files in the index. The uMovie units point at `rMovieOnDisk` (IDA name).

**What a timeline holds.** These figures are from `event_sdl_survey.txt`. Unit DTI ids were named by `jamcrc(name) & 0x7fffffff`, checked on rModel = 0x58a15856, over the bundle's class names and then IDA's (names marked "(IDA name)" in the output are corroboration only).

The survey covered 538 `.sdl`: 184 `_day`, 184 `_night`, and 121 `_light1`-`4`, the rest main timelines. `frame_max` runs from 510 to 14,000, with a median of 5,000. Track types: FLOAT 8,899, INT 8,887, VECTOR 4,703, BOOL 4,611, OBJECT 2,997, UNIT 2,762, RESOURCE 1,790, REF 744, SCHEDULER 274, SYSTEM 173, EVENT 149, MATRIX 149.

The units that make a film:
- **Camera:** uOfsMotionCamera, 37 units in 37 files. It keys `mpCameraList`, `mCut`, `mFrame`, `mSpeed`, `mInterPower`, `mStartInterFrame`, `mNearPlane`/`mFarPlane`. sCameraExt appears 36 times.
- **Actors:**
  - uDDOActorModelPl: 223 units. It keys `mUnitType`, `mUnitNo`, `mpMotionList`, `mOffsetPos`, `NpcEquip`, `mBakeJointType`. Its look comes through rCharacterEdit (166 references) and rNpcEditData (108).
  - uDDOActorModel: 162 units, keying `mpModel`, `mpMotionList`, `mOffsetPos`, `mEquipColorId`.
  - uDDOActorModelEm: 57 units, keying `mEnemyId`, `mpDDOMontage` (rDDOModelMontageEm, 39 references) and `mMontageId`.
  - uActorModel 4 and uBaseModel 21.
- **Subtitles:** uGUITelop, 36 units, keying `MessageResource` (rGUIMessage, 38 references) and `MessageIndex`.
- **Sound:** uSoundStream, 173 units, keying `mpStream` (rSoundStreamRequest, 313 references), `mStreamId` and `mDemoStartFlag`.
- **Effects:** uEffectExt 257, uCameraEffect 16, uEffectEmitter 11, uEffect2DExt 1 (rEffectList, 901 references).
- **Lights:**
  - uBlinkPointLight 989 units in 399 files;
  - uInfiniteLight 418;
  - uSpotLight 51;
  - uPointLight 31;
  - uHemiSphereLight 30;
  - uDayNightPointLight 26 and uDayNightSpotLight 18;
  - the Ext and shadow variants.
- **Filters:** uDOFFilter 35, uMotionBlurFilter 16, uImagePlaneFilter 51.
- **Other:** uMovie 12 (`Movie` is rMovieOnDisk, plus `mpRenderTarget`), sVibrationExt 33 (rVibration), sWeatherManager 63, sShadow 41, uResetFlag 37 (`mResetSoftBody`).
- **Null keys:** 880 RESOURCE keys are null (offset 0, which reads the meta block's "Root").

**Two kinds of event** (`event_canary.txt`). Of the 239 event folders:
- 37 have a camera, 36 have subtitles, and 36 have an actor; 30 have all three. These are the cutscenes.
- 12 have uMovie.
- 190 have none of those units. `st0100ev010` is typical: 11 `.fsm`, 1 `.cpl`, `.gmd`/`.mss`, `.sbkr`/`.srqr` and a day/night light `.sdl`. These are talk and gameplay events, driven by AI FSM graphs and camera parameters, not by a film timeline.

Motion-codec research had already found the event motion lists (`event\stXXXX\evNNN\list\motion\npc…`, 267 motions in 16 files) loaded by rScheduler as inner resources.

## 2. What the explorer has

- **Has a reader** (by its `#[resource(class = …)]` attributes, its XFS classes and hand impls; 204 classes parsed):
  - the timeline (rScheduler);
  - every model, material, texture and motion class;
  - effects (rEffectList, rEffectAnim, rEffectProvider);
  - messages (rGUIMessage, rMsgSet, rQuestTextData);
  - sound (rSoundStreamRequest, rSoundRequest, rSoundBank, xsew);
  - the XFS logic classes (rAIFSM, rCameraParamList, rQuestList, rScenario, rEventParam through tbl2).
- **What the round trip covers:**
  - `verify`, `export` and `import` are byte-for-byte for the read classes, per the CLI's contract. I did not run `verify` on the event or quest trees.
  - rScheduler's round trip is exact because everything after the track table is kept as bytes in the PC layout (its module doc). The keys and values are therefore not visible or editable. The same gap held the stage scheduler in SCENE-EXPORT-RESEARCH-1.
  - rMotionList goes to glTF and back byte for byte (MOTION-GLTF-1, 1b85930).
  - Models export to glTF.
- **No reader:** the 9 classes in the table above, every one already in a B21 package. One flag: B96's draft reads rCameraList as a "table image, the rest carried as bytes". An export needs the CAMERA_INFO curves decoded, beyond that image.

## 3. What an export would be

For a cutscene (`stNNNNevMMM`):
- **glTF scene:**
  - **The camera:** a camera node animated from the `.lcm`. Each CAMERA_INFO carries `frame_num`, `fovtype`, `aspect` and the `mot_pos`/`mot_target`/`mot_quat` (`nMotion::MOTION_PARAM`) and `mot_fov` (`nMotion::CURVE_PARAM`) curves. That is the motion codec's own type, so it reuses `motion_list/codec.rs`. uOfsMotionCamera's `mCut`/`mFrame`/`mSpeed` keys pick the cut and the time.
  - **The actors:** one node each. The model comes from `model export` (uDDOActorModel `mpModel`). The animation is `motion export` of the unit's `mpMotionList` on that skeleton, placed at `mOffsetPos`. Player-like actors (uDDOActorModelPl, the most common) need NPC-EXPORT-1's appearance route (`.edt`/`.ned`); enemies need ENEMY-MONTAGE-1.
  - **Lights:** KHR_lights_punctual for point, spot and infinite lights (position, colour, cone, `mStart`/`mEnd`), keyed where the timeline animates them.
  - **The stage (optional):** STAGE-EXPORT-1's scene for `stNNNN`.
- **Timeline JSON sidecar:** every unit, every track, and its keys (frame, mode, value) with resources as paths. It is the full, editable form and the input of a later import.
- **Subtitles:** WebVTT built from uGUITelop's (frame, MessageIndex) keys over the event's `.gmd` (`ui/00_message/event/stNNNN/evMMM.gmd`).
- **Audio:** a cue list from uSoundStream's keys (stream request, frame) plus the converted streams. The `sound` command converts xsew and sngw.
- **Resources it must resolve:** `.lcm`, `.lmt`, `.mod`/`.mrl`/`.tex`, `.edt`/`.ned`/`.dmt`/`.dme`, `.gmd`, `.stqr` and the stream files, `.efl`. Most are inside the event archive; the rest come from the client index (RESOLVE-1 / TOC-1).
- **Out of reach** (exported as named, timed placeholders or listed in the completeness report):
  - particle effects (`.efl`/`.ean`) and 2D effects;
  - DOF, motion-blur and image-plane filters;
  - cloth and soft-body resets;
  - vibration;
  - weather changes;
  - the 12 uMovie events, whose `.wmv` is only copied, not rebuilt.
- **Talk events** (the ~190 without a camera): the export is the timeline JSON plus the `rAIFSM` graphs, the camera parameters and the messages as documents. That needs no new reader.

## 4. Packages (ranked)

1. **SCHEDULER-VALUES-1** (5 h; first; also unblocks STAGE-EXPORT's scheduler values).
   - Change: rScheduler's keys and values as typed tracks in the export document, still byte-identical on import. The value kinds:
     - INT/BOOL/REF/EVENT as i32;
     - FLOAT;
     - VECTOR as 4 floats;
     - MATRIX as 16 floats;
     - RESOURCE as DTI plus a path in the meta block, with offset 0 meaning null;
     - STRING;
     - the frame word as 24 bits of frame plus 8 bits of mode.
   - Units are named by DTI.
   - Files: `crates/ddon-client/src/scheduler.rs` (+ `pc32/scheduler.rs`), conformance tests.
   - Canary: `event/st0120/ev045/st0120ev045.sdl` (the reference decoder is `sdl_probe.py`). Done when the 538 event `.sdl` and the 2,476 in the whole client round-trip with typed values.
2. **CAMERA-LIST-1** (4 h; after B96 PC32-TABLES-1, or folded into it).
   - Change: rCameraList's CAMERA_INFO curves decoded through the motion codec. `motion export` (or a `camera export`) writes a glTF camera animation, and import is byte for byte.
   - Canary: `st0120ev045/event/st0120/ev045/list/camera/camera.lcm`; 37 files.
3. **EVENT-RESOLVE-1** (4 h; after 1 and B107 RESOLVE-1).
   - Change: `event resolve stNNNNevMMM` lists units → resources → files (in the archive or in the client index), with a completeness report of what cannot be resolved.
   - Canary: st0120ev045.
4. **EVENT-EXPORT-1** (8 h; after 2, 3, B62 NPC-EXPORT-1 and B74 for enemy actors).
   - Change: `event export` writes the glTF (camera, actors with motion, lights), the timeline JSON, WebVTT subtitles and the audio cue list.
   - Canaries:
     - st0120ev045 (8,130,173 bytes; 2 Pl actors, 4 streams, 1 telop);
     - st0405ev300 for uDDOActorModel;
     - st0120ev010 (the largest, 110 MB) for the Em actor.
   - Checked in Blender headless and the Khronos validator.
5. **QUEST-EVENT-RESEARCH-1** (research, 45 min; low).
   - Question: how a quest (`.qst`, `.qmi`, `.fsm`) or rEventParam / rScenario names and starts an event `stNNNNevMMM`. That gives the quest → event index.
   - The readers it needs are B94's (qmi, fmi, pqt).
6. **EVENT-IMPORT-1:** not ready. Timeline edits come back through SCHEDULER-VALUES-1's documents; glTF camera and actor edits come back through CAMERA-LIST-1's and the motion import.

## Not verified

- The timeline frame rate is unmeasured. The motion export's `FRAMES_PER_SECOND` (`ddon_client::pose`) is assumed for `.sdl` and `.lcm` too.
- That the explorer's lmt codec decodes `.lcm`'s MOTION_PARAM unchanged. The type is the same in DWARF; nothing was decoded.
- Where `.stqr` streams resolve to (the sound stream files outside `rom/`).
- How a Pl actor's `mUnitType`/`mUnitNo` choose `.edt`/`.ned`. It is inferred from the property and resource names only.
- No `verify` was run over the event and quest trees.
- rPartnerPawnTalk's census row.
- The "(IDA name)" unit names are corroboration only.

## Files

- Scripts and outputs: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/event-research-1/scripts/` — `event_census.py`/`.txt`, `event_sdl_survey.py`/`.txt`, `event_canary.py`/`.txt`.
- The `.sdl` decoder they import: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/scene-export-research-1/sdl_probe.py`.
- The DWARF header behind the camera route: `C:/ddon-dwarf-reconstructor-rust/output_2026-12-02_024_merge965/shared/rCameraList.h`.
