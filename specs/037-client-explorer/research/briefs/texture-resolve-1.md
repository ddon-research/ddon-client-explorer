Slots: none.

# Brief: plan-TEXTURE-RESOLVE-1 with TOC-1: the client's archive index, keyed by path and by resource id; `model export --client` finds every texture, with a typed outcome per lookup (037 B59, B39's TOC-1)

Role: implementer, plan-TEXTURE-RESOLVE-1. Backlog B59 (037). Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: the user, 2026-12-01, on the sample glTF sidecars' `"missing": "no …tex under the texture root"`; and 2026-12-02: exports resolve their own dependency trees, with no ad-hoc scripts, and warn when incomplete. This package is RESOLVE-1's (B107) first half, the index; RESOLVE-1 is the walk over it, then NPC-EXPORT-1 (B62), STAGE-RESOLVE-1 (B80) and GUI-RESOLVE-1 (B88) use the same index. It refreshes `research/briefs/texture-resolve-1.md` onto explorer main 4b2c5c0, with NPC-EXPORT-PREP-1's amendments A1 (resource ids) and A2 (a typed outcome) from `research/prep4-npc-export/brief-draft-texture-resolve-1.md`.

**Coordinator's rulings (2026-12-02, PREP9):**
- **T1:** yes, an optional `--arc <archive>` names the model's own archive; without it the sorted order decides, and a warning names the other holders whose entry differs.
- **T2:** the key function is `resource_key` (`catalog::ResourceId` stays as it is).
- **Worktree:** core-1, after CHECK-CLIENT-RELEASE-1 (B119) has merged there.

## Where you work

The core lane's kept worktree `D:/ddon-client-explorer-wt/core-1` (free since MATERIAL-TRANSLATE-1 merged at 4b2c5c0), on a new branch from its root: `git switch -c texture-resolve-1 main`. Its target stays in the worktree (release only after 2026-12-02 ~07:55Z) while D has over 20 GB free (69 GB free on 2026-12-02); below that, `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/core-1`. Scratch under `C:/ddon-dwarf-reconstructor-rust/target/scratch/texture-resolve-1/`.

The explorer's `AGENTS.md` is binding: the domain (`ddon-client`) takes bytes and reads no file; the file system belongs to `ddon-client-fs`, arguments to the CLI; comments state what the code is now, with no task ids or provenance; tests drive public entries in `tests/` as rstest tables, the file system faked through an argument as `ClientFolder::resolve` does; no Python. Gate: `cargo xtask check`, then conformance in release: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo test --release --locked --workspace -- --nocapture 2>&1 | rg '^conformance:'` (until CHECK-CLIENT-RELEASE-1, B119, lands, run `cargo xtask check` with `DDON_CLIENT_DIR` unset: under coverage the client suites do not finish). Never push; never write into the client folders.

**Running beside you:** MOTION-POSE-1 (B78) in `model-vertex-1`. It adds a `families!` line (`pose`) to `crates/ddon-cli/tests/conformance/main.rs`, and edits `Cargo.toml`, `Cargo.lock`, `crates/ddon-client/Cargo.toml` and `crates/ddon-client/src/lib.rs`. Your only shared file is `conformance/main.rs`: add your line, and whichever lands second rebases (one line each). Add no dependency unless a step needs one; if you do, the lockfile is the rebase.

## What exists on main 4b2c5c0 (check, do not redo)

- **The texture lookup today** (`crates/ddon-cli/src/model.rs`):
  - lines 1-13, the module doc: a texture is looked up under `--tex-root`, or each folder above the `.mrl`;
  - `ExportArgs` (l. 74-108): `--tex-root`, `--mrl`, `--montage`, `--color`, `--model-parts`;
  - `texture_roots` (l. 409-417) and `texture_file` (l. 419-429), whose miss is the string `no {path}.tex under the texture root`;
  - `montage_file` (l. 399-407): `--montage`, else the `.dmt` beside the model. MATERIAL-TRANSLATE-1 asked that it stay one function RESOLVE-1 can replace; leave it to RESOLVE-1.
