# E4: the field tables against the client docs' class pages

The schema's field tables (`ddon-client-explorer fields`) against the class pages of the client
docs, both ways, by `docs-check`. Each disagreement gets the side the sources support: that side
is right, and the other side gets the item.

- **The command:** `ddon-client-explorer docs-check --docs D:/ddon-data-s2/docs --sources
  D:/ddon-data-s2`. It reads ddon-data-s2 at `c81532c0a`, with every class the schema reads at
  this branch's base (`4dcff64`, E3B).
- **The pages' structure:** a resource class's page lists its own members under ``### Fields of
  `T` ``, each nested type's under ``#### `T` ``, and a data class's page under `## Fields`. Each
  list is a table with `Offset`, `Field` and `Type` columns. The "Base chain" row and a nested
  type's "bases" line give its bases. The "Header" row names the reconstruction's header. No
  field is taken from prose.
- **What is compared:** a schema record is matched to the page type `class::record`, a base's
  `base::record`, `record`, or the one type whose last name is `record`. Its members come after
  its bases' members. A row is matched to a member by name. Failing that, it is matched by DWARF's
  member offset under another name. The 21 XFS classes are left out: their table is the
  container's, and each file carries its own classes' layouts.
- **The sides:** with `--sources`, the header the page names decides a name, offset or type,
  since each member declaration carries DWARF's offset (`u32 mId;  // offset: 0x8`). An order
  difference sides with the schema. The schema's order is the load's read order, which the
  byte-for-byte round trip of every file proves. The page's table is in member order, so the
  page gets the item of stating the read order. A member no field fills sides with the schema
  only for an rTbl2 class whose every read names a member. Elsewhere a temporary, or another
  record's field, may fill it, and the load body decides. Those 36 rows are resolved by hand
  below.

## The 38 unresolved, read from the load bodies

The page-only rows the command leaves unresolved, from each class's `load` or `loadData` in
`recompilation/src`.

| Class | Members | The load | Sides with | The item |
| --- | --- | --- | --- | --- |
| rCharacterEditColorDef | `mUIColor` | `loadData` reads `r32`, `g32`, `b32` and `a32` into it | docs | schema: cite the member the four reads fill |
| rEmblemColorTable | `mColor` | `loadData` packs `rr`, `gg`, `bb` and `aa` into `mColor.rgba` | docs | schema: cite the member |
| rEmblemColorTable | `mColorNo` | not read | schema | docs: the member is not in the file |
| rEffectAnim | `mParamBuffSize`, `mSeqNum`, `mOptionFlag` | set from `EAN_HEADER`'s `ParamBuffSize`, `SeqNum` and `OptionFlag` (rEffectAnim.cpp 44-64) | docs | schema: tie the header's fields to the members |
| rEffectList | `mBaseFps`, `mListNum`, `mJointNum`, `mUnitGeneratorType`, `mUnitMoveType`, `mJointShare`, `mUnitGeneratorParamOffset`, `mUnitMoveParamOffset`, `mUnitJointParamOffset`, `mUnitParamOffset`, `mParamBuffSize` | copied from `EFL_HEADER` (rEffectList.cpp 64-76) | docs | schema: tie the header's fields to the members |
| rEffectList | `mJointIndexOffset` | computed, `ListNum * 16` | schema | docs: computed, not in the file |
| rEffectList | `mResourceInfo`, `mResourceInfoNum`, `mpSerialEffect`, `mEffectList0419`, `mEffectList161a` | not set from the header in `load` (`setupResourceInfo` and run time) | schema | docs: not in the file |
| rMsgSet | `cMsgGroup::mMsgData` | the group's messages, a count and the `cMsgData` records | docs | schema: name the `message count` row by `mMsgData` |
| rSoundBank | `Element::mpSource` | created from the element's path and `mDTIID` (rSoundBank.cpp 69) | docs | schema: tie the path to the member |
| rStageMap | `cStageMap::mParamList` | the list the generator names by its count's temporary `nArray` | docs | schema: name the list by its member |
| rTexture | `mSHFactor` | read when the header's flag says so (rTexture.cpp 56) | docs | schema: cite the SH factor's member |
| rTexture | `mOrgWidth`, `mOrgHeight`, `mOrgDepth`, `mOrgInvWidth`, `mOrgInvHeight`, `mDetailBias` | computed from the header (rTexture.cpp 50-93) | schema | docs: computed, not in the file |
| rTexture | `mpTexture`, `mbStream`, `mStreamLv` | run time | schema | docs: not in the file |
| rCollGeom, rRegionBreakInfo | their records | no page, so no header to read | docs | docs: a page for the class |

