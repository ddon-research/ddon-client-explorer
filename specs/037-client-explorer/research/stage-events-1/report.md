# STAGE-EVENTS-1 (`B2032`): `ddon-client-explorer stage events <no>`

Research date: 2026-12-10. Read-only against `D:/ddon-client-explorer`, `D:/ddon-data-s2`, and `D:/DDON_02030004/nativePC`.

## 1. Client FSM encoding of stage events

### Resource and graph classes (`XFramework/rAIFSM.h`, `rAIFSM.cpp`)
- **Resource class:** `rAIFSM` (`.fsm`, DTI `0x66b45610`, XFS major version `15`, minor `DATA_VERSION = 2` in `rAIFSM.h:374`; read in `ddon-schema` as `AiFsm => "rAIFSM", "fsm", 2` in `crates/ddon-schema/src/xfs/classes.rs:57`).
- **Root properties (`rAIFSM::createProperty`, `rAIFSM.cpp:550-556`):**
  - `mOwnerObjectName: MtString` — owner class name; `"cFSMOrder"` for stage-order FSMs, `"cFSMCamEv"` for camera-event FSMs, `"cFSMBase"` for `st0201/fix_0001.fsm`.
  - `mpRootCluster: cAIFSMCluster*`
  - `mpConditionTree: rAIConditionTree*` (`0x785e6622`)
  - `mFSMAttribute: u32`
  - (`mQuality` from `cResource`, `mLastEditType` in the XFS stream.)
- **Cluster / Node / Link / Process hierarchy (`rAIFSM.h:43-319`):**
  - `cAIFSMCluster`: `mId: u32`, `mOwnerNodeUniqueId: u32`, `mInitialStateId: u32`, `mpNodeList: cAIFSMNode*[]` (`TYPE_CLASSREF`).
  - `cAIFSMNode`: `mName`, `mId: u32`, `mUniqueId: u32`, `mOwnerId: u32`, `mpSubCluster: cAIFSMCluster*`, `mpLinkList: cAIFSMLink*[]`, `mpProcessList: cAIFSMNodeProcess*[]`.
  - `cAIFSMLink`: `mName`, `mDestinationNodeId: u32`, `mExistCondition: bool`, `mConditionId: u32`.
  - `cAIFSMNodeProcess` (inherits `cAIUserProcessReference`, `cAIUserProcess.cpp:343-344`, `rAIFSM.cpp:467-471`):
    - `mContainerName: MtString` — action name registered via `cFSMCore::addFSMAction`.
    - `mCategoryName: MtString` — `"cAIFSMProcessContainer"`.
    - `mpParameter: cAICopiableParameter*` — action parameter object.

### Stage event actions and parameter struct (`DD_ONLINE/prog/cFSMOrder.cpp`, `cFSMOrderParam.h`)
- **`cFSMOrder::cFSMOrder()` (`cFSMOrder.cpp:522-523`)** registers the two stage event-launch actions, both bound to `cFSMOrder::DTI` and parameter `cFSMOrderParamCallEvent::DTI`:
  1. `"CallSchedulerEvent"` → `cFSMOrder::stateUpdateCallSchdlEv` / `cFSMOrder::stateCallSchdlEv` (`cFSMOrder.cpp:249-325`)
  2. `"CallFsmEvent"` → `cFSMOrder::stateUpdateCallFsmEv` / `cFSMOrder::stateCallFsmEv` (`cFSMOrder.cpp:327-336`)
- Both call `sEventManager::getInstance()->requestEvent(mStageNo, mEventNo, -1, -1)` (`cFSMOrder.cpp:277, 316`), which resolves the event index in `rEventParam` (`base/event/event_list.evp`) via `sEventManager::getEventID(stage, no)` (`sEventManager.cpp:159-188`).
- **`cFSMOrderParamCallEvent` (`cFSMOrderParam.h:334-405`, `cFSMOrderParam.cpp:328-408`, DTI `0x51f38e90`):**
  - `mStageNo: s32` (offset `0x8`) — target event stage number (`mStage` in `cEventParam`).
  - `mEventNo: s32` (offset `0xc`) — target event number (`mEvNo` in `cEventParam`).
  - `mNpcArray: MtTypedArray<cFSMOrderParamCallEvent::cNpcId>` (offset `0x10`, serialized as `MtArray` DTI `0x71134d41` with `mAutoDelete: bool` and `mpArray: cNpcId[]`).
