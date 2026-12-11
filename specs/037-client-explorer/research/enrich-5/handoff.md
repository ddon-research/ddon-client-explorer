# Handoff: plan-ENRICH-5 (037 B2127), paused

State: **paused by the coordinator** (metadata enrichment comes after the architecture cut and the GUI). This is the IDA half only. No explorer code is written, so no rule and no row exists yet.

## The count

Fields enriched, of 4,970: **170 before, 170 now** (no rule landed). The proofs below would add **15 fields** once written: 13 single-value rules and 2 set rules.

## Where things are

- **The explorer lane** is `D:/ddon-client-explorer-wt/montage-1`, branch `enrich-5`, made from main 70627b9. It has **no commits**: the branch is main's tip.
- **Rows:** none were added, so there is nothing to pass or fail. The branch's tree is main's, and main's gates stand for it.
- **IDA:** the private copy `C:/ddon-dwarf-reconstructor-rust/target/ida/enrich5/DDOORBIS.elf.i64` (02020005, 64-bit, image base 0). It was read only. `close_database` is withheld from agents, so the worker saves the copy when it exits; the user's database is untouched. A later package can reuse the copy or make a fresh one with `tools/ida/private_copy.sh`.
- No background tasks, no exports, nothing under `target/scratch/enrich-5/`.

## Proven: fields with a reader that uses them as the enum

Each entry gives: explorer class / record / field → the qualified enum (as `cargo xtask enums` would look it up in `recompilation/src`), then the function and the instruction that proves it. All addresses are in the 02020005 ELF.

### Enemy

1. `rEnemyBloodStain` / `CEnemyBloodStain` / `blood_stain_type` → `nEnemy::ENEMY_BLOOD_STAIN_TYPE`.
   - `cpEnemyBloodStain::setBloodStainRes` 0x1532c0.
   - 0x15331b `mov ecx, [pData+8]`, then 0x15331e `mov [this+cpEnemyBloodStain.mBloodStainType], ecx`. That member is declared `nEnemy::ENEMY_BLOOD_STAIN_TYPE` (`cpEnemyBloodStain.h`).
2. `rEmDamageDirInfo` / `CEmDamageDirInfo` / `dir_judge_type` → `nEnemy::DM_DIR_JUDGE_TYPE`.
   - `uEnemy::decideDamageReaction` 0x8f9840.
   - 0x8f98fc `mov r13d, [rax+cEmDamageDirInfo.mDirJudgeType]`, then 0x8f9933 `cmp esi, 3` (a switch of 4 cases, jump at 0x8f995d).
   - The switch's arms match the enumerators one for one: 0 calls `decideDamageReactionOnlyFront` (`DIR_TYPE_ONLY_FRONT`), 1 `…2DirFB` (`DIR_TYPE_2DIR_FB`), 2 `…2DirLR` (`DIR_TYPE_2DIR_LR`), 3 `…4Dir` (`DIR_TYPE_4DIR`).
3. `rEmDamageDirInfo` / `CEmDamageDirInfo` / `em_category` → **`nEnemy::EM_CLASS_TYPE`**, not `ENEMY_CATEGORY` as the extractor's type suggests.
   - `sObjCollision::getEmDamageDirShrinkInfo` 0x7f69d0 (and `…BlowInfo` 0x7f6ac0, `…StormInfo` 0x7f6ba0).
   - 0x7f6a57 `cmp [rax+cEmDamageDirInfo.mEmCategory], r14d`, where r14d is the parameter `nEnemy::EM_CLASS_TYPE emType`.
4. `rEmDmgTimerTbl` / `CEmDmgTimerTbl` / `type_` → `nEnemy::DMG_TIMER_TYPE`.
   - `cpEmDmgTimer::setDownTimer(nEnemy::DMG_TIMER_TYPE type)` 0x470f70.
   - Each arm on `type` searches the table for its own value. The arm taken when 0x470f8b `cmp r14d, 2` (`DTT_FROM_CRUSH`) holds compares the record with 0x470fd4 `cmp dword ptr [rax+8], 2`. The arms for 3 (0x471034) and 1 (0x471094) do the same.
5. `rNamedParam` / `CNamedParam` / `type_` → `cNamedParam::NAMED_TYPE` (`rNamedParam.h`: the enum is nested in `cNamedParam`; check its scope with `xtask enums`).
   - `sSetManager::getNamedMessage` 0x845560: 0x8455e9 `mov eax, [param+0Ch]`, then 0x8455ec `mov [mesType], eax`. With no record, the default stored is 1 (0x84559c).
   - `sGUIExt::getNamedEnemyName` 0x7a3a40 switches on that value, and each arm does what its enumerator names:
     - 4 (0x7a3af1) copies the named text alone: `NAMED_TYPE_REPLACE`;
     - 3 (0x7a3af6) formats default then named: `NAMED_TYPE_SUFFIX`;
     - 2 (0x7a3b54) formats named then default: `NAMED_TYPE_PREFIX`;
     - 1 (0x7a3a83) keeps the default name: `NAMED_TYPE_NONE`.
