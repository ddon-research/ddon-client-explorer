
**Summary (five lines)**
1. Rotation: the game builds each object's rotation in Z, then X, then Y order (column form `R = Ry·Rx·Rz`, quaternion `qy⊗qx⊗qz`), not XYZ. 200 of 200 random angles match only this order. This corrects the trial; the three yaw-only samples hold under any order.
2. Backdrops: the water planes `w00`/`w01`/`w03` are their own class, `uSkyWaterModel`, so they can get a layer by data. `md05` has the same class, the same draw mode and the same light group as 39 city units, so no data rule picks it out and it stays in scenery.
3. Lights: the colour is a plain linear RGB multiplier with no physical units, and the range runs from `mStart` to `mEnd` in cm. The spot cone and spread are full angles in degrees. No photometric mapping exists in the code, so the values stay in extras.
4. `_e` meshes are the "effect" collision (type 2). The 20 code sites that query it are projectiles, aiming, lock-on, AI sight, effects and shadow, water ripples, and footstep sounds. The `_h` meshes are type 1, the movement and camera collision (153 sites).
5. Archive: the game finds an object's archive through the archive-list files (`ala`), keyed by a hash of `"om%06d"`. `mArcTagID` plays no part: it is 0 in all 1,943 records. The resource id is a second lookup inside that archive, so it is not the whole lookup.

---

# SCENE-EVIDENCE-1: the code facts STAGE-EXPORT-1 rests on (037 B111)

**How it was done:** IDA 9.5 through MCP on a private copy, read-only:
- the copy: `C:/ddon-dwarf-reconstructor-rust/target/ida/scene_evidence_1/DDOORBIS.elf.i64`;
- checks: `idc.get_idb_path()` is the copy, 64-bit, image base 0, input SHA-256 `4236f598…c63c0`;
- nothing was renamed, retyped, commented or saved.

**Where the facts come from:**
- Field names, offsets and enums come from the DWARF bundle `output_2026-12-01_024_merge900`.
- Instruction anchors are in `specs/037-client-explorer/research/scripts/scene-evidence-1/anchors/`: Hex-Rays `.c` files and per-instruction `.asm` files, written by the helpers in `ida_anchors.py`.
- The data measurements use the PC client 02030004. Their scripts and outputs are in the same folder.

## 1. The rotation order of `cSetInfoCoord::mAngle` (radians)

**Verdict: correction. The order is ZXY (Z applied first, then X, then Y), not XYZ.**

**Objects (`cSetInfoOm*` records): `cLayoutSetOm::createUnitOm`, 0x2d7580–0x2d7d..**
- 0x2d7861 / 0x2d786f / 0x2d787d load the angles from the record: `mAngle.x` at +0x1c, `.y` at +0x20, `.z` at +0x24 (bundle `cSetInfoCoord.h`).
- 0x2d7893–0x2d7919 make six `_FSin` calls: `edi=0` (0x2d788b) gives the sines, `edi=1` (0x2d78d2) the cosines.
  - `_FSin` (0x1be8370) is the Orbis libc import. Its second argument is the quarter-turn offset, so 0 means sin and 1 means cos.
  - The naming is confirmed independently: `uCoord::setAngle` case 0 builds the XYZ row `(cy·cz, sz·cy, −sy)`.
- 0x2d794e–0x2d79e2 build a row-major `MtMatrix`:
  - `m0 = (sx·sy·sz + cy·cz, cx·sz, sx·sz·cy − sy·cz)`
  - `m1 = (sy·sx·cz − sz·cy, cx·cz, sy·sz + sx·cy·cz)`
  - `m2 = (sy·cx, −sx, cx·cy)`
  - `−sx` comes from the `vxorps` at 0x2d79c3.
- 0x2d79f4 calls `MtQuaternion::setRotationMatrix`. 0x2d79fd–0x2d7a17 flip the sign when `w < 0`.
- 0x2d7a34 calls `sOmManager::createOmCtrl`, and the quaternion is stored in `mLot.mQuat`.
- `cOmControl::createUnit` (0x3b2120) and `createInsUnit` (0x3b1eb0) copy `mLot.mQuat`, `mLot.mPos` and `mLot.mScale` into the unit.

