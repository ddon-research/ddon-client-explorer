Slots: none.

# Brief: plan-LIB-SPLIT-1: the documents into `ddon-schema`, and a `ddon-export` crate between the client crates and the CLI (037 B2195, B2152)

Role: implementer, plan-LIB-SPLIT-1. Backlog B2195 and B2152 (037). Size L. Time box: 3 hours. At 2 hours 45, commit and end with a handoff (`cut short: …` with what is left).

IDA: none.

## Why

**The user (2026-12-04):**
- "fix the architecture in 037 first so we are prepared for publishing the library. Then move on to the GUI."
- "make sure we have streaming support, lazy loading and can render files directly from .arc in-memory without needing to fully unpack it - this is important for the GUI aspect where I imagine not everyone wants to always unpack everything."

**Where it stands:** CLIENT-PORTS-1 is merged on explorer main (ea7754c): `ddon-client-api`'s ports (`ByteSource`, lazy streams, `SourceName`, `ResourceIndex`), the index and resolver in `ddon-client`, `MemorySource`, the versionlist build and `--client-build`. It was cut short before its Do 5, the documents' move, which is now B2195. Its handoff (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/client-ports-1/handoff.md`) lists what that move needs and the changed signatures.

**The items:** `rg -n '^- \[ \] B(2195|2152) ' C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/tasks.md`. Also read LIB-API-0's `packages.tsv` row 5 and GUI-PREP-1's `research/gui-prep-1/gaps.tsv` rows 8 to 10.

**The count:** moves none. It is the cut's package 5 of 8; GUI-0 (B2155) starts once this and TEST-KIT-1 are on main.

## Do

1. **B2195 first, the documents:** move them into `ddon-schema` behind the feature `document`, by the route SCHEMA-SPLIT-1's handoff gives (`research/schema-split-1/handoff.md`): the plain document takes its enrichment views as an argument, and the enriched route stays on the library side.
2. **B2152, `ddon-export`:** a crate between the client crates and `ddon-cli` holding the decoders (texture, font, sound), the document export with enrichment, the glTF builder and the scene assembler, behind a folder-or-memory sink.
   - It depends on `ddon-client` and `ddon-client-api`'s ports, never on `ddon-client-fs`.
   - Each format is an additive feature, none default.
   - GUI-PREP-1's rows: the model route looks up materials and textures lazily (one level at a time, through `Resolver::references`), never the whole dependency tree; textures as RGBA per mip, layer and cube face with `ddon-render`'s decode codec; font pages as RGBA with glyph rectangles; sound as a public block-wise PCM decoder over a `Read`, and the `.sngw` transform as a streaming reader.
3. **Architecture rules** in `xtask/tests/architecture.rs`, each with a planted row: `ddon-export` names no `std::fs`, `std::env` or `std::process` and takes no `Path` in its public API; it does not depend on `ddon-client-fs`. Add `crates.tsv` rows and the public-API snapshots.
4. **Rows:** a model exported from an `.arc` through `MemorySource` into a memory sink with nothing written to disk; the lazy material lookup reads only the model's direct references (count the bytes read); a sound decoded block by block stops after `take(n)`.
5. **Byte identity:** `ddon-cli`'s exports are byte-identical on named samples, main against the branch (CLIENT-PORTS-1's `compare.py` beside its handoff), and the same for ENRICH-1's subset.

## Where you work

- **The lane:** the explorer is its own repository. Use `D:/ddon-client-explorer-wt/model-vertex-1` (CLIENT-PORTS-1's, merged): `git -C D:/ddon-client-explorer-wt/model-vertex-1 switch -c lib-split-1 main`, where main is ea7754c or later.
- **Build on D,** with the lane's own `target/`. Stop and hand back if D falls under 60 GB (CLIENT-PORTS-1 met 38 GB during its gates). **Before you hand back, run `cargo clean --profile dev` and `--profile release`, and remove `target/llvm-cov-target`.**
- **Files and handoff:** anything the handoff cites is committed under `specs/037-client-explorer/research/lib-split-1/` on your agent worktree's branch.
- **The explorer's `AGENTS.md` binds you,** its Commands, Architecture and Tests sections as on main:
  - comments state what the code is now, with no references to the reconstructor or its packages;
  - development tooling stays out of the product crates;
  - tests drive the public API, in `tests/` as rstest tables;
  - no `unwrap`, no `#[cfg(test)]` in `src/`;
  - public items are documented.

## Gates

| Gate | Seconds |
|---|---|
| The workspace tests | about 250 warm, 460 cold |
| `cargo xtask conformance stage stage_deps model archive` | about 110 to 380 |
| The xtask's `check` | about 520 to 715 |

- Commits are signed. Push nothing.
- Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand.

## Done

- the documents in `ddon-schema` behind `document`, and `ddon-export` with its features;
- the rules with their plants, and the rows;
- the byte-identity comparisons, plain and enriched;
- the tip holding main, shown by `git merge-tree --write-tree main HEAD`;
- the handoff at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/lib-split-1/handoff.md`, with each gate's seconds and the free space on D at the end.
