
I inventoried 20,055 files: 19,981 in the five folders beside `rom` and the 74 unclassed files under `rom`. One file is unknown (`system/help/system.hlp`).
The folders beside `rom` hold three MT classes that are not in M: rShaderPackage, rShader2 and rSoundSourceOggVorbis. The explorer's catalog already has all three.
Of the 74 files under `rom`, only `lae` is an MT resource (rLinkageEnemy, 3 files). The dds, txt and tags files are tool leftovers: ARCtool output and two "[]" sidecars.
Adding the folders makes the denominator 294, adding `lae` makes it 292, and adding both makes it 295.
I also found that the loose files under `rom` that M counts are extractions: folders written in 2023–2025 beside the archives shipped in 2015–2017.

**Command:** `python -X utf8 -I specs/037-client-explorer/research/files-inventory-1/scripts/inventory.py`. It reads `D:/DDON_02030004/nativePC`, the explorer's `dti_table.rs` and `target/explorer/last-readers-1-verify.txt`. The census set it builds is 291 of 291: 285 classes read plus 6 unread. It writes `scripts/out/inventory.tsv` (20,055 rows), `summary.tsv` and `run.log`. `out/rom_unclassed_fd.txt` (74) and `out/rom_tex_fd.txt` (81,927 loose `.tex`, the same as verify's rTexture count) come from `fd`.

## Per folder and extension
| folder | ext | files | bytes | format / class | MT | explorer reads | in M |
|---|---|---|---|---|---|---|---|
| movie | wmv | 11 | 1,940,247,678 | ASF/WMV | no | no | – |
| movie | rtex | 1 | 16 | rRenderTargetTexture | yes | yes | yes |
| movie | txt | 1 | 130 | ARCtool log | no | no | – |
| sa | arc | 2 | 1,909,272 | rArchive, ARCC v7 | yes | yes | yes |
| sa | spkg | 2 | 8,360,712 | rShaderPackage (`SPK\0`), ARCtool extractions of the arcs' entries | yes | catalog | **no** |
| sa | txt | 3 | 371 | ARCtool log and lists | no | no | – |
| sound | sngw | 19,274 | 2,057,464,114 | rSoundSourceOggVorbis (keyed Ogg; Ogg page decoded in 19,274 of 19,274) | yes (PC-only class) | yes (`sound`) | **no** |
| sound | stqr | 675 | 5,151,904 | rSoundStreamRequest | yes | yes | yes |
| sound | sbb | 1 | 2,764 | rSoundBossBgm | yes | no | yes (unread) |
| system | tex | 7 | 628,768 | rTexture | yes | yes | yes |
| system | mod / mrl | 1 / 1 | 35,184 / 928 | rModel / rMaterial | yes | yes | yes |
| system | hlp | 1 | 8,205 | **unknown**: magic `help`, an index of 94 MT tool names (`tAIFSMConfig`…) | no | no | – |
| usershader | mfx | 1 | 1,315,517 | rShader2 (`MFX\0`) | yes | yes (`shader`) | **no** |
| rom | lae | 3 | 386 | rLinkageEnemy (`lae\0` v1) | yes | no | **no** |
| rom | dds | 12 | 9,307,776 | DDS | no | no | – |
| rom | txt | 57 | 80,146 | text | no | no | – |
| rom | tags | 2 | 4 | text `[]` | no | no | – |

"catalog": rShaderPackage and rShader2 are in the explorer's catalog but have 0 loose files under `rom` (verify lines 221–222). rSoundSourceOggVorbis is also in the catalog with 0 files there.

## Why the `rom` extensions have no class
- **dds and txt:** leftovers from ARCtool ("Loaded Dragon's Dogma Online extensions… RE6 tex format").
  - 12 dds and 12 txt in `rom/om/om511271/` are ARCtool's texture conversions: each `.txt` is a header dump (`TEX / Texversion=RE6 / DDSFormat=DXT1`) beside its `.tex`, all dated 2024-06-16.
  - The other 45 txt are 34 `*.arc.txt` file-order lists and 11 `log.txt`.
  - Neither extension has a DTI entry, and `"dds"`, `.dds"`, `"txt"` and `.txt"` appear 0 times in `recompilation/src` (`rg -c -F`).
- **tags:** leftovers. Two 2-byte `[]` files beside `itemlist.ipa` and `abilityinfo.abl`, dated 2023-04, written by an unknown tool. No DTI entry, and 0 hits in `recompilation/src`.
- **lae:** no DTI entry, because the season 2 ELF has no such class. `docs/reference/resource-classes/game-data-other/rLinkageEnemy.md` says so: DTI id `0x53dec7d3` is the JAMCRC of its name, and season 3 PC names `lae` (a lead only). `rLinkageEnemy` appears 0 times in `recompilation/src`. The 3 files are extractions from `EM022000.arc`, `EM080400.arc` and `EM080500.arc`.

## MT resources outside M
- **rShader2:** 1 `.mfx`. Its `getExt` is `"mfx"` (`recompilation/src/XFramework/rShader2.cpp:27`).
- **rShaderPackage:** 2 `.spkg`. Its `getExt` is `"spkg"` (`XFramework/rShaderPackage.cpp:27`). Neither extension is in the docs' extension table, so neither is in `dti_table.rs`.
- **rSoundSourceOggVorbis:** 19,274 `.sngw`. A PC-only class, with no season 2 ELF class (`ddon-client/src/sound_source_ogg.rs:1-4`).
- **rLinkageEnemy:** 3 `.lae`.

## What each set adds to M (291)
- **Folders beside `rom`:** +3, giving 294 (rShader2, rShaderPackage, rSoundSourceOggVorbis). If only the files the game ships count, rShaderPackage enters only through the 2 ARCC archives' entries. The other classes in these folders are already in M.
- **The 74 under `rom`:** +1, giving 292 (rLinkageEnemy). It has no load code in the ELF to cite. dds, txt and tags add 0.
- **Both:** 295.

## Finding outside the brief
M's loose files under `rom` are extractions:
- `rom/EM/EM022000/…` (2023) sits beside `EM022000.arc` (2017), and ARCtool's logs name the files they wrote.
- `sa/DX9/{launcher,root}/sc/DX9/*.spkg` are 2025-01-25 extractions of the shipped 2015 and 2016 arcs.

## Not verified
- I did not decrypt the ARCC entry lists of `sa/DX9/*.arc`. One `.spkg` entry each comes from ARCtool's `*.arc.txt` and the extracted files.
- I did not run the explorer's round trip for rShader2, rShaderPackage or rSoundSourceOggVorbis. "Explorer reads" means the class is in the catalog or a command takes the extension.
- What reads `system.hlp` is unknown: it has no class in the DTI table, and `.hlp` and `system.hlp` appear 0 times in `recompilation/src`.

Files (all under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/files-inventory-1/scripts/`):
- `inventory.py`
- `out/inventory.tsv`
- `out/summary.tsv`
- `out/arc_entries.tsv` (header only: the ARCC archives are encrypted)
- `out/run.log`
- `out/rom_unclassed_fd.txt`
- `out/rom_tex_fd.txt`
