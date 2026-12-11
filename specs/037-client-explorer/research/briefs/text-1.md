Slots: none.

# Brief: plan-TEXT-1: the text classes in binrw with the derive, versions as variants (037 B29)

Role: implementer, plan-TEXT-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: 037 runs beside 036 by the user's order; the user's standing order fills all eight places until 2026-12-04 06:00Z.

## Where you work

The explorer worktree `D:/ddon-client-explorer-wt/core-1`, on a new branch: `git -C D:/ddon-client-explorer-wt/core-1 switch -c text-1 main` (main is at cc6c3c9, your EFFECT-1, pushed). Never push. The explorer's `AGENTS.md` (Architecture, Writing, Tests, Coverage, Never) is binding; its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`.

The user's rules, as they stand in that AGENTS.md: comments state what the code is now, with no reference to the reconstructor, "witnesses", task ids or provenance; dev tooling lives in xtask, never a product crate; shared behaviour through traits, generics and macros rather than per-class copies; tests in `tests/` against the public API; every season 2 client file reads and writes back, a version being data and never a reason to refuse.

SOUND-1 runs beside you in another worktree on `wave*`, `sound_bank*`, `sound_request*`, `stream_request*`. Shared files (`core/*`, `ddon-client-derive`, `tests/conformance.rs`): keep your changes there small and additive; whichever branch merges second merges main first.

## The work

The design: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/explorer-design-1/report.md`, §3 and §5 (TEXT-1: `gui_message*`, `msg_set*`, `quest_text.rs`).

1. **rGUIMessage (`.gmd`), rMsgSet (`.mss`), rQuestTextData (`.qtd`)** as binrw declarations with `#[resource]` and `#[derive(FieldTable)]`, each version a variant plus `Unknown`. VERSIONS-1's census (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/versions-1/report.md`): GMD u32@4 0x10302 (6,840 files), mgst u16@4 3 (4,655), QTD u16@4 2 (1,355). Their hand Reader/Writer code goes, and their use of the old record interpreter (`Field`, `Kind`, `Value`, `read_record`) with it.
2. **Strings:** keep each class's text encoding and terminators exactly as the files hold them, so the round trip stays byte-identical.
3. **Conformance:** every `.gmd`, `.mss` and `.qtd` file reads and writes back, counts identical or higher; the version-status line shows them all season 2.
4. The text modules' in-src tests move to `tests/`, and their files leave the allowlists.

## Done

Conformance before and after, the allowlist counts, `cargo xtask check` passing, signed commits, and a final message with what changed and what is left.
