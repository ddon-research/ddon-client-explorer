Slots: none.

# Brief: plan-TEXTURE-RESOLVE-1 with TOC-1: the client's archive index, keyed by path and by resource id; `model export --client` finds every texture (037 B59, B39's TOC-1)

This refreshes `research/briefs/texture-resolve-1.md` with NPC-EXPORT-PREP-1's amendments A1 and A2 (`research/npc-export-prep-1/report.md` §1) and the order against MODEL-IBM-1. It is RESOLVE-1's first half: the index; RESOLVE-1 is the walk over it.

Role: implementer, plan-TEXTURE-RESOLVE-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: the user, 2026-12-01, on the sample glTF sidecars' `"missing": "no …tex under the texture root"`; and 2026-12-02: exports resolve their own dependency trees with no ad-hoc scripts and warn when incomplete.

## Where you work

**After ARC-MANIFEST-1 (B58: both edit the archive code) and MODEL-IBM-1 (its diff edits `crates/ddon-cli/src/model.rs` and `tests/models.rs`, which step 4 edits) have merged**, in the kept worktree `D:/ddon-client-explorer-wt/core-1`, on `git switch -c texture-resolve-1 main` from its root. Its target rule as CRATES-1's: D's `target/` while D has over 20 GB free, else `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/core-1`. Scratch under `C:/ddon-dwarf-reconstructor-rust/target/scratch/texture-resolve-1/`. Steps 2 and 3 touch no MODEL-IBM-1 file and may start before its merge if the coordinator places this package in another worktree; step 4 waits.

The explorer's `AGENTS.md` is binding: the domain takes bytes and reads no file; the file system belongs to `ddon-client-fs`, arguments to the CLI; comments as the code is now; tests drive public entries with the file system faked through an argument as `ClientFolder::resolve` does. Gate: `cargo xtask check`, then conformance: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo test --release --locked --workspace -- --nocapture 2>&1 | rg '^conformance:'`. Never push; never write into the client folders.

## Do

1. **Measure first:** a conformance test collects every texture path the 14,048 PC models' `.mrl` name (through the `Source` callback `model export` uses) and counts what each route finds (a loose `.tex`; an archive entry by path and rTexture's type id), what neither finds, the paths several archives hold, and of those how many differ in content.
2. **TOC-1, the domain** (`ddon_client::container`, a new `container/table.rs`): an archive's table read from a prefix of its bytes (header, then `resource_num` records, deciphered for ARCC; a short prefix says how many bytes it needs); one entry read from its stored range, deciphered and inflated, `orgsize` checked; ARCS's ids. Pure functions over slices; rstest rows for a prefix short by one, an exact prefix, and each kind.
3. **The client index** (`ddon-client-fs`, a new `index.rs`): every archive's table from a prefix read, as a sorted map **keyed by `(path, type id)` and by resource id `type_id << 32 | jamcrc(path)` (A1)**, from the same table read. Paths compare with ASCII case ignored, as `pack` does. A key several archives hold resolves in a fixed order: the model's own archive, then the archives in sorted path order; the index names every holder, and reports the **id collision count** (two paths under one id). A public `resource_id(type_id, path) -> u64` lives in the domain (`ddon_client::catalog` or `container`), since `core::JAMCRC` is crate-private. Name the build time on the client.
4. **`model export --client <rom>`** (or `DDON_CLIENT_DIR` through the CLI's `Context`). A texture lookup returns a **typed outcome (A2)**: `Loose(path)` under `--tex-root` (kept for edited files), `OwnArchive(record)`, `Indexed { archive, record }`, `RunTimeOnly { holder }` (decided by the holder's type id, rRenderTargetTexture, `ddon_client::render_target`; never by its name, as `scr\sky\DDCube0_CM` is), or `Absent { tried }`. The sidecar's `missing` names the routes tried.
5. **Tests:** a fake folder of two synthetic archives: a texture in another archive; one in two archives, taken in the fixed order; one held only as a render target; one nowhere, named; a loose file under `--tex-root` that wins; two paths whose ids collide, both named.

## Files

New `crates/ddon-client/src/container/table.rs`, `crates/ddon-client/src/container.rs` (its `mod` line), the domain's `resource_id`, new `crates/ddon-client-fs/src/index.rs`, `crates/ddon-client-fs/src/lib.rs`, `crates/ddon-cli/src/model.rs`, `crates/ddon-cli/src/model/textures.rs`, `crates/ddon-cli/src/lib.rs` (`Context` only), `crates/ddon-cli/tests/models.rs`, a new `crates/ddon-cli/tests/conformance/texture_paths.rs` and its `families!` line, `crates/ddon-client-fs/tests/`, the README's `model export` row.

## Done

- Step 1's counts, before and after; the id collision count.
- 0 texture paths of the 14,048 PC models `Absent` with `--client` alone, or each named by class.
- n0005's 15 models (`target/explorer-samples/npc-n0005/README.md`'s table) export with `--client <rom>` alone, and every remaining miss is `RunTimeOnly` (`DDCube0_CM`), checked in a conformance test on those named files.
- `cargo xtask check` green, and the handoff.

Hand back the tip; the coordinator reviews and merges.