- **`cFSMOrderParamCallEvent::cNpcId` (`cFSMOrderParam.h:347-380`, `cFSMOrderParam.cpp:386-408`, DTI `0x5aab020f`):**
  - `mNpcId: u32` (offset `0x8`).

### Related stage FSM / scenario types (distinct from event launches)
- **`cFSMCamEv` (`stNNNNevMMM.fsm`, `aStage::addFSMCamEvFromName`, `aStage.cpp:1151-1203`):** uses `"Camera_camev"` (`cFSMOrderParamCamera`: `Camera:ActType`, `Camera:CamRes`, `mCamId`), `"BGMRequest_camev"` (`cFSMOrderParamBGMRequest`), `"BGMStop_camev"` (`cFSMOrderParamBGMStop`), `"SetLocaName"` (`cFSMOrderParamSetLocationName` DTI `0x52393dfc`: `mStageNo`), `"Finish"`. None contain `cFSMOrderParamCallEvent` or match `event_list.evp`.
- **`rScenario` (`*_fsm.sce`, `cScenarioArg_BootFSM` DTI `0x54a1c553`, `cScenarioElement.h:77-115`):** defines stage trigger areas (`mTouchType`, `mFSMList`), not `CallFsmEvent` payloads; 296 of 302 `cScenarioArg_BootFSM` entries in the 2.3 PC client have an empty `mFSMList`.

---

## 2. Measured coverage across `D:/DDON_02030004/nativePC`

Measurements run directly with Python against `D:/DDON_02030004/nativePC/rom` and `D:/ddon-data-s2/client/02030004.csv`:

1. **All `rAIFSM` (`.fsm`) files in client (`1,826` total):**
   - `rom/event`: `1,520` (`0` with `cFSMOrderParamCallEvent`).
   - `rom/quest`: `249` (`0` with `cFSMOrderParamCallEvent`).
   - `rom/stage`: `57` across `16` stages (`st0100`, `st0101`, `st0200`, `st0201`, `st0211`, `st0330`, `st0401`, `st0402`, `st0403`, `st0404`, `st0408`, `st0410`, `st0411`, `st0418`, `st0576`, `st0622`), out of `293` `rStageInfo` entries (`285` distinct `mStageNo` values).
   - **Archive placement:** `57` of `57` stage `.fsm` entries live in `\stage\stNNNN\stNNNN.arc` (`scr\stNNNN\fsm\*.fsm`), the exact archive holding that stage's `rStageInfo` (`0` in archives without `rStageInfo`).
2. **Breakdown of the `57` stage `.fsm` files:**
   - **`31` `exe_stNNNNevMMM.fsm` files (across `9` stages):** `st0100` (1), `st0200` (2), `st0201` (17), `st0401` (2), `st0403` (2), `st0408` (2), `st0410` (2), `st0418` (1), `st0622` (2).
     - Every one has `mOwnerObjectName == "cFSMOrder"`, `0` subclusters, `0` condition `VariableNode`s, and `1` `cAIFSMNodeProcess` in node `s0000` with `mContainerName == "CallFsmEvent"` and `mpParameter` of `cFSMOrderParamCallEvent` (`31` calls total; `0` `CallSchedulerEvent`).
     - **`29` distinct `(mStageNo, mEventNo)` pairs:** two duplicates — `(408, 10)` appears in both `exe_st0201ev015.fsm` (cross-stage call from `st0201`) and `exe_st0408ev010.fsm`; `(403, 10)` appears in both `exe_st0403ev000.fsm` and `exe_st0403ev010.fsm`.
     - **Event register & archive match:** `31` of `31` match a record in `base/event/event_list.evp` (all `TYPE_FSM`, `mType == 2`), and `31` of `31` have an archive `rom/event/stNNNN/stNNNNevMMM.arc`.
     - **`mNpcArray`:** `31` non-empty arrays, `1..=19` `mNpcId` entries each (`217` total; includes `0` in `exe_st0201ev065.fsm`, `exe_st0201ev073.fsm`, `exe_st0201ev095.fsm`).
   - **`22` `stNNNNevMMM.fsm` files (`mOwnerObjectName == "cFSMCamEv"`):** camera-event FSMs (`Camera_camev`, `BGMRequest_camev`, `BGMStop_camev`, `SetLocaName`, `Finish`). `0` `CallFsmEvent`/`CallSchedulerEvent`, `0` match `event_list.evp`.
   - **`4` `fix_*.fsm` files (`st0100/fix_0001.fsm`, `fix_0002.fsm`, `st0101/fix_0001.fsm`, `st0201/fix_0001.fsm`):** `0` `CallFsmEvent`/`CallSchedulerEvent`.
