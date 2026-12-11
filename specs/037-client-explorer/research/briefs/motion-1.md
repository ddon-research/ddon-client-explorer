Slots: none.

# Brief: plan-MOTION-1: montage and scheduler in binrw with the derive, versions as variants; the untabled paths go (037 B29)

Role: implementer, plan-MOTION-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: 037 runs beside 036 by the user's order; the user's standing order fills all eight places until 2026-12-04 06:00Z.

## Where you work

The kept explorer worktree `D:/ddon-client-explorer-wt/sound-1` (its target/ is warm), on a new branch: `git -C D:/ddon-client-explorer-wt/sound-1 switch -c motion-1 main` (main is at 20e7ab2). Work only there, with absolute paths; never push. The explorer's `AGENTS.md` (Architecture, Writing, Tests, Coverage, Never) is binding; its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build).

The user's rules, as they stand in that AGENTS.md: comments state what the code is now, with no reference to the reconstructor, "witnesses", task ids or provenance; dev tooling lives in xtask, never a product crate; shared behaviour through traits, generics and macros rather than per-class copies; tests in `tests/` against the public API; every season 2 client file reads and writes back, a version being data and never a reason to refuse.

How the earlier categories did it: read `crates/ddon-schema/src/motion_list.rs` (a `ViaPc` class: `#[resource]` with `ps4 = Ps4Route::ViaPc(&CROSSING)`, `RelOffset` with `RelBounds` built from the count, `Rest` for the carried data), `sound_bank.rs` (a word of bit fields: `#[field(bits = …)]` on a `#[br(temp)]` word, `bit_field::<u8>(…) != 0` for a 1-bit bool, `pack_bits` on write) and `effect_anim.rs`, and `crates/ddon-schema/tests/effect.rs` for the tests' shape.

XFS-1 and TEXTURE-1 may run beside you. Shared files (`catalog.rs`, `core/*`, `ddon-client-derive`, `ddon-cli/src/{docs_check,fields,document}.rs`, `tests/conformance.rs`, `tests/catalog.rs`): keep your changes there small and additive; whichever branch merges second merges main first. Leave `pc32.rs` as it is, so MODEL-1 (which shares it) need not wait for you.

## The work

The design: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/explorer-design-1/report.md`, §3 and §5 (MOTION-1: `montage.rs`, `scheduler.rs`, `pc32/{motion,montage,scheduler}.rs`).

1. **rDDOModelMontage (`.dmt`) and rScheduler (`.sdl`)** as binrw declarations with `#[resource]` and `#[derive(FieldTable)]`, each version a variant plus `Unknown { version, bytes }`. VERSIONS-1's census (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/versions-1/report.md`): DMT 10 (2,038 files; the load's `cmp HEADER.version, 0Ah` at 0x65ee0d; the module reads a u32 today, so `#[brw(magic = 10u32)]`), SDL u16 22 (2,476 files; `cmp eax, 16h` at 0x11def21; `#[brw(magic = 22u16)]`, `track_num` u16 after it). Both stay `Ps4Route::ViaPc(&CROSSING)`. Their hand Reader/Writer code goes:
   - montage: `other` as `#[field(bits = "swing:1, dummy:31")]`; the eight header offsets as named `RelOffset` fields with their DWARF `member_offset` (the PS4's pointers from 0x28, 8 apart), replacing the `offsets: [Option<u32>; 8]` array and the hand `fields`;
   - scheduler: the header's `frame_max:24, floor_frame:1, reserved:7` word, `TRACK`'s `track_type:8, prop_type:8, key_num:16` word, `meta_data`, `key_frame` and `key_value` as `RelOffset`s whose bounds start after the track table (motion_list's `bounds` shape), the data as `Rest`.
   - Their use of `crate::stream` and `crate::image` goes; `image.rs` then serves rMaterial only (MODEL-1 removes it).
2. **The untabled paths go**, since every class has a field table: `catalog.rs`'s `field_table!` macro and its `none` arm (the registry lines lose their `table` token: `xtask/src/tbl2/emit.rs` line 55 writes it, so change the template and regenerate `tbl2/classes.rs` with `cargo xtask tbl2 --source D:/ddon-data-s2`, `--check` after); `ClassInfo::field_table` and `ResourceId::field_table` return `Vec<FieldRow>`; the CLI's `ClassFields::fields` is a `Vec` and `print_md`'s "No field table in the schema yet." goes; docs-check's `Report::untabled`, its Markdown row and the JSON key go; `tests/catalog.rs`'s `every_class_has_a_field_table` and the `is_some()` checks go (the type holds it now).
3. **The pc32 crossings stay as they are** (design: adapt, not rewrite), but `pc32/motion.rs`, `pc32/montage.rs` and `pc32/scheduler.rs` state their layouts by header and load (`rMotionList.h`, `rDDOModelMontage::load`), with no "ported from" or plan id, and leave the `no-provenance-in-comments` allowlist (`pc32/material*` stay for MODEL-1).
4. **Conformance:** every `.dmt`, `.sdl` and `.lmt` file reads and writes back, counts identical or higher; add `rDDOModelMontage`, `rScheduler` and `rMotionList` to `VERSIONED`, so the version-status line shows each of them all season 2. The crossing counts stay: 2,476 rScheduler and 2,038 rDDOModelMontage cross PC to PS4 to PC; rMotionList 1,273 cross and 545 are refused by name (`PS4_AMBIGUOUS`, the writer's own ambiguity, not a version).
5. `montage.rs` and `scheduler.rs`'s in-src tests move to `tests/` (a file per class, under the 800-line pin), and both leave the `no-test-module-in-src` allowlist. The documents of the two classes change shape (the version variant, named offsets): declare it.

## Files

`crates/ddon-schema/src/{montage,scheduler}.rs`, `crates/ddon-schema/src/pc32/{motion,montage,scheduler}.rs` (comments), `crates/ddon-schema/src/catalog.rs`, `crates/ddon-schema/src/tbl2/classes.rs` (regenerated), `xtask/src/tbl2/emit.rs` (one line), `crates/ddon-cli/src/{fields,docs_check}.rs`, `crates/ddon-cli/src/lib.rs` (the docs-check test's `untabled` line), new `crates/ddon-schema/tests/{montage,scheduler}.rs`, `crates/ddon-schema/tests/catalog.rs`, `crates/ddon-cli/tests/conformance.rs` (`VERSIONED`), `.ast-grep/allow/*.txt`. Not `pc32.rs`, `pc32/material*`, `material.rs`, `image.rs`.

## Gates

`cargo xtask check`; conformance before and after (release); `docs-check --docs D:/ddon-data-s2/docs --sources D:/ddon-data-s2` before and after, no new disagreement for rDDOModelMontage or rScheduler (their rows now come from the derive).

## Done

Conformance before and after (files read, round-tripped, crossed, by version status), docs-check's counts before and after, the allowlist counts, `cargo xtask check` passing, signed commits, and a final message with what changed and what is left.
