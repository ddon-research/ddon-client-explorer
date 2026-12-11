Slots: none.

# Brief: plan-SOUND-1: the sound classes in binrw with the derive, versions as variants (037 B29)

Role: implementer, plan-SOUND-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: 037 runs beside 036 by the user's order; the user's standing order fills all eight places until 2026-12-04 06:00Z.

## Where you work

A new explorer worktree: `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/sound-1 -b sound-1 main` (main is at cc6c3c9). Work only there, with absolute paths; never push. The explorer's `AGENTS.md` (Architecture, Writing, Tests, Coverage, Never) is binding; its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build).

The user's rules, as they stand in that AGENTS.md: comments state what the code is now, with no reference to the reconstructor, "witnesses", task ids or provenance; dev tooling lives in xtask, never a product crate; shared behaviour through traits, generics and macros rather than per-class copies; tests in `tests/` against the public API; every season 2 client file reads and writes back, a version being data and never a reason to refuse.

How the earlier categories did it: read `crates/ddon-schema/src/effect_list.rs`, `effect_anim.rs` and `motion_list.rs` on main (a `#[resource]` enum with `#[derive(FieldTable)]`, one variant per version plus `Unknown { version, bytes }`; the derive's `bits`, `record` and `elements` field attributes; `core`'s `pack_bits`, `bit_field`, `count`, `Rest`), and `crates/ddon-schema/tests/effect.rs` for the tests' shape.

TEXT-1 runs beside you in `D:/ddon-client-explorer-wt/core-1` on `gui_message*`, `msg_set*`, `quest_text.rs`. Shared files (`core/*`, `ddon-client-derive`, `tests/conformance.rs`): keep your changes there small and additive; whichever branch merges second merges main first.

## The work

The design: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/explorer-design-1/report.md`, §3 and §5 (SOUND-1: `wave*`, `sound_bank*`, `sound_request*`, `stream_request*`).

1. **rSoundBank, rSoundRequest, rSoundStreamRequest and the wave class** as binrw declarations with `#[resource]` and `#[derive(FieldTable)]`, each version a variant plus `Unknown`. VERSIONS-1's census (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/versions-1/report.md`): SBKR u16@4 4 (7,175 files), SRQR u16@4 3 (5,811), STQR u16@4 2 (1,323); the wave class's version from that census where it has a row, else from the format's own header as the module reads it now. Their hand Reader/Writer code goes, and their use of the old record interpreter (`Field`, `Kind`, `Value`, `read_record`) with it.
2. **Conformance:** every file of these classes reads and writes back, counts identical or higher; the version-status line shows them all season 2.
3. The sound modules' in-src tests move to `tests/`, and their files leave the allowlists.

## Done

Conformance before and after, the allowlist counts, `cargo xtask check` passing, signed commits, and a final message with what changed and what is left.
