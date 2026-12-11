# B51 (`GMD-CHAIN-ORDER-1`): `.gmd` bucket chain order verdict

## Summary (5 lines)
1. **No unrecorded random edit history:** Every one of the 6,840 PC `.gmd` files (`D:/DDON_02030004/nativePC/rom`, 2,144 keyed, 61,532 keys, 7,164 multi-key chains) is produced by just two deterministic entry-order (`0..mIndexNum`) insertion rules: `both_ge` (6,831/6,840 files, 6,870/7,164 multi-key chains) and `tail`/FIFO (9/6,840 files, 294 remaining chains; 0 files in neither).
2. **Exact dominant rule (`both_ge`):** Iterating entries `0..mIndexNum`, walk the bucket (`jamcrc(name) & 0xff`) from `head` while `new.hashA >= cur.hashA && new.hashB >= cur.hashB` and insert before `cur` (equivalent to stopping at `new.hashA < cur.hashA || new.hashB < cur.hashB`, a buggy two-field lexicographic check missing the `hashA ==` guard).
3. **Current explorer rule vs `both_ge`:** `ddon-schema/src/gui_message/keys.rs` (`compute_chains`) sorts by `(hashA, entry_idx)` ascending, matching only 6,721/6,840 files (2,025/2,144 keyed; 4,493/7,164 chains; 119 files fail). `both_ge` matches 6,831/6,840 files (2,135/2,144 keyed; 162/171 non-trivial distinct-key files, including `item_name.gmd`'s 13,459 keys).
4. **Why the remaining 9 files differ:** Those 9 files (8 distinct assets: `system_launcher_win`, `uGUI_Credits` x2, `tutorial_guide_step24/110`, `ng_word_charcter/chat`, `CaplinkError_res`, `chatfilter_res`) use pure `tail` insertion, but carry identical header metadata (`mVersion=0x10302`, `mLanguageId=0`, `mUpdateTime=0`, `mPackageName="TextWeb"`), 0 trailing bytes, and 0 `isSameHashDiffName` flags—so the `both_ge` vs `tail` mode bit is unrecorded in the binary.
5. **Recommendation:** Update `compute_chains` in `gui_message/keys.rs` to `both_ge` (tiny fix raising stripped byte-identity from 6,721 to 6,831/6,840) and close `B51` noting the 9 `tail`-mode files as unrecoverable tool-mode variance (or close `B51` directly as won't-fix since unstripped round-trip is 6,840/6,840 and stripped `.gmd` files already validate cleanly at runtime).

---

## 1. Existing implementation and client code

- **Explorer reader/writer (`D:/ddon-client-explorer/crates/ddon-schema/src/gui_message.rs` & `gui_message/keys.rs`):**
  - When `hash_table` and all `Index::link` fields are present, `keys::check_chains` (`keys.rs:221-271`) verifies that each bucket's chain visits every key whose `jamcrc(name) & 0xff` equals that bucket exactly once, preserving the stored order. Identity round-trips are `6,840 / 6,840` byte-identical.
  - When `hash_table` and `link` are omitted (`None`), `keys::compute_chains` (`keys.rs:197-218`) chains each bucket by ascending `(hashA, entry_idx)`. `crates/ddon-schema/tests/conformance/text.rs:20-68` (`every_message_package_writes_without_its_derived_fields`) strips derived fields and checks that all 6,840 `.gmd` files write without error (`6,721 / 6,840` byte-identical, `119` differing only in chain order).
- **Client source / binaries (`D:/ddon-data-s2`):**
  - `D:/ddon-data-s2/recompilation/src/XFramework/rGUIMessage.h:134` declares `u32 insertINDEXIntoHashTable(MT_CTSTR name, INDEX* pInsertIndex, u32 hashMode);`, and `INSERT_RESULT` (`rGUIMessage.h:45-52`) includes `INSERT_FAILURE_HASH_MODE_UNKNOWN = 4`. Neither `insertINDEXIntoHashTable` nor `hashString` appears in the client ELFs (`DDOORBIS_3.elf.c`, `_ddo_launcherORBIS_2.elf.c`); they were dead-stripped because the runtime client only loads `.gmd` files.
  - `rGUIMessage::searchINDEXFromHashTable` (`DDOORBIS_3.elf.c:882915-883016`, `0x115DDF0`) when `hashMode == 0` walks `mpHashTable[CRC_1].pIndex` along `pLink`, comparing `pIndex->hashA == CRC_2 && pIndex->hashB == CRC_3` and only invoking `strcmp` when bit 31 (`isSameHashDiffName`) is set (`*(_DWORD *)pIndex < 0`). Because `isSameHashDiffName == 0` for all `61,532` keys in the PC client, bucket chain order does not affect runtime lookup behavior.

## 2. Measurements on all 6,840 PC `.gmd` files

All measurements were run against `D:\DDON_02030004\nativePC\rom` using Python scripts under `C:\ddon-dwarf-reconstructor-rust\specs\037-client-explorer\research\scripts\gmd-chain-order-1\`.

### Corpus breakdown (`verify_counts.py`, `classify_all.py`, `check_properties.py`)
- Total `.gmd` files: **6,840** (all `V10302`, `mLanguageId = 0`, `mUpdateTime = 0`, `mPackageName = "TextWeb"`, `0` `isSameHashDiffName` flags set, `0` mismatches).
- Files with `mIndexNum > 0`: **2,144** (**61,532** keys total).
- Files with >= 1 multi-key bucket chain: **1,605** (**7,164** multi-key chains total).
  - Files where every multi-key chain contains only duplicate key names (identical `hashA` and `hashB`): **1,427** (**1,474** chains, all in entry-ascending order).
  - Files with >= 1 multi-key chain containing distinct keys: **178** (**5,690** distinct-key multi-key chains).

### Why the `hashA`-ascending hypothesis was an artifact
Running `test_sorts.py` over the 178 distinct-key files (5,690 chains) showed `hashA` ascending matched `59/178` files (`3,019/5,690` chains) while `hashA` descending matched only `13/178` files (`833/5,690` chains), and `entry_idx` descending matched `54/178` files (`2,939/5,690` chains).

Inspection of adjacent chain pairs `(a, b)` in `check_ha_hb.py` revealed why both `entry_idx` descending AND `hashA` ascending correlated simultaneously despite `entry_idx` and `hashA` being statistically independent (`~0.500` correlation):
- In `item_name.gmd` (13,459 keys, 256 chains), `hashA` and `hashB` are uncorrelated (`same_dir = 173,502 / 347,626 = 0.4991`).
- Yet for every adjacent step `(a, b)` with `a < b` (out of descending `entry_idx` order):
  - `item_name.gmd`: **3,086 / 3,086 (1.000)** satisfy **both** `a.hashA < b.hashA` and `a.hashB < b.hashB`.
  - `achievement_name.gmd`: **268 / 268 (1.000)** satisfy both.
  - `named_param.gmd`: **224 / 224 (1.000)** satisfy both.
  - `npc_name.gmd`: **114 / 114 (1.000)** satisfy both.
  - `simple_text.gmd`: **28 / 28 (1.000)** satisfy both.
  - `spot_name.gmd`: **61 / 61 (1.000)** satisfy both.
  - `stage_list.gmd`: **37 / 37 (1.000)** satisfy both.
  - `common_dialog.gmd`: **76 / 76 (1.000)** satisfy both.

An unrecorded human edit history cannot correlate with `CRC32^2(name)` and `CRC32^3(name)` across 3,894/3,894 steps (`p ≈ 0`). The builder itself compared both `hashA` and `hashB`.

### Exact insertion rule comparison (`verify_counts.py`, `check_9_tail.py`)
Simulating insertion in entry order `0 .. mIndexNum`:

| Rule | Description | Exact files (all 6,840) | Exact keyed files (2,144) | Exact multi-key chains (7,164) | Non-trivial distinct files (171) |
|---|---|---|---|---|---|
| `ha_ge` (current `keys.rs`) | Sort `(hashA, entry_idx)` asc | 6,721 | 2,025 | 4,493 | 52 |
| **`both_ge`** | Walk while `new.hashA >= cur.hashA && new.hashB >= cur.hashB`, insert before `cur` | **6,831** | **2,135** | **6,870** | **162** |
| `tail` | Append at chain tail (FIFO) | 6,678 | 1,982 | 2,562 | 9 (+7 tied) |
| **`both_ge` OR `tail`** | Either mode | **6,840** | **2,144** | **7,164** | **171** |

- **Zero files (`0 / 6,840`) fall outside `both_ge` and `tail`.**
- `both_ge` matches **100% of `hash_table[256]` heads and `linkOffst` values byte-for-byte** in **6,831 / 6,840** files (including `item_name.gmd`, `achievement_name.gmd`, `named_param.gmd`, `npc_name.gmd`, `common_dialog.gmd`, `spot_name.gmd`, `stage_list.gmd`, `simple_text.gmd`, `character_edit_dialog_win.gmd`, `q20035003_00.gmd`, `q60200107_00.gmd`).
- The **9 files** not matched by `both_ge` (8 distinct files, as `uGUI_Credits.gmd` is duplicated) all match **`tail`** 100% (294/294 chains):
  1. `launcher\browser_win\ui\00_message\ui\system_launcher_win.gmd` (26 keys, 2 chains)
  2. `stage\st0151\st0151\ui\00_message\ui\uGUI_Credits.gmd` (484 keys, 157 chains)
  3. `ui\uGUICredit\ui\00_message\ui\uGUI_Credits.gmd` (twin of #2; 484 keys, 157 chains)
  4. `tguide\tutorial_guide_110\ui\00_message\tutorial_guide\steps\tutorial_guide_step110.gmd` (4 keys, 1 chain)
  5. `tguide\tutorial_guide_24\ui\00_message\tutorial_guide\steps\tutorial_guide_step24.gmd` (2 keys, 1 chain)
  6. `ui\gui_cmn\ui\00_message\ng_word\ng_word_charcter.gmd` (45 keys, 2 chains)
  7. `ui\gui_cmn\ui\00_message\ng_word\ng_word_chat.gmd` (194 keys, 33 chains)
  8. `ui\gui_cmn\ui\00_message\ui\CaplinkError_res.gmd` (44 keys, 4 chains)
  9. `ui\gui_cmn\ui\00_message\ui\chatfilter_res.gmd` (12 keys, 1 chain)

### Unrecoverability of the 9-file mode choice (`check_distinction.py`, `check_internals.py`)
Checking all 6,840 files' header fields and inspecting all 8 distinct `tail` files against `both_ge` files in `ui\gui_cmn\ui\00_message\ui\`:
- All 6,840 files have `(mLanguageId=0, mUpdateTime=0, mPackageName="TextWeb")`.
- Both groups have `mIndexNum == mMessageNum`, `0` trailing bytes, UTF-8 messages, and ASCII keys, and coexist under `ui\gui_cmn\ui\00_message\ui\`.
- Thus no header or structural signal inside a `.gmd` file distinguishes whether its tool run used `both_ge` or `tail`; only an external per-path list or an exported metadata field could separate those 9 files.

## 3. Verdict and recommendation for `B51`

- **Verdict:** The 119-file discrepancy is **not** unrecorded edit history. `both_ge` is the exact deterministic builder rule for **6,831 / 6,840** files (missing only the 9 `tail`-mode files whose builder-mode choice is not stored in the `.gmd` header).
- **Recommendation:**
  - **Preferred:** Do a small, low-risk fix in `D:/ddon-client-explorer/crates/ddon-schema/src/gui_message/keys.rs` (`compute_chains`) switching `(hashA, entry_idx)` ascending to `both_ge`, bringing derived-stripped byte-identical writes from `6,721 / 6,840` to `6,831 / 6,840`, and close `B51` with the remaining 9 `tail`-mode files accepted as unrecoverable tool-mode variance (just as unstripped writes already stay `6,840 / 6,840` byte-identical and all stripped `.gmd` files are functionally valid for the client).
  - **Alternative:** Close `B51` directly as `won't-fix / unrecoverable` if the gap between `6,721` and `6,831` stripped byte-identical files does not justify touching `keys.rs`, since unstripped identity is already `6,840 / 6,840` and runtime lookup is order-independent.

## Scripts and outputs
Under `C:\ddon-dwarf-reconstructor-rust\specs\037-client-explorer\research\scripts\gmd-chain-order-1\`:
- `analyze_gmd.py` — corpus parser and initial chain-order summary
- `classify_all.py` — file- and chain-level classification across all 6,840 `.gmd` files
- `test_sorts.py` — exhaustive test of 18 candidate single-key asc/desc sort orders
- `check_ha_hb.py` — proof of `1.000` joint `(hashA, hashB)` ordering on non-descending entry steps
- `test_buggy_cmp.py`, `inspect_9_fails.py`, `check_9_tail.py` — verification of `both_ge` (6,831/6,840) and `tail` (9/6,840, 0 neither)
- `check_properties.py`, `check_distinction.py`, `check_internals.py`, `verify_counts.py` — full counts and structural comparison
