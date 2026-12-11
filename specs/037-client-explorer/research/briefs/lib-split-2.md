Slots: none.

# Brief: plan-LIB-SPLIT-2: the model route into `ddon-export`, lazy, with a folder-or-memory sink (037 B2152)

Role: implementer, plan-LIB-SPLIT-2. Backlog B2152 (037). Size L. Time box: 3 hours. At 2 hours 45, commit and end with a handoff (`cut short: …` with what is left).

IDA: none.

## Why

**The user (2026-12-04):** "fix the architecture in 037 first so we are prepared for publishing the library. Then move on to the GUI", and "make sure we have streaming support, lazy loading and can render files directly from .arc in-memory without needing to fully unpack it".

**LIB-SPLIT-1** is merged on explorer main (df05610): the documents in `ddon-schema` behind `document`; `ddon-export` with the `document`, `sound`, `texture` and `font` features. Its handoff names what is left of B2152: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/lib-split-1/handoff.md`. Read it first, and B2152's text (`rg -n '^- \[ \] B2152 ' C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/tasks.md`).

**The count:** moves none. It is the last part of the cut's package 5; GUI-0 (B2155) starts after this and TEST-KIT-1.

## Do

1. **The model route into `ddon-export`** behind a `model` feature: the glTF builder, the scene assembler, and the model, motion, camera and collision modules. `ddon-cli` keeps its paths through re-exports.
2. **Lazy lookups:** the model route looks up its materials and textures one level at a time through `Resolver::references`, never the whole dependency tree; the whole tree is built only when a caller asks for it (the CLI's export keeps its output).
3. **The sink:** a folder-or-memory sink; nothing in `ddon-export` writes the file system itself.
4. **Rules:** the architecture rules LIB-SPLIT-1 added still hold for the moved modules (no `std::fs`/`env`/`process`, no `Path` in the public API, no `ddon-client-fs`).
5. **Rows:** a model exported from an `.arc` through `MemorySource` into a memory sink with nothing written to disk; the lazy lookup counted in bytes read (only the model's direct references).
6. **Byte identity:** the CLI's model, motion, stage and collision exports on named samples, main against the branch (LIB-SPLIT-1's `compare.py`).

## Where you work

- **The lane:** `D:/ddon-client-explorer-wt/model-vertex-1`: `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -c lib-split-2 main`, main at df05610 or later. Delete `target/scratch/lib-split-1` there first (3.2 GB, read).
- **Disk:** `check` needs about 90 GB of build; D: has about 138 GB free. Stop and hand back if D: falls under 60 GB. Before you hand back: `cargo clean --profile dev` and `--profile release`, and remove `target/llvm-cov-target`.
- **Memory:** `CARGO_BUILD_JOBS=12`; one heavy gate at a time.
- **The explorer's `AGENTS.md` binds you:** comments state what the code is now, with no references to the reconstructor or its packages; development tooling stays out of the product crates; tests drive the public API, in `tests/` as rstest tables; no `unwrap`, no `#[cfg(test)]` in `src/`; public items documented.
- Files the handoff cites are committed under `specs/037-client-explorer/research/lib-split-2/` on your agent worktree's branch.

## Gates

| Gate | Seconds |
|---|---|
| The workspace tests | about 250 warm, 1,000 cold under load |
| `cargo xtask conformance stage stage_deps model archive` | about 110 to 380 |
| The xtask's `check` | about 520 to 715 |

- Commits are signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand outside your lane's `target/`.

## Done

- the model route in `ddon-export` with its rows; the lazy lookup counted; the sink; the byte-identity comparison; the tip holding main (`git merge-tree --write-tree main HEAD`); the handoff with each gate's seconds and D:'s free space at the end.
