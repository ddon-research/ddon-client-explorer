
# PREP2-EXPLORER: 037's next packages, CRATES-1 first (036 B1850)

## Summary
1. I wrote six implementer brief drafts in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep2-explorer/`: `brief-draft-crates-1.md`, `brief-draft-arc-manifest-1.md` (B58), `brief-draft-texture-import-1.md` (B45), `brief-draft-texture-resolve-1.md` (B59 with TOC-1), `brief-draft-model-import-followups-1.md` (B61 with B54) and `brief-draft-hlsl-1.md` (B57, B60, B56).
2. **CRATES-1** is one size-L package of four commits, each of which builds:
   - 0: the baseline;
   - 1: ddon-schema renamed to ddon-client;
   - 2: ddon-container folded in as `ddon_client::container`;
   - 3: ddon-explorer split into `ddon_client::dti` and a new `ddon-client-fs`.

   If the time box ends after step 2, step 3 becomes CRATES-1b. The edits are mechanical: 387 lines in 105 files name a crate it renames, and 111 files move with their crate (measured: `scripts/prep2-explorer/crates_touch.tsv`).
3. **The only open explorer branch is `e3g-classes`** (3dc55a2, based at 621bce9, not merged). It is a read-only reference and is never merged, so CRATES-1 has nothing to conflict with. `git show e3g-classes:<old path>` keeps working. The draft `explorer-next-2/brief-draft-e3g-redo.md` and the older drafts there name `crates/ddon-schema/...`, and need the new paths after CRATES-1.
4. **Order for the two free worktrees:**
   - `core-1`: CRATES-1, then ARC-MANIFEST-1, then TEXTURE-RESOLVE-1/TOC-1. This is the archive and crate lane; B58 and B59 both edit the archive code, so they run one after the other.
   - `model-vertex-1`: TEXTURE-IMPORT-1 beside CRATES-1, then MODEL-IMPORT-FOLLOWUPS-1, then HLSL-1. The HLSL package takes whichever worktree frees first.
   - B21's redo (rank 6) follows CRATES-1 and never runs beside it. It touches tbl2 and xtask only, so it could run beside B58 or B59 in a third worktree if D's disk allows.

## Method
- Read-only work at explorer main 5112e79:
  - `git log`, `git branch --no-merged main` (gives only `e3g-classes`) and `git worktree list`;
  - the crates' manifests, `lib.rs` files and the code each package touches.
- Documents read:
  - in 037: report-d, tasks.md's Backlog and the plan Status lines, design report §4 and §5, gui-research-1 §4, and the briefs `model-gltf-import-1.md` and `mod-pack-1.md`;
  - the MOD-PACK-1 receipt: its numbers are in the plan Status line, and no separate receipt file exists in 037.
- One script: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/prep2-explorer/crates_touch.py`, run as `python -X utf8 -I crates_touch.py D:/ddon-client-explorer`, with its output in `crates_touch.tsv`.
- Nothing was built, no conformance ran, and no git state was changed.

## 1. CRATES-1 (B29)
- **What it changes** (measured: crates_touch.tsv):
  - `ddon_schema` appears 311 times in 78 files; the derive also generates 22 `::ddon_schema::` paths;
  - `ddon_container` appears in 17 files and `ddon_explorer` in 22;
  - by area: ddon-cli 207 lines, ddon-schema 115, the derive 22, xtask 17, ddon-explorer 10, `.ast-grep` 7, Cargo.toml 6.
- **Steps.** Each ends with `cargo xtask check` green and the sorted `^conformance:` lines identical to the baseline at main. The two conformance binaries are ddon-cli's `tests/conformance/` and ddon-explorer's `tests/conformance.rs`.
  - Step 1: `git mv` and a `sd -F` rename. Besides the code, it updates `extern crate self as ddon_client` (lib.rs:40), xtask's `TABLE` path (`tbl2.rs:22`), the ast-grep rule `document-types-through-model.yml`'s glob and the paths in `.ast-grep/allow/*.txt`.
  - Step 2: the container's six modules move under `src/container/`, `crate::` becomes `super::`, and its dependencies move to ddon-client.
  - Step 3: `dti.rs` and `dti_table.rs` move to `ddon_client::dti`, with `xtask dti`'s path (`dti.rs:16`, `tests/dti.rs:90`). The rest becomes `ddon-client-fs` (`ClientFolder`, `archive_paths`, the entry paths, `verify_archives`). The new crate keeps the 80% per-crate coverage floor (`xtask/src/coverage.rs`).
- **Traps:**
  - If the ast-grep rule's glob is not moved, the rule stops matching without failing.
  - The rename has to update `Cargo.lock` once without `--locked`.
  - Each commit message records its mechanical commands, so a rebase can run them again instead of resolving conflicts.
- **Measurement it depends on: missing.** No recorded set of conformance lines exists at 5112e79, so step 0 of the brief records it.

## 2. The other packages