3. **XFS typed decoding compatibility:**
   - Across all `57` stage `.fsm` files, the XFS property `(kind, bytes)` pairs are `(1, 4), (2, 4), (3, 1), (4, 1), (6, 4), (10, 4), (12, 4), (14, 4), (20, 16)`. All `9` are supported by `ddon_schema::xfs::TypedXfs::of` (`crates/ddon-schema/src/xfs/scalar.rs:80-108`).
4. **Scenario `.sce` cross-check (`232` files):**
   - `302` `cScenarioArg_BootFSM` (`0x54a1c553`) entries: `296` empty `mFSMList`, `6` non-empty (`st0401_fsm.sce` ×2 naming `event\st0401\ev000\fsm\st401ev000` and `ev010`; `st0560_fsm.sce` ×4 naming `scr\st0560\fsm\lostpawn_voice1_fsm`..`4_fsm`).

---

## 3. Domain API (`ddon-client`) and CLI (`ddon-cli`) design

### Pure domain API (`crates/ddon-client/src/stage_events.rs`, re-exported from `ddon-client` and `ddon-client-fs`)
Respects hexagonal architecture (no `std::fs`, `std::env`, or `HashMap` in public returns; ordered `Vec`/`BTreeSet`; typed errors via `thiserror`; `serde::Serialize` for `--json`).

1. **Types:**
   ```rust
   /// Which `cFSMOrder` action registered the event call (`cFSMOrder.cpp:522-523`).
   #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
   pub enum StageEventAction {
       /// `"CallFsmEvent"`.
       Fsm,
       /// `"CallSchedulerEvent"`.
       Scheduler,
       /// Another action name carrying `cFSMOrderParamCallEvent`.
       Other(String),
   }

   /// Event register metadata joined from `base/event/event_list.evp` (`rEventParam`).
   #[derive(Clone, Debug, PartialEq, Eq, Serialize)]
   pub struct RegisteredEvent {
       pub id: usize,
       pub kind: EventType,
       pub flags: EventFlags,
       pub fname: String,
   }

   /// One `cFSMOrderParamCallEvent` call extracted from a stage `rAIFSM`.
   #[derive(Clone, Debug, PartialEq, Eq, Serialize)]
   pub struct StageEventCall {
       /// Entry path inside the stage archive (e.g. `scr\st0201\fsm\exe_st0201ev015`).
       pub fsm_path: String,
       /// `rAIFSM::mOwnerObjectName` (e.g. `"cFSMOrder"`).
       pub owner: String,
       /// `cAIFSMNode::mName` holding the process (e.g. `"s0000"`).
       pub node: String,
       /// Registered FSM action (`CallFsmEvent` or `CallSchedulerEvent`).
       pub action: StageEventAction,
       /// `cFSMOrderParamCallEvent::mStageNo`.
       pub stage_no: i32,
       /// `cFSMOrderParamCallEvent::mEventNo`.
       pub event_no: i32,
       /// `stNNNNevMMM` when both `stage_no` and `event_no` fit in `u16`.
       pub event_name: Option<EventName>,
       /// `cFSMOrderParamCallEvent::mNpcArray`, each `cNpcId::mNpcId` in file order.
       pub npc_ids: Vec<u32>,
       /// Matching record from `base/event/event_list.evp`, when present.
       pub registered: Option<RegisteredEvent>,
       /// Archive path under `rom` (`event/stNNNN/stNNNNevMMM.arc`), when indexed.
       pub archive: Option<String>,
   }

   /// All FSM event calls found in a stage's archive(s).
   #[derive(Clone, Debug, PartialEq, Eq, Serialize)]
   pub struct StageEvents {
       pub number: u32,
       pub name: Option<String>,
       pub archives: Vec<String>,
       pub fsm_count: usize,
       pub calls: Vec<StageEventCall>,
   }
   ```
   *(Note: `EventType` and `EventFlags` in `crates/ddon-schema/src/event_list.rs` should derive `serde::Serialize` or serialize via `Display` / wrapper if `--json` emits `StageEvents` directly.)*

