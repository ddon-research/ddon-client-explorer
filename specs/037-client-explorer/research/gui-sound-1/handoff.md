# GUI-SOUND-1 handoff (037 B2158, plan-GUI-SOUND-1)

Explorer branch `gui-sound-1` in `D:/ddon-client-explorer-wt/model-vertex-1`, from main 6175de8: two commits, e8f455a and 9d12233. Nothing pushed. Moves none of 037's counts. On the client, one bank's waves and one stream decode for the sound tab (the conformance row below), and the stream played on the machine's audio device through the window's own speaker (a one-off smoke, below).

## What plays

**The sound tab** (`Sound`, after `3D`) is offered for every record and plays three classes:
- **rSoundSourceMSADPCM (`.xsew`):** `Wave::read`, then `ddon_export::sound::decode` (Microsoft ADPCM, or 16-bit PCM as stored).
- **rSoundSourceOggVorbis (`.sngw`):** `OggVorbis::read` (the key, then XOR and nibble swap), then `ddon_export::sound::decode_stream`.
- **rSoundBank (`.sbkr`):** `SoundBank::read`. Then each element's wave is listed once per path and class, in the bank's order. It is found through `ArchiveIndex::resolve(path, mDTIID, own)`, the bank's own archive first, and is read and decoded like a wave.

