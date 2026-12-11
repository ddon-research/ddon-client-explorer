Slots: none.

# Brief: plan-CORE-1: the explorer's shared resource core and registry, every class adapted behind it with no byte change (037 B29)

Role: implementer, plan-CORE-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

## Where you work

Only in the explorer worktree `D:/ddon-client-explorer-wt/core-1` (branch `core-1` from the explorer's `main` at da0b80b). Never push. The explorer's `AGENTS.md` (Architecture, Writing, Tests, Coverage, Never) is binding; its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`.

## The work

The design: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/explorer-design-1/report.md`, sections 2 ("Shared core"), 3 and 5 (CORE-1), with the addendum in B24's record: a version is data, a binrw enum with one variant per version and a raw `Unknown { version, bytes }` fallback last, so every client file reads and writes back.

1. `core/`: `Ctx`, `Magic<M>`, `Version16<V>`/`Version32<V>`, `Word`, `Zeros<N>`, `RelOffset`, `Error`'s `From<binrw::Error>` keeping the position; the `Resource` trait (associated `CLASS`, `EXTENSION`, `PS4` route; provided `read`/`write` doing the route and the trailing-bytes check once); `VersionStatus`.
2. The `resources!` registry macro: one line per class, generating `AnyResource`, `ClassInfo`, the lookups and the dispatch, replacing `catalog.rs`'s hand matches.
3. Adapt every existing class behind the trait (its `read`/`write` called from the trait), no format rewritten. Conformance counts identical before and after, byte for byte.
4. Your files' tests in `tests/`; your files leave both ast-grep allowlists where you touch them.

## Done

Conformance before and after (identical), the allowlist counts, `cargo xtask check` passing, signed commits, and a final message with what changed and what is left.