## E3B's five

E3B found five disagreements by hand (037 B12). Two are in the tables: rMsgSet's group read
order (`order`, `cMsgGroup`) and rEffectList's header fields (`record missing`, `EFL_HEADER`). The
other three are in the pages' prose and the files' values, which no table holds, so they stay
filed by hand. They are rSoundBank's 64-byte path, rSoundSourceMSADPCM's `tIME` and `ver.`
chunks, and rSoundRequest's absent table.

## Counts

| | |
| --- | --- |
| Classes compared | 156 |
| Of them with a page of their own | 154 |
| XFS classes left out (each file carries its classes) | 21 |
| Fields matched to a page member | 1657 |
| Fields of the file alone | 344 |
| Class pages parsed | 710 |
| Class pages unparsed | 0 |
| Disagreements | 109 |
| The sources side with the schema | 38 |
| The sources side with the docs | 33 |
| Unresolved | 38 |

| Kind | Schema | Docs | Unresolved |
| --- | --- | --- | --- |
| no page | 2 | 0 | 0 |
| record missing | 4 | 0 | 2 |
| page only | 14 | 0 | 36 |
| order | 18 | 0 | 0 |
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

### rKeyConfigTextTable

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| page only | `nKeyConfigTextTable::cKeyText` | no field fills it | `mSerialNumber` at 0x18 (`u32`) | schema |
| page only | `nKeyConfigTextTable::cKeyText` | no field fills it | `mCustomSortNo` at 0x1c (`u32`) | schema |

### rKeyCustomParam

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| order | `cKeyCustomParam` | mKbc, mOverlapGroup, mGmdId, mKbmFlags, mKey, mBtn, mPadFlags, mPad, mPadFlags2, mPad2 | mKbc, mOverlapGroup, mGmdId, mKbmFlags, mKey, mBtn, mPadFlags, mPadFlags2, mPad, mPad2 | schema |

### rLegCtrl

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| order | `rLegCtrl` | mDisablePS3, mDiffMax, mDiffMin, mCOGMin, mDiffSpeed, mPitchSpeed, mFootDiffSpeed, mResetDiffSpeed, mResetFootDiffSpeed, mHandBlend, mHandHeight, mHandToe, mHandHeel, mFootBlend, mFootHeight, mFootToe, mFootHeel, mCheckHeight, mCheckHeightHand, mLegType, mFlag | mDisablePS3, mDiffMax, mDiffMin, mCOGMin, mDiffSpeed, mPitchSpeed, mFootDiffSpeed, mResetDiffSpeed, mResetFootDiffSpeed, mHandBlend, mHandHeight, mHandHeel, mHandToe, mFootBlend, mFootHeight, mFootToe, mFootHeel, mCheckHeightHand, mCheckHeight, mLegType, mFlag | schema |

### rMsgSet

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| page only | `cMsgGroup` | no field fills it | `mMsgData` at 0x20 (`MtTypedArray<rMsgSet::cMsgData>`) | unresolved |
| order | `cMsgGroup` | mGroupSerial, mNpcId, mGroupNameSerial, mGroupType, mNameDispOff | mGroupSerial, mGroupType, mNpcId, mGroupNameSerial, mNameDispOff | schema |

### rMyRoomActParam

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| order | `cMyRoomActParam` | mAngleY, mWaypoint, mNpcMotNo, mStartIdx, mNeedOM, mNeedOM2, mNeedOM3, mNeedOM4, mNeedOM5, mMessage, mCondition, mLinkActNo, mLinkActLv, mChangeEquip, mIsGriffin, mIsNotAvoid, mIsSingle | mAngleY, mWaypoint, mNpcMotNo, mStartIdx, mNeedOM, mMessage, mCondition, mLinkActNo, mLinkActLv, mChangeEquip, mIsGriffin, mIsNotAvoid, mIsSingle, mNeedOM2, mNeedOM3, mNeedOM4, mNeedOM5 | schema |

### rOcdPriorityParam

| Kind | Record | Schema | Page | Sources side with |
| --- | --- | --- | --- | --- |
| order | `cOcdPriorityParam` | mOcdUID, mIsMultiApply, mIsMultiNumLimit, mMultiApplyNum, mOcdClass, mOcdLank | mOcdUID, mOcdClass, mOcdLank, mIsMultiApply, mIsMultiNumLimit, mMultiApplyNum | schema |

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

## Unparsed pages

