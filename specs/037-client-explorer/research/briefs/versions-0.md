Slots: none.

# Brief: plan-VERSIONS-0: the client builds and resource versions the library must support, and the API that carries them (037 B2170)

Role: researcher, plan-VERSIONS-0. Backlog B2170. Read-only. Time box: 60 minutes.

IDA: none.

## Why

**The user's direction** (2026-12-04, verbatim):

> The architecture additionally needs to account for supporting season 1 and later season 3. Make sure the API and library surfaces are designed as such. Or more concretely: whatever additional lower and higher versions we identify in the client resource files. The problem will just be that things like rTbl2 derivatives might not actually include a version and will then have to be either heuristically decoded or we will need to use files like the local version file from the client folder to identify the build version first.

**The count:** moves none of 037's counts. This shapes the architecture cut before it is built: SCHEMA-SPLIT-1 (B2164) and CLIENT-PORTS-1 (B2165), from LIB-API-0's plan in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/lib-api-0/report.md` and its `cut.tsv`. The evidence rules prefer a recorded fact (the client's own version file) over a guess, and name each heuristic.

## Do

1. **The builds at hand:** list every client build on this machine and in the references, with its build number, season and platform. Include at least:
   - the PC 2.3 client `D:/DDON_02030004`;
   - the PS4 builds under `D:/research/DDON-binaries/IDA9.3/`;
   - the season 3 PC database's build `PC_DDON_03040008`;
   - any season 1 data.

   For each, say where its own build or version file is (the client folder's version file: its name, format and fields), and whether its resource files are on disk.
2. **The resource versions:**
   - For each class the explorer reads, say whether its file header carries a version (the header field) and which values the builds at hand hold. The explorer's catalog and readers on main (`D:/ddon-client-explorer`, read-only) hold what is known; the PS4 season 3 cross-checks already done are in its history.
   - List the classes with no version in the file (the rTbl2 derivatives and others), and how a reader could tell their layout: from the client's build, a layout's size or record count, or a heuristic. Name each heuristic as one.
3. **The API design:** propose how the library carries the build.
   - A `ClientBuild` (or similar), read from the client folder's version file by `ddon-client-fs`, or given by the caller for loose files.
   - A read entry that takes the bytes and that build, for example `read(bytes, &ReadContext)`.
   - Format modules per version range inside the schema crates, without a crate per season.
   - What happens on an unknown version: refused by name, never guessed.
   - How the ports (`ByteSource` and `ResourceIndex`) and the CLI expose it, for example `--client-build`, which `stage import` already takes.
   - Check the design against the cut in `cut.tsv`, and say what SCHEMA-SPLIT-1 and CLIENT-PORTS-1 must add.
4. **The test route:** how each version's layout is tested when its files are not on this machine. Use samples from other builds if any exist; otherwise say the version is unsupported until a sample exists.

## Rules

- Read-only: write only under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/versions-0/`, and make no git change.
- Never write into `D:/ddon-client-explorer`, `D:/DDON_02030004`, `D:/research` or `D:/ddon-data-s2`. Never delete files by hand.
- Say "N of M" with M stated.

## Done

Your final message is the report, which the hook saves as `report.md` in that folder, at most 700 words; tables go in `.tsv` files beside it. The report holds:
- the builds and their version files;
- the classes with and without a file version, and how each without one is told apart;
- the API design, and what it adds to SCHEMA-SPLIT-1 and CLIENT-PORTS-1;
- the test route, and the questions only the user can answer.
