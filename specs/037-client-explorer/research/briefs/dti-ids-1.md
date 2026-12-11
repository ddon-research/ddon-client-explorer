Slots: none.

# Brief: plan-DTI-IDS-1: the classes behind DTI ids 0x6901500b and 0x1392b6e7, and their loads (037 B2073's last two)

Role: researcher, plan-DTI-IDS-1. Backlog B2073 (037). Read-only. Time box: 60 minutes.

IDA: read-only, on private copies (scripted idalib or this variant's MCP server); never save a database.

## Why

The lead number of spec 037 is 289 of 295 once LAST-READERS-2 merges. Its handoff (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/last-readers-2/handoff.md`; read it) leaves two classes unread. Each one's single client file (PC 02030004) holds an element of a DTI-chosen list whose class no season 2 source names:
- **rPriorityThink** reads 157 of 192 command codes, then stops at 0x561a on DTI id **0x6901500b**. Two of its command loads are stubs in the recompilation sources.
- **rPawnAIAction** (the `cPawnAIActInter` list) reads to 0x130a9 of 79,044 bytes, then stops on DTI id **0x1392b6e7**.

Neither id matches a name in the season 2 sources, IDA's header or the PS4 ELF's DTI names (`dti_search.py` beside that handoff). The client is PC 2.3, so these are likely classes the PS4 02020005 build lacks. A DTI id is the JAMCRC of the class name (`ddon_client::dti::class_id`), computed at startup, so it never appears as bytes.

## Do

1. **Name the two ids.** Compute the JAMCRC over every class-name-like string in each binary below, and match it. LINKAGE-ENEMY-1 (`specs/037-client-explorer/research/linkage-enemy-1/`, its `scripts/`) found rLinkageEnemy's DTI registration this way in the PC 03040008 dump.
   - PC 03040008 `D:/research/DDON-binaries/IDA9.5/PC_DDON_03040008/2022_01_29_DDO_DUMP_FIX.exe` (with IDA 9.5's `.c` export beside it);
   - the other dumps under `D:/research/DDON-binaries/PC/`;
   - the PS4 builds under `D:/research/DDON-binaries/IDA9.3/`, including the season 3.4 app LINKAGE-ENEMY-1 found.
2. **For each class found:**
   - its DTI registration (parent, size);
   - its vtable's `load` with the reads in order;
   - the stub command loads rPriorityThink needs, if the same binary has them.
3. **Check against the files:** with those loads, does each file read to its end? Extend LAST-READERS-2's `paa_walk.py` under your output folder. Say how many bytes are accounted for, of how many.

## Rules

- Read-only: no repository change outside your output folder, and no git change.
- IDA only on a private copy under `C:/ddon-dwarf-reconstructor-rust/target/ida/`. Open without saving; never rename, retype or comment.
- Never write into `D:/research`, `D:/DDON_02030004` or `D:/ddon-data-s2`.
- Say "N of M" with M stated.
- Never delete files by hand.

## Done

Your scripts and outputs go under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/dti-ids-1/`. Your final message is the report, which the hook saves as `report.md` there, at most 600 words:
- each id's class;
- the binary, and its registration and load addresses;
- the reads;
- each file's bytes accounted for;
- the source each reader would cite. A build other than 02030004 is a lead; say so.