**The same matrix elsewhere:** `cSetInfoCoord::getMatrix` (0x55d060) builds the identical matrix. Its inverse, `cSetInfoCoord::setMatrix` (0x55d1f0), calls `MtMatrix::eulerAngleZXY`.

**Units placed through `cSetInfoCoord::applyInfo` (0x55d580):**
- A `uCoord` unit goes to `uCoord::setAngle` (call at 0x55d6b8), which switches on `uCoord::mOrder`, the 16-bit field at +0x54 (DWARF enum `ORDER_XYZ=0 … ORDER_ZXY=4`).
- `uCoord::uCoord` (0xe7fe00) stores the qword `0x30004FFFFFFFF` at +0x50: `mParentNo = −1`, `mOrder = 4` (ZXY), `mParentFlags = 3`.
- Case 4 of `setAngle` (0xe806e0) is the same matrix as above.
- The three water units in `lb000_m00` carry `mOrder = 4` in data.

**NPC records:** `cSetInfoNpc::applyInfo` (0x55f980) uses only `mAngle.y`, through `uDDOModel::setFinalAngleY` and `uControl::setNetDir`. NPCs ignore x and z. The `uControl` branch of `cSetInfoCoord::applyInfo` (0x55d5f8–0x55d640) sets only the position.

**Numeric check:** `rotation_check.py` → `rotation_check.txt`. Over 200 random angles, Z-X-Y matches 200 of 200 and the five other orders match 0. Against the research's three yaw-only samples (x = z = 0) every order reduces to `Ry`, so they agree with ZXY and cannot tell the orders apart.

**A placement fact the brief did not ask for:** `createUnitOm` adds `mpGroupParam->mPartsOffset` to the position when `mDataCommon & 0x10000000`. This is the group parameter from `rLayoutGroupParamList` (`.gpl`), which the explorer does not read. `cLayoutSetNpc::createControl` (0x2d6510) does the same for NPCs. I did not measure how many stage 200 groups set this flag.

## 2. Backdrops and water

**Verdict: water holds, by class. `md05` as a backdrop is unproven by data, so it stays in scenery.**

**Classes.** I named the classes by hashing every `X::MyDTI::newInstance` class name (DTI id = `jamcrc(name) & 0x7fffffff`; checked on `rModel` = 0x58a15856):

| DTI | Class |
|---|---|
| 0x1ed52eb1 | `uScrBaseModel` |
| 0x131980d4 | `uScrBaseModelDayNight` |
| 0x5fbf562b | `uSkyWaterModel` (a subclass of `uScrBaseModel`) |
| 0x72199a12 | `uSkyGrass` |
| 0x2ce16a52 | `uGrassReceiver` |

**Per-track table:** `sdl_units.py` → `sdl_units.txt`, over `lb000_m00` (90 units).

**`md05` is not distinguishable by data:**
- It is a `uScrBaseModel`, like 81 other units.
- Its tracks are the same 11 names the class uses (`mpModel`, `mDrawMode`, `mLightGroup`, `mDisableZone`, `mZoneLocalGp[0..6]`).
- `mDrawMode = 8199` (0x2007), shared with 39 city units.
- `mLightGroup = 1`, the same for all 82 units of the class.
- It differs from the others only in zone-group numbers.
- No far-clip, LOD or draw-priority track is set for any `uScrBaseModel`. `uScrBaseModel`'s own fields (`mZoneUnitCtrl`, `mDisableZone`, `mMoveSkip`, `mOffsetPos`) hold none of these either.

**Water is distinguishable:**
- `w00`, `w01` and `w03` are all `uSkyWaterModel`, which has its own `setup`, `draw`, `setCommonState` and `isPrioAttrTransparency` (vtable).
- Their data differs from the scenery's: `mDrawMode = 3`, `mDrawPriority = 3`, `mLightGroup = 2`, `mLODLowDist = 1000`, `mLODMidDist = 3000`, and sky-colour fields (`mUseSkyColor = 1`, …).
- `w03` is in this class too, so the class means "water", not "backdrop".

