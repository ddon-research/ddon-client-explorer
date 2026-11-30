# E4: the field tables against the client docs' class pages

The schema's field tables (`ddon-client-explorer fields`) against the class pages of the client
docs, both ways, by `docs-check`. Each disagreement gets the side the sources support: that side
is right, and the other side gets the item.

- **The command:** `ddon-client-explorer docs-check --docs D:/ddon-data-s2/docs --sources
  D:/ddon-data-s2`. It reads ddon-data-s2 at `c81532c0a`, with every class the schema reads at
  the explorer's main `c552c69` (E3C's classes merged).
- **The pages' structure:** a resource class's page lists its own members under ``### Fields of
  `T` ``, each nested type's under ``#### `T` ``, and a data class's page under `## Fields`. Each
  list is a table with `Offset`, `Field` and `Type` columns. The "Base chain" row and a nested
  type's "bases" line give its bases. The "Header" row names the reconstruction's header. No
  field is taken from prose.
- **What is compared:** a schema record is matched to the page type `class::record`, a base's
  `base::record`, `record`, or the one type whose last name is `record`. Its members come after
  its bases' members; a base whose page lists no fields (`cSetInfoCharacter`) is passed through
  to the next base its page's chain names, and a record whose own page lists none
  (`cSetInfoOmTreasureBox`) has its bases' members. A row is matched to a member by name. A row
  that reads a word of bit-fields, named by them joined with `:` (`frame:mode`,
  `disp:…:bridge`), matches the bit-fields at its DWARF offset. Failing that, a row is matched
  by DWARF's member offset under another name. The 21 XFS classes are left out: their table is
  the container's, and each file carries its own classes' layouts. A class whose module has no
  field table yet (rSoundStreamRequest) is left out and counted.
- **The sides:** with `--sources`, the header the page names decides a name, offset or type,
  since each member declaration carries DWARF's offset (`u32 mId;  // offset: 0x8`). An order
  difference sides with the schema. The schema's order is the load's read order, which the
  byte-for-byte round trip of every file proves. The page's table is in member order, so the
  page gets the item of stating the read order. A member no field fills sides with the schema
  only for an rTbl2 class whose every read names a member. Elsewhere a temporary, a setter, or
  another record's field, may fill it, and the load body decides. Those 92 rows, and the two
  records with no page, are resolved by hand below.

## E4C: after the schema's fixes and the pages' hand-written forms

The report below is E4's. E4C (037 B18) fixed the schema's side and taught `docs-check` the
forms the pages use by hand. Over ddon-data-s2 `88b929f32` (E4B's docs fixes), the command
went from 199 disagreements to 55:

| Kind | Before: schema, docs, unresolved | After: schema, docs, unresolved |
| --- | --- | --- |
| record missing | 0, 1, 0 | 0, 1, 0 |
| page only | 17, 0, 92 | 0, 0, 50 |
| order | 50, 0, 0 | 4, 0, 0 |
| type | 0, 39, 0 | 0, 0, 0 |

- **Types:** the bit-field rows give their widths (`u32 : 4`), `rSoundBank::Header::mMagic` is
  `s32`, and the rTbl2 generator types a read stored in a `bool` member as a bool
  (`cSpotItemData`).
- **Order:** rSoundRequest's `Element` lists `mpBank` and `mpPackage` in member order.
- **Names:** rEffectProvider's reads name the members they fill (`mpEffectList[0]`,
  `mEffectParam.mSetType`, `mInfo.mpEffectIndex`; `mpEffectElement:mEffectElementNum` for a list
  and its count). rMsgSet's group count is `mMsgData`.
- **The pages' forms:** a member whose Meaning begins "*Not in the file:*" (or whose Read is "not
  read") is no page-only disagreement. A layout page's Read column, chained by its "In the file"
  paragraph ("its own reads → `cSetInfoCoord`'s reads"), gives a record's read order. So does each
  table, paragraph or list of "Inner workings" that names the members in turn, where
  "`a` to `b`" is a range.
