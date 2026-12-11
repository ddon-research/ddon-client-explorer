Slots: none.

# Brief: plan-GUI-SOUND-1: the sound tab, waves and Ogg streams played from memory (037 B2158)

Role: implementer, plan-GUI-SOUND-1. Backlog B2158 (037). Size M. Time box: 2 hours 30. At 2 hours 15, commit and end with a handoff.

IDA: none.

**Draft (GUI-PREP-1, 2026-12-04).** Before sending it, the coordinator checks every item name below against the merged cut and GUI-0's handoff.

## Why

- **The user, 2026-12-04:** the resource mode plays sound too. The user answered GUI-PATHWAY-1's question 3 that way (B39).
- **What the explorer reads today:**
  - rSoundSourceMSADPCM (`.xsew`): RIFF WAVE files in Microsoft ADPCM, 90,483 files (measured: explorer `crates/ddon-client/src/wave.rs` module doc). The `sound` command decodes them through symphonia.
  - rSoundSourceOggVorbis (`.sngw`): loose under `nativePC/sound`, read and written back for 19,274 files (measured: 037 tasks.md, plan-SNGW-1 status), and decoded to PCM through symphonia.

**The count:** none of 037's counts move.

## Waits on

- **GUI-0**, merged.
- **LIB-SPLIT-1**, through GUI-0: ddon-export's `sound` feature, with the decoders made public as a packet-wise decoder that yields PCM blocks. Today `decode` and `decode_stream` in `crates/ddon-cli/src/sound/decode.rs` are `pub(crate)` and return the whole `Pcm` (GUI-PREP-1 gaps.tsv, row 10). If LIB-SPLIT-1 moved them without the block form, add it here, in ddon-export.
- **CLIENT-PORTS-1:** the `.sngw` files are not archive entries, so the index must list the loose files under `nativePC/sound` beside the archives (GUI-PREP-1 gaps.tsv, row 1). Without that, this tab has no streams to play.

## Crates

- **rodio 0.23.0** (MIT OR Apache-2.0, measured: gui-pathway-1 `scripts/crates_versions.out.tsv`), which brings cpal, WASAPI on Windows.
  - It goes in `ddon-gui` only: a new `externals.tsv` row `rodio ddon-gui` and a `deny.toml` ban with `wrappers = ["ddon-gui"]`.
  - Name every new licence it brings in `deny.toml`, with its reason.
- **The audio device is opened only in the platform layer**, the composition root. The app state gets a sink it can send PCM to, so the tests use a fake sink.
- Turn on ddon-export's `sound` feature in `ddon-gui`'s manifest.

## Do

1. **Play from memory:**
   - Selecting a `.xsew` or `.sngw` reads its bytes through `ByteSource`. A long `.sngw` is read as a stream.
   - The worker decodes PCM block by block into a bounded queue that the audio sink drains. Playback starts before the whole file is decoded.
   - Nothing is written to disk.
2. **The tab:**
   - Play, pause, stop and seek.
   - The position and length.
   - The file's facts: channels, sample rate, frames, loop points (`smpl`, which `sound --to` does not carry), and the Ogg stream's serial and page count.
   - A waveform overview, built on the worker from a decimated pass over the blocks.
   - The page-CRC check result, from `OggVorbis::checked_pages`.
3. **Seeking:** a `.xsew` seeks by ADPCM block. A `.sngw` seeks by Ogg page granule position, then decodes forward. State the seek's precision in the tab.
4. **Save:** "Save as WAV" and "Save as FLAC" go through ddon-export's folder sink to an rfd path, and write the bytes `sound --to wav|flac` writes.
5. **No output device:** the tab shows `unavailable` with the reason and keeps the facts and the waveform.

## Tests

- **Block decoding,** in rstest rows over synthetic files (the RIFF writer from the schema; a synthetic Ogg Vorbis stream if TEST-KIT-1 or the explorer has one, else a named real file in a conformance row):
  - one block, many blocks, and an odd tail;
  - mono and stereo;
  - the concatenated blocks equal the whole-file `Pcm`;
  - a truncated file is refused by name.
- **Playback state,** against a fake sink:
  - play, pause, seek to 0, to the end, and one past the end, which is refused;
  - stop clears the queue;
  - the queue never exceeds its bound.
- **Lazy reads,** with the counting source: selecting a sound reads only its own bytes, and a stream is read in chunks as playback advances.
- **kittest:** select a sound, press Play by its label, and see the position move under the fake sink's clock. No real audio device and no wall clock.
- **The real client:** one row over `DDON_CLIENT_DIR`, reporting `unavailable` without it, that decodes one named `.xsew` and one named `.sngw` from the client by blocks and compares them with the whole-file decode.

## Where you work

- An idle explorer lane the coordinator names, on a branch `gui-sound-1` from main after GUI-0's merge. Build on D, in the lane's own `target/`.
- The handoff and what it cites go under `specs/037-client-explorer/research/gui-sound-1/` on your agent worktree's branch.
- The explorer's AGENTS.md binds you.

## Gates

| Gate | Seconds |
|---|---|
| `cargo test --locked -p ddon-gui` and `-p ddon-export --features sound` (built) | under 10 |
| `cargo xtask conformance <the sound family>` | measure it |
| `cargo xtask check` | GUI-0's measured time |

Commits are signed. Push nothing. Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`.

## Done

- The sound tab plays `.xsew` and `.sngw` from memory, streamed, with the rows above.
- The tip holds main.
- The handoff is at `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-sound-1/handoff.md`. It gives each gate's seconds, and the time from selecting the named `.sngw` to its first audio block.
