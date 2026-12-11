Slots: none.

# Brief: plan-GUI-SOUND-1: the resource mode's sound tab: the client's banks and streams played in the window (037 B2158)

Role: implementer, plan-GUI-SOUND-1. Backlog B2158 (037). Size M. Time box: 2 hours 30. At 2 hours 15, commit and end with a handoff (`cut short: …`).

IDA: none.

## Why

**The user, 2026-12-04:** the resource mode plays sound too. GUI-0, GUI-0b, GUI-2D-1 and GUI-3D-1 have merged (explorer main 6175de8): the window shows text, fields, hex, dependencies, 2D images and 3D models. This package adds a sound tab that plays:
- **MSADPCM banks:** rSoundBank and its waves;
- **.sngw Ogg streams:** GUI-RESEARCH-1's lead is "XOR shYF then nibble swap, 1,764 of 1,764 page CRCs".

Decode through the library's existing decoders: `crates/ddon-export/src/sound.rs` and ddon-client's sound readers, the route `ddon-cli`'s `sound` command takes. Never call `ddon-cli` itself.

**The count:** none. It is shown when one bank's wave and one stream play from the client.

## Do

1. **A sound tab** for the classes the library decodes to PCM:
   - list a bank's waves, with their rate, channels and length;
   - play, pause, stop and seek one wave or stream;
   - show a waveform overview.
2. **Audio output** through a maintained crate (`cpal` or `rodio`, the newest stable). Name its version and licence, and add it to `deny.toml` and `externals.tsv` with its reason. Only the composition root (`main.rs` or `platform.rs`) opens the device; the state below it takes a port, so tests run with a fake sink.
3. **A sound the library refuses** shows the refusal's reason. No audio device shows `Not played: <why>`.
4. **Tests:**
   - state rows over synthetic PCM (a mono and a stereo wave, a seek past the end, a refusal);
   - kittest rows driving the tab by its labels with the fake sink;
   - a conformance row in the `window` family decoding one named bank wave and one stream from the client (decode only, no device needed).

## Rules

- **The explorer lane:** `D:/ddon-client-explorer-wt/model-vertex-1`. Run `git switch -C gui-sound-1 main` there (main is 6175de8). Push nothing.
- **Files:** `crates/ddon-gui/**`, a port in the library crate that already decodes sound if the GUI needs one (name each hook), and `deny.toml` and `xtask/architecture/externals.tsv` for the audio crate.
- Follow the explorer's `AGENTS.md`. Commit no game bytes. Never write to the client folder.
- **Memory:** `CARGO_BUILD_JOBS=12`. Run `cargo clean` in the lane at the end.

## Gates

| Gate | Seconds |
|---|---|
| `cargo test -p ddon-gui` | under 5 warm |
| `cargo xtask conformance window` on the client | about 330 cold |
| `cargo xtask check` in the lane | about 1,500 |

## Done

- **The handoff and receipt** go under `specs/037-client-explorer/research/gui-sound-1/`. They give:
  - what plays;
  - the refusals;
  - the audio crate;
  - the tests;
  - `done = "B2158"` when one bank wave and one stream play from the client.
