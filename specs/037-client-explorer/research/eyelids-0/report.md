
- The eyelids flag can never be set for the goblin, so montage 70 never applies to em010100.
- For the 4 enemies that can have the flag, it changes with the motion being played, so their line stays `inferred` as a permanent limit.
- For every other enemy, the eyelids clause in `enemy export`'s line should go, and enemy step 2 is no longer held by it.

## The flag's setters
In the PS4 ELF, read on a private IDA copy (`target/ida/dme_color_0/`) with no change and no save:
- **`cpStatusChange::cpStatusChange` (0x539534) and `MyDTI::newInstance` (0x53937e):** set `mFlgEyelidsMontage` (+0x1598) to 0.
- **`uEnemy::update`, the store at 0x8f53f9:** the only other writer I found. It runs only when `i_6[index].enemyFlag & 0x400` is set (test at 0x8f53b5). It then stores `mObjStatus bit 31 || cpOcdCtrl::isOcdActive(0x1003)`.
- **What sets bit 31:** `mObjStatus` bits come from the current motion's sequence flags (`uCharacter::updateObjStatus`: `mObjStatus |= 1 << SEQUENCE_INFO.work[24..28]`). OCD 0x1003 is a run-time effect state.
- **Which enemies can have it:** in `EM_BASIC_INFO` (`i_6` at 0x1befe40), 4 of 386 ids carry flag 0x400: 0x015720, 0x015721, 0x080600 and 0x070950. The goblin's flag is 0x0 (`research/scripts/enemy-evidence-1/em_basic_info.txt`).

Search scope: the writer search covered only functions whose names contain StatusChange, uEnemy or Em, so a writer elsewhere would be missed.

## Montage 70's parts
- `applyMontage(70, PARTS_ON, 0)` takes `mindex[70 % montage_max]` (ENEMY-EVIDENCE-1 §6).
- I did not read the goblin's montage 70 parts. The question is moot for it, because its flag is never set.

## The ruling
1. **For the 4 ids with flag 0x400:** the montage follows the motion being played and OCD 0x1003, which the export cannot know. It is a permanent limit, and the line stays `inferred`.
2. **For the other 382 ids:** the game never applies montage 70. The clause is not a limit; the line is wrong to print it.
   - **The change:** `crates/ddon-cli/src/enemy.rs`, line 380 on main a78819e, prints the clause only for those 4 ids. They become a 4-entry constant table, with the PS4 `i_6` address beside it.
   - **The size:** about 15 lines and one table row, from 0x010100 without the clause and 0x015720 with it.
   - **One check before relying on the table:** `i_6` was read from the PS4 build 02020005. Whether PC 02030004 has the same 4 ids is unmeasured.

With DME-COLOR-1 merged, the goblin's step 2 would be left with only permanent limits.

No new files were written. The evidence is the existing `research/scripts/enemy-evidence-1/em_basic_info.txt` and the IDA addresses above.
