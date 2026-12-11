
Summary:
1. 0x6901500b is **cPrioThkCmdIsPhotoAct** and 0x1392b6e7 is **cPawnActInterPhotoAction**. JAMCRC name matching found each one exactly once, and both controls matched as well.
2. Both are in PC 03040008, in all four PC dumps, and in the PS4 season 3.4 app. They are absent from all five IDA9.3 PS4 builds, 02020005 included. The packed PC `DDO.exe` files (02030004, 02030010, v1.1, v3.05) can't be read for strings.
3. In PC 03040008, IsPhotoAct derives from cPrioThkCmdIsBase and inherits its `load`, which reads one bool. PhotoAction derives from cPawnActInterBase, and its `load` reads an f32, then a u32.
4. With these added, **priothk.ptk reads 26,603 of 26,603 bytes (192 of 192 codes)** and **pwact_tbl.paa reads 79,044 of 79,044 bytes (354 records)**.
5. All of this comes from PC 03040008, so it is a lead, not a fact of build 02030004. Moves the lead number by up to +2 once readers land.

## Method
- `scripts/jamcrc_scan.py` hashes every identifier-like run in a binary (3 to 120 bytes) and each `::` suffix of it, using `(crc32 ^ ~0) & 0x7fffffff`. Outputs: `out/scan_pc0304.txt` and `out/scan_all.txt` (15 binaries).
- The controls were cPrioThkCmdIsHp and cWSCSound. They were found in every unpacked binary.
- Each name occurs once in each PC dump, at file offsets 0x17e5ba4 and 0x187250c.
- I read addresses with `scripts/pe_xref.py` and `objdump -d` (Strawberry) on `2022_01_29_DDO_DUMP_FIX.exe` (SHA-256 `f1c974d0…fa20`), plus IDA 9.5's `.c` export as text. Disassembly: `out/pc0304_*.asm`.
- I did not use IDA's MCP: `private_copy.sh` copies only the season 2 database.

## cPrioThkCmdIsPhotoAct (ptk)
- **Registration:** function 0x1A66F70, DTI object 0x21AD5A4. Parent is cPrioThkCmdIsBase (0x21AD124), size 8.
- **Construction:** newInstance at 0xAE9360 sets `mIs = 1`. The object vtable is at 0x1C728A8.
- **Load:** slot 6, 0xAE7780. It reads one byte as a bool into +4 (mIs). The same address is in cPrioThkCmdIsBase's vtable (0x1C72308), so the `load` is inherited. The season 2 source matches: `cPrioThkCmdIsBase::load`, `readData(r, mIs)`.
- **The two stubbed loads,** from the same binary:
  - cPrioThkCmdAddEnemyHp: registration 0x1A663B0, DTI 0x21ACEC4, size 0xC, vtable 0x1C71FF0. Its `load` at 0xAE6D90 reads a bool into +4 (cPrioThkCmdAddBase's mFilter), then a bool into +8 (mIsMax).
  - cPrioThkCmdAddEnemyRange: registration 0x1A663F0, DTI 0x21ACEA4, vtable 0x1C71FC8. Its `load` at 0xAE6E10 reads the same two bools, the second being mIsFar.
  - Neither class appears in priothk.ptk: 0 uses.

## cPawnActInterPhotoAction (paa)
- **Registration:** function 0x1A3B9C0, DTI object 0x2193184. Parent is cPawnActInterBase (0x2192A84, whose own parent is MtObject), size 0xC.
- **Construction:** newInstance at 0x8D28A0 sets +4 to 150.0f and +8 to 0. The object vtable is at 0x1BE6118, and getDTI at 0x8C95E0 returns 0x2193184.
- **Load:** slot 8, 0x8D0180. It reads an f32 (the reader's +0x24) into +4, then a u32 (the reader's +0x08) into +8.
- **Save:** slot 9, 0x8D32F0. It writes an f32 (+0x1C), then a u32 (+0x08).
- **Slot mapping:** MSVC slot = PS4 slot − 1. On PS4, cPawnActInterBase's `load` is slot 9 and `save` slot 10.
- **The file's one instance** (at 0x130a9) holds 150.0 and 0, the constructor's defaults.

## Files
Extracted with the lane's release CLI: `extract --filter '**/*.{paa,ptk}'` over `D:/DDON_02030004/nativePC/rom` (18,918 archives, 2 entries).

| File | Before | With the PC classes |
|---|---|---|
| priothk.ptk | stops at code 157 of 192, 0x561a (22,042 of 26,603 bytes) | **192 of 192 codes, 26,603 of 26,603 bytes** |
| pwact_tbl.paa | stops at 0x130a9 | **79,044 of 79,044 bytes, 354 records, 1 PhotoAction** |

- **ptk:** `scripts/ptk_walk.py` walks with the season 2 source loads, reduced to their no-refill path; a class without its own `load` takes its base's. `--without-pc` reproduces LAST-READERS-2's stop exactly. Outputs: `out/ptk_walk.out`, `out/ptk_walk_without_pc.out`.
- **paa:** `scripts/paa_walk2.py` extends `paa_walk.py`. It uses the enums of the side branch `last-readers-2-paa-wip`, saved through `git show` as `out/classes_paa_wip.rs`. The baseline reproduces the 0x130a9 stop. Outputs: `out/paa_walk2.out`, `out/paa_walk_baseline.out`.

## Source each reader would cite
Cite PC 03040008 `2022_01_29_DDO_DUMP_FIX.exe`:
- **ptk:** IsPhotoAct's registration 0x1A66F70 and the inherited `load` 0xAE7780. For the two stubs if ever needed: 0xAE6D90 and 0xAE6E10.
- **paa:** registration 0x1A3B9C0, `load` 0x8D0180, `save` 0x8D32F0.

This is a build other than 02030004, so a lead. Two things support it: every byte of both files is read, and the PhotoAction values equal its constructor's defaults. The PS4 season 3.4 app has both names (`CUSA02053-app/DDOORBIS.elf`, offsets 0x21c6a8d and 0x21de1c7); it is a second lead and has no database.

## Not verified
- The reader vtable slots (+0x24 as readF32, +0x08 as readU32) are inferred from `fstp` and the save's `movss`. LINKAGE-ENEMY-1 found +0x08 as readU32 the same way.
- The member names of PhotoAction's f32 and u32: no property list registers them (its createProperty at 0x8C8960 is `ret 4`).
- The ptk walker's per-class reads come from the source text, not from the generator.

## Decisions for you
- `out/extract/` holds the two client files (105,647 bytes of game data), and `out/classes_paa_wip.rs` is a copy of the lane's file. Commit neither unless you want them in git.
- `out/paa_walk_baseline_tmp.py` is a `sed` copy of `paa_walk.py`.

No git or repository change was made outside `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/dti-ids-1/`.
