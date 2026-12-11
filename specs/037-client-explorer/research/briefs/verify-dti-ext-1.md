Slots: none.

# Brief: plan-VERIFY-DTI-EXT-1: files whose extension spells their DTI id read, round-tripped and counted (037 B2007)

Role: implementer, plan-VERIFY-DTI-EXT-1. Backlog B2007 (037). Size S. Time box: 1.5 hours. At 1.25 hours, commit and end with a handoff.

IDA: none.

Usage: VERIFY-UNREAD-1's handback. Measured on explorer main 827796e and the PC client `D:/DDON_02030004/nativePC/rom` (PREP13-037-READY, `fd -u -t f -e <ext>`):

- 84 files end in `.5362A636` (rPartsCtrlTable, `dti_table.rs:201`, extension `ptc`) and 1 in `.2EA55F30` (rPlayerExpTable, `dti_table.rs:110`, extension `exp`): `game_common/param/PlayerExpTable.2EA55F30`, byte-identical (SHA-256) to `PlayerExpTable.exp` beside it. The 84 sit under `EM/*/obj/em/*/params/` (sizes 76 ×70, 212 ×10, 348 ×3, 144 ×1) and start with the tbl2 version 256 the reader takes (`V256`).
- The class extensions hold 1 `.ptc` (`EM/EM010300/.../em010300.ptc`) and 1 `.exp`; so `verify` reports rPartsCtrlTable with 1 file and rPlayerExpTable with 1 today.
- `crates/ddon-cli/src/verify.rs:159-164` (`unread_extensions`) resolves a spelled extension through `dti::type_id_of` and `dti::class_of`, then `catalog::by_class`, and so counts the 85 files as read; the read loop in `classes` (`verify.rs:203`) takes `catalog::by_extension` alone and skips them. They are neither read nor counted unread.
- The same gap: `crates/ddon-cli/src/export.rs:126-130` (`format_of`, lower-cased, `by_extension` alone: `export` refuses these files) and `crates/ddon-cli/tests/conformance/support.rs:55-58` (`format_of`).

## Where you work

An explorer lane the coordinator names (a reader lane; VERIFY-UNREAD-1's worktree `D:/ddon-client-explorer-wt/verify-unread-1` if it is reused); a new branch `verify-dti-ext-1` from main. The explorer's `AGENTS.md` is binding. Never push; never write into `D:/ddon-data-s2/client/` or `D:/DDON_02030004`.

## Do

1. **Measure first:** on main, run `verify` over the client and record rPartsCtrlTable's and rPlayerExpTable's `files/read/round_tripped` (1/1/1 each expected) and the unread ratchet's class count (60).
2. **One resolver:** in `crates/ddon-client/src/catalog.rs`, the class a file's extension names: `by_extension` first, else `dti::type_id_of` (it already reads eight hex digits in either case) → `dti::class_of` → `by_class`. Extend `catalog` rather than adding a helper in the CLI; `type_id_of`, `class_of` and `by_class` exist.
3. Use it in `verify::classes` (the read loop), `verify::unread_extensions` (replacing its own chain), `export::format_of` and conformance `support::format_of`. A spelled id whose class has no reader stays unread, as today.
4. **Tests** (`crates/ddon-cli/tests/verify_unread.rs`'s fake folder, rstest rows through `verify::report`): a spelled id of a read class in upper case, in lower case, beside its class extension; a spelled id of a known class with no reader (unread line, with its class); eight hex digits no class has (unread, no class); seven and nine hex digits (not an id); a spelled id whose file does not round-trip (its class's first failure). One row in `crates/ddon-client/tests/catalog.rs` for the resolver's classes (named, spelled upper and lower, unknown id, not hex).

## Files

`crates/ddon-client/src/catalog.rs`, `crates/ddon-cli/src/verify.rs`, `crates/ddon-cli/src/export.rs` (one function), `crates/ddon-cli/tests/conformance/support.rs` (one function), `crates/ddon-cli/tests/verify_unread.rs`, `crates/ddon-client/tests/catalog.rs`. Overlap with running packages: none on these files. TABLES-REST-1 and LAYOUT-GROUP-1 edit `conformance/main.rs` (the ratchet line); leave that line alone unless the count moves (it should not: the 85 were never counted unread). TEXTURE-RESOLVE-1's archive index is not touched.

## Gates

The explorer's `cargo xtask check` with the client folder set; release conformance.

## Done

`verify` over the client: rPartsCtrlTable 85 files, 85 read, 85 round-tripped (from 1); rPlayerExpTable 2/2/2 (from 1); `every_loose_file_of_a_known_class_round_trips` green with them; the unread ratchet unchanged at 60; `export` writes a `.5362A636` file's document; the rows above; a handoff with the tip and the counts.
