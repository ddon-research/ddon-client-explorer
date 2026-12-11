
- I found rLinkageEnemy's code in 2 of 30 binary files: PC 03040008 (in every copy of that build) and the PS4 season 3.4 ELF. Only PC 03040008 can be read as code here.
- The season 2 ELF has the source files `prog\rLinkageEnemy.cpp`, `sLinkageEnemy.cpp` and `tLinkageEnemy.cpp`, but they compiled to nothing: their DWARF units hold only system-header types and their symbol ranges are empty.
- PC 02030004's DDO.exe (the client these files come from) is packed. Its strings can't be read, and no unpacked copy of it is on the machine, so its own `load` can't be cited.
- The citable `load` is PC 03040008's, at 0xAAA0A0. It accounts for 386 of the 3 files' 386 bytes.
- The DTI id never appears as bytes in any file (0 hits, little- or big-endian). It is worked out from the name when the program starts.

## Table

| Binary | Build | Class | What was found (address) |
|---|---|---|---|
| PS4 `DDOORBIS.elf` | 00020004, 01000006, 01020003, 02000004 | no | 0 hits for `LinkageEnemy`; the control string `rArchive` is found 1,198–1,366 times |
| PS4 `_ddo_launcherORBIS.elf` | 00020004, 01020003, 02000004 | no | 0 hits |
| PS4 `DDOORBIS.elf` | 02020005 | **only empty files** | The `rLinkageEnemy.cpp` unit at 0x1199cfb3 (0xc99 bytes): 0 class DIEs; the file symbol is #22284 and nothing follows it. `sLinkageEnemy.cpp` is at 0x13fc7389 and `tLinkageEnemy.cpp` at 0x15a99b86, neither with Linkage types. The `cQuestTask::cQuestProcess::*LinkageEnemyFlag*` functions (0x1b45c0, 0x1b6c10, 0x1b6c20, 0x1b45d0) are 3 bytes each. |
| PS4 app `DDOORBIS.elf` + launcher | `publishDDO_PS4_03_04_Master` (season 3.4) | **yes** (strings only) | Stripped (no section headers). The class names, `lae` (0x21db730), `rLinkageEnemyXml`, `lae.xml` and the property names are present. There is no IDA database for it. The launcher: 0 hits. |
| PC `DDO.exe` | 01010004, 02030004 (= `DDO_v2.3.0.exe`, same SHA-256), 02030010, `DDO_v3.05.exe` | packed, can't tell | `rLinkageEnemy` 0 hits, and the control string `rArchive` also 0 hits |
| PC dump `2022_01_29_DDO_DUMP_FIX.exe` | 03040008 (`publishDDO_PC_03_04_Master`) | **yes** | DTI registration at 0x1A620C0: `"rLinkageEnemy"`, parent cResource, size 0x90, object 0x21AB514. Vtable at 0x1C66398: getExt at [6] 0xAAA010 returns `"lae"` (0x1C66434); `load` at [10] 0xAAA0A0; `save` at [11] 0xAAA340. Its createProperty at [3] 0xAA9DF0 is just `ret 4`. `rLinkageEnemyXml` (0x1A62100, size 0x98) has its vtable at 0x1C663D4. |
| The other 03040008 dumps and the installed `DDO.exe` | 03040008 | yes | Same string offsets as the dump above |
| Ghidra `DDOORBIS.elf.out.c`/`.h` (02020005), `EBOOT.ELF.out.*` | — | no | 0 hits. `EBOOT.ELF` is the 2012 PS3 Dragon's Dogma, not DDON. |
| PS3 `.self`/`EBOOT.BIN` (00010007, A0105); PS Vita `eboot.bin` | — | can't tell | All are encrypted SCE files (magic `SCE\0`): 0 hits. The Vita title is Dragon's Dogma Quest. |
| Android | — | skipped | A Unity app, not MT Framework |

## Layout (PC 03040008, 32-bit)

Size and nested classes:
- rLinkageEnemy is 0x90 bytes and derives from cResource.
- `mLinkageEnemyInfoList` (an array of `cEmInfo*`) is at +0x68, and `mEmParamInfoList` (an array of `cEmParamInfo*`) at +0x7C.
- `rLinkageEnemyXml` registers these two names, plus its own `mEnemyId` (u32) at +0x90.
- `cEmInfo` (0x24 bytes): u8 at +4, s32 at +8, s32 at +12, and a list of `cEmOperateParam` at +16.
- `cEmOperateParam` (0xC bytes): u8 at +4, s32 at +8.
- Neither of these two registers any properties (both createProperty functions are `ret 4`), so their member names are unknown.
- `cEmParamInfo` (0xC bytes): `mParamID` (u8) at +4 and `mParam` (s32) at +8, registered at 0xAA9D30.

Read order in the `load` at 0xAAA0A0 (the DataReader's virtual at +8 is readU32):
1. A u32 that must equal 0x0065616C (`lae\0`), compared at 0xAAA0C4.
2. A u32 that must equal 1, compared at 0xAAA0D6. Either mismatch returns false.
3. The `cEmInfo` list (reader at 0xAA91D0): a u32 count, then for each entry a u8, s32, s32, and its operate list.
4. Each operate list (reader at 0xAA9390): a u32 count, then for each entry a u8 and an s32.
5. The `cEmParamInfo` list (reader at 0xAA94D0): a u32 count, then **only a u8** per entry. `mParam` is never read; objdump confirms there is no readS32 call in that reader.

The `save` at 0xAAA340 (the same body is at 0xAA9C90) writes the same sequence through 0xAA9610, 0xAA9690 and 0xAA9700.

Checked against the files with `parse_lae.py`: **386 of 386 bytes read, in all 3 files**.

| File | Bytes read | cEmInfo entries | cEmParamInfo values |
|---|---|---|---|
| em022000 | 154 of 154 | 6 | ids 1..5 |
| em080400 | 213 of 213 | 9 | ids 1..10 |
| em080500 | 19 of 19 | 0 | ids 1..3 |

## Source to cite

Cite the PC 03040008 executable `2022_01_29_DDO_DUMP_FIX.exe` (SHA-256 `f1c974d0…fa20`):
- the `load` at 0xAAA0A0, with its readers at 0xAA91D0, 0xAA9390 and 0xAA94D0;
- the `save` at 0xAAA340;
- the DTI registration at 0x1A620C0.

It is another build than the files' build (02030004), so it is a lead, not a fact of that build. Two things support it: the files carry version 1, which is the version this `load` accepts, and every byte of the 3 files is read.

The 02030004 executable's own `load` can't be the citation: it is packed and there is no unpacked copy of it on the machine.

I did not use IDA's MCP. The disassembly and decompile are corroboration only: I read the existing IDA 9.5 `.c` export as text and ran objdump on the dump.

## Not verified

- The meaning of the property type words 0x10004 and 0x1000A. I read them as u8 and s32 by matching them with the reads and writes.
- The member names inside cEmInfo and cEmOperateParam.

Everything is in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/linkage-enemy-1/`:
- the scripts: `scripts/bytesearch.py`, `bytesearch2.py`, `context.py`, `filesyms.py`, `cufind.py`, `pe_read.py`, `parse_lae.py`;
- their outputs, in `out/`.