**Shadow proxies:** the 9 `lb000_shadow*` units have `mDrawMode = 8200` (0x2008): bit 3 set, the Draw bit (2) clear, and `mDisableZone = 1`. That is a data mark of non-drawn proxies, replacing the M5 rule by name. This assumes `cUnit::UNIT_ATTR` (`UATTR_DRAW = 2`, `UATTR_FIX = 8`) is the bit map of `mDrawMode`: the DWARF enum is in `cUnit`, but I did not trace the bit test in code.

## 3. Light colour and range

**Verdict: holds as stated below. No photometric mapping exists, so the values go in extras.**

**The light classes** are named by DTI: `uBlinkPointLight` (99), `uDayNightPointLight` (19), `uPointLightExt` (5), `uSpotLightExt` (5).

**What the light pass reads:**
- **Point lights.** `uPointLight::moveAfter` (0xf104e0) and `uPointLightExt::moveAfter` (0xc9bcd0):
  - `LightColor = mColor`, negated when attribute bit 4 is set;
  - when attribute bit 2 is clear, the colour is scaled by `1 − 0.5·|mBalance|`;
  - `LightAttn = (mStart, 1/(mEnd − mStart), −8.0, 1.0)` (the qword `0x3F800000C1000000`);
  - the bounding sphere's radius is `mEnd`.
  - Distances are stage units (cm), the same space as `mPos`. The attenuation curve itself lives in the shader package, not the ELF: **unproven** past "starts at `mStart`, scaled by 1/(`mEnd`−`mStart`)".
- **Spot lights.** `uSpotLight::moveAfter` (0xf133c0) and `uSpotLightExt::moveAfter` (0xc9d5f0):
  - outer half-angle = `mCone · 0.5` degrees → radians (0.017453294);
  - inner half-angle = `(mCone − mSpread) · 0.5` degrees;
  - `LightAttn.z = cos(outer)` and `.w = 1/(cos(inner) − cos(outer))`, from `_FSin` with `edi=1` at 0xf13890 and 0xf138ac;
  - `LightAttn2.x = mFalloff`;
  - the shadow frustum is `setPerspectiveFovRH(near 10, far mEnd, fov mCone°)`.
  - So `mCone` is the full outer cone in degrees and `mSpread` is the angular width of the falloff band, also in degrees.
- **Ext lights' colour each frame:**
  - `mColor = mZoneIntensityBlend × mBaseLightColor` (0xc9bcd0 lines ~151–158; 0xc9d5f0 ~190–197);
  - `setup` sets `mBaseLightColor = mColor` (0xc9b930, 0xc9d320);
  - `mZoneIntensityBlend` fades between 0 and 1 with zone membership (`uPointLightExt::move`, 0xc9b980).
- **`uBlinkPointLight::move` (0xc9ed00):** when `mBlinkEnable`, `mBaseLightColor = mLightColor × clamp(min + amp + amp·sin(timer°), mBlinkIntensityMin, mBlinkIntensityMax)`. The `LightColor` property is backed by `mLightColor` (`setLightColor`, 0x1b08cd0).
- **`uDayNightPointLight::move` (0xd19ee0):** `mBaseLightColor = rate × blink × lerp(mLightColor, mNightColor, mDayNightBlendRate)`. Here `rate` comes from `cLightParamTimeCtrl::calcLightRate` when `mEnableTimeCtrl` is set. The scheduler's `mColor` (1,1,1 on 16 of the 19) is overwritten every frame.
- **Data values** (`sdl_units.txt`): colours reach 20 and spot `mCone` reaches 140°. These are HDR multipliers with no unit. Nothing in the code converts them to candela or lumen.

## 4. `CollisionEffSbc` (`_e` meshes)

**Verdict: holds. The `_e` meshes are the effect collision ("EFF", type 2).**

**Registration:** `aStage::loadStageResource` (0xb8d0) registers `mprScrSbc[i]` with `sCollision::registResource(type 1)` and `mprEffSbc[i]` with `type 2`, both `group 0, force, not movable`.