2. **Pure FSM extractor (`parse_fsm_events` / `fsm_events`):**
   - `pub fn fsm_event_calls(bytes: &[u8], layout: Layout, fsm_path: &str) -> Result<Vec<StageEventCall>, StageEventsError>`
   - Reads `AiFsm::read(bytes, layout)?` → `XfsFile::V15(xfs)` → `TypedXfs::of(&xfs)?`.
   - Walks `mpRootCluster` recursively (following both `mpNodeList` and `cAIFSMNode::mpSubCluster`, guarding against cyclic `TypedClass::Reference` object ids via a `BTreeSet<u16>`).
   - For each `cAIFSMNodeProcess` whose `mContainerName` is `"CallFsmEvent"` or `"CallSchedulerEvent"` OR whose `mpParameter` object has DTI `class_id("cFSMOrderParamCallEvent")` (`0x51f38e90`):
     - Reads `mStageNo` (`i32`), `mEventNo` (`i32`), and `mNpcArray -> mpArray -> mNpcId` (`u32`), handling `Null`/`Reference` safely via object-id map in `TypedXfs` (never panicking on missing or `Null` `mNpcArray`).
     - Computes `EventName` if `u16::try_from(stage_no)` and `u16::try_from(event_no)` succeed.
   - Leaves `registered` and `archive` as `None` (enriched by `stage_events`).

