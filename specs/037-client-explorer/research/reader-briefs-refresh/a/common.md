# The common sections of half a's briefs (checked against explorer main 1b85930, 2026-12-02)

Each brief in this folder points here for these sections and binds its implementer to them, with `<package>` its own name; they are here once so a later refresh changes one place (the coordinator may inline them when promoting a brief).

## Where you work

A new explorer worktree from main (1b85930 or later): `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/<package> -b <package> main`. Build with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/<package>` in every cargo and xtask call (never a target/ on D); scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/<package>/`. Work only in your worktree, with absolute paths; never push; never write into `D:/DDON_02030004` or `D:/ddon-data-s2`.

The explorer's `AGENTS.md` is binding: the domain (`ddon-client`) takes bytes and reads no file; a layout cites its source by header or function (`rQuestMarkerInfo::load`); comments state what the code is now (no reconstructor, task id, count or provenance); tests live in `tests/`, drive public entries and are rstest tables; no Python. Gate: `cargo xtask check`, then conformance: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo test --release --locked -p ddon-cli --test conformance -- --nocapture 2>&1 | rg '^conformance:'`.

## How a class is added (main 1b85930)

- A `#[resource(...)]` version enum over binrw records with `#[derive(FieldTable)]`. The binary helpers are `crates/ddon-client/src/core.rs`'s re-exports: `Magic`, `Version16`, `Version32`, `Word`, `SignedWord`, `Zeros`, `Ps4Zeros`, `Bits`, `bit_field`, `pack_bits`, `count`, `RelOffset`, `RelBounds`, `Rest`, `Align`, `Computed`, `Place`/`Placed`; inside the crate also `derived`, `write_checked`, `write_ranged`, `index_in`.
- One line in `crates/ddon-client/src/catalog.rs`'s table (`crate::tbl2::with_tables! { Variant(crate::module::Type); … }`, which the `resources!` macro expands), a module line in `lib.rs`, its `Ps4Route` (`Same`, or `ViaPc(&Crossing)` with `ddon_client::pc32::Crossing`, a module under `crates/ddon-client/src/pc32/` and its line in `pc32.rs`), and its conformance family (`families!` in `crates/ddon-cli/tests/conformance/main.rs`, one module per family).
- Shapes to copy: `stage_adjoin.rs` (a small versioned class), `parts_info.rs` (two small load-only classes, PARTS-DISPLAY-1), `montage.rs` with `pc32/montage.rs` and `scheduler.rs` with `pc32/scheduler.rs` (PC images crossed to the PS4), `gui_message.rs` (a pooled format), `tests/conformance/stage.rs` (a family with its `versioned` list), `tests/conformance/tbl2.rs` (`least: Some(("rTbl2", 153))`).
- The rTbl2 generator is `cargo xtask tbl2 --source D:/ddon-data-s2 [--check]` (`xtask/src/tbl2.rs`, `tbl2/{emit,interpret,source}.rs`, `interpret/{embedded,inlined,members}.rs`, `tests.rs`, `tests_embedded.rs`); it writes `crates/ddon-client/src/tbl2/classes.rs`, whose `UNREAD` list names each class it refuses with its reason (rCollNode, rOmLoadList, rPawnAIAction, rPriorityThink, rWeatherInfoTbl on main).

Facts come from the reconstruction sources' `load` and `save` (`D:/ddon-data-s2/recompilation/src`, read only), the class pages (`D:/ddon-data-s2/docs/reference/resource-classes/<category>/<class>.md`, read only) and the DWARF layouts in `C:/ddon-dwarf-reconstructor-rust/output_2026-12-02_024_merge974/` (`rg -l 'struct NAME\b|class NAME\b' C:/ddon-dwarf-reconstructor-rust/output_2026-12-02_024_merge974/shared`; a header is named for its declaring file, so `shared/<class>.h` may not exist when the class is declared in another). The reconstructor harness's PC readers (`C:/ddon-dwarf-reconstructor-rust/crates/reconstructor-harness/src/pc32/`) are facts to copy, never a code dependency. A part with no source stays bytes and is named; a width is never guessed from a sample. A version is data: each class's season 2 word is a variant, plus `Unknown`.

## The unread ratchet

VERIFY-UNREAD-1 (B93, queued, first of the readers wave) makes `verify` list each class with files and no reader and adds a conformance ratchet: the unread class count at most a constant (93 at its start). Each reader package lowers that constant by the classes it reads. If B93 has not merged when you finish, give the count your classes take off in the handoff, and the coordinator lowers it at merge.

## Registry lines

`lib.rs`, `catalog.rs`, `pc32.rs` and `conformance/main.rs` take append-only one-liners that other reader packages also add; the coordinator resolves those at merge. Keep every other edit inside your package's files.

## Never (every package)

- No change outside your worktree; no push; no write into `D:/DDON_02030004` or `D:/ddon-data-s2`.
- No Python or script in the explorer: a generator is an xtask command with `--check`.
- No guessed width, no name heuristic, no `unwrap`, no `#[cfg(test)]` in `src/`, no committed game file (tests write synthetic files).
- No claim that every client file round-trips: `verify` counts the classes the schema reads; say how many classes with files are still unread beside it.
- No model call.

## Done (every package, beside its own lines)

- `cargo xtask check` green; conformance before and after (release): every earlier count identical or higher, and each new class N of N read and written back byte for byte (PC), crossed PC to PS4 to PC where its route says so; the unread ratchet lowered by the package's classes.
- `export` and `import` cover each new class (the whole-folder check does it once the class is registered).
- A handoff in your final message: the counts per class, what stays bytes with its reason, crates added (version, licence), the tip. Hand back the tip; the coordinator reviews and merges.
