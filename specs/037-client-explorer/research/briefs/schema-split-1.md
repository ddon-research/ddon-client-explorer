Slots: none.

# Brief: plan-SCHEMA-SPLIT-1: the schema surface as its own crates, carrying the client build (037 B2164)

Role: implementer, plan-SCHEMA-SPLIT-1. Backlog B2164 (037). Size L, mostly mechanical. Time box: 3 hours. At 2 hours 45, commit and end with a handoff.

IDA: none.

## Why

**The user's direction** (2026-12-04):
- "a clean -api module, -impl module and a -test module ... the library surface, schema surface and cli and gui surfaces";
- the library and API support season 1, season 3 and any other resource versions found;
- "fix the architecture in 037 first so we are prepared for publishing the library. Then move on to the GUI."

**The plan:**
- LIB-API-0's cut: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/lib-api-0/cut.tsv`, the rows of surface `schema`. Its `report.md` is beside it.
- The version design: VERSIONS-0's `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/versions-0/report.md`, sections "API" and "Test route", and `api.tsv`.
- The user's rulings on versions, at the end of that report: 01010004 is original data, and PS3 is out of scope.

**The count:** moves none of 037's counts. It is the cut's package 3 of 8, and the GUI waits on the cut.

## Do

1. **The crates, as `cut.tsv` gives them:**
   - `ddon-schema-api`: the Resource trait, the context, Layout, Error, Text, FieldRow, FieldTable and FieldType, and the binary building blocks.
   - `ddon-schema-derive`: the derives. It emits `ddon_schema_api` paths, and the api crate re-exports it.
   - `ddon-schema`: the format modules, catalog, dti, tbl2, xfs, framed and enemy. The JSON Schema documents move in from ddon-cli behind the feature `document`.
   - `ddon-client` re-exports both crates for now, so the CLI and the other lanes compile unchanged.
2. **The build, in the same churn** (VERSIONS-0's API rows, so every format module changes once):
   - `BuildNumber`: exactly 8 digits.
   - `ClientBuild { platform, number: Option<BuildNumber> }`.
   - `ReadContext` replaces `Ctx`, and every read is `read(bytes, &ReadContext)`.
   - `ClassInfo.versions` is a list of `VersionInfo { word, builds: BuildRange, source }`, replacing `SEASON2_VERSION`.
   - The derive's `#[builds(from, to)]` refuses overlapping ranges at compile time.
   - `Unknown { version, bytes }` is kept and round-trips; a typed read of it is refused, naming the class, the word and the build.
   - The errors `UnknownBuild` and `UncitedVersion`.
   - `build:` goes in documents.
   - **Today's layouts:** every existing layout gets its season 2 range only (02030004 to 02030010), with its source. **Don't add season 1 or season 3 layouts here;** the packages after the cut do.
3. **Behaviour unchanged:**
   - the workspace's tests pass;
   - `export` of ENRICH-1's subset is byte for byte the same as main's build, except for the new `build:` line, which you show;
   - the round trip `conformance` rows the lane already runs still pass.
4. **Architecture tests:** when LIB-API-1's architecture test target is on main, add the schema surface's rules there, each a named test with a planted violation:
   - `ddon-schema-api` depends on no impl crate;
   - only `ddon-schema-api` depends on `ddon-schema-derive`;
   - `ddon-schema` touches no fs, env or process.

   If the target is not on main yet when you finish, list the rules in your handoff instead.

## Where you work

- **The lane:** the explorer is its own repository. Use `D:/ddon-client-explorer-wt/model-vertex-1` (STAGE-2's lane, merged): `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -c schema-split-1 main`, where main is 98aa232 or later.
- **Build on D,** with the lane's own `target/` and no `CARGO_TARGET_DIR`. Stop and say so if D falls under 60 GB free.
- **Exports:** only ENRICH-1's subset, under your agent worktree's `target/scratch/schema-split-1/`. Commit no exported game text.
- **Files and handoff:** anything the handoff cites is committed under `specs/037-client-explorer/research/schema-split-1/` on your agent worktree's branch.
- **The explorer's `AGENTS.md` binds you,** its Commands and Tests sections as on main:
  - comments state what the code is now, with no reference to the reconstructor or task ids;
  - tests go in `tests/` as rstest tables;
  - no `unwrap`, and no `#[cfg(test)]` in `src/`.
- **Beside you:** LIB-API-1 runs in `D:/ddon-client-explorer-wt/core-1`. It touches the manifests, `deny.toml`, `clippy.toml`, xtask's guards and the crate docs (`//!`). Expect to merge main once it lands, and keep its doc lines when you move a `lib.rs`.

## Gates

| Gate | Seconds |
|---|---|
| The workspace tests | measure it |
| `export` of the subset, before and after | about 4 to 8 each |
| The xtask's `check` | about 640 to 1,010 |

- Never run the unfiltered `conformance`.
- Commits are signed. Push nothing.
- Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand.

## Done

- the three crates with the build types, and every format module on `ReadContext`;
- the export diff against main (only `build:`);
- the architecture rules, or their list;
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/schema-split-1/handoff.md`, with each gate's seconds.
