# Handoff: plan-LAST-READERS-2 (037 B2073; plan-P5)

State: done for four classes. rPriorityThink and rPawnAIAction each read all but the part of their one client file that holds a class the season 2 sources and ELF do not have. Those two are left, with their evidence below.

## The lead number

Classes read and written back byte for byte, of 291 (`verify` from the release CLI over `D:/DDON_02030004/nativePC/rom`).

| Where | Classes read | Classes with files and no reader |
|---|---:|---:|
| main 80b83c7, before | 285 | 6 |
| 005089a (the three classes of `last-readers-1-wip`) | 288 | 3 |
| a5c821e (with rWeatherInfoTbl) | 289 | 2 |
| fdc4615, the tip (the merge of main 143ed91) | 289 | 2 |

This package moved the count by 4. The brief expected up to 5; the coordinator's scope change made it up to 6 with rPawnAIAction.

## Where the code is

- Lane `D:/ddon-client-explorer-wt/montage-1`, branch `last-readers-2`, tip `fdc4615`, signed, nothing pushed. Its commits over main 80b83c7: the merge of `last-readers-1-wip`, 005089a, d8c3d1e, a5c821e, 6c6c722 (fmt), 13e90a8 (clippy), and fdc4615 (the merge of main 143ed91, clean).
- The tip holds main 143ed91: the merge commit is that merge.
- Side branch `last-readers-2-paa-wip`, tip `442f045` (on a5c821e): rPawnAIAction, not gated (below).

## Per class

| Class | How | `verify` (files, read, round trip) | PS4 route |
|---|---|---|---|
| rSoundBossBgm (`.sbb`) | hand module | 1, 1, 1 | `Same`: fixed-width values, no pointer |
| rAbilityList (`.abl`) | hand module, `BufferNeedSize` stored | 1, 1, 1 | `Same`: fixed-width values, no pointer, the size kept as read |
| rMagicCommandList (`.mgcc`) | hand module | 1, 1, 1 | `Same`: fixed-width values, no pointer |
| rWeatherInfoTbl (`.wta`) | generated (`cargo xtask tbl2`) | 1, 1, 1 | `Same`, as every generated rTbl2 class: each value at its own width, no pointer |
| rPriorityThink (`.ptk`) | unread | 1, 0, 0 | none |
| rPawnAIAction (`.paa`) | unread on the tip; read but for one element on the side branch | 1, 0, 0 | none |

