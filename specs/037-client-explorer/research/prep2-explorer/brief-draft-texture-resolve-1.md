Slots: none.

# Brief: plan-TEXTURE-RESOLVE-1 with TOC-1: the client's archive index; `model export --client` finds every texture (037 B59, B39's TOC-1)

Role: implementer, plan-TEXTURE-RESOLVE-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: the user, 2026-12-01, on the sample glTF sidecars' `"missing": "no …tex under the texture root"`. Today `model export --tex-root` finds a texture only as a loose file, so a model whose textures live in other archives loses them. Two examples are `effect\mod\mod_tex\*` in `effect_common.arc` and the `m_cm03_00` maps in their own archive. TOC-1, the GUI's first package (GUI-RESEARCH-1 §4), needs the same client index, so it is built once, here.

## Where you work

**After CRATES-1 and ARC-MANIFEST-1 have merged** (both edit the archive code), in the kept explorer worktree `D:/ddon-client-explorer-wt/core-1`, on a new branch: `git -C D:/ddon-client-explorer-wt/core-1 switch -c texture-resolve-1 main`. Use CRATES-1's target rule. Scratch goes under `C:/ddon-dwarf-reconstructor-rust/target/scratch/texture-resolve-1/`.

The explorer's `AGENTS.md` is binding, and its gate is `cargo xtask check` plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build). The domain takes bytes and reads no file. The file system belongs to `ddon-client-fs`, and arguments to the CLI. Comments state what the code is now, with no reference to the reconstructor, task ids or provenance. Tests drive public entries, with the file system faked through an argument as `ClientFolder::resolve` does. Never push; never write into the client folders.

## Do

1. **Measure first:** add a conformance test that collects every material texture path the 14,048 PC models name. The texture paths come from each model's `.mrl` through the same `Source` callback `model export` uses. Count:
   - how many each route finds: a loose `.tex` under rom, and an archive entry (path and rTexture's type id);
   - how many neither route finds;
   - how many paths several archives hold, and of those, how many differ in content (inflate and compare).

   This gives the done line's baseline before the index exists.
2. **TOC-1, the domain** (`ddon_client::container`):
   - an archive's table read from a prefix of its bytes: the header, then `resource_num` records, deciphered for ARCC. When the prefix is short, the call says how many bytes it needs;
   - one entry read from its stored range: deciphered and inflated, its `orgsize` checked;
   - ARCS gives its ids.
   - These are pure functions over byte slices, with an rstest table covering a prefix that is short by one, an exact prefix, and each kind.
3. **The client index** (`ddon-client-fs`): every archive under the folder gives its table from a prefix read, built into a sorted map from (path, type id) to (archive, record). Paths are compared with ASCII case ignored, as `pack` already compares them. A key that several archives hold resolves in a fixed order: the model's own archive first, then the archives in sorted path order. The index can name every holder of a key. Name the build time on the client.
4. **`model export --client <rom>`** (also the folder `DDON_CLIENT_DIR` names, through the CLI's `Context`). A texture is looked for in this order:
   1. a loose file under `--tex-root`, kept for edited files;
   2. the model's own archive;
   3. the index.

   The sidecar's `missing` names the routes it tried.
5. **Tests:** a fake folder of two synthetic archives, covering:
   - a texture in another archive;
   - one in two archives, taken in the fixed order;
   - one nowhere, named in the result;
   - a loose file under `--tex-root` that wins over every archive.

## Files

`crates/ddon-client/src/container/archive.rs` (or a new `container/table.rs`), a new `crates/ddon-client-fs/src/index.rs`, `crates/ddon-client-fs/src/lib.rs`, `crates/ddon-cli/src/model.rs`, `crates/ddon-cli/src/model/textures.rs`, `crates/ddon-cli/src/lib.rs` (the `Context` only), `crates/ddon-cli/tests/models.rs`, `crates/ddon-cli/tests/conformance/model_gltf.rs` or a new `conformance/texture_paths.rs`, `crates/ddon-client-fs/tests/`, and the README's `model export` row.

## Done

- Step 1's counts, before and after.
- 0 texture paths of the 14,048 PC models missing with `--client` alone, or each one left named by class (for example, a path no archive holds).
- The sample's three models report no missing texture with `--client <rom>` alone. The coordinator names their paths. If they are not named, take one model per example above and one other, and name them.
- `cargo xtask check` green, and the handoff.

Hand back the tip; the coordinator reviews and merges.