- **The texture callback:** `Source::texture: &dyn Fn(&str) -> Result<Vec<u8>, String>` (`model.rs` l. 128-135). `crates/ddon-cli/src/model/textures.rs` calls it from `rgba` (l. 126-141), and `material` (l. 143-213) writes `TextureMap { slot, path, file, missing }` (`model/sidecar.rs`). `write_files` (`model.rs` l. 386-392) prints `missing\t<material>\t<path>\t<why>` lines.
- **The client folder:** `ddon_client_fs::ClientFolder` / `ClientDirs { native, rom }` (`crates/ddon-client-fs/src/lib.rs`); the CLI's `Context { client_from_env }` (`crates/ddon-cli/src/lib.rs` l. 152-154) already finds the effect file from it (`effect_file` in `model.rs` l. 216-234).
- **The archives:** `ddon_client_fs::archive_paths` (every `.arc` under rom, sorted), `entry_path` and `relative_path` (`crates/ddon-client-fs/src/archives.rs`). `ddon_client::container::Archive::read` (`container/archive.rs` l. 90-102) needs the **whole** file: `ResourceArchive::read` slices every entry, then checks the gaps and the trailing bytes (l. 163-194). Nothing reads a table alone. `ResourceInfo { path, type_id, datasize, size: PackedSize, offset }` and `path_text` are in `container/format.rs`. `Cipher::pc()` deciphers ARCC.
- **What ARC-MANIFEST-1 (22abefd) gives, and what it does not:** a per-archive manifest (`<archive>.arc.json`, `crates/ddon-cli/src/pack/manifest.rs`, `pub(crate)` in the CLI) that `extract` writes beside each archive's folder: kind, version, each entry's path, type id, quality, offset and kept stream, or an ARCS file's ids. It is written only after a full extraction and lives in the CLI, so it is no index: no lookup from a path or an id to an archive and record exists on main.
- **MODEL-IBM-1 (79c2df6)** changed `model.rs` and `sidecar.rs` (alpha, skins, hidden primitives), not the texture lookup.
- **Hashes:** `ddon_client::core::JAMCRC` is `pub(crate)` (`core.rs` l. 29-30). `ddon_client::catalog::ResourceId` is already a name (the enum of classes), so the new function must not be called `resource_id`: name it for what it is, for example `container::resource_key(type_id, path) -> u64`.
- **Render targets:** `ddon_client::render_target` reads rRenderTargetTexture (`.rtex`, DTI `0x7808ea10`, `dti_table.rs` l. 282).

## What the samples need (measured from the files, 2026-12-02)

- **Leo (n0005), 15 models:** each of their 115 texture paths (distinct per model, summed) has an entry in the model's **own** archive (measured: `research/prep9-037-ready/scripts/own_archive.py`, output `own_archive.out.txt` beside it, over NPC-SAMPLE-1's manifests in `target/scratch/npc-n0005/arc/` and the sidecars in `target/explorer-samples/npc-n0005/`: 115 own, 0 only elsewhere, 0 nowhere; the own archive is matched by the archive's name, a check for this sample only). The only miss in their sidecars is `scr\sky\DDCube0_CM` (19 lookups in all), which each armour and weapon archive holds as type `0x7808ea10`, rRenderTargetTexture, not as a texture. So Leo needs the own-archive route and the run-time-only outcome; the index route is not exercised by Leo.
- **The other-archive case** is the user's 2026-12-01 sample, `target/explorer-samples/4-models/model{1,2,3}.ddon.json` (from `1-extracted/EM010113` and `game_common`): `model1` names `effect\mod\cm\m_cm01_00\m_cm01_00_00_BM`, which `game_common.arc` holds and `EM/EM010113.arc` does not, although EM010113 holds `m_cm01_00_00.mod`; `model2`'s `m_cm01_02_00_BM` is in both; `model3`'s eight `m_cm03_00` and `mod_tex` maps are in EM010113, and `mod_tex_00_{BM,CM,MM}` also in `game_common.arc` (and the item names `effect_common.arc`, which exists under rom). Their 12 misses came from a texture root that held no extraction.

## Do

1. **Measure first** (a conformance test, `conformance:` lines): collect every texture path the 14,048 PC models' `.mrl` files name, through the same `Source` callback `model export` uses, and count:
   - how many each route finds: a loose `.tex` under rom; the model's own archive; another archive (path and rTexture's type id);
   - how many neither finds, split by the type the holder has (`.rtex`, another type, no entry);
   - how many paths several archives hold, and of those how many differ in content (inflate and compare).
   This is the done line's baseline before the index exists. Name the run time.
2. **TOC-1, the domain** (`ddon_client::container`, a new `container/table.rs`, its `mod` and `pub use` lines in `container.rs`):
   - an archive's table read from a **prefix** of its bytes: the header, then `resource_num` records (deciphered for ARCC), or ARCS's ids; a prefix too short says how many bytes it needs (one header read gives the length);
   - one entry read from its stored range: deciphered, inflated, `orgsize` checked (reuse `inflate` and `Cipher::apply`; do not copy `ResourceArchive::read`'s loop, extract what both need);
   - `resource_key(type_id, path) -> u64` = `type_id << 32 | jamcrc(path)` over the record's path bytes as stored (A1; NPC-EXPORT-PREP-1 §0 fact 2 measured it on wepResTable's `ModelResId` 0x58a15856_b3022ec9 for `obj\aa\aa200000\model\aa200000_00`: make that a test row);
   - pure functions over slices, rstest rows for a prefix short by one, an exact prefix, and each kind (ARC, ARCC, ARCS).