6. `rShrinkBlowValue` / `CShrinkBlowValue` / `damage_type` → `nObjCollision::SHRINK_BLOW_TYPE`.
   - `sObjCollision::getShBlValue(nObjCollision::SHRINK_BLOW_TYPE type, u32 Lv)` 0x7f6940.
   - 0x7f69a8 `cmp [pData+cShrinkBlowValue.mDamageType], r15d`, where r15d is `type`.
7. `rCatchInfoParam` / `CCatchInfoParam` / `catch_type` → `nCatch::CATCH_TYPE`. It holds **one value, not a set of bits** (the extractor's `Set<CatchType>` is wrong here).
   - `cpCatchCtrl::catchHitGroupPlayer` 0x4541e0: 0x4542dd `cmp [r13+8], eax` matches the record. 0x454414 `movzx esi, byte ptr [r13+8]` passes its value as `catchType` to `cpCatchCtrl::setClutched` 0x4549f0.
   - That function stores it at 0x454ab6 `mov [this+cpCatchCtrl.mCatchType], bl`.
   - `uDDOModel::getCatchType` 0x8dc460, declared to return `nCatch::CATCH_TYPE`, returns that member: 0x8dc46e `movzx eax, [rcx+cpCatchCtrl.mCatchType]`.
8. `rCaughtInfoParam` / `CCaughtInfoParam` / `catch_type` → `nCatch::CATCH_TYPE`, again one value.
   - `cpCatchCtrl::setCaught` 0x455210: 0x4552bf loads `mCaughtInfo.mCatchType`, and 0x4552f7 `cmp [rax+8], r12d` matches the record against it.
   - `setClutched` stores the same `catchType` into `mCaughtInfo.mCatchType` (0x454a10) and into `mCatchType` (0x454ab6). `getCatchType` returns the latter as `nCatch::CATCH_TYPE`.

### Events

9. `rEventParam` / `CEventParam` / `type_` → `cEventParam::EVENT_TYPE`.
   - `sEventManager::reqPlay` 0x77ea20: 0x77ea4c loads `mType`, and 0x77ea6e `cmp edx, 2` sets state 6. `sEventManager::move` 0x77c4a0 runs `move_r0_init_fsm` in state 6. So 2 is `TYPE_FSM`.
   - Two more tests of 2: `sEventManager::move_r0_cancel` 0x77cf37 skips the fade, and `aStage::move_main` 0xd03d.
   - 1 skips the light schedulers in `sEventManager::loadResource` (0x77e003).
10. `rEventParam` / `CEventParam` / `light_ctrl` → `cEventParam::LIGHT_CTRL_TYPE`.
    - `aStage::stopMoveUnitLight` 0x11af0: 0x11b30 `mov ecx, [param+cEventParam.mLightCtrl]`.
    - 0 does nothing (`LIGHT_CTRL_NONE`).
    - 3 (0x11b3b) returns in daytime, hours 4 to 19: `LIGHT_CTRL_ONLY_NIGHT`.
    - 2 (0x11b4e) returns at night: `LIGHT_CTRL_NO_NIGHT`.
    - Any other value applies always: `LIGHT_CTRL_ALL`.
11. `rEventParam` / `CEventParam` / `flag` → `cEventParam::EVENT_FLAG`, **a set of masks**. Each mask the code tests does what its enumerator names:
    - 0x10 `aStage::move_event` 0xe036: then `sSoundExt::changeSubMixer` (`FLAG_CHG_SUB_MIXER` = 16);
    - 8 `aStage::isPartyLoadFinish` 0x11a56: the party wait is skipped (`FLAG_NO_PARTY` = 8; also 0x77d35a, 0x77e27c, 0x77ef03);
    - 4 `sEventManager::loadResourceFSM` 0x77e738: the FSM schedule is skipped (`FLAG_NO_FSM_SDL` = 4);
    - 1 `sEventManager::loadResource` 0x77e035: the `"%s_light%d"` schedule is forced to light 1 (`FLAG_LIGHT1` = 1).
12. `rEventParam` / `CEventParamCOmList` / `ctrl_type` → `cEventParam::OM_CTRL_TYPE`.
    - `sOmManager::startCutscene(const MtTypedArray<cEventParam::cOmList>*)` 0x7f9f00.
    - 0x7f9f7c `cmp edx, 4` sends the object to `sOmManager::addOmArcLoader` (0x7f9fcd): `OM_CTRL_ARC_LOAD` = 4.
    - 0x7fa038 `cmp edx, 3` adds it to the moved objects: `OM_CTRL_UPDATE` = 3.

### Quests

13. `rPawnQuestTalk` / `RPawnQuestTalkCTalkData` / `msg_type` → `rPawnQuestTalk::MSGTYPE`.
    - `rPawnQuestTalk::cTalkData::getMsgType` 0x6b50d0, declared to return `rPawnQuestTalk::MSGTYPE`: 0x6b50d0 `movzx eax, [this+cTalkData.mMsgType]`.
    - Also `rPawnQuestTalk::getTalkData` 0x6b4fe0: 0x6b5028 `cmp esi, ebx` against its `MSGTYPE msgType` parameter.
14. `rPawnQuestTalk` / `RPawnQuestTalkCTalkData` / `res_type` → `rPawnQuestTalk::RESTYPE`.
    - `rPawnQuestTalk::getTalkData` 0x6b4fe0: 0x6b50b2 `movzx eax, byte ptr [rdi+0Dh]`, then 0x6b50ba `mov [rcx], eax` into its `rPawnQuestTalk::RESTYPE *resType` out-parameter.

### A set the extractor named as a single enum

15. `rEmBaseInfoSv` / `CEmBaseInfoSv` / `em_category` → `nEnemy::ENEMY_CATEGORY`, **a set of bits indexed by the enumerator**.
    - `sEnemyManager::isCategoryActive(nEnemy::ENEMY_CATEGORY category, u32 enemyID)` 0x7796e0.
    - 0x779759 `mov eax, [pData+0Ch]`, then 0x77975c `bt eax, r14d`, where r14d is `category`.

Fields 11 and 15 need **a new lookup kind**: an enum set whose bits are either masks (11) or bit positions named by the enumerator's value (15). The existing `Lookup::Enum` names one value only.

- A suggested form is `Lookup::Flags(name, Bits)`, with `enum Bits { Mask, Position }` (a two-variant enum, not a `bool`), each set bit named and joined like the aliases.
- It is a new rule kind, so it needs its own row.

The other 13 entries (1 to 10, 12 to 14) are plain `enumerated(...)` rules. Their `ENUMS` names go in `xtask/src/enums.rs`, and the table is regenerated with `cargo xtask enums --source D:/ddon-data-s2`. Each rule's comment cites its function, as the two existing ones do (with no provenance words, per the explorer's `AGENTS.md`).

