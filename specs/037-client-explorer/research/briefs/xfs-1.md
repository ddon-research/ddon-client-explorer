Slots: none.

# Brief: plan-XFS-1: the XFS header and database in binrw, the value interpreter adapted, the 21 classes in the registry (037 B29)

Role: implementer, plan-XFS-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: 037 runs beside 036 by the user's order; the user's standing order fills all eight places until 2026-12-04 06:00Z.

## Where you work

The kept explorer worktree `D:/ddon-client-explorer-wt/core-1` (its target/ is warm), on a new branch: `git -C D:/ddon-client-explorer-wt/core-1 switch -c xfs-1 main` (main is at 20e7ab2). Work only there, with absolute paths; never push. The explorer's `AGENTS.md` (Architecture, Writing, Tests, Coverage, Never) is binding; its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build).

The user's rules, as they stand in that AGENTS.md: comments state what the code is now, with no reference to the reconstructor, "witnesses", task ids or provenance; dev tooling lives in xtask, never a product crate; shared behaviour through traits, generics and macros rather than per-class copies; tests in `tests/` against the public API; every season 2 client file reads and writes back, a version being data and never a reason to refuse.

How the earlier categories did it: `crates/ddon-schema/src/gui_message.rs` (a PS4 layout through the context: `Word`, `Ps4Zeros<N>`, offsets the writer computes, names joined after the read), `sound_request.rs` (`parse_with`/`write_with` over a table the file declares), `motion_list.rs` (a version enum after a magic), and `crates/ddon-schema/tests/text.rs` for the tests' shape.

MOTION-1 and TEXTURE-1 may run beside you. Shared files (`catalog.rs`, `core/*`, `ddon-client-derive`, `ddon-cli/src/{document,docs_check}.rs`, `tests/conformance.rs`, `tests/catalog.rs`): keep your changes there small and additive; whichever branch merges second merges main first. STAGE-1 comes after you: leave `zone*` alone, and keep `Xfs::read_from` and `Xfs::write_to` (the two calls rZone makes, through `stream::Reader`/`Writer`) working as thin bridges over the binrw types (`Reader::binrw`, `Writer::binrw`); STAGE-1 removes them.

## The work

The design: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/explorer-design-1/report.md`, §2 "Class 2: XFS", §3 and §5 (XFS-1: `xfs.rs`, `xfs/*`).

1. **The header and the database in binrw:** `HEADER` (magic `XFS\0`, `major_version`, `minor_version`, `max_object_id`, `reserved`, `object_num` and `database_size` computed on write); the object table (pointer-width `Word` slots, each checked where its record lies: `Placed`/`Place`); `OBJECTDATA` with `#[field(bits = "prop_num:15, init:1, reserved:16")]`; `PROPERTYDATA` per layout with `Ps4Zeros` for the PS4's gaps (PC: name, param32, offset +8, count +0xc, setter +0x10, setcount +0x14, 0x18 bytes; PS4: name 8 bytes, param32 +8, offset +0x10, count +0x14, setter +0x30, setcount +0x34, 0x50 bytes; the rows `records()` holds today), `param32`'s `bytes` checked against the layout's pointer width for the four pointer types. The string pool (names in first-use order, padded to four) comes from a layout pass the writer takes through `args`; the reader keeps its check that the pool is what the writer would build.
2. **The value stream stays an interpreter:** `xfs/values.rs` becomes a manual `BinRead`/`BinWrite` for the root with the database as its args, on binrw's reader and error types; its logic does not change.
3. **The major version is data:** a standalone file is a version enum, `V15` (`#[brw(magic = 15u16)]`, `deserializeBinary`'s `MAJOR_VERSION`) plus `Unknown { version, bytes }`, so another major reads as bytes. The graph rZone embeds is the V15 body alone (an `Unknown` cannot end inside another stream): rZone's own version pins it.
4. **The 21 standalone classes in the registry:** each a one-line `Resource` (a `macro_rules!` newtype per class over the shared type; const `&str` generics are unstable) with its class, extension and its season 2 minor from VERSIONS-1's census (rAIFSM 2, rBowActParamList 20, rCameraParamList 6, rCameraQuakeList 1, rCnsIK 4, rFullbodyIKHuman2 0, rLoadingParam 4, rOccluderEx 1, rOmKey 0, rOutlineParamList 1, rQuestList 117, rScenario 6, rShlParamList 31, rSoundAttributeSe 3, rSoundMotionSe 9, rSoundSequenceSe 1, rSoundSubMixerSet 1, rStartPos 2, rTblMenuComm 3, rTblMenuOption 4, rTexDetailEdit 6). A file's version status: season 2 when the major is 15 and the minor is the class's; another minor under V15 is `Other(minor)`, since its layout is the file's own database. rQuestList's 117 has no constant in the load (the run-time global `version_0`): state that beside its line, and ask the coordinator in your handoff before you call it season 2. Then `XfsClass`, `XFS_CLASSES` and `Kind::Xfs` go, with their arms in `catalog.rs`, `ddon-cli/src/document.rs` (`Data::Xfs`: the document shape changes, declare it) and `docs_check.rs` (which partitions on `Family::Xfs` instead).
5. **Conformance:** all 4,681 XFS files of the 21 classes read and write back and cross PC to PS4 to PC, counts identical or higher; they join the version-status lines; `CLASSES`' XFS minimum follows the classes that have files.
6. `xfs/tests.rs` moves to `tests/xfs.rs` against the public API; `xfs.rs` leaves the `no-test-module-in-src` allowlist, and `xfs.rs` and `xfs/values.rs` leave `no-provenance-in-comments` (the module texts name `MtSerializer.h` and `serializeBinary`, not the harness or a plan id).

## Files

`crates/ddon-schema/src/xfs.rs`, `crates/ddon-schema/src/xfs/*`, `crates/ddon-schema/src/catalog.rs` (the XFS lines and arms), `crates/ddon-cli/src/document.rs` (the XFS arms), `crates/ddon-cli/src/docs_check.rs` (the partition), `crates/ddon-cli/src/lib.rs` and `crates/ddon-cli/tests/documents.rs` (their `xfs::` imports), new `crates/ddon-schema/tests/xfs.rs`, `crates/ddon-schema/tests/catalog.rs`, `crates/ddon-cli/tests/conformance.rs`, `.ast-grep/allow/*.txt`. Not `zone*`.

## Gates

`cargo xtask check`; conformance before and after (release); `export`/`import` of the XFS files unchanged in count.

## Done

Conformance before and after (files read, round-tripped, crossed, by version status per class), the allowlist counts, `cargo xtask check` passing, signed commits, and a final message with what changed, the rQuestList question, and what is left.