This is the route `ddon-cli sound` takes (the library's readers and `ddon_export::sound`); ddon-cli itself is not called.

- **The list:** each sound is a row, `<name>: <encoding>, <rate> Hz, <n> channel(s), <seconds> s`, or `<name>: refused: <why>`. A click on a row chooses it.
- **The player** (`sound::Player`) has `Play`, `Pause` and `Stop`, a `Position` slider in seconds that seeks, and a status label (`Stopped`, `Playing`, `Paused`):
  - a seek past the end stops at the end;
  - a play from the end starts again from the start;
  - a sound played to its end stops there.
- **The waveform:** an overview of 512 columns (each column's lowest and highest sample over every channel), drawn with the position as a line. A click on it seeks there. The canvas is named `Waveform` (Role::Image).
- **The audio port:** `sound::Speaker` (`play(sound, from)`, `pause`, `resume`, `stop`, `played`, `ended`) and `sound::Audio::{Device, Unavailable(why)}`. `State::set_audio` takes it. Only the composition root opens the device: `platform::audio()` does it, and main.rs passes it to `State::set_audio`. Its `DeviceSpeaker` gives each play a `rodio::Player` of its own on the default device's mixer (a `SamplesBuffer` of the PCM from the seek frame, as f32), so its position counts from that frame. `ended` is `Player::empty`: the device reported its position 166 frames short of the stream's end, so the end comes from the queue, not the position.
- **Loose files in the tree:** `.sngw` streams are loose files beside the archives (`nativePC/sound/stream`), which the tree did not list.
  - `Tree::of` now adds each loose file the index lists whose extension names a class (sngw, and with it the effect file `.mfx` and the shader package `.spkg`).
  - `Entry` holds `held: Held` (a record or a loose file), `type_id`, and `archive: Option<usize>` (`None` for a loose file).
  - `Records::read_held` reads either. A loose selection's archive reads `the native folder` (`state::LOOSE`).
  - A loose file's type id is `dti::class_id(class)` (jamcrc of the class name, the rule every DTI id follows), since the PS4 build's table has no rSoundSourceOggVorbis.
- `model3d::Asked` moved to `state::Asked<T>` and is now generic, shared by the mesh and the sounds.

## The refusals

Each shows as `Refused: <reason>`:
- a wave of a format the decoder does not take (`format tag N is not one `sound` decodes …`), and a wave, stream or bank that does not read (the library's error);
- a stream that is no Ogg stream (`Ogg Vorbis: …`);
- a bank of a version with no layout (`a bank of version N, which has no layout`);
- for a bank's element, on its own row and below the player when chosen:
  - a wave the client does not hold (`the client holds no such wave`);
  - an element of another class (`<class> is not a class the sound tab plays`);
  - an id with no class (`no class of type id …`).

Other messages:
- **No audio device**, or a device that does not open, shows `Not played: <why>` on Play. The window starts with `the window opened no audio device` until the root sets the device.
- **A class the tab does not play** shows `No sound of <class>: it plays rSoundSourceMSADPCM, rSoundSourceOggVorbis, rSoundBank`.

## The audio crate

**rodio 0.23.0** (MIT OR Apache-2.0), with `default-features = false, features = ["playback"]`, so none of its decoders are built: the library decodes and rodio only plays PCM. It brings **cpal 0.18.2** (Apache-2.0). Both are in deny.toml's bans (rodio's wrapper is ddon-gui, cpal's is rodio) and `rodio ddon-gui` is in `xtask/architecture/externals.tsv`. `cargo xtask deny`: advisories, bans, licenses and sources ok, with no new licence. The workspace `Cargo.toml` names the dependency with its reason (one hook outside ddon-gui's globs, beside Cargo.lock).

## Tests

- **ddon-gui `tests/window/sound.rs`, 26 rows**, on a synthetic client: `sound/se_a.arc` holds a mono and a stereo 16-bit PCM wave, a wave of format tag 3, a bank naming mono, stereo, mono again and a missing wave, and a bank of version 9. A loose `sound/stream/broken.sngw` of 8 bytes sits beside it.
  - **State rows:**
    - the listing of a mono wave, a stereo wave, and a bank's waves (each once, the missing one refused);
    - 3 refusals: another wave format, another bank version, a loose stream that is no Ogg stream;
    - a class with no sound.
  - **Sound rows** over synthetic PCM: frames, summary and waveform extremes, for mono, stereo and empty.
  - **Player rows** over a fake speaker, 11 cases, each run in mono and in stereo: play, frames played, pause, stop, seek while playing, seek then play, a seek past the end (playing and stopped), played to the end, ended a buffer short of the end, play after the end. Plus no audio device.
  - **kittest rows:**
    - the tab driven by its labels with the fake speaker: `3 sounds`, the `Waveform` image, choosing the stereo row, Play / Playing, Pause / Paused, Stop / Stopped, and choosing the refused row;
    - 3 cases of what the tab shows: `Not played: no output device`, a refusal, a bank's list.
- **The existing rows** keep passing with `Entry::held` (reads.rs takes the record's datasize through a helper).
- **The conformance row** (window family, the existing row extended): `**/em_shl_mgc.sbkr` (rSoundBank) and `sound/stream/vo/jp/np/m_06/wave/npc_m_06_01.sngw` (rSoundSourceOggVorbis, loose) are selected from the client's tree and decoded for the sound tab. Decoding only: no device is opened.

## Gates

| Gate | Result |
|---|---|
| `cargo test --locked -p ddon-gui` | 140 window rows pass (26 new), 2.3 s warm |
| `cargo xtask conformance window` (`DDON_CLIENT_DIR=D:/DDON_02030004/nativePC`, on e8f455a plus the row) | exit 0; the window row 65.3 s. The bank `sound/se/shl/em_share/magic/em_shl_mgc.sbkr`: 3 of 3 waves decode in 40 ms, the first `sound\se\shl\em_share\magic\wave\em_shl_mgc_start` (MS_ADPCM, 47,989 Hz, 1 channel, 4.70 s). The stream `sound/stream/vo/jp/np/m_06/wave/npc_m_06_01.sngw`: 1 of 1 decodes in 11 ms (OGG_VORBIS, 48,000 Hz, 1 channel, 0.42 s) |
| Device smoke (a temporary example, deleted) | `platform::audio()` and `Player` over the same stream on the default device: `Playing`, 13,440 of 20,326 frames after 250 ms, `Stopped at 20326` after 650 ms |
| `cargo xtask deny` | advisories, bans, licenses, sources ok |
| `cargo xtask check` (on 9d12233) | exit 0, about 1,203 s: lint 154, doc 596, deny 2, coverage 451; ddon-gui 83.2% (2,306 of 2,770 lines), workspace 87.3% |

The lane is cleaned (`cargo clean`, 62.5 GiB).

## Left

- **The device speaker** (`platform.rs`) runs only in the binary. The smoke above played it once; no test drives it, since the tests need no device.
- **A palette command** for the sound tab is not added (deferred, moves no count).
- **A bank's programs** (their element ranges, levels, pitches) are not shown: the tab lists and plays the waves only.