3. **Stage archive resolution (`stage_events`):**
   - `pub fn stage_events(archives: ClientArchives<'_>, native: Option<&dyn ByteSource>, number: u32) -> Result<StageEvents, StageEventsError>`
   - Finds all `stage_infos(index)` entries whose `StageInfo::V81(info)` has `u32::try_from(info.stage_no) == Ok(number)`; returns `Err(StageEventsError::NoStage(number))` if none match.
   - Collects distinct stage archive indices (`archives: Vec<String>`, sorted).
   - Best-effort resolves `name: Option<String>` from `STAGE_LIST` + `STAGE_NAMES` (reusing `stage_tree.rs`'s lookup logic).
   - Best-effort loads `EventList` from `base\event\event_list` (`EventParam::CLASS`) via `Resolver` (if present and malformed, returns error; if absent in a minimal archive set, leaves `registered: None`).
   - Builds an ASCII-lowercased `BTreeSet<String>` of `index.archives()` normalized with `/` for `event/.../*.arc` presence checks.
   - Finds all `rAIFSM` entries in the stage's archive(s) (`type_id == type_id_of_class(AiFsm::CLASS)`), sorted by entry path, reads each via `Resolver` (with `archives.own = Some(own)` so loose overrides also work) or `index.read_entry`, counts `fsm_count`, extracts calls, enriches `registered` and `archive`, and sorts `calls` deterministically by `(fsm_path, node, action, stage_no, event_no)`.

### CLI design (`crates/ddon-cli/src/stage.rs`)
- Add variant to `StageCommand`:
  ```rust
  /// List the events launched by a stage's `rAIFSM` graphs (`CallFsmEvent` /
  /// `CallSchedulerEvent`), joined with the event register and event archives.
  Events(EventsArgs),
  ```
- `EventsArgs`:
  ```rust
  #[derive(Args, Debug)]
  pub(crate) struct EventsArgs {
      /// The stage's number in the stage list (`mStageNo`).
      number: u32,
      /// The client folder (its native folder or `rom`); without it, the one
      /// `DDON_CLIENT_DIR` names.
      #[arg(long)]
      client: Option<PathBuf>,
      /// Print the stage's event calls as JSON.
      #[arg(long)]
      json: bool,
  }
  ```
- Uses `lookup::client(Some(folder))?` (matching `stage deps` and `stage export` — note `--client` rather than `--rom`, consistent with `StageCommand`).
- **Output (`--json`):** `serde_json::to_writer_pretty(&mut *out, &events)` + newline.
- **Output (default TSV):**
  ```text
  stage	<no>	<name>	<archive1[,archive2]>
  fsm	node	action	event	stage_no	event_no	id	type	flags	archive	npcs
  <fsm_path>	<node>	<action>	<event_name|->	<stage_no>	<event_no>	<id|->	<type|->	<flags|->	<archive|no archive>	<comma-joined npcs|->
  total	fsms	<fsm_count>
  total	calls	<calls.len()>
  total	registered	<registered_count>
  total	archive	<archive_count>
  ```
  - Example row for stage `201` (`exe_st0201ev015.fsm` cross-stage call):
    `scr\st0201\fsm\exe_st0201ev015	s0000	CallFsmEvent	st0408ev010	408	10	...	TYPE_FSM	...	event/st0408/st0408ev010.arc	2,5,6000`
  - For a stage with 0 `.fsm` files or only `cFSMCamEv`/`fix_*` FSMs (e.g. `stage events 101`): prints the `stage` line, column header, and `total` lines (`total\tfsms\t1`, `total\tcalls\t0`, ...), exiting `0`.
  - For an unknown stage number (no `rStageInfo`): returns `Failure::Refused("no stage info of stage <no>")`.

### Test plan
1. **Unit tests in `crates/ddon-client/tests/it/stage_events.rs` (wired into `tests/it/main.rs`):**
   - `rstest` table over synthetic `AiFsm` XFS graphs (`XfsFile::V15` + `TypedXfs` serialized via `AiFsm::write`):
     - Empty / `cFSMCamEv` / `fix_*` FSM (0 calls);
     - `CallFsmEvent` with `mNpcArray` of 0, 1, and many `cNpcId` entries;
     - `CallSchedulerEvent`;
     - Nested `mpSubCluster` containing `CallFsmEvent`;
     - Cross-stage `(mStageNo != stage_number)` and negative `mStageNo` / `mEventNo` (`event_name == None`);
     - `XfsFile::Unknown` version or malformed bytes refused cleanly with typed error (no panic).
   - `MemorySource` + `ArchiveIndex` integration unit tests (pure in-memory, no disk):
     - Stage with `CallFsmEvent` + matching `event_list.evp` + `event/stNNNN/stNNNNevMMM.arc` present vs absent;
     - Stage with multiple `.fsm`s (`exe_*`, `camev`, `fix_*`) checking `fsm_count` vs `calls.len()`;
     - Unknown stage number refused;
     - Multi-`rStageInfo` stage number deduplicated.
2. **CLI unit tests in `crates/ddon-cli/tests/it/stage_events.rs` (wired into `tests/it/main.rs`):**
   - Fake client temp folder (mirroring `tests/it/stage_deps.rs` / `stage_client.rs`):
     - TSV output rows + totals for a stage with `CallFsmEvent` (registered + unregistered / missing archive);
     - Stage with 0 event calls (`total\tcalls\t0`, exits `0`);
     - `--json` output parses back as `StageEvents`;
     - Refusals: missing client folder, unknown stage number.
3. **Conformance tests in `crates/ddon-cli/tests/conformance/stage_events.rs` (registered in `families!` in `tests/conformance/main.rs`):**
   - Reports `unavailable` when `DDON_CLIENT_DIR` is unset.
   - Named-stage checks (fast, no full walk):
     - `stage events 201 --json`: asserts `fsm_count == 18`, `calls.len() == 17`, cross-stage call `exe_st0201ev015 -> st0408ev010` (`stage_no = 408, event_no = 10`, `npc_ids = [2, 5, 6000]`), all 17 registered (`TYPE_FSM`) and with archives.
     - `stage events 100`: asserts `fsm_count == 11`, `calls.len() == 1` (`exe_st0100ev071 -> st0100ev071`, `npc_ids = [6, 6000]`).
     - `stage events 101`: asserts `fsm_count == 1`, `calls.len() == 0` (`fix_0001.fsm` only).
     - `stage events 403`: asserts `fsm_count == 4`, `calls.len() == 2` (both `exe_st0403ev000` and `exe_st0403ev010` launch `st0403ev010`).
   - Milestone row (`#[ignore = "milestone: walks all stage archives for rAIFSM event calls"]`): runs across all `stage_infos` in `DDON_CLIENT_DIR`, verifying `57` stage `.fsm`s, `31` `CallFsmEvent` calls across `9` stages (`29` distinct events), `31/31` registered as `TYPE_FSM` with archives.
4. **Gates before landing:** `cargo xtask public-api` (update `xtask/public-api/ddon-client.txt` and `ddon-schema.txt` if `EventType`/`EventFlags` gain `Serialize`), `cargo xtask check`, `cargo xtask conformance stage_events`, `cargo xtask doc`.