3. **The client index** (`ddon-client-fs`, a new `src/index.rs`, its `pub use` in `lib.rs`): every archive's table from a prefix read (the read comes in as a closure, as `verify_archives` takes `read`), built in parallel (rayon, already a dependency) into sorted maps keyed by `(path, type id)` with the path compared ASCII case-insensitively (as `pack` compares), and by `resource_key` (A1). A key several archives hold resolves in a fixed order: the model's own archive first, then the archives in sorted path order; the index names every holder, and reports the key collision count (two paths under one key). Print the build time over the client in the conformance test.
4. **`model export --client <rom>`** (or the folder `DDON_CLIENT_DIR` names, through `Context`). Change the callback to a typed outcome (A2), in the domain-free CLI layer: `Loose(path)` under `--tex-root` (kept for edited files, and still first), `OwnArchive { archive, record }`, `Indexed { archive, record }`, `RunTimeOnly { holder }` (decided by the holder's type id being rRenderTargetTexture, never by the name, since `scr\sky\DDCube0_CM` is a name), or `Absent { tried }`. The model's own archive: `--arc <archive under rom>`; without it, the index's fixed order (decision T1 below). The sidecar's `TextureMap` gains the outcome as an optional field with `#[serde(default)]` (old sidecars still read); its `missing` text names the routes tried; `write_files` prints `missing` for `Absent` and `run-time` for `RunTimeOnly`. Update the module doc (l. 1-13) to the new order.
5. **Tests** (rstest, a fake folder of two synthetic archives, through the CLI's public entry and `ddon-client-fs`'s): a texture in the own archive; one only in another archive; one in two archives, taken in the fixed order; one held only as a render target (`RunTimeOnly`); one nowhere (`Absent`, its routes named); a loose file under `--tex-root` that wins over every archive; two paths whose keys collide, both named.

## Files

New `crates/ddon-client/src/container/table.rs`; `crates/ddon-client/src/container.rs` (mod and re-export lines); new `crates/ddon-client/tests/container_table.rs`; new `crates/ddon-client-fs/src/index.rs`; `crates/ddon-client-fs/src/lib.rs`; new `crates/ddon-client-fs/tests/index.rs`; `crates/ddon-cli/src/model.rs` (`--client`, `--arc`, the lookup, the doc); `crates/ddon-cli/src/model/textures.rs` (the outcome into `TextureMap`); `crates/ddon-cli/src/model/sidecar.rs` (the optional field); `crates/ddon-cli/tests/models.rs` and the other tests that build a `Source` (`model_materials.rs`, `model_skin.rs`: the callback's type); new `crates/ddon-cli/tests/conformance/texture_paths.rs` and its `families!` line in `conformance/main.rs` (shared with MOTION-POSE-1); the README's `model export` row. If `textures.rs` or `model.rs` nears the 800-line pin, move the lookup into a new `crates/ddon-cli/src/model/lookup.rs` (by concept).

## Decisions for the coordinator

- **T1, the own archive.** A `.mod` given as a file does not say which archive it came from (EM010113 and game_common both hold `m_cm01_00_00.mod`). Proposed: `--arc` names it; without `--arc`, the index's sorted order decides and, when the holders' contents differ, a warning names them. RESOLVE-1 finds models by resource key and knows the archive, so `--arc` is for the single-model command only.
- **T2, the key function's name** (`resource_key`, or another not clashing with `catalog::ResourceId`).

## Never

Write into `D:/DDON_02030004` or `D:/ddon-data-s2`; push; touch `montage_file` (RESOLVE-1's); decide run-time-only by a path or name; read a whole archive where a table prefix does.

## Done

- Step 1's counts, before and after; the key collision count; the index's build time.
- 0 texture paths of the 14,048 PC models `Absent` with `--client` alone, or each left named by class (no entry; a type other than rTexture and rRenderTargetTexture).
- In a conformance test on named files: Leo's 15 models (`target/explorer-samples/npc-n0005/README.md`'s table) export with `--client <rom>` alone and every remaining miss is `RunTimeOnly` (`DDCube0_CM`, 19 lookups); `m_cm01_00_00` with `--arc EM/EM010113.arc` resolves its BM as `Indexed` from `game_common.arc`; `m_cm03_00_00` from EM010113 reports no miss.
- `cargo xtask check` green, conformance in release green, and the handoff.

Hand back the tip; the coordinator reviews and merges.