**The types and filters in DWARF** (`sCollisionExt`):
- the types: `COLLISION_TYPE_SCR = 1`, `COLLISION_TYPE_EFF = 2`;
- the EFF filters: `SHL` (shells, i.e. projectiles), `PHY` (physics), `SHADOW`, `ADHESION`, `SCR_HIT_EFF`, `WATER`, `NO_SPLASH`, `ADULTWALL`;
- the EFF surface attributes: `EFF_ATTR_0_SOIL`/`SAND`/`STONE`/`WOOD`/`METAL`/`GRASS`/`CARPET`/`ROCK`/`GRAVE`/`CLOTH`/`TREE`;
- the SCR filters: player/pawn/NPC/enemy/camera, ground/wall/slope/climb/water.

**Query sites** (`collision_type_callsites.json`): calls of `sCollision::Param::Param` and `setCollisionTarget` with an immediate `_type`:
- **type 2, 20 sites:**
  - projectiles: `uShlBase::update`/`isCollisionWall`, `uShlArrow`, `uShlLaser`, `uShlMeteo`, `uShlJob08Cs12Pad`;
  - aiming: `cPlActWpnBow::calcTargetPos`, `cpJob03::calcShotSpline`/`calcTargetLine`, `sLockOnManager::getShootTarget`/`getMagicTarget`;
  - AI sight: `cAISensorNode::searchSensorSubScr`;
  - effects and shadow: `sEffectExt::getGroundInfo`/`setWaterRippleEffect`, `uEffectExt::getShadowRate`;
  - character effects: `uHuman::updateWaterEff`/`effectCondistionFromScr`;
  - footstep sounds: `uSoundMotionSe::requestAttributeSe`.
- **type 1, 153 sites:** `uHuman` 18, wall climb 10, cameras (`cCamImpBase`) 9, cliff hang 7, …
- 174 sites pass `0x7FFFFFFF` (all types) and 5 pass a register. Neither is classified.
- **Layer name:** "effect collision" (projectiles, aiming, effects, surface material), beside "scroll collision" (movement and camera).

## 5. The archive an object unit loads from

**Verdict: correction. `mArcTagID` does not decide the archive, and the resource id is not the whole lookup.**

**The lookup chain:**
- `sOmManager::cOmArcLoader::move` (0x7fa650):
  - `snprintf(tag, "om%06d", mOmID)`;
  - `rArchiveListArray::convTagId` (0x642ef0) → `MtCRC::getCRC(name, 0xFFFFFFFF)` (0xd7e390). Its table entry [1] is 0x77073096, the standard reflected CRC-32 with no final xor, so this is jamcrc;
  - `sArchiveManager::isEnableArcTag` → `loadAlaFile` (0x7209e0, `"ala\\%02x"` of `tag & 0x7f`, from `convTargetTagtNo` 0x642f10);
  - `rArchiveListArray::searchListTag` (0x642f30, a binary search on `mTagId`);
  - `cArcLoaderBase::loadReqTag`.
- `sArchiveManager::getArchivePath` (0x720f30) returns the tag entry's `mpArcPath`.

**`mArcTagID` is unused for this:**
- IDA's member xrefs to `cOmParam::mArcTagID` are only `rOmParam::loadData` and `saveData`.
- `arctag_probe.py` → `arctag_probe.txt` reads it at record offset 287, in `loadData`'s order. Every one of the 1,943 records holds 0, and every `mTargetJntNo` is −1.
- The client docs' extractor reports 1148846080 (0x447A0000) for every record. That suggests the extractor's fields are shifted there, as the doc itself suspects.

**Measured** (`ala_all_om.py` → `ala_all_om.txt`):

| Om ids (1,943) | Count |
|---|---|
| Archive path `om\om<id>` | 1,739 |
| Archive path `armor\om6…` (`om600001`, `om602000`–`602012`, `om603003`/`603006`) | 17 |
| No tag | 187 |

For stage 200 (`ala_stage_om.txt`): 87 of 88 units resolve to `om\<name>`. `om511151` has no tag, which matches it having no archive.

