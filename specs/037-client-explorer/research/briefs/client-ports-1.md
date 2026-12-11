Slots: none.

# Brief: plan-CLIENT-PORTS-1: the library's ports, streaming and lazy, carrying the client build (037 B2165)

Role: implementer, plan-CLIENT-PORTS-1. Backlog B2165 (037). Size M-L. Time box: 3 hours. At 2 hours 45, commit and end with a handoff.

IDA: none.

## Why

**The user (2026-12-04):**
- "fix the architecture in 037 first so we are prepared for publishing the library. Then move on to the GUI."
- "make sure we have streaming support, lazy loading and can render files directly from .arc in-memory without needing to fully unpack it - this is important for the GUI aspect where I imagine not everyone wants to always unpack everything."
- Season 1, season 3 and other builds are supported, with the build read from the client folder's version file.

**The plan:**
- LIB-API-0's `cut.tsv` (the `library` surface rows) in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/lib-api-0/`.
- VERSIONS-0's `research/versions-0/report.md`, the "API" section.
- GUI-PREP-1's `research/gui-prep-1/gaps.tsv`, rows 1 to 7.
- SCHEMA-SPLIT-1's `research/schema-split-1/handoff.md`, for the documents' move.
- The B2165 item: `rg -n '^- \[ \] B2165 ' C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/tasks.md`.

**The count:** moves none. It is the cut's package 4 of 8.

## Do

1. **`ddon-client-api`:** the ports and key types.
   - `ByteSource` reads one entry or a byte range of a named archive or loose file. It also gives a stream: an `io::Read` with incremental inflate, cancellable by drop, so `take(n)` works and bytes read can be counted.
   - `ResourceIndex` maps a key to its holders.
   - Both are `Send + Sync`, shareable by `Arc`.
   - Archives are named source-neutrally (a path under `rom` as a string), never by `Path`.
2. **Move into `ddon-client`, over the ports:** the index build, the resolver and the stage logic (from `ddon-client-fs`). Add a one-level reference lookup (one resource's references, each with its lookup, no recursion).
   - The index cache's read and write move here. The source supplies the stamps.
   - A rescan names the archives added, removed and changed.
   - Loose files beside `rom` (`.sngw`, `.mfx`, `.spkg`) are in the index.
3. **`ddon-client-fs` keeps the folder:** `FsSource`, the walk and stat, and the build.
   - `ClientFolder::build()` reads `dlinfo/versionlist` (8 ASCII digits) through an injected read and gives Recorded, Absent or Malformed. The platform comes from `nativePC`/`nativePS4`.
   - A given build is a library argument. The CLI's one global `--client-build` is refused by name when it disagrees with the folder's versionlist.
4. **`MemorySource::new(build, …)`:** a dropped `.arc` or a set of entries held in memory, with nothing written to disk. `ResourceIndex` carries its build.
5. **The documents:** move them into `ddon-schema` behind the feature `document`, by the route SCHEMA-SPLIT-1's handoff gives: the plain document takes its enrichment views as an argument, and the enriched route stays on the library side.
6. **Architecture rules** in `xtask/tests/architecture.rs`, each with a planted row:
   - `ddon-client` and `ddon-schema` name no `std::fs`, `std::env`, `std::process` or `std::net`, and take no `Path` in their public API;
   - only `ddon-client-fs` depends on the file system;
   - `ddon-client-api` depends only on `ddon-schema-api`.

   Add `crates.tsv` rows and the public-API snapshots.
7. **Rows:**
   - a model's document is read straight from an `.arc` through `MemorySource` and through `FsSource`, with nothing written to disk, counting the bytes read;
   - a stream read of a large entry stops after `take(n)`;
   - the versionlist cases (Recorded, Absent, Malformed, and a mismatch with the flag);
   - the one-level lookup;
   - a rescan of an added archive.

## Where you work

- **The lane:** the explorer is its own repository. Use `D:/ddon-client-explorer-wt/model-vertex-1` (SCHEMA-SPLIT-1's, merged): `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -c client-ports-1 main`, where main is 77d73fd or later.
- **Build on D,** with the lane's own `target/`. Stop if D falls under 60 GB. **Before you hand back, run `cargo clean --profile dev` and remove `target/llvm-cov-target`:** a lane's build reached 136 GB today.
- **Files and handoff:** anything the handoff cites is committed under `specs/037-client-explorer/research/client-ports-1/` on your agent worktree's branch.
- **The explorer's `AGENTS.md` binds you,** its Commands, Architecture and Tests sections as on main:
  - comments state what the code is now;
  - tests go in `tests/` as rstest tables;
  - no `unwrap`, no `#[cfg(test)]` in `src/`;
  - public items are documented.

## Gates

| Gate | Seconds |
|---|---|
| The workspace tests | about 460 cold |
| `cargo xtask conformance stage stage_deps model archive` | about 110 to 380 |
| The xtask's `check` | about 520 to 715 |

- Commits are signed. Push nothing.
- Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand.

## Done

- the ports and their rows;
- the rules with their plants;
- `export` of ENRICH-1's subset unchanged against main, except `build:` now filled from the versionlist;
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/client-ports-1/handoff.md`, with each gate's seconds.
