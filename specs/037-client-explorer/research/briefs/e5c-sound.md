Slots: none.

# Brief: plan-E5C-SOUND: `sound` to WAV and FLAC (037 B9)

Role: implementer, plan-E5C-SOUND. Time box: 3 hours. At 2.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

## Where you work

- **Only** in the explorer worktree `D:/ddon-client-explorer-wt/e5c-sound` (branch `e5c-sound`, from the explorer's `main` at 7cf5bce, which holds E5B). Never modify `C:/ddon-dwarf-reconstructor-rust` or the explorer's main checkout. Never push: the coordinator merges.
- The repository's `AGENTS.md` is the rule set; its gate is `cargo xtask check` (the reconstructor's `target/tools/bin` first on PATH if a tool is missing).
- No receipts, trains or corpus. Unit tests plus conformance tests on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`. E3B-CLASSES adds classes to `ddon-schema` at the same time: keep to the sound classes and the CLI.

## The work

1. **Find the formats:** which resource classes hold audio in the client (by DTI and extension, from the explorer's catalog, ddon-extractor at `D:/ddon-extractor` (MIT), and the reconstruction's `load` bodies in `D:/ddon-data-s2/recompilation/src/DD_ONLINE/prog`), their file counts, and their sample encodings (PCM, ADPCM variants, Ogg Vorbis or others). Cite a source for every header field; a field without one is a refusal, not a guess.
2. **Each audio class byte for byte** in `ddon-schema` on E2's conventions (Layout, serde with `crate::float` on f32 fields, field tables), with conformance on every loose file.
3. **`sound <in…> --to wav|flac --out <dir>`** in its own CLI module, sharing `inputs.rs`'s name-collision refusal:
   - WAV through `hound` (Apache-2.0) or another maintained crate; FLAC through a maintained pure-Rust encoder (name it, its version and licence).
   - Decoding of the stored encodings through maintained crates where one exists (for example `symphonia` for Vorbis); a codec with no crate is hand-written only with its specification cited, and has rows against known vectors.
   - An encoding you cannot decode is refused per file with its reason, and counted.
   - Rows: one synthetic file per encoding. Conformance: a sample of real files converts without error, with each encoding's count.

## Done

- The audio classes with their round-trip counts; the encodings with their conversion counts and refusals.
- `cargo xtask check` passes, with signed commits.
- Your final message: the counts, the crates added (version and licence), and what is left.
