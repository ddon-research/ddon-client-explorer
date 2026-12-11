Slots: none.

# Brief: plan-SNGW-1: rSoundSourceOggVorbis (`.sngw`) byte for byte, its Ogg Vorbis decoded (037 B15)

Role: implementer, plan-SNGW-1. Time box: 2.5 hours. At 2.25 hours, commit and end with a handoff.

IDA: none.

Usage: 037 runs beside 036 by the user's order; the user's standing order fills all eight places until 2026-12-04 06:00Z.

## Where you work

A new explorer worktree: `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/sngw-1 -b sngw-1 main` (main is at 20e7ab2). Work only there, with absolute paths; never push. The explorer's `AGENTS.md` (Architecture, Writing, Tests, Coverage, Never) is binding; its gate is `cargo xtask check`, plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` (release build). The `.sngw` files are loose under `D:/DDON_02030004/nativePC/sound` (19,274), not in archives: read them in place, never write there.

The user's rules, as they stand in that AGENTS.md: comments state what the code is now, with no reference to the reconstructor, "witnesses", task ids or provenance; dev tooling lives in xtask, never a product crate; shared behaviour through traits, generics and macros rather than per-class copies; tests in `tests/` against the public API; every season 2 client file reads and writes back, a version being data and never a reason to refuse.

MOTION-1 (`D:/ddon-client-explorer-wt/sound-1`) and XFS-1 (`D:/ddon-client-explorer-wt/core-1`) run beside you. Shared files (`catalog.rs`, `core/*`, `ddon-client-derive`, `ddon-cli/src/{docs_check,fields,document,sound*}.rs`, `tests/conformance.rs`, `tests/catalog.rs`): keep your changes there small and additive; whichever branch merges second merges main first.

## Why

GUI-RESEARCH-1 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-research-1/report.md`, §3 and its scripts `sngw_xor_probe.py`, `sngw_ogg_crc.py`) found the transform: the file's first 4 bytes are a key (`shYF` in all 200 sampled files), and every following byte is `swap_nibbles(b ^ key[i & 3])`; the decoded stream is Ogg with its first word (`OggS`) replaced by the key. On 200 files, 1,764 Ogg page CRC-32s (RFC 3533 §6) check and none fails. Coordinator ruling (2026-12-01, B15): the page CRCs over every page of every file plus a byte-for-byte round trip of all 19,274 files are the evidence; no cited load is needed (the PS4 ELF has no such class).

## The work

1. **Measure first:** over all 19,274 files, the key (one key or several), the decoded stream's every Ogg page CRC, and where `i` counts from (after the key, or from the file start). A file that fails is a finding to report, never a skipped file.
2. **The class** `rSoundSourceOggVorbis` in `ddon-schema` as a `Resource` (`#[resource]`, `#[derive(FieldTable)]` where it has fields): the key word and the body, with the transform as a pure function both ways (decode and encode), and the decoded Ogg exposed as bytes. Versions: if the file has no version word, say so in the module text and treat the key as data. Its registry line, extension `sngw`.
3. **Decoding to PCM** in the CLI's sound path beside the MSADPCM decoder (`ddon-cli/src/sound/decode.rs`): symphonia's ogg format and vorbis codec (`symphonia-format-ogg`, `symphonia-codec-vorbis` 0.6, MPL-2.0, already allowed in `deny.toml`), so `export` writes WAV/FLAC as for `.xsew`.
4. **Conformance:** every `.sngw` reads and writes back byte for byte, and its pages check; a conformance line for the class with its counts. Decode a sample (every 100th file) to PCM end to end and report sample rate, channels and length.
5. **Tests in `tests/`:** the transform both ways on a short synthetic stream (a table: empty body, one byte, a body not a multiple of 4, each nibble value), a page CRC refusal when a byte is flipped, and a fixture-free read of a generated file.

## Files

New `crates/ddon-schema/src/sound_source_ogg.rs` (or the sound family's module layout), its registry line in `catalog.rs`, `crates/ddon-cli/src/sound/decode.rs` (the vorbis arm), `crates/ddon-cli/tests/conformance.rs` (the loose `sound` folder's `.sngw`), new `crates/ddon-schema/tests/sound_source_ogg.rs`, `Cargo.toml`s for the two symphonia crates.

## Gates

`cargo xtask check`; conformance before and after (release), no count lower.

## Done

The all-files measurement (keys, pages checked, failures), conformance before and after, the decode sample, `cargo xtask check` passing, signed commits on `sngw-1`, and a final message with the branch tip, what changed and what is left.
