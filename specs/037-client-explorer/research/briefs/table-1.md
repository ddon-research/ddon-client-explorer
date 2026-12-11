Slots: none.

# Brief: plan-TABLE-1: the rTbl2 tables as generated binrw types with the derive, versions as variants (037 B29)

Role: implementer, plan-TABLE-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

## Where you work

The explorer worktree `D:/ddon-client-explorer-wt/core-1`, on a new branch: `git -C D:/ddon-client-explorer-wt/core-1 switch -c table-1 main` (main is at 1d5adbe, your DERIVE-1). Never push. The explorer's `AGENTS.md` (Architecture, Writing, Tests, Coverage, Never) is binding; its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`.

The user's rules, as they stand in that AGENTS.md: comments state what the code is now, with no reference to the reconstructor, "witnesses", task ids or provenance; dev tooling lives in xtask, never a product crate; shared behaviour through traits, generics and macros rather than per-class copies; tests in `tests/` against the public API; every season 2 client file reads and writes back, a version being data and never a reason to refuse.

## The work

The design: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/explorer-design-1/report.md`, §2 "Class 1: an rTbl2 class", §3, §5 (TABLE-1) and decision 5.

1. **`xtask tbl2` emits typed records:** one binrw struct per class and version with `#[derive(FieldTable)]` (field names and member offsets from its source, declaration order the load's read order), a `Tbl2Body<R>` with the class's head, and a version enum per class (the season 2 version's variant plus `Unknown`). It replaces the runtime interpreter over `&'static [Field]`. Fixed arrays, nested records (flatten a nested record into its parent's table: DERIVE-1 left that open), counted lists, embedded tables, `res_ptr`/`MtString` as shared types, and the 3 interleaved classes through an `Interleaved<T, K, N>` helper.
2. **The registry:** a `tables!` line per class (or the generator writing the `resources!` lines), so every rTbl2 class is a `Resource` with its own type.
3. **Versions:** VERSIONS-1's census (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/versions-1/report.md`) found one version word per rTbl2 class in the season 2 client, each cited to its `getDataVersion`; use those as the season 2 variants. No other version needs a typed variant here.
4. **Conformance:** every table file reads and writes back byte for byte, counts identical or higher than before; the document shape changes from positional values to named fields (declared). Count files by `version_status` in conformance's output (DERIVE-1 left that open).
5. The tbl2 modules' in-src tests move to `tests/`, and their files leave both allowlists.

## Done

Conformance before and after, the allowlist counts, `cargo xtask check` passing, signed commits, and a final message with what changed and what is left.
