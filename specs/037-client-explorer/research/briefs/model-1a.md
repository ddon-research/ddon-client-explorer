Slots: none.

# Brief: plan-MODEL-1a: rModel and rCollision in binrw with the derive, versions as variants; `record.rs` goes (037 B29)

Role: implementer, plan-MODEL-1a. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: 037 runs beside 036 by the user's order; the user's standing order fills all eight places until 2026-12-04 06:00Z.

## Where you work

A new explorer worktree: `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/model-1a -b model-1a main` (main is at 20e7ab2, or later if a category branch has merged: take the current main). Work only there, with absolute paths; never push. **Disk:** D is nearly full (the user, 2026-12-01): build with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/model-1a` in every cargo and xtask call, never a target/ on D; scratch and copies only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/model-1a/`. The explorer's `AGENTS.md` (Architecture, Writing, Tests, Coverage, Never) is binding; its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build).

The user's rules, as they stand in that AGENTS.md: comments state what the code is now, with no reference to the reconstructor, "witnesses", task ids or provenance; dev tooling lives in xtask, never a product crate; shared behaviour through traits, generics and macros rather than per-class copies; tests in `tests/` against the public API; every season 2 client file reads and writes back, a version being data and never a reason to refuse.

How the earlier categories did it: `crates/ddon-schema/src/gui_message.rs` and `sound_request.rs` (a `Direct` PS4 layout through the context: `Word`, `Ps4Zeros<N>`, `Placed`/`Place` for a header offset checked where its block lies, offsets and counts the writer computes), `sound_bank.rs` (a word of bit fields: `#[field(bits = …)]` on a `#[br(temp)]` word, `bit_field`, `pack_bits`), `motion_list.rs` (a version enum after a magic), and `crates/ddon-schema/tests/sound.rs` for the tests' shape.

MOTION-1 (`D:/ddon-client-explorer-wt/sound-1`), XFS-1 (`core-1`), TEXTURE-1 (`texture-1`), SNGW-1 (`sngw-1`) and SHADER-1 (`shader-1`, new shader classes) run beside you; MODEL-1b follows later. Shared files (`catalog.rs`, `lib.rs`, `core/*`, `ddon-client-derive`, `tests/conformance.rs`, the allowlists): keep your changes there small and additive; whichever branch merges second merges main first. TEXTURE-1 may add a `FieldType` for `Option<T>` (its conditional `SHFACTOR`): if it has merged, use it; if not, add the same thing in your branch and say so.

## The work

The design: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/explorer-design-1/report.md`, §3 and §5 (MODEL-1, the coordinator's split: model, collision, `record.rs`).

1. **rModel (`.mod`)** as a binrw declaration with `#[resource]` and `#[derive(FieldTable)]`: MOD u16 210 in all 14,048 files (VERSIONS-1, `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/versions-1/report.md`: 0x11d7b1a compares the magic and the u16 version as one 48-bit word), `#[brw(magic = 210u16)]` plus `Unknown { version, bytes }`; `Ps4Route::Direct` stays. `MODEL_HDR`'s seven section offsets are `Word`s placed by the writer (`Placed`/`Place`), `padding1` is `Ps4Zeros<4>`, `rcn_data` follows `Align<4>`; `PRIMITIVE_INFO`'s boundary pointer is a `Word` (zero in every file); `JOINT_INFO`'s bit fields through `#[field(bits)]`. `MATERIAL_NAME` (128 bytes: the name, a NUL, zeros) has no core type: a module-local one, since rMaterial's `rpath` keeps its fill and is not the same thing. The vertex, index and recalculated-normal buffers stay bytes.
2. **rCollision (`.sbc`)** the same way: `Id` is the magic `b"SBC"` and a byte the load does not check (a field), then `Version` u32 2,011,120,600 in all 3,350 files (`cmp eax, 77DF43D8h` at 0x1b95a0a), `#[brw(magic = 2011120600u32)]` plus `Unknown`; `Ps4Route::Direct` stays. The nodes, triangles, vertices, materials and leaves become typed binrw records with DWARF's member offsets (`Triangle` 0x20, `Vertex` 0x10, `MaterialInfo` 0x20, `Leaf` 0xa, `NodeQuad` 0x70, `NodeBinaryOptimize` 0x50 with its eleven trailing bytes kept as the file holds them), a tree's nodes chosen by its type through `args`. Then `record.rs` (`pub mod record`, the DWARF-member interpreter, used by rCollision alone) goes.
3. **Derived fields (MOD-WRITE-RESEARCH-1, `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/mod-write-research-1/report.md`):** compute every count that sizes a list the model holds, as binrw's `try_calc = count(…)`: rCollision's `NodeNum` for a type-1 or type-2 tree (copied and checked today), the totals and `PartsInfoNum` (computed today), rModel's `index_num`, `vertexbuf_size`, `parts_num` and the boundary counts. Keep copied, as plain fields whose comment says the file's value is kept, what no list sizes and MOD-REFS-1 will measure: rModel's `vertex_num`, `polygon_num`, `texture_num`, the bounding sphere and box and each primitive's vertex and index ranges; rCollision's `LeafNum` in a tree's header, each `PartsInfo`'s leaf, triangle and vertex ranges, `bv`, `TotalAABB` and the trees' boxes.
4. **What stays refused, named:** a `cGridCollision` tree (space-division type 2): no file has one and no layout is cited here. A known top version whose inner BVH header (`BVHC`, 0x77b17b24) differs is refused, since `Unknown` cannot take a file whose version has a layout; no file is affected (state it in a comment by the load it follows).
5. **Conformance:** every `.mod` (14,048) and `.sbc` (3,350) file reads and writes back and crosses PC to PS4 to PC, counts identical or higher; add `rModel` and `rCollision` to `VERSIONED`.
6. `model/tests.rs` and `collision/tests.rs` move to `tests/model.rs` and `tests/collision.rs` against the public API (under the 800-line pin); `model.rs`, `collision.rs` and `record.rs` leave the `no-test-module-in-src` allowlist. The documents of both classes change shape (the version variant, typed records): declare it.

## Files

`crates/ddon-schema/src/model.rs`, `crates/ddon-schema/src/model/*`, `crates/ddon-schema/src/collision.rs`, `crates/ddon-schema/src/collision/*`, `crates/ddon-schema/src/record.rs` (deleted), `crates/ddon-schema/src/lib.rs` (`pub mod record` and the module list), `crates/ddon-schema/src/catalog.rs` (two lines), new `crates/ddon-schema/tests/{model,collision}.rs`, `crates/ddon-cli/tests/conformance.rs` (`VERSIONED`), `.ast-grep/allow/no-test-module-in-src.txt`. Not `material*`, `obj_collision.rs`, `pc32*`, `image.rs`, `stream.rs` (MODEL-1b's and the others').

## Gates

`cargo xtask check`; conformance before and after (release); `docs-check --docs D:/ddon-data-s2/docs --sources D:/ddon-data-s2` before and after, no new disagreement for rModel or rCollision (their rows now come from the derive).

## Done

Conformance before and after (files read, round-tripped, crossed, by version status), docs-check's counts before and after, the allowlist counts, which derived fields are now computed and which stay copied, `cargo xtask check` passing, signed commits, and a final message with what changed and what is left.
