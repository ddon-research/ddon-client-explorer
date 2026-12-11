Slots: none.

# Brief: plan-TEXTURE-1: rTexture and rRenderTargetTexture in binrw with the derive, versions as variants (037 B29)

Role: implementer, plan-TEXTURE-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: 037 runs beside 036 by the user's order; the user's standing order fills all eight places until 2026-12-04 06:00Z.

## Where you work

A new explorer worktree: `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/texture-1 -b texture-1 main` (main is at 20e7ab2). Work only there, with absolute paths; never push. **Disk:** D is nearly full (the user, 2026-12-01): build with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/texture-1` in every cargo and xtask call, never a target/ on D; scratch, exported DDS/PNG and copies only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/texture-1/`. The explorer's `AGENTS.md` (Architecture, Writing, Tests, Coverage, Never) is binding; its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build).

The user's rules, as they stand in that AGENTS.md: comments state what the code is now, with no reference to the reconstructor, "witnesses", task ids or provenance; dev tooling lives in xtask, never a product crate; shared behaviour through traits, generics and macros rather than per-class copies; tests in `tests/` against the public API; every season 2 client file reads and writes back, a version being data and never a reason to refuse.

How the earlier categories did it: `crates/ddon-schema/src/sound_bank.rs` (a word of bit fields: `#[field(bits = …)]` on a `#[br(temp)]` word, `bit_field::<u8>(…) != 0` for a 1-bit bool, `pack_bits` on write), `motion_list.rs` (a version enum after a magic), `gui_message.rs` (`parse_with` over a table, offsets the writer computes), and `crates/ddon-schema/tests/sound.rs` for the tests' shape.

MOTION-1 and XFS-1 may run beside you. Shared files (`catalog.rs`, `core/*`, `ddon-client-derive`, `ddon-cli/src/document.rs`, `tests/conformance.rs`): keep your changes there small and additive; whichever branch merges second merges main first. `image.rs` is not yours, whatever the design's cut says: it holds the offset helpers of rMaterial, rScheduler and rDDOModelMontage, not texture code.

## The work

The design: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/explorer-design-1/report.md`, §3 and §5 (TEXTURE-1: `texture*`, `render_target.rs`).

1. **rTexture (`.tex`)** as a binrw declaration with `#[resource]` and `#[derive(FieldTable)]`, each version a variant plus `Unknown { version, bytes }`. VERSIONS-1's census (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/versions-1/report.md`): TEX u16@4 0x209d in all 81,927 files (`mov esi, 209Dh` at 0x11e1f7a). The version is the low 16 bits of `HEADER`'s first word, so the variant's magic is `0x209du16` and the word's other 16 bits are `attr:8, prebias:4, type:4`; words 2 and 3 are `level_count:6, width:13, height:13` and `array_count:8, format:8, depth:13, auto_resize:1, render_target:1, use_vtf:1`, every row at its word's DWARF `member_offset`. The module accepts 0xa09d too today (`getDataVersion()` without sRGB); no file holds it: keep it as a second variant over the same body, and say in the handoff whether its status should be `Other` (the derive allows one `season2` variant). `SHFACTOR` is read when `type` is 6 (`#[br(if(…))]`), and the writer refuses a cube without it or another type with it. The subresource offsets are pointer-width words (`Word`), each the running file position, and each subresource runs to the next offset, the last to the end of the file: a `parse_with`/`write_with` pair in the module (a helper in `core` only when a second class needs the same table).
2. **rRenderTargetTexture (`.rtex`)** the same way over rTexture's header: RTX u16@4 0x9e (158, 1,773 files; `xor rsi, 9Eh` at 0x11ddbb0), `Ps4Route::Same`. Its refusal of a header without `render_target` goes: it is the game's check, not a byte the writer could not give back (B27).
3. Their hand Reader/Writer code, `BITS`/`BitField` and the hand `fields` go (`crates/ddon-cli/tests/conformance.rs`'s `format_code` reads `texture::BITS`: give it the format byte's place another way). `ddon-cli/src/document.rs`'s texture arm (header, SH factors, the `.pixels` sidecar) and `ddon-cli/src/texture*` follow the new model; the sidecar's bytes stay the same.
4. **Conformance:** every `.tex` (81,927) and `.rtex` (1,773) file reads and writes back, and every `.tex` crosses PC to PS4 to PC, counts identical or higher; add `rTexture` and `rRenderTargetTexture` to `VERSIONED`; the texture sample (1,366 files) still converts to DDS and PNG; `export`/`import` of the textures unchanged in count.
5. `texture/tests.rs` and `render_target.rs`'s in-src tests move to `tests/texture.rs` against the public API; `texture.rs` and `render_target.rs` leave the `no-test-module-in-src` allowlist. The document shape of both classes changes (the version variant): declare it.

## Files

`crates/ddon-schema/src/texture.rs`, `crates/ddon-schema/src/texture/*`, `crates/ddon-schema/src/render_target.rs`, `crates/ddon-cli/src/document.rs` (the texture arm), `crates/ddon-cli/src/texture.rs`, `crates/ddon-cli/src/texture/format.rs`, new `crates/ddon-schema/tests/texture.rs`, `crates/ddon-cli/tests/{conformance,textures}.rs`, `.ast-grep/allow/no-test-module-in-src.txt`. Not `image.rs`.

## Gates

`cargo xtask check`; conformance before and after (release); `docs-check --docs D:/ddon-data-s2/docs --sources D:/ddon-data-s2` before and after, no new disagreement for rTexture or rRenderTargetTexture (the version row now comes from the variant's magic; its member stays the bit field at 0x4).

## Done

Conformance before and after (files read, round-tripped, crossed, by version status; the DDS and PNG sample), docs-check's counts before and after, the allowlist counts, `cargo xtask check` passing, signed commits, and a final message with what changed, and what is left. Coordinator rulings on the draft (2026-12-01): 0xa09d, which no file holds, reads as the derive's Other status (data, never refused), not a second season 2 variant; render_target.rs's refusal of a header without `render_target` goes (a game-side refusal, B27); the derived version row is a u16 field over DWARF's `u32 : 16` bit field: if docs-check reports it, the row names the bit field.
