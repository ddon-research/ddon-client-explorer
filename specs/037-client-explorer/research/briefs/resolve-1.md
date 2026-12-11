Slots: none.

# Brief: plan-RESOLVE-1: one dependency resolver for every model export, with a completeness report, `--strict` and `--strict-applied` (037 B107)

Role: implementer, plan-RESOLVE-1. Backlog B107 (037). Size M. Time box: 3 hours. At 2.75 hours, commit, write the handoff and end. Push nothing.

IDA: none.

Usage: the user, 2026-12-02, on the NPC n0005 sample: "I hope in the future when we have the model export feature complete we don't have to create any ad-hoc scripts to discover dependency trees. I would expect that to be a built in behavior and warnings about exporting unclean/incomplete model requests." The draft is `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep4-npc-export/brief-draft-resolve-1.md`; this brief replaces it where they differ, because TEXTURE-RESOLVE-1 (B59, explorer main 4844a44) has since built half of it.

What main 4844a44 already has (read it before designing anything; extend it, never a second copy):

- `ddon_client_fs::ArchiveIndex` (`crates/ddon-client-fs/src/index.rs`): built in parallel from table prefixes over the client (16,923 archives, 319,556 records, 0 unindexed, 0 key collisions, 14 to 18 s). It looks up by path (any case) and type, and by resource key; `resolve(path, type_id, own)` takes the own archive first, then sorted order; `read_entry`, `collisions`, `unindexed`.
- `ddon_client::container::table` (`ArchiveTable::read` over a prefix, `entry_content`) and `ResourceInfo::resource_key`, a `ResPathId` (`dti.rs`'s cResPath id; row `aa200000_00` gives 0x58a15856_b3022ec9).
- `crates/ddon-cli/src/model/lookup.rs` (`TextureRoutes::lookup`) and the sidecar's optional `origin` field, a typed `TextureOrigin` (`model/sidecar.rs` about line 235): `Loose`, `OwnArchive`, `Indexed` (with the other holders whose content differs), `RunTimeOnly` (decided by the rRenderTargetTexture class), `Absent` (the routes tried and the classes the archives hold the path as). Over the client, 96,298 lookups from 14,048 models: 93,903 loose, 2,395 run-time only (all `scr\sky\DDCube0_CM`), 0 absent; Leo's 15 models 226 lookups, 19 run-time only, 0 missing (log: `C:/ddon-dwarf-reconstructor-rust/target/scratch/core-1/texture-paths-2.log`).
- Left by TEXTURE-RESOLVE-1: `montage_file` (the montage still comes from `--montage`), and finding models by resource key. `model export` still needs `--effect` and `--mrl` for a client file.

## Where you work

The explorer lane `D:/ddon-client-explorer-wt/core-1` (its branch texture-resolve-1 is merged): `git -C D:/ddon-client-explorer-wt/core-1 switch -c resolve-1 main`, with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/core-1` (warm). Scratch under your own agent worktree's `target/scratch/resolve-1/` (the main checkout's is refused). The explorer's `AGENTS.md` is binding: the domain takes bytes and reads no file; the index and the file system belong to `ddon-client-fs`, arguments to the CLI; comments describe the code as it is; tests drive public entries with a fake folder; no Python. Never push; never write into `D:/DDON_02030004` or any client folder; never delete files by hand.

## The rulings it implements (B62 D3, the coordinator, 2026-12-02)

`--strict` fails on any `Missing` other than `RunTimeOnly`; `--strict-applied` also fails on any `NotApplied`. A complete but untinted NPC passes `--strict` and says what it did not apply.

## Do

1. **Measure first:** a conformance test resolves each of the 14,048 PC models' dependencies through the index alone (its rMaterial and effect, its textures, its montage at the same path) and counts each node's status by edge kind and reason. That is the done line's baseline; textures should reproduce TEXTURE-RESOLVE-1's counts.
2. **The domain** (`ddon_client::deps`, a new `deps.rs`): `Edge` (`Material`, `Effect`, `Texture { slot }`, `Montage`, and only the other kinds this package walks; name the rest, among them the weapon table's `mpModelRes`/`mpMontageRes` ids and the edit palettes, in the handoff) and `references(class, bytes, ...) -> Vec<(Edge, key)>`, pure, the key a path with its type or a `ResPathId`. Rows (rstest) per class over synthetic files.
3. **The adapter** (`ddon_client_fs`, a new `resolve.rs`, on `ArchiveIndex`): a resolver walks the references into a dependency tree, children sorted; each node's status is resolved (loose path, or archive and record), missing (run-time only with its holder, absent with the routes tried, unreadable with why) or not applied (set by the export for what it read and did not use). Reuse `TextureOrigin`'s cases rather than a parallel enum: move or generalize it so the texture lookup and the tree share one type. A cycle is unreadable `cycle`, never a hang.
4. **`model export --client [<rom>]`** needs no `--effect`, `--mrl` or `--montage` for a client file; each, when given, still wins. On stderr, one line per node not resolved, then the summary:
   ```
   missing	<edge path>	<key>	<why>
   not-applied	<edge path>	<what>
   completeness	<n> resolved, <m> missing (<r> run-time only), <k> not applied
   ```
   The existing `missing`/`run-time`/`warning` lines keep their first two fields. The sidecar gains an optional `dependencies` field (`#[serde(default)]`; `Sidecar` is `deny_unknown_fields`, so old sidecars must still import: a row). `--strict` and `--strict-applied` exit with `Failure::Findings` as the rulings say.
5. **Tests** (`crates/ddon-cli/tests/resolve.rs`, a fake folder of synthetic archives): every dependency found; one absent; one held only as a render target; one unreadable; a loose override; a cycle; the exit of `--strict` and `--strict-applied` for each class; an old sidecar without `dependencies` imports.

## Files and overlap

New `crates/ddon-client/src/deps.rs` (and `lib.rs`'s module line), new `crates/ddon-client-fs/src/resolve.rs` (and `lib.rs`), `crates/ddon-cli/src/model.rs`, `model/{lookup,textures,sidecar,export}.rs`, new `crates/ddon-cli/tests/resolve.rs`, a new `crates/ddon-cli/tests/conformance/dependencies.rs` and its `families!` line, the README's `model export` row.

**Running beside you:** EDIT-COLOR-APPLY-1 (B1931, font-read-1 lane) edits `model.rs` (its palette arguments), `model/materials.rs` (`not_applied` and one call), new `model/edit_colors.rs`, `model/colors.rs`. Keep your `model.rs` change to the arguments and the resolver's call, leave `materials.rs` to it, and when it merges into main (the coordinator tells you), merge main and take both sides. Its `not_applied` is the source of your `NotApplied` nodes: if it lands first, wire its list in; if not, name the hook in the handoff. CLASS-ALPBLD-1 (B121) edits `material/named.rs` and `conformance/material.rs`: read only here. STAGE-STREAM-1 (B99) is in the stage readers: no overlap.

## Gates

The explorer's `cargo xtask check` with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (it runs conformance in release), its log under your scratch. Commits signed (`git log --format='%G? %h'` shows `G`).

## Done

- Step 1's counts, before and after, by edge kind and reason.
- 0 of 14,048 models with an absent dependency, or each remaining one named by class.
- Leo n0005's 15 models export with `--client` alone, every `missing` line run-time only `scr\sky\DDCube0_CM`, checked in a conformance test on those named files; each document valid through the existing Rust checks (W·IBM = I, bind-pose bounds, the `gltf` crate's validation).
- `cargo xtask check` green; the tip, merged with main or `merge-tree` clean against it; the handoff (first line `Report: …`) with the edge kinds left.
