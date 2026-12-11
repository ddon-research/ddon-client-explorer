
1. Four PC builds on this machine have a version file, `dlinfo/versionlist`, and their full rom folder: 01010004 (season 1), 02030004 and 02030010 (season 2), 03040008 (season 3). The PS4 3.32 app has 25,595 archives but no versionlist. For PS4 seasons 1 and 2 only the ELFs are here.
2. 293 of the explorer's 297 classes have a version word in the file header, and every rTbl2 class is among them. 4 classes have none.
3. The version word does not always pick the layout. rAreaInfo has word 2 in seasons 1, 2 and 3, but the season 1 record has no PosX/PosY, and the season 2 reader refuses that file.
4. The design: a `ClientBuild` read from versionlist and a `ReadContext` passed to every read. Each layout variant is keyed by the version word plus a build range. A file with an unknown version is kept as bytes, and a typed read of it is refused by name.
5. SCHEMA-SPLIT-1 takes the new types and the signature change. CLIENT-PORTS-1 takes reading versionlist, the build on the index and the CLI flag.

## Builds (`builds.tsv`, 13 rows)
- **The version file** is `<install>/dlinfo/versionlist`: 8 ASCII digits and no newline, read with `xxd`. The values in the four PC folders are `01010004`, `02030004`, `02030010` and `03040008`.
- **Files on disk** (`fd` counts under each `rom` folder):
  - 01010004: 9,757 archives and 162,384 files.
  - 02030004: 18,918 archives and 336,551 files.
  - 02030010: 16,624 archives and 17,026 files.
  - 03040008: 28,317 archives and 510,392 files.
  - The Benchmark has 817 archives and no versionlist.
- **PS4:** the app at `PS4DDO/CUSA02053-app` is 03.32 (`param.sfo` APP_VER, built 2019-01-25) and has archives only. Its ELF names `dlinfo/versionlist`, which is likely written at run time (a lead). The PS4 builds 00020004 to 02020005 are ELFs only; I listed the 7z of 02020005 and it holds only `DDOORBIS.elf`.
- **PS3:** the folders hold 41 launcher files, each wrapped in an SFH container.

## Classes and versions
`classes.tsv` lists all 297 classes from the explorer's sources (`scripts/class_versions.py`, explorer main 63b737c).

**rTbl2 does carry a version.** `loadRoot` reads a u32 `getDataVersion()`, and the word changes between seasons:
- Against the first word of each sample file in `*-headers.csv` (`cross_season.tsv`), the season 1 word differs from season 2's in 28 of 134 tables and the season 3 word in 29 of 159.
- 3 rTable classes start with `TBL\0` instead of the word, so they are not in those counts.

**Loose-file sample** (`scripts/loose_sample.py`: 2 files per extension per build, first 8 bytes):
- Season 2 is the control: 0 of 291 sampled classes hold a word the explorer does not read.
- Season 1: 48 of 246 classes do (20 own-module classes, 28 tables).
- Season 3: 44 of 287 classes do (15 own-module classes, 29 tables).
- Per class: `versions_by_build.tsv`.

**The season 2 reader on other builds** (`export`, one file of 16 KB or less per class; `scripts/export_summary.txt`):
- Season 1: 177 of 178 files whose word matches a season 2 version read to the end. The one that fails is rAreaInfo ("runs past the end").
- Season 3: 221 of 221 read.
- Files with any other word were all kept as `Unknown` bytes: 44 in season 1, 39 in season 3.

**Classes where the word does not settle the layout** (`versionless.tsv`):
- **Recorded fact first:** rMagicCommandList and rAIPawnAutoMotionTbl have no word, so the build decides. Their season 1 and season 3 samples read with no finding.
- **Documented formats:** rSoundSourceMSADPCM (RIFF) and rSoundSourceOggVorbis (Ogg) describe themselves.
- **rAreaInfo:** the build decides. The file bytes show it: the season 1 file is 48 bytes, a count of 9 and 9 ids. The extractor's season 1 reader says the same, but that is only a lead.
- **XFS** (21 classes): each file holds its own type table, so any minor version reads.
- **Heuristic H1, "the whole file fits":** use it only to refuse, or when no build is given.
- **Heuristic H2, "same word, same layout":** rAreaInfo shows it is false. A (class, word) pair counts as proven only for builds whose whole folder reads and writes back byte for byte.

## API (`api.tsv`)
**The types** (ddon-schema-api):
- `BuildNumber`: exactly 8 digits.
- `ClientBuild { platform, number: Option<BuildNumber> }`. Today's `Layout` remains as the pointer width.
- `ReadContext` replaces `Ctx`; reads become `read(bytes, &ReadContext)`.
- A per-class `VERSIONS: &[VersionInfo { word, builds: BuildRange, source }]` replaces `SEASON2_VERSION`.
- `VersionStatus` is relative to the build being read.
- Two new errors: `UnknownBuild` and `UncitedVersion`.

**Format modules per range:** the derive adds `#[builds(from, to)]` on a version variant and refuses overlapping ranges at compile time. A module splits into one file per range only when that range needs its own records. `xtask tbl2` takes several source sets. There is no crate per season.

**Unknown versions:** a file is kept as `Unknown { version, bytes }` and still round-trips. A typed view refuses it by naming the class, the word and the build. A build that no range of a build-dependent class covers is refused. Nothing falls back to a default season, unlike the extractor's `ClientVersionDetector`, which falls back to season 3.

**SCHEMA-SPLIT-1 must add:** the types above, the `ReadContext` signature in every format module (one churn instead of two), `ClassInfo.versions`, the derive's ranges, and `build:` in documents.

**CLIENT-PORTS-1 must add:**
- `ClientDirs.install` and `ClientFolder::build()`, which returns Recorded, Absent or Malformed through an injected file read, with the platform taken from `nativePC`/`nativePS4`.
- `ResourceIndex` carries its build. `ByteSource` stays bytes only.
- `MemorySource::new(build, …)`.
- One global `--client-build`, refused by name when it disagrees with the folder's versionlist.

## Test route
- Each (word, range) variant gets synthetic round-trip unit tests, plus a conformance run over its build's folder (one variable per build) that reports `unavailable` without the folder.
- PC seasons 1, 2 and 3 and the PS4 3.32 files are on this machine.
- PS4 seasons 1 and 2 have no files, so those layouts stay unsupported until a sample exists.
- Today the only real PS4 files read are the 3.32 shaders, while `Layout::Ps4` comes from 02020005's code.

## Questions for the user
1. What should the Benchmark and the PS4 3.32 app be called, since neither has a versionlist?
2. Are the 01010004 files original? The samples have 2024 modification times and a hook DLL sits beside the exe; rAreaInfo's season 1 layout rests on them.
3. Which order: 03040008 PC, 01010004, or the PS4 3.32 app first?
4. Is PS3 out of scope?

## Not verified
- Whether the 02030010 folder is complete.
- The catalog's 297 against `ResourceId::ALL` (I did not run the test).
- What the PS4 3.32 files' version words are.

**For the coordinator:** `scripts/out/export-*` holds 23 MB of disposable JSON from the export run. Don't commit it; I did not delete it, per the brief.

## The user's rulings (2026-12-04)

- **01010004:** "Original data": its resource files are the season 1 PC client's own; layouts proven on them count as facts.
- **PS3:** out of scope until resource files exist.
- **The coordinator's choices:** the order is season 1 (01010004), then season 3 (03040008), then the PS4 3.32 app, following the user's "season 1 and later season 3". Builds without a versionlist are named by platform and app version (`pc-benchmark`, `ps4-03.32`), given by the caller.
