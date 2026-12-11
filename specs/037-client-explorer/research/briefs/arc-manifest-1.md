Slots: none.

# Brief: plan-ARC-MANIFEST-1: every archive packs back byte for byte from its folder and manifest (037 B58)

Role: implementer, plan-ARC-MANIFEST-1. Time box: 2.5 hours. At 2.25 hours, commit and end with a handoff.

IDA: none.

Usage: modding (the user, 2026-12-01, on the sample `<archive>.arc.json`): "How are we going to repackage the files & folders into arc if you don't include the magic version?" Today `extract` and `pack` (MOD-PACK-1, be98c81) reproduce 15,642 of 18,918 PC archives byte for byte. The other 3,276 fall into three groups:
- 8 are identical only once laid out afresh;
- 1,273 keep zlib streams that level 6 does not reproduce;
- 1,995 are ARCS id lists, for which `extract` writes nothing.


**Rulings (the coordinator, 2026-12-01, on PREP2-EXPLORER's questions):** (1) a version is data: read every archive version and report its status, never refuse it (the explorer's AGENTS.md and design decision 10 rule over B58's first wording); (2) the done line rules: pack from the folder and the manifest alone, choosing after step 1 a zlib level as data, else the stream in the manifest, else a stream file beside it; a change to the ddon-research zlib-bitexact-rs fork is allowed if a level needs it.

## Where you work

In a new explorer worktree (core-1 is MODEL-IBM-1's; the coordinator, 2026-12-02): `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/arc-1 -b arc-manifest-1 main`, with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/arc-1` (D has under 30 GB free). Scratch goes under `C:/ddon-dwarf-reconstructor-rust/target/scratch/arc-manifest-1/`.

The explorer's `AGENTS.md` is binding, and its gate is `cargo xtask check` plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build). Comments state what the code is now, with no reference to the reconstructor, task ids or provenance; the game's function names (`rArchive::load`) are domain words. Dev tooling lives in xtask. Tests drive public entries, and a version is data. Never push; never write into the client folders. The archive code is `ddon_client::container` after CRATES-1, and the manifest lives in `ddon-cli/src/pack.rs`.

## Do

1. **Measure first** (a conformance print, no new code path). For each of the 1,273 archives that keep streams, find:
   - how many entries they hold and their total stored bytes;
   - the zlib header's FLEVEL (the second byte's top two bits) of each such stream, as a histogram;
   - whether a zlib level other than 6 reproduces them, if `zlib-bitexact-rs` can be driven at that level without changing the fork. A fork change is a separate decision: say so and stop there.

   Write the counts in the handoff. They choose step 3's route.
2. **The version and the layout as data.**
   - The manifest gains `version` (the header's word; `pack` writes it, so the constant `DATA_VERSION` is a default only), and, for an archive whose layout `relayout` does not give back, each entry's `offset`. That covers the 8.
   - New fields are optional with the defaults pack uses today, so a manifest written before still packs.
   - Reading a header whose version is not 7: follow the coordinator's ruling in the brief's Decisions. Until then, do not change the read.
3. **The kept streams.** `extract` records, for each entry whose stored stream level 6 does not reproduce, enough for `pack` to write that stream again while the file is unchanged. The record is keyed by the content's SHA-256, so an edited file is compressed afresh. The route, in order of preference:
   - (a) the compressor's parameters as data, if step 1 shows a level that reproduces them;
   - (b) the stored stream inside the manifest (base64), if step 1's bytes are small next to the archives;
   - (c) a stream file beside the manifest, which `pack` reads and its unclaimed-file check knows.

   Whichever route you take, it is the folder and manifest alone that rebuild the archive, never the original archive.
4. **ARCS:** `extract` writes an ARCS file's manifest (`kind: "ARCS"`, `version`, the ids as 16-digit hex strings so JSON tools keep them exact), and `pack` writes it back.
5. **Tests** (`tests/packing.rs`, one rstest table):
   - a repack is identical for each class: a plain archive, a ciphered one, one with holes, one with a kept stream, and ARCS;
   - an edited file under a kept stream is recompressed;
   - an old manifest without the new fields packs as before;
   - a manifest whose version or offsets disagree is refused by name.
6. **Conformance:** `tests/conformance/archive.rs` counts every archive as `Identical`, with no `LaidOutAfresh`, `KeptStreams` or `Ids` left.

## Files

`crates/ddon-cli/src/{pack,extract}.rs`, `crates/ddon-client/src/container/{archive,format,verify,zlib}.rs` (only where the version and offsets become data), `crates/ddon-cli/tests/packing.rs`, `crates/ddon-cli/tests/conformance/archive.rs`, and the README's `pack`/`extract` rows.

## Decisions (the coordinator's, before step 2's read change)

- B58's text says "reading still refuses what the build refuses". The explorer's AGENTS.md (Coverage) and design decision 10 say a version is reported, never a reason to refuse. Every PC archive is version 7, so the done line does not depend on this; season 1 (038) will.
- B58's text names "the content's hash and its source archive", which needs the original archive at pack time. The done line says "from its folder and manifest alone". This brief follows the done line.

## Done

18,918 of 18,918 PC archives extracted and packed back byte for byte from their folder and manifest alone, with:
- step 1's counts;
- `cargo xtask check` green;
- the conformance line;
- the handoff.

Hand back the tip; the coordinator reviews and merges.