**What the entries' node lists seem to be:** for `om502580` the node `(0xee3fcc55, 0x58a15856)` equals its `mrModel`. Across all records, `mrModel` is among the entry's nodes for 900 and not for 804, so the node list's meaning is **unproven**.

**Layout caveat:** the `.ala` layout used here was read from the files, not from DWARF: 24-byte entries from 0x10 (path offset, tag, 0, 0, node count, node offset).

## Rules for STAGE-EXPORT-1

1. **Object rotation:** build it from `angle` (radians) as Z first, then X, then Y. In column form `R = Ry(y)·Rx(x)·Rz(z)`; as a quaternion `q = qy ⊗ qx ⊗ qz`. MT is right-handed and Y-up with row vectors (`setPerspectiveFovRH`), so this maps straight into glTF's Y-up frame (cm → m). In Blender the mode is `'ZXY'`, not `'XYZ'`.
2. **NPC marks:** use only `angle.y` (yaw).
3. **Group offset:** when a record's group parameter has `mDataCommon & 0x10000000`, add `mPartsOffset` to the position. Until the explorer reads `.gpl`, mark such placements as partial.
4. **Water:** put `uSkyWaterModel` units (DTI 0x5fbf562b) in a `water` layer by class. Keep every `uScrBaseModel`, `md05` included, in scenery: no data field marks a backdrop.
5. **Shadow proxies:** take `uScrBaseModel` units whose `mDrawMode` lacks bit 2 (`8200` here) as non-drawn proxies, instead of the name rule (caveat in §2).
6. **Lights:** keep `mColor`/`mLightColor`/`mNightColor`, `mStart`, `mEnd`, `mCone`, `mSpread`, `mFalloff` and the blink, time and night parameters in extras, unchanged.
   - glTF `range = mEnd / 100` (m).
   - Spot `outerConeAngle = mCone/2`°, `innerConeAngle = (mCone − mSpread)/2`° (radians in glTF), clamped to glTF's limits.
   - Any glTF `intensity` is a display choice; label it as such.
   - Use `mLightColor` for BlinkPointLight and the day blend `mLightColor` for DayNightPointLight. Their scheduler `mColor` is overwritten at run time.
7. **Collision:** name the `_e` meshes "effect collision (projectiles, aiming, effects, surface material)" and the `_h` meshes "scroll collision (movement, camera)".
8. **Object archives:** resolve through the archive list:
   - tag = `jamcrc("om%06d")`;
   - file = `ala/<tag & 0x7f, 2 hex digits>.ala`;
   - find the tag's entry; its path names the archive.
   - Then find the resource by `mrModel` (`DTI << 32 | jamcrc(path)`) inside that archive.
   - Do not use `mArcTagID`, and do not build the archive name from the om id (17 ids live under `armor\`).

## Unverified
- What bit 0x2000 of `mDrawMode` means (set on 40 scenery units including `md05`). It does not single out `md05`.
- The shader's attenuation curve between `mStart` and `mEnd`.
- What the `.ala` node lists hold, and the `.ala` entry layout's field names.
- The probe's `uBlinkPointLight` `LightColor` table shows 4 position-like values (for example [4343, 12226, 19647]). This may be `sdl_probe.py` attributing a track to the wrong unit; I did not check it.
- The type-1/2 site counts cover only immediate `_type` arguments to two functions.

## Files
All under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/scene-evidence-1/`:
- the scripts and their outputs: `sdl_units.py`/`.txt`, `rotation_check.py`/`.txt`, `arctag_probe.py`/`.txt`, `ala_probe.py`/`.txt`, `ala_all_om.py`/`.txt`, `ala_stage_om.py`/`.txt`;
- `ida_anchors.py`, the helpers that wrote `anchors/`;
- `anchors/`: 78 files, about 517 KB in all: `.c` and `.asm` per function, plus `collision_type_callsites.json`.
- The private database copy is `C:/ddon-dwarf-reconstructor-rust/target/ida/scene_evidence_1/DDOORBIS.elf.i64`. It was never saved by me; the MCP worker may save it when it exits, which is harmless.
