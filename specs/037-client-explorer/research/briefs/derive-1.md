Slots: none.

# Brief: plan-DERIVE-1: the explorer's proc-macro crate (`#[derive(FieldTable)]`, `#[resource]`) proven on rMotionList rewritten in binrw (037 B29)

Role: implementer, plan-DERIVE-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

## Where you work

The explorer worktree `D:/ddon-client-explorer-wt/core-1`, on a new branch: `git -C D:/ddon-client-explorer-wt/core-1 switch -c derive-1 main` (main is at 2eb83b9, your CORE-1). Never push. The explorer's `AGENTS.md` (Architecture, Writing, Tests, Coverage, Never) is binding; its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`.

The user's rules, as they stand in that AGENTS.md: comments state what the code is now, with no reference to the reconstructor, "witnesses", task ids or provenance; dev tooling lives in xtask, never a product crate; shared behaviour through traits, generics and macros rather than per-class copies; tests in `tests/` against the public API; every season 2 client file reads and writes back, a version being data and never a reason to refuse.

## The work

The design: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/explorer-design-1/report.md`, §3 (`#[derive(FieldTable)]`, `#[resource]`), §5 step 2, and §6 A (versions).

1. **`crates/ddon-client-derive`** (proc-macro): `#[derive(FieldTable)]` walking a binrw struct's fields into `FieldRow`s (`#[field(name = "…", member_offset = 0x…)]`; a field's type gives its kind and width, `Word` the layout's width, `Vec` variable), one table per version variant; and `#[resource(class = "…", ext = "…", magic = …, ps4 = …)]` expanding to the binrw attributes and the `impl Resource`, checking the type is a version enum whose last variant is the raw `Unknown { version, bytes }`.
2. **The canary: rMotionList in binrw.** `Magic<LMT\0>`, then the version enum (`V67` plus `Unknown`), the count by `calc`, the table as `RelOffset`s, `data` to the end. Its old hand Reader/Writer code goes. Conformance counts for `.lmt` identical, PC and PS4.
3. **CORE-1's deviations, where the canary needs them:** `RelOffset` with its (base, end) bounds, `version_status` from the variant.
4. Your files' tests in `tests/`; motion_list's in-src test module moves there too, so it leaves the test-module allowlist.

## Done

Conformance before and after (identical for every class; `.lmt` through the new code), the allowlist counts, `cargo xtask check` passing, signed commits, and a final message with what changed and what the category packages can now use.
