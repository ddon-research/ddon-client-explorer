Slots: none.

# Brief: plan-RESOLVE-1: one dependency resolver for every export, with a completeness report, `--strict` and `--strict-applied` (037 B62 P2)

Role: implementer, plan-RESOLVE-1. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

Usage: the user, 2026-12-02, on the NPC n0005 sample: "I hope in the future when we have the model export feature complete we don't have to create any ad-hoc scripts to discover dependency trees. I would expect that to be a built in behavior and warnings about exporting unclean/incomplete model requests." Today `model export` needs `--mrl`, `--effect` and `--tex-root`, and reports only the textures it could not find.

## Where you work

**After TEXTURE-RESOLVE-1 (with A1 and A2: the index by resource id, the typed lookup outcome) has merged.** By reuse in `D:/ddon-client-explorer-wt/core-1`, on `git switch -c resolve-1 main` from its root; target rule as TEXTURE-RESOLVE-1's. Scratch under `C:/ddon-dwarf-reconstructor-rust/target/scratch/resolve-1/`.

The explorer's `AGENTS.md` is binding: the domain takes bytes and reads no file; the index and the file system belong to `ddon-client-fs`, arguments to the CLI; comments as the code is now; tests drive public entries with a fake folder; no Python. Gate: `cargo xtask check`, then conformance: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo test --release --locked --workspace -- --nocapture 2>&1 | rg '^conformance:'`. Never push; never write into the client folders.

## The rulings it implements (B62 D3, the coordinator, 2026-12-02)

`--strict` fails on any `Missing` other than `RunTimeOnly`; `--strict-applied` also fails on any `NotApplied`. So a complete but untinted NPC passes `--strict` and says what it did not apply.

## Do

1. **Measure first:** a conformance test resolves each of the 14,048 PC models' dependencies through the index alone (its material, the effect file, the textures, the montage of its path) and counts each node's status by edge kind and reason. That is the done line's baseline.
2. **The domain** (`ddon_client::deps`, a new `deps.rs`):
   - `ResourceKey`: `Path { path, type_id }` or `Id(u64)` (the resource id `type_id << 32 | jamcrc(path)`: wepResTable row Mtag 1's `ModelResId` 0x58a15856_b3022ec9 is rModel's id with jamcrc(`obj\aa\aa200000\model\aa200000_00`) (measured: `research/npc-export-prep-1/report.md` §0 fact 2));
   - `Edge`: `Material`, `Effect`, `Texture { slot }`, `Montage`, `EquipModel { slot }`, `Palette { kind }`, `WeaponOffset`, `PartsList`; add only the kinds this package walks and name the rest in the handoff;
   - `references(class, bytes, layout) -> Vec<(Edge, ResourceKey)>`, pure, for rModel (its rMaterial and rDDOModelMontage at the same path, the effect file), rMaterial (its textures), rWeaponResTable rows (`mpModelRes`, `mpModelRes2`, `mpMontageRes`, `mpEffRes`, `mpSndRes` as ids, 0 skipped; `crates/ddon-client/src/tbl2/classes.rs` 7290) and the edit palettes' `mPath` (`edt_mod_pal`, `edt_tex_pal`: classes.rs 1349, 1464), each an rstest row over a synthetic file.
3. **The adapter** (`ddon_client_fs::resolve`, a new `resolve.rs`): `Resolver` walks the references through the index into `DependencyTree { root: Node }`, `Node { key, edge, status, children }`, children sorted; `Status` is `Resolved(Location)` (`Loose(path)` or `Entry { archive, record }`), `Missing(Why)` (`RunTimeOnly { holder }`, `Absent { tried }`, `Unreadable(String)`) or `NotApplied(What)`, which an export sets for what it read and did not use. A cycle is `Missing(Unreadable("cycle"))`, never a hang.
4. **`model export --client <rom>`** needs no `--mrl`, `--effect` or `--tex-root` for a client file; each, when given, still wins. On stderr, one line per node not resolved, then the summary:
   ```
   missing	<edge path>	<key>	<why>
   not-applied	<edge path>	<what>
   completeness	<n> resolved, <m> missing (<r> run-time only), <k> not applied
   ```
   The `missing` line keeps its current first two fields. The sidecar gains an optional `dependencies` field (`#[serde(default)]`: `Sidecar` is `deny_unknown_fields`, old sidecars still import). `--strict` and `--strict-applied` exit with `Failure::Findings` as the rulings say. If MATERIAL-TRANSLATE-1 has merged, its montage lookup becomes the `Montage` edge.
5. **Tests** (`crates/ddon-cli/tests/resolve.rs`, a fake folder of synthetic archives): every dependency found; one absent; one held only as a render target; one unreadable; a loose override; a cycle; the exit code of `--strict` and `--strict-applied` for each class.

## Files

New `crates/ddon-client/src/deps.rs`, `crates/ddon-client/src/lib.rs` (module line), new `crates/ddon-client-fs/src/resolve.rs`, `crates/ddon-client-fs/src/lib.rs`, `crates/ddon-cli/src/model.rs`, `crates/ddon-cli/src/model/{textures,sidecar}.rs`, new `crates/ddon-cli/tests/resolve.rs`, a new `crates/ddon-cli/tests/conformance/dependencies.rs` and its `families!` line, the README's `model export` row.

## Done

- Step 1's counts, before and after.
- 0 of 14,048 models with an `Absent` dependency, or each remaining one named by class.
- n0005's 15 models export with `--client` alone, every `missing` line `RunTimeOnly` `scr\sky\DDCube0_CM`, checked in a conformance test on those named files; each document valid through MODEL-IBM-1's Rust check (W·IBM = I, bind-pose bounds, the `gltf` crate's validation). A Blender preview only if the coordinator asks.
- `cargo xtask check` green, and the handoff.

Hand back the tip; the coordinator reviews and merges.
