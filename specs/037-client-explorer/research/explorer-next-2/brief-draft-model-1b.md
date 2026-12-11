Slots: none.

# Brief: plan-MODEL-1b: rMaterial and rObjCollision in binrw with the derive, versions as variants; `image.rs` goes (037 B29)

Role: implementer, plan-MODEL-1b. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: 037 runs beside 036 by the user's order; the user's standing order fills all eight places until 2026-12-04 06:00Z.

## Where you work

A new explorer worktree: `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/model-1b -b model-1b main` (take the current main). Work only there, with absolute paths; never push. **Disk:** D is nearly full (the user, 2026-12-01): build with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/model-1b` in every cargo and xtask call, never a target/ on D; scratch and copies only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/model-1b/`. The explorer's `AGENTS.md` (Architecture, Writing, Tests, Coverage, Never) is binding; its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build).

The user's rules, as they stand in that AGENTS.md: comments state what the code is now, with no reference to the reconstructor, "witnesses", task ids or provenance; dev tooling lives in xtask, never a product crate; shared behaviour through traits, generics and macros rather than per-class copies; tests in `tests/` against the public API; every season 2 client file reads and writes back, a version being data and never a reason to refuse.

How the earlier categories did it: `crates/ddon-schema/src/motion_list.rs` (a `ViaPc` class: `#[resource]` with `ps4 = Ps4Route::ViaPc(&CROSSING)`, `RelOffset` with `RelBounds` built from a count, `Rest` for the carried data) and MOTION-1's montage and scheduler once merged (the same shape over a header of offsets), `sound_bank.rs` (bit fields), `effect_provider.rs` (records over `tbl2::types`), and `crates/ddon-schema/tests/sound.rs` for the tests' shape.

MOTION-1 (`D:/ddon-client-explorer-wt/sound-1`), XFS-1 (`core-1`), TEXTURE-1 (`texture-1`), SNGW-1 (`sngw-1`) and MODEL-1a run beside you. Shared files (`catalog.rs`, `lib.rs`, `core/*`, `ddon-client-derive`, `pc32.rs`, `tests/conformance.rs`, the allowlists): keep your changes there small and additive; whichever branch merges second merges main first. `image.rs` is used by rMaterial, rScheduler and rDDOModelMontage on main: stop using it in `material.rs`; delete it only once MOTION-1 has merged (else leave it to whichever of you merges last, and say so).

## The work

The design: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/explorer-design-1/report.md`, §3 and §5 (MODEL-1, the coordinator's split: material, `pc32/material*`, obj_collision, `image.rs`).

1. **rMaterial (`.mrl`)** as a binrw declaration with `#[resource]` and `#[derive(FieldTable)]`: MRL 34 in all 14,122 files (VERSIONS-1, `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/versions-1/report.md`: `cmp HEADER.version, 22h` at 0x11d3a2f; the module reads a u32 today, so `#[brw(magic = 34u32)]`), plus `Unknown { version, bytes }`; `Ps4Route::ViaPc(&CROSSING)` stays. `TEXTURE_INFO`'s union is chosen by `dti` (non-zero: `rpath[64]` to its NUL with the bytes after it kept as the file holds them; zero: `LUT_INFO`); `MATERIAL_INFO`'s two words of bit fields through `#[field(bits)]`; the `states` and `animation_list` offsets as `RelOffset`s into the carried data (`Rest`), replacing `image.rs`'s `relative`/`absolute`. `shader_version` is data (0x4363cdf4 in every PC file; the module does not refuse another, keep it so).
2. **rObjCollision (`.col`)** the same way: COL u16 110 in all 1,383 files (`cmp eax, 6Eh` at 0x6b1104), `#[brw(magic = 110u16)]`, `dmy` u16, then rCollIndex's, rCollNode's and rAttackParam's tables. The two rTbl2 tables are their own class enums (`crate::tbl2`); rCollNode's records (a whole rCollGeom table, then `mAttr`, `mNodeID`, `mIndex`, `mColNodeFlag`, `mHitCollisionFlag`) are a typed binrw record whose version 110 is a variant magic. An embedded table's `Unknown` would read to the end of the file: an embedded table of another version is refused, named (no file is affected); say it in the handoff.
3. **The pc32 crossing stays as it is** (design: adapt, not rewrite), but `pc32/material.rs` and `pc32/material/animation.rs` state their layouts by header and load (`rMaterial.h`, `nDrawMaterial.h`), with no "ported from" or plan id, and leave the `no-provenance-in-comments` allowlist.
4. **Derived fields (MOD-WRITE-RESEARCH-1, `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/mod-write-research-1/report.md`):** the table offsets and the material and texture counts stay computed (they size the model's lists). `state_bufsize`, `animation_bufsize`, `state_num` and the offsets into the carried data stay copied, as plain fields whose comment says the file's value is kept: they describe bytes the model does not decode, and MOD-REFS-1 or a later decode owns them. `name` (a hash of a name the file does not hold) is data.
5. **Conformance:** every `.mrl` (14,122) and `.col` (1,383) file reads and writes back; every `.mrl` crosses PC to PS4 to PC (14,122); counts identical or higher; add `rMaterial` and `rObjCollision` to `VERSIONED`.
6. `material/tests.rs` and `obj_collision.rs`'s in-src tests move to `tests/material.rs` and `tests/obj_collision.rs` against the public API; `material.rs` and `obj_collision.rs` leave the `no-test-module-in-src` allowlist. Their use of `crate::stream` goes. The documents of both classes change shape (the version variant, named fields): declare it.

## Files

`crates/ddon-schema/src/material.rs`, `crates/ddon-schema/src/material/*`, `crates/ddon-schema/src/pc32/material.rs`, `crates/ddon-schema/src/pc32/material/*` (comments), `crates/ddon-schema/src/obj_collision.rs`, `crates/ddon-schema/src/image.rs` (deleted, see above), `crates/ddon-schema/src/lib.rs` (`mod image`), `crates/ddon-schema/src/catalog.rs` (two lines), new `crates/ddon-schema/tests/{material,obj_collision}.rs`, `crates/ddon-cli/tests/conformance.rs` (`VERSIONED`), `.ast-grep/allow/*.txt`. Not `model*`, `collision*`, `record.rs` (MODEL-1a's), `pc32.rs`'s code.

## Gates

`cargo xtask check`; conformance before and after (release); `docs-check --docs D:/ddon-data-s2/docs --sources D:/ddon-data-s2` before and after, no new disagreement for rMaterial or rObjCollision.

## Done

Conformance before and after (files read, round-tripped, crossed, by version status), docs-check's counts before and after, the allowlist counts, `cargo xtask check` passing, signed commits, and a final message with what changed, whether `image.rs` went, and what is left.
