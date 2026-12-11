Slots: none.

# Brief: plan-RESOLVE-1: one dependency resolver for every export, with a completeness report and `--strict` (037 B62)

Role: implementer, plan-RESOLVE-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: the user, 2026-12-02, on the NPC n0005 sample: "I hope in the future when we have the model export feature complete we don't have to create any ad-hoc scripts to discover dependency trees. I would expect that to be a built in behavior and warnings about exporting unclean/incomplete model requests." Today `model export` needs `--mrl`, `--effect` and `--tex-root`, and reports only textures it could not find.

## Where you work

**After TEXTURE-RESOLVE-1 has merged**, with its amendments A1 and A2 (the client index keyed by resource id as well, `type_id << 32 | jamcrc(path)`, and the texture lookup's typed outcome with `RunTimeOnly`). Work in the kept explorer worktree `D:/ddon-client-explorer-wt/core-1`, on a new branch: `git -C D:/ddon-client-explorer-wt/core-1 switch -c resolve-1 main`. Use CRATES-1's target rule. Scratch goes under `C:/ddon-dwarf-reconstructor-rust/target/scratch/resolve-1/`.

The explorer's `AGENTS.md` is binding, and its gate is `cargo xtask check` plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build). The domain takes bytes and reads no file; the file system and the index belong to `ddon-client-fs`, and arguments to the CLI. Comments state what the code is now, with no reference to the reconstructor, task ids or provenance. Tests drive public entries, with the file system faked through an argument. Never push; never write into the client folders.

## Do

1. **Measure first:** a conformance test resolves the dependencies of each of the 14,048 PC models through the index alone: its material, the effect file and its textures. Count each node's status by edge kind and by reason. This is the baseline the done line names.
2. **The domain** (`ddon_client::deps`):
   - `ResourceKey` (`Path { path, type_id }` or `Id(u64)`);
   - `Edge` (`Material`, `Effect`, `Texture { slot }`, `Montage`, `EquipModel { slot }`, `Palette { kind }`, `Preset { kind }`, `WeaponOffset`, `PartsList`; add only the kinds this package walks, and name the rest in the handoff);
   - `references(class, bytes, layout) -> Vec<(Edge, ResourceKey)>`, for:
     - rModel: its rMaterial at the same path, and the effect file;
     - rMaterial: its textures;
     - rWeaponResTable rows: `mpModelRes`, `mpModelRes2`, `mpMontageRes`, `mpEffRes` and `mpSndRes` as ids, any that is 0 skipped;
     - the edit model and texture palettes' `mPath`.
   - Use an rstest table of synthetic files, one row per class and edge.
3. **The adapter** (`ddon_client_fs::resolve`):
   - `Resolver` walks the references through the index into a `DependencyTree { root: Node }`;
   - a `Node` is `{ key, edge, status, children }`;
   - `Status` is one of:
     - `Resolved(Location)`, where `Location` is `Loose(path)` or `Entry { archive, record }`;
     - `Missing(Why)`, where `Why` is `RunTimeOnly { holder }` (decided from the holder's type id, rRenderTargetTexture), `Absent { tried }` or `Unreadable(String)`;
     - `NotApplied(What)`, which an export sets for what it read and did not apply.
   - The tree is ordered (sorted children). A cycle is a `Missing(Unreadable("cycle"))`, never a hang.
4. **`model export --client <rom>`** (or `DDON_CLIENT_DIR` through `Context`) needs no `--mrl`, `--effect` or `--tex-root`; each, when given, still wins. On stderr, one line per node that is not resolved, then a summary:
   ```
   missing	<edge path>	<key>	<why>
   not-applied	<edge path>	<what>
   completeness	<n> resolved, <m> missing (<r> run-time only), <k> not applied
   ```
   The `missing` line keeps its current first two fields. The sidecar gains an optional `dependencies` field (`#[serde(default)]`; old sidecars still import). `--strict` exits with `Failure::Findings` on any `Missing` other than `RunTimeOnly`, and on any `NotApplied`. The coordinator's ruling on decision D3 may narrow this to `Missing` only.
5. **Tests** use a fake folder of synthetic archives and cover:
   - every dependency found;
   - one absent;
   - one held only as a render target;
   - one unreadable;
   - a loose override;
   - `--strict`'s exit code for each class.

## Files

New `crates/ddon-client/src/deps.rs` (and `deps/`), new `crates/ddon-client-fs/src/resolve.rs`, `crates/ddon-client-fs/src/lib.rs`, `crates/ddon-cli/src/model.rs`, `crates/ddon-cli/src/model/{textures,sidecar}.rs`, new `crates/ddon-cli/tests/resolve.rs`, a new `crates/ddon-cli/tests/conformance/dependencies.rs`, and the README's `model export` row.

## Done

- Step 1's counts, before and after.
- 0 of 14,048 models with an `Absent` dependency, or each remaining one named by class.
- The n0005 sample's 15 models export with `--client` alone. Every `missing` line is `RunTimeOnly` `scr\sky\DDCube0_CM`.
- Three of them import in Blender through `specs/037-client-explorer/research/scripts/npc-sample-1/blender_probe.py`, bounds inside their boxes.
- `cargo xtask check` green, and the handoff.

Hand back the tip; the coordinator reviews and merges.