- **rAbilityList:** `BufferNeedSize` stays a stored field. Its `save` (`rAbilityList.cpp`) writes `getAllocateSize`'s value, a sum of in-memory record sizes, which the file's contents do not give (LAST-READERS-1's `abl_probe.py`: 72,476 derived, 98,728 stored).
- **The three hand modules** were LAST-READERS-1's, unbuilt. Two fixes: the boss music's "count past the end" row set a count of 2 over one 16-byte record, which the one-byte-per-item count check lets through, so it now sets 20; the ability rows' slices are typed.
- **rWeatherInfoTbl** is 4 records with 66 commands: cWSCEpv 12, cWSCSound 36, cWSCSoundRnd 12, cWSCSoundVolume 4, cWSCTimer 2.

Rows: `counted_lists.rs` 31 (the three hand classes), `weather_info.rs` 21 (no record, a record without commands, one, many; each command class's DTI id; the record count, a command count past the end, an id no class has, a trailing byte; another version; field table rows), generator rows in `xtask/src/tbl2/tests.rs` (+6, 86 to 92: the DTI-chosen list, the reader's vtable lookup, and four refusals: a base load outside a record, a stubbed variant load, a load of a class that is not a base, a use of the vtable). Conformance: one row in `tables` (`.sbb`, `.abl`, `.mgcc`, which also join the family's PS4 crossing) and one in `tbl2` (`.wta`).

## What the generator reads now

- **`nDDOIO::readMtArrayEx`** (`nDDOIO.h`): a count, then per element the `u32` DTI id of its class and that class's `load`. It is generated as `t::List<{Base}ByDti>`, an enum with one variant per class that is the array's class or derives from it and has a `getDTI` body, each behind its id. Any variant whose `load` does not read refuses the whole class. An id no variant has is refused at read time.
- **DTI ids:** `ddon_client::dti::class_id(name)` is jamcrc of the name with the top bit clear. All 292 ids of the class table (`dti_table.rs`) agree, and every id the `.wta` file holds is one of these.
- **`this->Base::load(r)`** inside a record class's own `load` reads the base's load into the same record. A template's instance (`cResPath<rSoundRequest>`) has the template's members.
- **A virtual call's lookup on the reader** (`*(&r + 0)`, MtDataReader's vtable pointer, then a slot loaded from it) reads nothing, so the generator passes over it. A statement that uses either value is refused (planted once: removing the refusal fails its row).

## What is left, with the count it moves

**rPriorityThink (+1).** The generator reads all 79 command classes but two: `cPrioThkCmdAddEnemyHp::load` and `cPrioThkCmdAddEnemyRange::load` are `DDON_STUB` in the sources and have no body in the DWARF bundle. Their ids are not in the client file. With those two left out of the enum (tried, not committed), `priothk.ptk` reads 157 of its 192 codes and stops at 0x561a: code 157 (at 0x5611) holds 3 commands, `cPrioThkCmdIsBattle` (1 byte), then the DTI id **0x6901500b**, one byte, then `cPrioThkCmdRetActInter` at 0x561f.

**rPawnAIAction (+1), on `last-readers-2-paa-wip`.** The coordinator's ruling and the ELF give the path:
- `cPawnAIActInter::load` is inlined into `nDDOIO::readMtArray<cPawnAIActInter>` (0x1AAB3F0; `DDOORBIS.elf.c` line 6537801). The generator gets it as that caller's code, `mNameID = r.readU32(); nDDOIO::readData(r, mpCmdInter);`, from a table in `xtask/src/tbl2.rs`.
- `readData` of a `cScopedPtr<T>` is the DTI id of the object's class and that class's `load`. The id of `MtObject` (`ps__1` in the export) means no object and nothing more read. It is generated as an enum with a `None` variant.
- Every `cPawnActInter*` class with a DTI reads. `pwact_tbl.paa` then reads to 0x130a9 of 79,044 bytes: the last records' first interface holds the DTI id **0x1392b6e7** (`paa_walk.py`).

**Neither id has a name** in the season 2 sources' class declarations, IDA's `DDOORBIS.elf.h`, or the export's `MtDTI` constructor names (`dti_search.py`, `dti_search.out`, with two known ids as controls). The client is PC build 02030004, so these are classes this PS4 build (02020005) does not have. Their layouts need PC 2.3 evidence: the PC client itself (its strings are not readable in `DDO.exe` as it is on disk), or the season 3 PC database as a lead. I did not guess a layout from the bytes.

**For whoever takes them:** the paa side branch needs rows for the `Object` kind (generator and `ddon-client`), and then a layout for 0x1392b6e7; the ptk needs the `refused` variants the paa branch does not have, or bodies for the two stubbed loads, and a layout for 0x6901500b.

## Gates, with their seconds

| Gate | Result | Seconds |
|---|---|---:|
| `cargo xtask check` at 13e90a8 (no client folder) | exit 0; coverage workspace 87.9%, ddon-client 90.4% | 354 (coverage 315) |
| the same at fdc4615, the merge of main | exit 0; coverage workspace 87.8%, ddon-client 90.4% | 655 (a cold build after the merge) |
| `cargo xtask conformance tables` at 005089a | 6 passed | 133 (debug build included) |
| `cargo xtask conformance tbl2` at d8c3d1e | 1 passed | about 120 (build included), the row 0.1 |
| `cargo xtask conformance tables tbl2` at fdc4615 | 7 passed, the milestone rows left out | 157 (build included) |
| `verify` from the release CLI at 005089a | exit 0, 288 of 291 | 615 (the release build included) |
| `verify` at a5c821e | exit 0, 289 of 291 | 693 (the release build included) |
| `verify` at fdc4615 | exit 0, 289 of 291 | 668 (the release build included) |
| own rows: `counted_lists` 31, `weather_info` 21, `xtask tbl2::` 92 | passed | under 4 each once built |

The first two `check` runs on the tip failed at fmt and then at clippy (`clone` on a `Copy` array; `inlined` past 85 lines); 6c6c722 and 13e90a8 fix them.

## For the coordinator

- The catalog test's "class without a reader" row stays on `paa`: rPawnAIAction is unread on the tip.
- `unread.txt` lost rSoundBossBgm, rAbilityList, rMagicCommandList and rWeatherInfoTbl.
- D had 71 GB free at the start.
