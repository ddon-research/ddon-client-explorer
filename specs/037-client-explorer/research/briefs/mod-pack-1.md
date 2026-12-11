Slots: none.

# Brief: plan-MOD-PACK-1: `pack` and `replace` write client archives from edited files (037 B36)

Role: implementer, plan-MOD-PACK-1. Time box: 2.5 hours. At 2.25 hours, commit and end with a handoff.

IDA: none.

Usage: 037 runs beside 036 by the user's order; the user wants edited JSON/YAML documents to become valid client binaries (modding). MOD-GMD-1, MOD-REFS-1 and MOD-VALIDATE-1 (merged, main 07c15ea) make a document's file valid; this package puts files back into the archives the client loads.

## Where you work

The kept explorer worktree `D:/ddon-client-explorer-wt/core-1` (its target/ on D is warm), on a new branch: `git -C D:/ddon-client-explorer-wt/core-1 switch -c mod-pack-1 main`. The explorer's `AGENTS.md` (Architecture, Writing, Tests, Coverage, Never) is binding; its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build; set `DDON_PS4_CLIENT_DIR` too when the PS4 cross-checks apply). The user's rules as they stand there: comments state what the code is now, with no reference to the reconstructor, task ids or provenance; dev tooling lives in xtask; shared behaviour through traits, generics and macros; tests in `tests/` against the public API; every season 2 client file reads and writes back, a version being data and never a reason to refuse. Never push; never write into the client folders. Scratch under your own worktree's `target/scratch/<package>/`. MODEL-VERTEX-1 runs beside you in another worktree (rModel's vertex code): stay in the archive code and the CLI.

## Do

From MOD-WRITE-RESEARCH-1 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/mod-write-research-1/report.md`, §3 and §4 item 4): the archive library already has `Entry::new`, `set_content` and `relayout`, and `verify --recompress` reproduces an ARCC archive bit for bit; the CLI has no `pack` or `replace`, and nothing fills an entry's `type_id` from the catalog.

1. `replace <arc> <entry> <file> --out <arc>`: the entry's content replaced, the archive relaid out, its cipher kept.
2. `pack <folder> --manifest <arc.json> --out <arc>`: an archive from an extracted folder and the manifest `extract` writes; `type_id` from the catalog by extension where the manifest has none; the manifest's cipher; bit-exact zlib through the same compressor `verify --recompress` uses.
3. **Tests** (`tests/`): a repack of an extracted archive reproduces its bytes (layout-normalised where the source layout is not canonical, said so); a replaced entry inflates to the new file; an unknown extension without a manifest type is refused by name; one case table.
4. **Conformance:** repack every PC `.arc` from its extraction in a temp folder (or the largest sample the run time allows, named) and count byte-identical repacks.

## Done

The tip with `cargo xtask check` green, the repack counts, and the handoff. Hand back the tip; the coordinator reviews and merges.
