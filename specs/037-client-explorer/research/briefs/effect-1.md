Slots: none.

# Brief: plan-EFFECT-1: the effect classes in binrw with the derive, versions as variants (037 B29)

Role: implementer, plan-EFFECT-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

## Where you work

The explorer worktree `D:/ddon-client-explorer-wt/core-1`, on a new branch: `git -C D:/ddon-client-explorer-wt/core-1 switch -c effect-1 main` (main is at e7cb18d, your TABLE-1). Never push. The explorer's `AGENTS.md` (Architecture, Writing, Tests, Coverage, Never) is binding; its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`.

The user's rules, as they stand in that AGENTS.md: comments state what the code is now, with no reference to the reconstructor, "witnesses", task ids or provenance; dev tooling lives in xtask, never a product crate; shared behaviour through traits, generics and macros rather than per-class copies; tests in `tests/` against the public API; every season 2 client file reads and writes back, a version being data and never a reason to refuse.

## The work

The design: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/explorer-design-1/report.md`, §3 and §5 (EFFECT-1).

1. **rEffectAnim (`.ean`), rEffectList (`.efl`), rEffectProvider (`.epv`)** as binrw declarations with `#[resource]` and `#[derive(FieldTable)]`, each version a variant plus `Unknown` (VERSIONS-1's census, `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/versions-1/report.md`, cites each one's season 2 version: EAN u32 0x20120224, EFL u32 0x20120306, epv u16 20). Their hand Reader/Writer code goes. rEffectList's parameter buffer stays bytes (B22: no load body decodes it).
2. **effect_provider off the old interpreter** (`Field`, `Kind`, `Value`, `read_record`): its records become typed binrw structs, so only stage_layout still uses the interpreter (STAGE-1 removes it).
3. **Conformance:** every `.ean`, `.efl` and `.epv` file reads and writes back, counts identical or higher; the version-status line shows them all season 2.
4. The effect modules' in-src tests move to `tests/`, and their files leave both allowlists.

## Done

Conformance before and after, the allowlist counts, `cargo xtask check` passing, signed commits, and a final message with what changed and what is left.