## Left out, with what was looked at

- `rRageTable` / `CRage` / `mind_status` → `cRage::MIND_STATUS`.
  - `cRage::checkRageStatus` 0x4759e0 only compares `mMindStatus == 1` and sets `mNowMindStatus` (a `u32`) to 1 or 0.
  - `cpEnemyThink::setResourceRage` 0x478110 only copies the record.
  - No function or member has the enum's type, so only the class's nested enum suggests it.
- `rShopGoods` / `CShopGoods` / `category`, `sale_type`, `replenish_type` → `cShopGoods::CATEGORY_TYPE`, `SALE_TYPE`, `REPLENISH_TYPE`.
  - The only code touching the three members is `rShopGoods::loadData` 0x6e6b80, `rShopGoods::saveData` 0x6e6e40 and `cShopGoods::createProperty` 0x6e5d00.
  - `sItemManager::cShop::mpGoodsList` is only created, released and listed as a property.
  - No consumer reads the fields in this build.
- `rSoundOptData` / `CSoundOptData` / `category` → `rSoundRequest::SOUND_REQUEST_CATEGORY`.
  - `sSoundExt::calcOptionVolumeRate` 0x852c40 and `…_0` 0x852ef0 use the value only as a row index into a volume table (`32 * category + 4 * item`), and compare it with 0 to 3 for a scaling.
  - No function or member has the enum's type.

**Not reached** (left for the resuming package, with their leads):
- `rQuestTextData` / `TextData` / `kind` → `nQuest::QUEST_TEXT_TYPE`. `cQuestResourceManager::getGmdIdx` is not in this build. Read `cQuestResourceManager::cQuestResource::getRewardName` 0x1b8050 and `getOrderMsg` 0x1b82f0, the only readers of `mpQuestTextDetail`.
- `rScenario` (XFS, `.sce`) `mTaskType`/`mBootType` → `SCENARIO_TASK_ENUM`, `SCENARIO_BOOT_ENUM`. `cScenario::getTaskType` 0x557e20 and `getBootType` 0x557e30 are declared to return the enums. First check that an XFS document's leaves reach `RULES` with a `(record, field)` holder at all (`enrich/walk.rs`).
- ENRICH-6's half (scheduler, properties, items, layouts, UI), untouched.

## Gates

| Gate | Result | Seconds |
|---|---|---|
| Rows | none written | 0 |
| `export` plain / `--enrich` on the subset | not run (no code change) | 0 |
| The xtask's `check` | not run (coordinator: do not run) | 0 |

The tip holds main trivially: `enrich-5` is main 70627b9 itself.