| Package | First measurable step | Done line | Beside CRATES-1? |
|---|---|---|---|
| ARC-MANIFEST-1 (B58) | For the 1,273 archives with kept streams (measured: plan-MOD-PACK-1 Status): the entries, their stored bytes, a histogram of the zlib header's FLEVEL, and whether a zlib level other than 6 reproduces them. Missing; it chooses how the kept streams are stored. | 18,918 of 18,918 archives byte-identical from folder and manifest. Today 15,642 identical, 8 laid out afresh, 1,273 kept streams, and 1,995 ARCS with no manifest at all (measured: same). | Wait. It edits `archive.rs`, `format.rs`, `pack.rs` and `extract.rs`, which CRATES-1 moves and changes. |
| TEXTURE-RESOLVE-1 + TOC-1 (B59) | A conformance census of every material texture path across 14,048 models: found loose, found in an archive, found nowhere, held by several archives. Missing; today's model glTF conformance reads no texture (`model_gltf.rs:3`). | The sample's three models have no missing texture with `--client` alone, plus a whole-corpus count. | Wait. The index belongs in `ddon-client-fs`, which CRATES-1 creates, and it runs after B58 because both edit the archive code. |
| TEXTURE-IMPORT-1 (B45) | The DDS route `tex → dds → tex` over the 81,927 `.tex`. Missing. | DDS byte-identical; PNG within a measured tolerance per format. | Yes. Its overlap is 1 moving file and `use` lines in 6 files, plus one new dependency (measured: crates_touch.tsv). |
| MODEL-IMPORT-FOLLOWUPS-1 (B61 + B54) | The count of vertices each candidate normal/tangent encoder rule reproduces, against 13,263,336 of 106,239,974 kept today (measured: plan-MODEL-GLTF-IMPORT-1 / B61). Missing. | The round trip stays 14,048 of 14,048; the kept count falls; boundary, sphere and RCN recomputation counts are reported. | After CRATES-1 (second in its lane). |
| HLSL-1 (B57, B60, B56) | B57 first: the timeout count at several caps on concurrent fxc runs, against 423 in conformance and 20 solo (measured: plan-SHADER-HLSL-1 Status). Then the full histogram of verdict classes. Partly measured. | 0 timeouts; 0 `.hlsl.err` with X3078; classes before and after, against 5 byte-identical and 128 instruction-identical. | After CRATES-1, and last by rank. |

Where the code is:
- B58: the manifest holds `kind` and `entries` (`pack.rs:18-51`). The header's version is written as the constant `DATA_VERSION` (`archive.rs:343`), and the read asserts that it is 7 (`format.rs:52`). `extract` returns early on ARCS (`extract.rs`).
- B59: textures are resolved only through `--tex-root` (`model.rs:85,344`), and the `Source`'s texture callback is where the index plugs in.
- B45: image_dds 0.7.2's `encode` feature pulls in intel_tex_2, which covers BC1-BC7. I checked this in its Cargo.toml in the registry. Whether it links on the `x86_64-pc-windows-gnu` CI job is unverified.
- HLSL: the loop counter is `format!("i{depth}")` in `statement.rs`'s `38` arm; the unbounded `par_iter` is in `cli/shader/hlsl.rs`; `COMPILE_LIMIT` is at `disasm.rs:9`.

## 3. Coupling between the packages
- **B58 and B59:** both edit the archive code (`archive.rs`, the table and entry reads), so they run one after the other in `core-1`.
- **B59 and B39 (TOC-1, GUI-0):** B59 builds TOC-1's client index, once, for both.
- **B61 and B54:** B61 holds the encoder rule; B54 keeps only the joint's top bit 0x8000.
- **B45 and B59:** B59 only reads through the texture conversion, and B45 edits it. They are disjoint.
- **B45 and CRATES-1:** they meet in `use` lines and in the Cargo.toml/Cargo.lock dependency. Whichever merges second renames its new lines.
- **MEDIA-1 (B39)** later moves the CLI's texture, model and shader modules into a library, so it comes after B45, B61 and HLSL-1.

## 4. Decisions for the coordinator or the user
1. **B58's read of a non-7 archive version.** B58's text says "reading still refuses what the build refuses". The explorer's AGENTS.md Coverage section and design decision 10 say a version is data and never a reason to refuse. Every PC archive is version 7, so the done line does not depend on it; season 1 (038) will. My recommendation is to read every version and report its status.
2. **B58's kept streams.** The item text names "the content's hash and its source archive", which needs the original archive at pack time. The done line says "from its folder and manifest alone". The draft follows the done line, choosing after step 1 in this order: a zlib level as data, else the stream in the manifest, else a stream file beside the manifest. A level other than 6 may need a change to the zlib-bitexact-rs fork, which is a separate decision.
3. **B45's inverse transforms.** The BCX transforms are inferred, not cited (B10, deferred). The PNG import's inverse rests on that same inference; the byte-exact route is DDS.
4. **CRATES-1 and TEXTURE-IMPORT-1 in parallel.** This rests on a cheap rebase of `use` lines. If the coordinator wants no rebase at all, B45 waits for CRATES-1 and `model-vertex-1` stays idle for about 3 h.

## Least sure
- **The cost of a full conformance run.** The archive repack extracts all 18,918 archives into temp folders. CRATES-1 runs it at least three times, so its 3-hour box may be tight; that is why step 3 can be dropped to CRATES-1b.
- **B59's sample.** I could not find the user's sample's three models, so the draft asks the coordinator to name them.
- **Where the DTI table goes.** I placed it as `ddon_client::dti`; the design report put it in `catalog.rs`. Both are moves without behaviour change.
- **B61's rule.** If no encoder rule reaches 100%, the sidecar keeps the rest, which is the status quo. Whether the game's truncation comes from a citable function is unknown (B54).
- **Disk.** D was at 98% (26 GB free, worktrees.md). The renamed crates rebuild into `core-1`'s 13 GB target on D, so the drafts move it to C when D falls under 20 GB free.

## Files
- `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep2-explorer/brief-draft-crates-1.md`
- `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep2-explorer/brief-draft-arc-manifest-1.md`
- `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep2-explorer/brief-draft-texture-import-1.md`
- `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep2-explorer/brief-draft-texture-resolve-1.md`
- `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep2-explorer/brief-draft-model-import-followups-1.md`
- `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep2-explorer/brief-draft-hlsl-1.md`
- `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/prep2-explorer/crates_touch.py`
- `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/prep2-explorer/crates_touch.tsv`
