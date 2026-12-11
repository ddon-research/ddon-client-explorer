Slots: none.

# Brief: plan-LINKAGE-ENEMY-1: rLinkageEnemy in every DDON binary on the machine (037 B2125)

Role: researcher, plan-LINKAGE-ENEMY-1. Backlog B2125 (037). Read-only. Time box: 60 minutes.

IDA: read-only, on private copies (scripted idalib or this variant's MCP server); never save a database.

## Why

The user, 2026-12-04, ruling D4: "Add all four and check in all the binaries if you can find something related to rLinkageEnemy."

The class census M grows from 291 to 295. rShader2, rShaderPackage and rSoundSourceOggVorbis come from beside `rom`, and rLinkageEnemy from `rom` (FILES-INVENTORY-1, `specs/037-client-explorer/research/files-inventory-1/report.md`).

What is known of rLinkageEnemy:
- Its 3 `.lae` files (386 bytes) are extractions from `EM022000.arc`, `EM080400.arc` and `EM080500.arc` in the PC 02030004 client (`D:/DDON_02030004/nativePC/rom`). Each has magic `lae\0` and version 1.
- The season 2 PS4 ELF (02020005) has no such class, and the recompilation sources do not name it.
- The class page `D:/ddon-data-s2/docs/reference/resource-classes/game-data-other/rLinkageEnemy.md` gives its DTI id `0x53dec7d3`, the JAMCRC of its name, and says season 3 PC names `lae`, a lead only.

The reader needs a `load` (or `save`) to cite, and the class's members and their order.

## Where to look, every binary

Name each binary you search and whether the class is in it. Search for the name `rLinkageEnemy`, the DTI id `0x53dec7d3` (as an immediate and as little-endian bytes), the extension string `lae`, and the class's `load`, `save`, `getExt` and DTI registration.

- **PS4 ELFs with DWARF:** `D:/research/DDON-binaries/IDA9.3/PS4_DDON_{00020004_2015-07-24,01000006_2015_09_08,01020003_2015-12-15,02000004_2016_06_15,02020005_2016_12_21}/`.
  - Each holds `DDOORBIS.elf`. 00020004, 01020003 and 02000004 also hold the launcher `_ddo_launcherORBIS.elf`.
  - The IDA 9.3 databases and exports (`.elf.h`, `.elf.c`) sit beside them.
  - DWARF needs no IDA: `llvm-dwarfdump --name=rLinkageEnemy` (or the Orbis tools) on each ELF.
- **The PC season 3 client:** `D:/research/DDON-binaries/IDA9.5/PC_DDON_03040008/` (IDA 9.5 database) and `IDA9.3/PC_DDON_03040008/`.
- **The other PC builds:** under `D:/research/DDON-binaries/PC/` (`01010004`, `02030004`, `02030010`, `03040008`, and the `*_DDO_DUMP*.exe` dumps). 02030004 is the client whose files these are: its executable is the most direct evidence. It has no symbols, so look for the DTI registration by id and the `lae` string, then the `load` its vtable names.
- **Ghidra:** `D:/research/DDON-binaries/Ghidra11.4/` has PS4 and PS3 decompiled exports (`*.out.c`).
- **PS3, PSV, Android:** skip them after a byte search for the name and the id, unless it finds something.

## Do

1. **A table:** binary, build or version, the class found (yes or no), and what was found (DWARF type, `load`, `save`, vtable, DTI registration, string), each with its address.
2. **The layout,** wherever a `load` or DWARF type exists:
   - the members and their order;
   - the read calls, in order;
   - the version check.

   Checked against the 3 files' bytes: every byte accounted for.
3. **The best source for the explorer's reader,** and what it cites. Say whether the PC 02030004 executable's own `load` can be the citation.

## Rules

- Read-only: no repository change outside your output folder, and no git change.
- IDA only on a private copy of a database under `C:/ddon-dwarf-reconstructor-rust/target/ida/`. Open without saving; never rename, retype or comment.
- Never write into `D:/research`, `D:/DDON_02030004` or `D:/ddon-data-s2`.
- Say "N of M" with M stated.
- Never delete files by hand.

## Done

Your scripts and outputs go under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/linkage-enemy-1/`. Your final message is the report, which the hook saves as `report.md` there, at most 700 words:
- the table;
- the layout, with every byte of the 3 files accounted for;
- the source to cite.