- **Left:** the 4 orders are the pages' items. rAttackParam's and rEventParam's statements name
  members by shorthand (`SpeedZ`, the `cOmList` entries), and cSetInfoOmDoor and
  cSetInfoOmOneWay lack `mQuestFlag` and `mQuestID`. `cCollNode` has no member list. The 50 page-only
  rows need the schema to tie a field of one record to the member of another that it fills
  (EFL_HEADER's and EAN_HEADER's fields to rEffectList's and rEffectAnim's members, rTexture's
  SHFACTOR, rScheduler's TRACKs, rSoundBank's element path, rObjCollision's three tables). Or
  they need the rTbl2 generator to follow a setter or a packing expression into the members
  (rOcdStatusParamRes's `set…()` 10, rMagicChantParam's `time` 3, rCharacterEditColorDef,
  rEmblemColorTable, rStageMap's `nArray`). rMaterial's 3 PS4 padding words and rZone's 11
  members of its byte body need their own rows.

## The 94 unresolved, read from the load bodies

The rows the command leaves unresolved, from each class's `load` or `loadData` in
`recompilation/src`. Of the 94, the sources side with the docs for 73 and with the schema for 21.

| Class | Members | The load | Sides with | The item |
| --- | --- | --- | --- | --- |
| rCharacterEditColorDef | `mUIColor` | `loadData` reads `r32`, `g32`, `b32` and `a32` into it | docs | schema: cite the member the four reads fill |
| rEmblemColorTable | `mColor` | `loadData` packs `rr`, `gg`, `bb` and `aa` into `mColor.rgba` | docs | schema: cite the member |
| rEmblemColorTable | `mColorNo` | not read | schema | docs: the member is not in the file |
| rEffectAnim | `mParamBuffSize`, `mSeqNum`, `mOptionFlag` | set from `EAN_HEADER`'s `ParamBuffSize`, `SeqNum` and `OptionFlag` (rEffectAnim.cpp 44-64) | docs | schema: tie the header's fields to the members |
| rEffectList | `mBaseFps`, `mListNum`, `mJointNum`, `mUnitGeneratorType`, `mUnitMoveType`, `mJointShare`, `mUnitGeneratorParamOffset`, `mUnitMoveParamOffset`, `mUnitJointParamOffset`, `mUnitParamOffset`, `mParamBuffSize` | copied from `EFL_HEADER` (rEffectList.cpp 64-76) | docs | schema: tie the header's fields to the members |
| rEffectList | `mJointIndexOffset` | computed, `ListNum * 16` | schema | docs: computed, not in the file |
| rEffectList | `mResourceInfo`, `mResourceInfoNum`, `mpSerialEffect`, `mEffectList0419`, `mEffectList161a` | not set from the header in `load` (`setupResourceInfo` and run time) | schema | docs: not in the file |
| rEffectProvider | `mInfo`; `EffectIndex::mpEffectElement`, `mEffectElementNum`; `EffectElement::mResourceType`, `mEffectType`, `mEffectParam`; `EffectMotSyncParam`'s nine other members; `EffectEventParam::mEventWorkNo`, `mEfcIndexNo`, `mEfcElementNo` | set by their setters from the reads (rEffectProvider.cpp 33-226: `setEffectElementNum`, `setResourceType`, `setMotionNo` at 190, `setEventWorkNo` at 219) | docs | schema: name each row by the member its setter fills (`ResourceType` is `mResourceType`) |
| rEffectProvider | `EffectElement::mpEffectList`, `mpEffect2D` | created from the element's 64-byte paths (rEffectProvider.cpp 66-86) | docs | schema: tie the paths to the members |
| rEffectProvider | `EffectElement::mEffectReleaseVer` | read into the temporary `ReleaseVer` (line 64), never stored | schema | docs: the release version is the file's, not the member's |
| rEffectProvider | `EffectMotSyncParam::__Reserve__` | not read | schema | docs: not in the file |
| rLayout | `cSetInfoNpc::mFsmResource` | the load reads the string into `mFilePath` (cSetInfoNpc.cpp 79-80); the save writes `mFsmResource.getName()` (line 187) | schema | docs: the load fills `mFilePath`, the save writes the string from `mFsmResource` |
| rLayout | `cSetInfoOmGather::mEnemyGroupNo` | not read by `cSetInfoOmGather::load` (cSetInfoOm.cpp 2092); copied from another set-info at line 2187 | schema | docs: not in the file |
| rMagicChantParam | `mChantTime_Gi`, `mChant2Time_Gi`, `mCustomChantTime_Gi` | set by `setChantTime`, `setChant2Time` and `setCustomChantTime` from the reads the schema names `time` (rMagicChantParam.cpp 37-47, rMagicChantParam.h 157-193) | docs | schema: name the `time` rows by the members their setters fill |
| rMaterial | `HEADER::padding1`, `MATERIAL_INFO::padding`, `TEXTURE_INFO::padding` | the load reads the whole block, so the PS4 file holds these words; the PC build has none | docs | schema: a row for each PS4 padding word |
| rMsgSet | `cMsgGroup::mMsgData` | the group's messages, a count and the `cMsgData` records | docs | schema: name the `message count` row by `mMsgData` |
| rObjCollision | `mpCollIndex`, `mpCollNode`, `mpAttackParam` | created in `load` and filled by each one's `loadRoot` from the file (rObjCollision.cpp 64-86) | docs | schema: tie the embedded tables to the members |
| rOcdStatusParamRes | `mEndurance`, `mActiveTime`, `mCureValue`, `mFreeParam0`, `mFreeParam1` and their five `…CheatCheck` copies | each setter stores its read in the member and its copy (rOcdParam.cpp 45-54, cOcdParamRes.cpp 154-177) | docs | schema: name the `setEndurance()` rows by the members the setters fill |
| rScheduler | `HEADER::track` | the `TRACK` records the schema reads after the header are this array | docs | schema: tie the `TRACK` records to `HEADER::track` |
| rSoundBank | `Element::mpSource` | created from the element's path and `mDTIID` (rSoundBank.cpp 69) | docs | schema: tie the path to the member |
| rStageMap | `cStageMap::mParamList` | the list the generator names by its count's temporary `nArray` | docs | schema: name the list by its member |
| rTexture | `mSHFactor` | read when the header's flag says so (rTexture.cpp 56) | docs | schema: cite the SH factor's member |
| rTexture | `mOrgWidth`, `mOrgHeight`, `mOrgDepth`, `mOrgInvWidth`, `mOrgInvHeight`, `mDetailBias` | computed from the header (rTexture.cpp 50-93) | schema | docs: computed, not in the file |
| rTexture | `mpTexture`, `mbStream`, `mStreamLv` | run time | schema | docs: not in the file |
| rZone | `mpLayoutElements`, `mLayoutElementsNum`, `mGlobalLayoutIndexArrayNum`, `mpGlobalLayoutIndexArray`, `mContentsPool`, `mpUniqueIDTable`, `mUniqueIDTableNum`, `mpGroupManagerArray`, `mGroupManagerArrayNum`, `mpGrid`, `mpGridRegisterInfo` | sized by the memory header and read from the body (rZone.cpp 63-89, `cMemoryHeader::load` at 461) | docs | schema: type the body it keeps as bytes |
| rZone | `mCategoryVersion` | not read | schema | docs: not in the file |
| rCollGeom, rRegionBreakInfo | their records | no page, so no header to read | docs | docs: a page for the class |

## E3B's five

E3B found five disagreements by hand (037 B12). Two are in the tables: rMsgSet's group read
order (`order`, `cMsgGroup`) and rEffectList's header fields (`record missing`, `EFL_HEADER`). The
other three are in the pages' prose and the files' values, which no table holds, so they stay
filed by hand. They are rSoundBank's 64-byte path, rSoundSourceMSADPCM's `tIME` and `ver.`
chunks, and rSoundRequest's absent table.

## E3C's prose disagreements

E3C's classes (rMaterial, rModel, rLayout, rZone, rScheduler, rDDOModelMontage,
rEffectProvider, rMotionList, rObjCollision) found these in the pages' prose, which no table
holds. Each sides with the explorer, whose reader round-trips every file byte for byte, and the
docs get the item.

- **PC record sizes:** the docs give only the PS4 sizes. The PC and PS4 sizes are rModel's
  `MODEL_HDR` 0x80 and 0xa0 and `PRIMITIVE_INFO` 0x30 and 0x38; rMaterial's `HEADER` 0x1c and
  0x28, `TEXTURE_INFO` 0x4c, `MATERIAL_INFO` 0x3c and `STATE` 0xc and 0x18; rScheduler's
  `HEADER` 0x18 and `TRACK` 0x20 and 0x30; rDDOModelMontage's `HEADER` 0x44 and 0x68.
- **rMaterial:** the page omits the LUT texture entries (`dti` 0), whose union holds a lookup
  table's curve where a texture's holds its path.
- **Texture paths:** the bytes after a path's NUL are the tool's fill (0xcd in most files), and
  a round trip keeps them.
- **rLayout's pages:**
  - cSetInfoOmOldDoor's *Read* column hides three interleaved rounds of `mKind`, `mGroup` and
    `mID`;
  - cSetInfoOmWall's `mNavOBB` leaves out reads 2 to 5;
  - cSetInfoOmDoor lacks `mQuestFlag`;
  - cSetInfoOmOneWay lacks `mQuestID`;
  - cSetInfoOmRange's load is a stub, so its fields come from its save.
- **rEffectProvider:** its save writes each path with `writeData(const char*)`, while its load
  reads `readData(r, path, 64)`; the page says the save "writes the same".
- **rZone:** the page says 2,742 of the 3,141 files load and the other 399 read past their end;
  all 3,141 round-trip in the explorer.

## Counts

| | |
| --- | --- |
| Classes compared | 176 |
| Of them with a page of their own | 174 |
| XFS classes left out (each file carries its classes) | 21 |
| Classes with no field table yet, left out | 1 rSoundStreamRequest |
| Fields matched to a page member | 2880 |
| Fields of the file alone | 464 |
| Class pages parsed | 710 |
| Class pages unparsed | 0 |
| Disagreements | 202 |
| The sources side with the schema | 74 |
| The sources side with the docs | 34 |
| Unresolved | 94 |

| Kind | Schema | Docs | Unresolved |
| --- | --- | --- | --- |
| no page | 2 | 0 | 0 |
| record missing | 5 | 1 | 2 |
| page only | 17 | 0 | 92 |
| order | 50 | 0 | 0 |
| type | 0 | 33 | 0 |

## Disagreements

### rAIPawnOrder

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| order | `cAIPawnOrderParam` | mID, mOrderType, mOrderGroup, mOrderCategory, mEnableFrame, mOrderAttrFlag, mOrderSpID, mOrderAttrActID, mOrderAttrActGroup, mActionCancelFlag | mID, mOrderType, mOrderGroup, mOrderCategory, mEnableFrame, mOrderSpID, mOrderAttrFlag, mOrderAttrActID, mOrderAttrActGroup, mActionCancelFlag | schema |

### rAreaMasterSpotDetailData

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| type | `cSpotItemData` | `mIsFeature`: `u8` | `bool` | docs |
| type | `cSpotItemData` | `mIsCannotPawnTake`: `u8` | `bool` | docs |

### rAttackParam

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| page only | `cAttackParam` | no field fills it | `mFlag2` at 0x11c (`u32`) | schema |
| order | `cAttackParam` | mIndex, mPhysAttack2, mPhysAttackRate, mAttackType2, mWeaponBadStatusRate, mIsPhysAttackOnly, mMgcAttack2, mMgcAttackRate, mElementType2, mElement, mShrinkRate, mShrinkType2, mBlowRate, mBlowType2, mDownRate, mShakesRate, mClimbAttackFlag2, mClimbBonusRate, mClimbBonusRateShrink, mClimbBonusRateBlow, mClimbBonusRateShake, mClimbBonusRateDown, mHpUp, mHpUpRate, mStaminaUp, mStaminaUpRate, mSPReactionType2, mWindReactionLv2, mWindReactionSpeedZ, mWindReactionAccelerateZ, mWindReactionSpeedY, mWindReactionGravityY, mRangeType2, mAttackID, mWork2, mHitStopTime, mHitSlowRate, mHitStopFlag2, mDamageAngle, mDamageFlag, mGroundShrinkLv2, mGroundShrinkSpeedZ, mGroundShrinkAccelerateZ, mGroundShrinkSpeedY, mGroundShrinkGravityY, mAirShrinkLv2, mAirShrinkSpeedZ, mAirShrinkAccelerateZ, mAirShrinkSpeedY, mAirShrinkGravityY, mGroundBlowLv2, mGroundBlowSpeedZ, mGroundBlowAccelerateZ, mGroundBlowSpeedY, mGroundBlowGravityY, mAirBlowLv2, mAirBlowSpeedZ, mAirBlowAccelerateZ, mAirBlowSpeedY, mAirBlowGravityY, mBadOcdUID_1, mOcdEndurance_1, mBadOcdUID_2, mOcdEndurance_2, mBadOcdUID_3, mOcdEndurance_3, mBadOcdUID_4, mOcdEndurance_4, mBadOcdUID_5, mOcdEndurance_5, mGoodStatusFlag, mBadStatusFlag2, mGuardAngle, mGuardFlag2, mGuardActionRate, mGuardDefence2, mGuardAttackerReaction2, mMultiHit, mMultiHitResetTime2, mHitCollisionFlag2, mEffectType2, mEffectAngle2, mEffectFlag2, mSeType2, mSeSize2, mWepCategory2, mSeFlag2, mFlag3, mCatchType, mCatchFlag2, mCorePointDispTime2, mAbilityAttackFlag, mFreeBit, mDamageMin2 | mIndex, mPhysAttack2, mPhysAttackRate, mAttackType2, mElementType2, mMgcAttack2, mWeaponBadStatusRate, mMgcAttackRate, mElement, mShrinkRate, mShrinkType2, mBlowType2, mClimbAttackFlag2, mSPReactionType2, mBlowRate, mDownRate, mShakesRate, mClimbBonusRate, mClimbBonusRateShrink, mClimbBonusRateBlow, mClimbBonusRateShake, mClimbBonusRateDown, mHpUp, mHpUpRate, mStaminaUp, mStaminaUpRate, mWindReactionLv2, mRangeType2, mGroundShrinkLv2, mHitStopFlag2, mWindReactionSpeedZ, mWindReactionAccelerateZ, mWindReactionSpeedY, mWindReactionGravityY, mWork2, mAttackID, mHitStopTime, mHitSlowRate, mDamageAngle, mDamageFlag, mGroundShrinkSpeedZ, mGroundShrinkAccelerateZ, mGroundShrinkSpeedY, mGroundShrinkGravityY, mAirShrinkLv2, mGroundBlowLv2, mAirBlowLv2, mCatchFlag2, mAirShrinkSpeedZ, mAirShrinkAccelerateZ, mAirShrinkSpeedY, mAirShrinkGravityY, mGroundBlowSpeedZ, mGroundBlowAccelerateZ, mGroundBlowSpeedY, mGroundBlowGravityY, mAirBlowSpeedZ, mAirBlowAccelerateZ, mAirBlowSpeedY, mAirBlowGravityY, mBadOcdUID_1, mBadOcdUID_2, mBadOcdUID_3, mBadOcdUID_4, mBadOcdUID_5, mGoodStatusFlag, mOcdEndurance_2, mOcdEndurance_1, mOcdEndurance_3, mOcdEndurance_4, mOcdEndurance_5, mGuardDefence2, mGuardFlag2, mGuardAttackerReaction2, mMultiHitResetTime2, mGuardAngle, mGuardActionRate, mHitCollisionFlag2, mEffectFlag2, mEffectType2, mEffectAngle2, mSeType2, mSeSize2, mWepCategory2, mCatchType, mSeFlag2, mFlag3, mCorePointDispTime2, mDamageMin2, mAbilityAttackFlag, mBadStatusFlag2, mFreeBit, mIsPhysAttackOnly, mMultiHit | schema |

### rCatchInfoParam

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| order | `cCatchInfoParam` | mCatchType, mCatchActionTblNo, mIsConst, mRevAdjust, mConstScaleOff, mConstJointNo, mLoopTimer, mLeverGachaPoint, mIsCheckSlaveDist, mCheckSlaveDist | mCatchType, mCatchActionTblNo, mIsConst, mRevAdjust, mConstScaleOff, mIsCheckSlaveDist, mCheckSlaveDist, mConstJointNo, mLoopTimer, mLeverGachaPoint | schema |

### rCharacterEditColorDef

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| page only | `cCharacterEditColorDef` | no field fills it | `mUIColor` at 0x30 (`MtColor`) | unresolved |

### rChildRegionStatusParam

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| order | `cChildRegionStatusParam` | mNo, mShrinkAdj, mBlowAdj, mDownAdj, mOcdAdj, mRageShrinkAdj, mShakeAdjShake, mHitStopAdj, mHitSlowAdj, mHitStopDefenceAttr, mSurface, mIsClimbBonus, mIsDownWeakRegion, mCorePointType, mCorePointID, mCoreJointNo, mCoreJointOffset, mCoreEpvIndex, mCoreEpvElementNo | mNo, mShrinkAdj, mBlowAdj, mDownAdj, mRageShrinkAdj, mOcdAdj, mShakeAdjShake, mHitStopAdj, mHitSlowAdj, mHitStopDefenceAttr, mCorePointType, mCorePointID, mCoreJointNo, mCoreJointOffset, mCoreEpvIndex, mCoreEpvElementNo, mSurface, mIsClimbBonus, mIsDownWeakRegion | schema |

### rChildRegionStatusParamList

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| order | `cChildRegionStatusParamList` | mpChildRegion, mStatusNo, mStatusType, mStatusPrio | mStatusNo, mStatusType, mStatusPrio, mpChildRegion | schema |

### rCollGeom

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| no page | `rCollGeom` | reads its files | absent | schema |
| record missing | `cCollGeom` | members mShape, mOption, mScaleOption, mPriority, mLayer, mDmy0, mIndex, mJnt0, mJnt1, mRegionNo, mRangeCheckBaseJnt, mRadius, mAngle0.x, mAngle0.y, mAngle1.x, mAngle1.y, mOffset0, mOffset1, mExtent, mIsUseData | no member list | unresolved |

### rCollIndex

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| record missing | `cCollIndex` | members mNode, mAttack, mLinkID, mLinkTop | no member list | schema |

### rEffectAnim

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| record missing | `EAN_HEADER` | members Magic, Version, ParamBuffSize, SeqNum, OptionFlag | no member list | schema |
| page only | `rEffectAnim` | no field fills it | `mParamBuffSize` at 0x70 (`u32`) | unresolved |
| page only | `rEffectAnim` | no field fills it | `mSeqNum` at 0x74 (`u32 : 24`) | unresolved |
| page only | `rEffectAnim` | no field fills it | `mOptionFlag` at 0x74 (`u32 : 8`) | unresolved |

### rEffectList

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| record missing | `EFL_HEADER` | members Magic, Version, ParamBuffSize, BaseFps, ListNum, JointNum, UnitGeneratorType, UnitMoveType, JointShare, EFLHeader0415, EFLHeader1616, EFLHeader3218, EFLHeader321c, UnitGeneratorParamOffset, UnitMoveParamOffset, UnitJointParamOffset, UnitParamOffset | no member list | schema |
| page only | `rEffectList` | no field fills it | `mBaseFps` at 0x70 (`f32`) | unresolved |
| page only | `rEffectList` | no field fills it | `mParamBuffSize` at 0x80 (`u32`) | unresolved |
| page only | `rEffectList` | no field fills it | `mResourceInfo` at 0x88 (`rEffectList::ResourceInfo*`) | unresolved |
| page only | `rEffectList` | no field fills it | `mListNum` at 0x90 (`u32 : 16`) | unresolved |
| page only | `rEffectList` | no field fills it | `mJointNum` at 0x90 (`u32 : 16`) | unresolved |
| page only | `rEffectList` | no field fills it | `mResourceInfoNum` at 0x94 (`u32 : 16`) | unresolved |
| page only | `rEffectList` | no field fills it | `mJointIndexOffset` at 0x94 (`u32 : 16`) | unresolved |
| page only | `rEffectList` | no field fills it | `mUnitGeneratorType` at 0x98 (`u32 : 4`) | unresolved |
| page only | `rEffectList` | no field fills it | `mUnitMoveType` at 0x98 (`u32 : 4`) | unresolved |
| page only | `rEffectList` | no field fills it | `mJointShare` at 0x98 (`u32 : 4`) | unresolved |
| page only | `rEffectList` | no field fills it | `mEffectList0419` at 0x98 (`u32 : 4`) | unresolved |
| page only | `rEffectList` | no field fills it | `mEffectList161a` at 0x98 (`u32 : 16`) | unresolved |
| page only | `rEffectList` | no field fills it | `mpSerialEffect` at 0xa0 (`rEffectList*`) | unresolved |
| page only | `rEffectList` | no field fills it | `mUnitGeneratorParamOffset` at 0xa8 (`u32`) | unresolved |
| page only | `rEffectList` | no field fills it | `mUnitMoveParamOffset` at 0xac (`u32`) | unresolved |
| page only | `rEffectList` | no field fills it | `mUnitJointParamOffset` at 0xb0 (`u32`) | unresolved |
| page only | `rEffectList` | no field fills it | `mUnitParamOffset` at 0xb4 (`u32`) | unresolved |

### rEffectProvider

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| page only | `rEffectProvider` | no field fills it | `mInfo` at 0x70 (`rEffectProvider::INFO_PROV`) | unresolved |
| page only | `rEffectProvider::EffectElement` | no field fills it | `mpEffectList` at 0x8 (`rEffectList* [8]`) | unresolved |
| page only | `rEffectProvider::EffectElement` | no field fills it | `mpEffect2D` at 0x48 (`rEffect2D* [1]`) | unresolved |
| page only | `rEffectProvider::EffectElement` | no field fills it | `mEffectReleaseVer` at 0x50 (`u32`) | unresolved |
| page only | `rEffectProvider::EffectElement` | no field fills it | `mResourceType` at 0x54 (`u32`) | unresolved |
| page only | `rEffectProvider::EffectElement` | no field fills it | `mEffectType` at 0x58 (`u32`) | unresolved |
| page only | `rEffectProvider::EffectElement` | no field fills it | `mEffectParam` at 0x60 (`rEffectProvider::EffectParam`) | unresolved |
| page only | `rEffectProvider::EffectEventParam` | no field fills it | `mEventWorkNo` at 0x8 (`u32`) | unresolved |
| page only | `rEffectProvider::EffectEventParam` | no field fills it | `mEfcIndexNo` at 0xc (`u32`) | unresolved |
| page only | `rEffectProvider::EffectEventParam` | no field fills it | `mEfcElementNo` at 0x10 (`u32`) | unresolved |
| page only | `rEffectProvider::EffectIndex` | no field fills it | `mpEffectElement` at 0x8 (`rEffectProvider::EffectElement*`) | unresolved |
| page only | `rEffectProvider::EffectIndex` | no field fills it | `mEffectElementNum` at 0x10 (`u32`) | unresolved |
| page only | `rEffectProvider::EffectMotSyncParam` | no field fills it | `mMotionNo` at 0x8 (`u32`) | unresolved |
| page only | `rEffectProvider::EffectMotSyncParam` | no field fills it | `mBlendIndex` at 0xc (`u32`) | unresolved |
| page only | `rEffectProvider::EffectMotSyncParam` | no field fills it | `mStartFrame` at 0x10 (`f32`) | unresolved |
| page only | `rEffectProvider::EffectMotSyncParam` | no field fills it | `mEndFrame` at 0x14 (`f32`) | unresolved |
| page only | `rEffectProvider::EffectMotSyncParam` | no field fills it | `mInterval` at 0x18 (`f32`) | unresolved |
| page only | `rEffectProvider::EffectMotSyncParam` | no field fills it | `mLeaveFlag` at 0x1c (`u32 : 1`) | unresolved |
| page only | `rEffectProvider::EffectMotSyncParam` | no field fills it | `mSetOnceFlag` at 0x1c (`u32 : 1`) | unresolved |
| page only | `rEffectProvider::EffectMotSyncParam` | no field fills it | `__Reserve__` at 0x1c (`u32 : 30`) | unresolved |
| page only | `rEffectProvider::EffectMotSyncParam` | no field fills it | `mEfcIndexNo` at 0x20 (`u32`) | unresolved |
| page only | `rEffectProvider::EffectMotSyncParam` | no field fills it | `mEfcElementNo` at 0x24 (`u32`) | unresolved |

### rEmSoundTable

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| order | `cEmSoundTable` | mIdx, mSoundResNo, mSoundNo, mAttachFlag, mRequestType, mBoneNo, mOffsetPos, mDieIsNoCall | mIdx, mDieIsNoCall, mSoundResNo, mSoundNo, mAttachFlag, mRequestType, mBoneNo, mOffsetPos | schema |

### rEmblemColorTable

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| page only | `cEmblemColorTable` | no field fills it | `mColorNo` at 0x8 (`u32`) | unresolved |
| page only | `cEmblemColorTable` | no field fills it | `mColor` at 0xc (`MtColor`) | unresolved |

### rEnemyLocalEst

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| order | `cEnemyLocalEstTable` | mIdx, mBitNo, mStatus, mCheckBit, mPlayAlways, mControlType, mControlIndex, mBitContrlCommand, mSetUpOff | mIdx, mSetUpOff, mStatus, mBitNo, mCheckBit, mPlayAlways, mControlType, mControlIndex, mBitContrlCommand | schema |

### rEnemyLocalShelTable

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| order | `cEnemyLocalShelTable` | mIdx, mShellNo, mDieIsNoCall, mSyncFlagMax32 | mIdx, mShellNo, mSyncFlagMax32, mDieIsNoCall | schema |

### rEnemyReactResEx

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| order | `rEnemyReactResEx` | mOverallConditionsType, mOverallConditions0, mOverallConditions1, mOverallConditionsReverse, mOverallConditionsBitMode, mWhereNoRev, mPlayTypeGuard, mPlayTypeNamed, mPlayTypeAnger, mPlayTypeNanteki, mPlayTypeYojinoboriAttack, mPlayTypeHP, mPlayTypeHPParamReverse, mPlayTypeUseSeq, mPlayTypeUseSeqWorkNo, mPlayTypeSeqNo, mPlayTypeSeqWorkNo, mResetTypeBlow, mResetTypeBlowCount, mResetTypeShrink, mResetTypeShrinkCount, mResetTypeDown, mResetTypeDownCount, mResetType, mFResetParam, mUResetParam, mResultThinkTable, mResultThinkTableNo, mResultThinkTableActionGet, mResultAction, mResultActionNo, mOverallConditionsBit | mOverallConditionsType, mOverallConditions0, mOverallConditions1, mOverallConditionsBit, mOverallConditionsBitMode, mOverallConditionsReverse, mWhereNoRev, mPlayTypeHP, mPlayTypeHPParamReverse, mPlayTypeUseSeq, mPlayTypeUseSeqWorkNo, mPlayTypeSeqNo, mPlayTypeSeqWorkNo, mPlayTypeGuard, mPlayTypeNamed, mPlayTypeAnger, mPlayTypeNanteki, mPlayTypeYojinoboriAttack, mResetTypeBlow, mResetTypeBlowCount, mResetTypeShrink, mResetTypeShrinkCount, mResetTypeDown, mResetTypeDownCount, mResetType, mFResetParam, mUResetParam, mResultThinkTable, mResultThinkTableNo, mResultThinkTableActionGet, mResultAction, mResultActionNo | schema |

### rEnemyStatusChange

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| order | `cEnemyStatusChange` | mGroupNo, mGroupSubNo, mNextGroupSubNo, mNextGroupSubOneGo, mSelectNo, mType, mRepeatSetting, mChangeStatus, mSystemParamWait, mBitContrlCommand, mTypeReverse | mGroupNo, mGroupSubNo, mNextGroupSubNo, mNextGroupSubOneGo, mType, mTypeReverse, mRepeatSetting, mChangeStatus, mSelectNo, mSystemParamWait, mBitContrlCommand | schema |

### rErosionRegion

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| page only | `cErosionRegionRes` | no field fills it | `mRegeneratePriority` at 0xc (`s32`) | schema |

### rEventParam

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| page only | `cEventParam` | no field fills it | `mVersion` at 0x4c (`u32`) | schema |
| order | `cEventParam` | mType, mStage, mEvNo, mFlag, mFname, mQuestId, mLightCtrl, mStartFadeType, mEndFadeType, mSubMixerBefore, mSubMixerAfter, mOmAQCScale, mOmList | mType, mStage, mEvNo, mFlag, mFname, mQuestId, mLightCtrl, mStartFadeType, mEndFadeType, mSubMixerBefore, mSubMixerAfter, mOmList, mOmAQCScale | schema |

### rFurnitureLayout

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| order | `cFurnitureLayout` | mID, mIsRemovable, mGroupId, mGmdIdx, mSortNo | mID, mGroupId, mIsRemovable, mSortNo, mGmdIdx | schema |

### rHumanEnemyParam

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| order | `cHumanEnemyParam` | mLv_pri, mMaxHp, mAtk_pri, mWepAtk, mDef_pri, mMAtk_pri, mWepMAtk, mMDef_pri, mStrength_pri, mStanPower_pri, mConstitution_pri, mFireResist_pri, mIceResist_pri, mThunderResist_pri, mHolyResist_pri, mDarkResist_pri, mSpreadResist_pri, mFreezeResist_pri, mShockResist_pri, mAbsorbResist_pri, mDarkElmResist_pri, mPoisonResist_pri, mSlowResist_pri, mSleepResist_pri, mStunResist_pri, mWetResist_pri, mOilResist_pri, mSealResist_pri, mCurseResist_pri, mSoftResist_pri, mStoneResist_pri, mGoldResist_pri, mFireReduceResist_pri, mIceReduceResist_pri, mThunderReduceResist_pri, mHolyReduceResist_pri, mDarkReduceResist_pri, mAtkDownResist_pri, mDefDownResist_pri, mMAtkDownResist_pri, mMDefDownResist_pri, mGuardDef, mReturnTerritoryContTime, mBeardownEffective, mGuardCounterCnt, mErosionResist_pri, mItemSealResist_pri | mLv_pri, mAtk_pri, mDef_pri, mMAtk_pri, mMDef_pri, mStrength_pri, mStanPower_pri, mConstitution_pri, mFireResist_pri, mIceResist_pri, mThunderResist_pri, mHolyResist_pri, mDarkResist_pri, mSpreadResist_pri, mFreezeResist_pri, mShockResist_pri, mAbsorbResist_pri, mDarkElmResist_pri, mPoisonResist_pri, mSlowResist_pri, mSleepResist_pri, mStunResist_pri, mWetResist_pri, mOilResist_pri, mSealResist_pri, mCurseResist_pri, mSoftResist_pri, mStoneResist_pri, mGoldResist_pri, mFireReduceResist_pri, mIceReduceResist_pri, mThunderReduceResist_pri, mHolyReduceResist_pri, mDarkReduceResist_pri, mAtkDownResist_pri, mDefDownResist_pri, mMAtkDownResist_pri, mMDefDownResist_pri, mErosionResist_pri, mItemSealResist_pri, mMaxHp, mGuardDef, mWepAtk, mWepMAtk, mGuardCounterCnt, mReturnTerritoryContTime, mBeardownEffective | schema |

### rJumpParamTbl

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| page only | `cJumpParam` | no field fills it | `mComment` at 0x28 (`MtString`) | schema |

### rKeyConfigTextTable

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| page only | `nKeyConfigTextTable::cKeyText` | no field fills it | `mSerialNumber` at 0x18 (`u32`) | schema |
| page only | `nKeyConfigTextTable::cKeyText` | no field fills it | `mCustomSortNo` at 0x1c (`u32`) | schema |

### rKeyCustomParam

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| order | `cKeyCustomParam` | mKbc, mOverlapGroup, mGmdId, mKbmFlags, mKey, mBtn, mPadFlags, mPad, mPadFlags2, mPad2 | mKbc, mOverlapGroup, mGmdId, mKbmFlags, mKey, mBtn, mPadFlags, mPadFlags2, mPad, mPad2 | schema |

### rLayout

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| page only | `cSetInfoNpc` | no field fills it | `mFsmResource` at 0x50 (`cFSMRelate`) | unresolved |
| page only | `cSetInfoOmGather` | no field fills it | `mEnemyGroupNo` at 0x7a (`s16`) | unresolved |
| order | `cSetInfoEnemy` | mGroup, mPresetKind, mEmReactNo, mSubGroupNo, mReturnPoint2nd, mName, mUnitID, mPosition, mAngle, mScale, mAreaHitNo | mName, mPosition, mAngle, mScale, mUnitID, mAreaHitNo, mPresetKind, mGroup, mEmReactNo, mSubGroupNo, mReturnPoint2nd | schema |
| order | `cSetInfoGeneralPoint` | mName, mUnitID, mPosition, mAngle, mScale, mAreaHitNo, mRadius, mObjectID, mGroup | mName, mPosition, mAngle, mScale, mUnitID, mAreaHitNo, mRadius, mObjectID, mGroup | schema |
| order | `cSetInfoNpc` | mNpcId, mFilePath, mIsCommunicate, mClothType, mDefNPCMotCategory, mDefNPCMotNo, mThinkIndex, mJobLv, mLantern, mDisableScrAdj, mDisableLedgerFinger, mIsForceListTalk, mIsAttand, mDisableTouchAction, mDispElseQuestTalk, mName, mUnitID, mPosition, mAngle, mScale, mAreaHitNo | mName, mPosition, mAngle, mScale, mUnitID, mAreaHitNo, mNpcId, mFilePath, mIsCommunicate, mClothType, mDefNPCMotCategory, mDefNPCMotNo, mLantern, mThinkIndex, mJobLv, mDisableScrAdj, mDisableLedgerFinger, mIsForceListTalk, mIsAttand, mDisableTouchAction, mDispElseQuestTalk | schema |
| order | `cSetInfoOm` | mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mName, mUnitID, mPosition, mAngle, mScale, mAreaHitNo | mName, mPosition, mAngle, mScale, mUnitID, mAreaHitNo, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest | schema |
| order | `cSetInfoOmBadStatus` | mBadRadius, mBadHeight, mBadPos, mBreakHitNum, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mName, mUnitID, mPosition, mAngle, mScale, mAreaHitNo | mName, mPosition, mAngle, mScale, mUnitID, mAreaHitNo, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mBadRadius, mBadHeight, mBadPos, mBreakHitNum | schema |
| order | `cSetInfoOmBlock` | mQuestID, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mName, mUnitID, mPosition, mAngle, mScale, mAreaHitNo | mName, mPosition, mAngle, mScale, mUnitID, mAreaHitNo, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mQuestID | schema |
| order | `cSetInfoOmBoard` | mBoardID, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mName, mUnitID, mPosition, mAngle, mScale, mAreaHitNo | mName, mPosition, mAngle, mScale, mUnitID, mAreaHitNo, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mBoardID | schema |
| order | `cSetInfoOmBowlOfLife` | mbWaitBowlOfLife, mbFullBowlOfLife, mbSetEM, mbInvisible, mIsQuest, mQuestId, mKind, mGroup, mID, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mName, mUnitID, mPosition, mAngle, mScale, mAreaHitNo | mName, mPosition, mAngle, mScale, mUnitID, mAreaHitNo, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mbWaitBowlOfLife, mbFullBowlOfLife, mbSetEM, mbInvisible, mIsQuest, mQuestId, mKind, mGroup, mID | schema |
| order | `cSetInfoOmBreakTarget` | mBreakHitNum, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mName, mUnitID, mPosition, mAngle, mScale, mAreaHitNo | mName, mPosition, mAngle, mScale, mUnitID, mAreaHitNo, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mBreakHitNum | schema |
| order | `cSetInfoOmCtrl` | mKeyItemNo, mIsQuest, mQuestId, mAddGroupNo, mAddSubGroupNo, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mName, mUnitID, mPosition, mAngle, mScale, mAreaHitNo | mName, mPosition, mAngle, mScale, mUnitID, mAreaHitNo, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mKeyItemNo, mIsQuest, mQuestId, mAddGroupNo, mAddSubGroupNo | schema |
| order | `cSetInfoOmDoor` | mbPRT, mPRTPos, mPRTScale, mTextType, mTextQuestNo, mTextNo, mQuestID, mQuestFlag, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mName, mUnitID, mPosition, mAngle, mScale, mAreaHitNo | mName, mPosition, mAngle, mScale, mUnitID, mAreaHitNo, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mQuestFlag, mIsNoSbc, mIsMyQuest, mbPRT, mPRTPos, mPRTScale, mTextType, mTextQuestNo, mTextNo, mQuestID | schema |
| order | `cSetInfoOmElfSW` | mPLCount, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mName, mUnitID, mPosition, mAngle, mScale, mAreaHitNo | mName, mPosition, mAngle, mScale, mUnitID, mAreaHitNo, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mPLCount | schema |
| order | `cSetInfoOmEx` | mQuestID, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mName, mUnitID, mPosition, mAngle, mScale, mAreaHitNo | mName, mPosition, mAngle, mScale, mUnitID, mAreaHitNo, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mQuestID | schema |
| order | `cSetInfoOmFall` | mFallHeight, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mName, mUnitID, mPosition, mAngle, mScale, mAreaHitNo | mName, mPosition, mAngle, mScale, mUnitID, mAreaHitNo, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mFallHeight | schema |
| order | `cSetInfoOmGather` | mItemListID, mGatheringType, mIsGatherEnemy, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mName, mUnitID, mPosition, mAngle, mScale, mAreaHitNo | mName, mPosition, mAngle, mScale, mUnitID, mAreaHitNo, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mItemListID, mGatheringType, mIsGatherEnemy | schema |
| order | `cSetInfoOmHakuryuu` | mStoneLevel, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mName, mUnitID, mPosition, mAngle, mScale, mAreaHitNo | mName, mPosition, mAngle, mScale, mUnitID, mAreaHitNo, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mStoneLevel | schema |
| order | `cSetInfoOmHeal` | mHealType, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mName, mUnitID, mPosition, mAngle, mScale, mAreaHitNo | mName, mPosition, mAngle, mScale, mUnitID, mAreaHitNo, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mHealType | schema |
| order | `cSetInfoOmLadder` | mHeight, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mName, mUnitID, mPosition, mAngle, mScale, mAreaHitNo | mName, mPosition, mAngle, mScale, mUnitID, mAreaHitNo, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mHeight | schema |
| order | `cSetInfoOmLever` | mbReqLever, mCamEvNo, mFSMCamEv, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mName, mUnitID, mPosition, mAngle, mScale, mAreaHitNo | mName, mPosition, mAngle, mScale, mUnitID, mAreaHitNo, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mbReqLever, mCamEvNo, mFSMCamEv | schema |
| order | `cSetInfoOmNav` | mNavOBBExtent, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mName, mUnitID, mPosition, mAngle, mScale, mAreaHitNo | mName, mPosition, mAngle, mScale, mUnitID, mAreaHitNo, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mNavOBBExtent | schema |
| order | `cSetInfoOmOldDoor` | mIsQuest, mQuestId, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mName, mUnitID, mPosition, mAngle, mScale, mAreaHitNo | mName, mPosition, mAngle, mScale, mUnitID, mAreaHitNo, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mIsQuest, mQuestId | schema |
| order | `cSetInfoOmOneWay` | mQuestID, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mName, mUnitID, mPosition, mAngle, mScale, mAreaHitNo | mName, mPosition, mAngle, mScale, mUnitID, mAreaHitNo, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mQuestID | schema |
| order | `cSetInfoOmRange` | mRange, mGrp, mIsAll, mIsOneTime, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mName, mUnitID, mPosition, mAngle, mScale, mAreaHitNo | mName, mPosition, mAngle, mScale, mUnitID, mAreaHitNo, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mRange, mGrp, mIsAll, mIsOneTime | schema |
| order | `cSetInfoOmText` | mTextNo, mTextQuestNo, mTextType, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mName, mUnitID, mPosition, mAngle, mScale, mAreaHitNo | mName, mPosition, mAngle, mScale, mUnitID, mAreaHitNo, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mTextNo, mTextQuestNo, mTextType | schema |
| order | `cSetInfoOmTreasureBox` | mItemListID, mGatheringType, mIsGatherEnemy, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mName, mUnitID, mPosition, mAngle, mScale, mAreaHitNo | mName, mPosition, mAngle, mScale, mUnitID, mAreaHitNo, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mItemListID, mGatheringType, mIsGatherEnemy | schema |
| order | `cSetInfoOmWall` | mWallType, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mName, mUnitID, mPosition, mAngle, mScale, mAreaHitNo | mName, mPosition, mAngle, mScale, mUnitID, mAreaHitNo, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mWallType | schema |
| order | `cSetInfoOmWarp` | mStageNo, mStartPosNo, mQuestNo, mFlagNo, mSpotId, mTextType, mTextQuestNo, mTextNo, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mName, mUnitID, mPosition, mAngle, mScale, mAreaHitNo | mName, mPosition, mAngle, mScale, mUnitID, mAreaHitNo, mDisableEffect, mDisableOnlyEffect, mOpenFlag, mEnableSyncLight, mEnableZone, mInitMtnNo, mAreaMasterNo, mAreaReleaseNo, mAreaReleaseON, mAreaReleaseOFF, mWarpPointId, mKeyNo, mIsBreakLink, mIsBreakQuest, mBreakKind, mBreakGroup, mBreakID, mQuestFlag, mIsNoSbc, mIsMyQuest, mStageNo, mStartPosNo, mQuestNo, mFlagNo, mSpotId, mTextType, mTextQuestNo, mTextNo | schema |

### rLegCtrl

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| order | `rLegCtrl` | mDisablePS3, mDiffMax, mDiffMin, mCOGMin, mDiffSpeed, mPitchSpeed, mFootDiffSpeed, mResetDiffSpeed, mResetFootDiffSpeed, mHandBlend, mHandHeight, mHandToe, mHandHeel, mFootBlend, mFootHeight, mFootToe, mFootHeel, mCheckHeight, mCheckHeightHand, mLegType, mFlag | mDisablePS3, mDiffMax, mDiffMin, mCOGMin, mDiffSpeed, mPitchSpeed, mFootDiffSpeed, mResetDiffSpeed, mResetFootDiffSpeed, mHandBlend, mHandHeight, mHandHeel, mHandToe, mFootBlend, mFootHeight, mFootToe, mFootHeel, mCheckHeightHand, mCheckHeight, mLegType, mFlag | schema |

### rMagicChantParam

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| page only | `cMagicChantParam` | no field fills it | `mChantTime_Gi` at 0xc (`f32`) | unresolved |
| page only | `cMagicChantParam` | no field fills it | `mChant2Time_Gi` at 0x1c (`f32`) | unresolved |
| page only | `cMagicChantParam` | no field fills it | `mCustomChantTime_Gi` at 0x24 (`f32[10]`) | unresolved |
| order | `cMagicChantParam` | mChantMot, mEndType, mIsChant2, mChant2Mot, mSetType, mIsConst, mJointNo, mShotOption, mShotMot, mIsMotLoop, mShotLoopingTime, mIsUseShotLimitXAngle, mShotLimitXAngle, mEndMotion, mChantCameraNumber, mShotCameraNumber, mEndCameraNumber, mShlBornFrame, mShlGroupNumber, mShlIndexNumber, mShlGroupNumberNext, mShlIndexNumberNext, mIsCanMove, mChantAttribute, mIsUseChantCommand, mChantCommandLevel, mMagocCommandNo, mIsUseAutoRock, mAutoRockRange, mAutoRockAngle, mChant2EffectIndex, mChant2EffectNumber, mChant2EffectFrame, mChant2SeFrame, mIsSetCustomChantTime, mIsAimTargetSpot, mAimTargetSpotMaxRange, mAimTargetSpotMinRange, mIsNoChantSe, mAddHealHate | mChantMot, mEndType, mIsChant2, mChant2Mot, mIsSetCustomChantTime, mSetType, mIsConst, mJointNo, mShotOption, mShotMot, mIsMotLoop, mShotLoopingTime, mIsUseShotLimitXAngle, mShotLimitXAngle, mEndMotion, mChantCameraNumber, mShotCameraNumber, mEndCameraNumber, mShlBornFrame, mShlGroupNumber, mShlIndexNumber, mShlGroupNumberNext, mShlIndexNumberNext, mIsCanMove, mChantAttribute, mIsUseChantCommand, mChantCommandLevel, mMagocCommandNo, mIsUseAutoRock, mAutoRockRange, mAutoRockAngle, mChant2EffectIndex, mChant2EffectNumber, mChant2EffectFrame, mChant2SeFrame, mIsAimTargetSpot, mAimTargetSpotMaxRange, mAimTargetSpotMinRange, mIsNoChantSe, mAddHealHate | schema |

### rMaterial

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| page only | `HEADER` | no field fills it | `padding1` at 0x14 (`u32`) | unresolved |
| page only | `MATERIAL_INFO` | no field fills it | `padding` at 0x4 (`u32`) | unresolved |
| page only | `TEXTURE_INFO` | no field fills it | `padding` at 0x4 (`u32`) | unresolved |

### rModel

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| record missing | `MODEL_HDR` | members magic, version, jnt_num, primitive_num, material_num, vertex_num, index_num, polygon_num, vertexbuf_size, texture_num, parts_num, padding1, joint_info, parts_info, material_info, primitive_info, vertex_data, index_data, rcn_data, bounding_sphere, bounding_box, modelinfo | no member list | schema |

### rMsgSet

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| page only | `cMsgGroup` | no field fills it | `mMsgData` at 0x20 (`MtTypedArray<rMsgSet::cMsgData>`) | unresolved |
| order | `cMsgGroup` | mGroupSerial, mNpcId, mGroupNameSerial, mGroupType, mNameDispOff | mGroupSerial, mGroupType, mNpcId, mGroupNameSerial, mNameDispOff | schema |

### rMyRoomActParam

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| order | `cMyRoomActParam` | mAngleY, mWaypoint, mNpcMotNo, mStartIdx, mNeedOM, mNeedOM2, mNeedOM3, mNeedOM4, mNeedOM5, mMessage, mCondition, mLinkActNo, mLinkActLv, mChangeEquip, mIsGriffin, mIsNotAvoid, mIsSingle | mAngleY, mWaypoint, mNpcMotNo, mStartIdx, mNeedOM, mMessage, mCondition, mLinkActNo, mLinkActLv, mChangeEquip, mIsGriffin, mIsNotAvoid, mIsSingle, mNeedOM2, mNeedOM3, mNeedOM4, mNeedOM5 | schema |

### rObjCollision

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| record missing | `cCollNode` | members mAttr, mNodeID, mIndex, mColNodeFlag, mHitCollisionFlag | no member list | docs |
| page only | `rObjCollision` | no field fills it | `mpCollIndex` at 0x70 (`rCollIndex*`) | unresolved |
| page only | `rObjCollision` | no field fills it | `mpCollNode` at 0x78 (`rCollNode*`) | unresolved |
| page only | `rObjCollision` | no field fills it | `mpAttackParam` at 0x80 (`rAttackParam*`) | unresolved |

### rOcdPriorityParam

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| order | `cOcdPriorityParam` | mOcdUID, mIsMultiApply, mIsMultiNumLimit, mMultiApplyNum, mOcdClass, mOcdLank | mOcdUID, mOcdClass, mOcdLank, mIsMultiApply, mIsMultiNumLimit, mMultiApplyNum | schema |

### rOcdStatusParamRes

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| page only | `cOcdStatusParamRes` | no field fills it | `mEndurance` at 0x10 (`f32`) | unresolved |
| page only | `cOcdStatusParamRes` | no field fills it | `mActiveTime` at 0x18 (`f32`) | unresolved |
| page only | `cOcdStatusParamRes` | no field fills it | `mCureValue` at 0x20 (`f32`) | unresolved |
| page only | `cOcdStatusParamRes` | no field fills it | `mFreeParam0` at 0x24 (`f32`) | unresolved |
| page only | `cOcdStatusParamRes` | no field fills it | `mFreeParam1` at 0x28 (`f32`) | unresolved |
| page only | `cOcdStatusParamRes` | no field fills it | `mEnduranceCheatCheck` at 0x2c (`f32`) | unresolved |
| page only | `cOcdStatusParamRes` | no field fills it | `mActiveTimeCheatCheck` at 0x30 (`f32`) | unresolved |
| page only | `cOcdStatusParamRes` | no field fills it | `mCureValueCheatCheck` at 0x34 (`f32`) | unresolved |
| page only | `cOcdStatusParamRes` | no field fills it | `mFreeParam0CheatCheck` at 0x38 (`f32`) | unresolved |
| page only | `cOcdStatusParamRes` | no field fills it | `mFreeParam1CheatCheck` at 0x3c (`f32`) | unresolved |

### rParentRegionStatusParam

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| page only | `cParentRegionStatusParam` | no field fills it | `mHpMax` at 0x18 (`HP_DATATYPE`) | schema |

### rPrologueHmStatus

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| order | `cPrologueHmStatus` | mJob, mLv, mAtk, mDef, mMAtk, mMDef, mCustomId1, mCustomId1Lv, mCustomId2, mCustomId2Lv, mCustomId3, mCustomId3Lv, mCustomId4, mCustomId4Lv, mNormalId1, mNormalId2, mNormalId3 | mJob, mLv, mAtk, mDef, mMAtk, mMDef, mCustomId1, mCustomId2, mCustomId3, mCustomId4, mCustomId1Lv, mCustomId2Lv, mCustomId3Lv, mCustomId4Lv, mNormalId1, mNormalId2, mNormalId3 | schema |

### rRageTable

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| page only | `cRage` | no field fills it | `mEnable` at 0x8 (`bool`) | schema |
| page only | `cRage` | no field fills it | `mMindStatusForced` at 0x1c (`bool`) | schema |
| page only | `cRage` | no field fills it | `mMindStatusFrame` at 0x20 (`f32`) | schema |
| page only | `cRage` | no field fills it | `mNowMindStatus` at 0x24 (`u32`) | schema |

### rReaction

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| page only | `cReaction` | no field fills it | `mActPrio` at 0x12c (`u32`) | schema |

### rRegionBreakInfo

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| no page | `rRegionBreakInfo` | reads its files | absent | schema |
| record missing | `cRegionBreakInfo` | members mLockOffJointID, mLockOnJointID, mSoundJointNo | no member list | unresolved |

### rRenderTargetTexture

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| type | `HEADER` | `version`: `u32 bit field` | `u32 : 16` | docs |
| type | `HEADER` | `attr`: `u32 bit field` | `u32 : 8` | docs |
| type | `HEADER` | `prebias`: `u32 bit field` | `u32 : 4` | docs |
| type | `HEADER` | `type`: `u32 bit field` | `u32 : 4` | docs |
| type | `HEADER` | `level_count`: `u32 bit field` | `u32 : 6` | docs |
| type | `HEADER` | `width`: `u32 bit field` | `u32 : 13` | docs |
| type | `HEADER` | `height`: `u32 bit field` | `u32 : 13` | docs |
| type | `HEADER` | `array_count`: `u32 bit field` | `u32 : 8` | docs |
| type | `HEADER` | `format`: `u32 bit field` | `u32 : 8` | docs |
| type | `HEADER` | `depth`: `u32 bit field` | `u32 : 13` | docs |
| type | `HEADER` | `auto_resize`: `u32 bit field` | `u32 : 1` | docs |
| type | `HEADER` | `render_target`: `u32 bit field` | `u32 : 1` | docs |
| type | `HEADER` | `use_vtf`: `u32 bit field` | `u32 : 1` | docs |

### rScheduler

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| page only | `HEADER` | no field fills it | `track` at 0x20 (`rScheduler::TRACK[1]`) | unresolved |

### rSoundBank

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| record missing | `Header` | members mMagic, mVersion, mProgramNum, mElementNum, mBusNum | no member list | schema |
| page only | `Element` | no field fills it | `mpSource` at 0x0 (`rSoundSource*`) | unresolved |
| type | `Program` | `mProgramNumber`: `u32 bit field` | `u32 : 16` | docs |
| type | `Program` | `mMonophonic`: `u32 bit field` | `u32 : 1` | docs |
| type | `Program` | `mElementNum`: `u32 bit field` | `u32 : 10` | docs |
| type | `Program` | `mHistoricalRandom`: `u32 bit field` | `u32 : 1` | docs |
| type | `Program` | `mPadding`: `u32 bit field` | `u32 : 4` | docs |

### rSoundRequest

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| order | `Element` | mReqNo, mKey, mVelocity, mCategory, mCommand, mGlobal, pad_01, mID_1, mID_2, mID_3, mPriority, mPrioMode, pad_02, mLimit, mLink, mProgramNo, mPan, pad_04, mVol, mEffectSend, mPitchShift, mDelayTimer, mBookingTimer, mVolumeCurveID, mEffectCurveID, mDirectionalCurveID, mFreeArea00_07, mFreeArea08, mFreeArea09, mFreeArea10, mFreeArea11, mFreeArea12, mFreeArea13, mFreeArea14, mFreeArea15, mBankFileNameTableIndex, mLFESend, mLFECurveID, mCenterVolume, mEqNo, mEqEffectNo, mEffectNo, pad_03, mInteriorDistance, mDopplerScaler, mSpeakerSetIndex, mpBank, mpPackage, mpSpeakerSet | mReqNo, mKey, mVelocity, mCategory, mCommand, mGlobal, pad_01, mID_1, mID_2, mID_3, mPriority, mPrioMode, pad_02, mLimit, mLink, mProgramNo, mPan, pad_04, mVol, mEffectSend, mPitchShift, mDelayTimer, mBookingTimer, mVolumeCurveID, mEffectCurveID, mDirectionalCurveID, mFreeArea00_07, mFreeArea08, mFreeArea09, mFreeArea10, mFreeArea11, mFreeArea12, mFreeArea13, mFreeArea14, mFreeArea15, mBankFileNameTableIndex, mpBank, mpPackage, mLFESend, mLFECurveID, mCenterVolume, mEqNo, mEqEffectNo, mEffectNo, pad_03, mInteriorDistance, mDopplerScaler, mSpeakerSetIndex, mpSpeakerSet | schema |

### rStageMap

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| page only | `cStageMap` | no field fills it | `mParamList` at 0x18 (`MtTypedArray<cStageMap::cParam>`) | unresolved |

### rStatusCheck

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| order | `cStatusCheck` | mGroup, mResult, mType, mResultAdd, mResultOver, mTypeReverse | mGroup, mType, mResultOver, mResultAdd, mResult, mTypeReverse | schema |

### rTexture

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| page only | `rTexture` | no field fills it | `mSHFactor` at 0x70 (`rTexture::SHFACTOR`) | unresolved |
| page only | `rTexture` | no field fills it | `mpTexture` at 0xe0 (`nDraw::Texture*`) | unresolved |
| page only | `rTexture` | no field fills it | `mOrgInvWidth` at 0xe8 (`f32`) | unresolved |
| page only | `rTexture` | no field fills it | `mOrgInvHeight` at 0xec (`f32`) | unresolved |
| page only | `rTexture` | no field fills it | `mOrgWidth` at 0xf0 (`u32`) | unresolved |
| page only | `rTexture` | no field fills it | `mOrgHeight` at 0xf4 (`u32`) | unresolved |
| page only | `rTexture` | no field fills it | `mOrgDepth` at 0xf8 (`u32`) | unresolved |
| page only | `rTexture` | no field fills it | `mDetailBias` at 0xfc (`u32`) | unresolved |
| page only | `rTexture` | no field fills it | `mbStream` at 0x100 (`bool`) | unresolved |
| page only | `rTexture` | no field fills it | `mStreamLv` at 0x104 (`u32`) | unresolved |
| type | `HEADER` | `version`: `u32 bit field` | `u32 : 16` | docs |
| type | `HEADER` | `attr`: `u32 bit field` | `u32 : 8` | docs |
| type | `HEADER` | `prebias`: `u32 bit field` | `u32 : 4` | docs |
| type | `HEADER` | `type`: `u32 bit field` | `u32 : 4` | docs |
| type | `HEADER` | `level_count`: `u32 bit field` | `u32 : 6` | docs |
| type | `HEADER` | `width`: `u32 bit field` | `u32 : 13` | docs |
| type | `HEADER` | `height`: `u32 bit field` | `u32 : 13` | docs |
| type | `HEADER` | `array_count`: `u32 bit field` | `u32 : 8` | docs |
| type | `HEADER` | `format`: `u32 bit field` | `u32 : 8` | docs |
| type | `HEADER` | `depth`: `u32 bit field` | `u32 : 13` | docs |
| type | `HEADER` | `auto_resize`: `u32 bit field` | `u32 : 1` | docs |
| type | `HEADER` | `render_target`: `u32 bit field` | `u32 : 1` | docs |
| type | `HEADER` | `use_vtf`: `u32 bit field` | `u32 : 1` | docs |

### rWeaponResTable

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| page only | `cWeaponResTable` | no field fills it | `mResVer` at 0x8 (`u16`) | schema |
| page only | `cWeaponResTable` | no field fills it | `mIsCheck` at 0xa (`bool`) | schema |
| page only | `cWeaponResTable` | no field fills it | `mComment` at 0x10 (`MtString`) | schema |

### rWeatherFogInfo

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| page only | `cWeatherFogInfo` | no field fills it | `mChgMode` at 0x18 (`u32`) | schema |

### rWepCateResTbl

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| page only | `cWepCateResTbl` | no field fills it | `mComment` at 0x10 (`MtString`) | schema |

### rZone

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| page only | `rZone` | no field fills it | `mCategoryVersion` at 0x70 (`u32`) | unresolved |
| page only | `rZone` | no field fills it | `mpLayoutElements` at 0x88 (`nZone::cLayoutElement*`) | unresolved |
| page only | `rZone` | no field fills it | `mLayoutElementsNum` at 0x90 (`u32`) | unresolved |
| page only | `rZone` | no field fills it | `mGlobalLayoutIndexArrayNum` at 0x94 (`u32`) | unresolved |
| page only | `rZone` | no field fills it | `mpGlobalLayoutIndexArray` at 0x98 (`u32*`) | unresolved |
| page only | `rZone` | no field fills it | `mContentsPool` at 0xa0 (`nZone::cContentsPool`) | unresolved |
| page only | `rZone` | no field fills it | `mpUniqueIDTable` at 0xd0 (`u32*`) | unresolved |
| page only | `rZone` | no field fills it | `mUniqueIDTableNum` at 0xd8 (`u32`) | unresolved |
| page only | `rZone` | no field fills it | `mpGroupManagerArray` at 0xe0 (`rZone::cGroupManager*`) | unresolved |
| page only | `rZone` | no field fills it | `mGroupManagerArrayNum` at 0xe8 (`u32`) | unresolved |
| page only | `rZone` | no field fills it | `mpGrid` at 0xf0 (`cGridCollision*`) | unresolved |
| page only | `rZone` | no field fills it | `mpGridRegisterInfo` at 0xf8 (`cGridCollisionRegistInfo*`) | unresolved |
| order | `rZone` | mBroadPhaseMode, mCategoryName, mCategoryDtiID, mCategoryAttribute | mCategoryAttribute, mCategoryName, mCategoryDtiID, mBroadPhaseMode | schema |

## Unparsed pages

