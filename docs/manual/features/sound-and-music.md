# Sound and music

The explorer reads, plays, converts and replaces the client's sound waves, music streams, banks, requests and trigger graphs through both the command line and the desktop window's **Sound** pane. Every format keeps its original container chunks, cipher key and loop markers so unchanged samples round-trip byte for byte.

## At a glance

| Class | Extension | Version | Layouts | Role | Reference |
| --- | --- | --- | --- | --- | --- |
| `rSoundSourceMSADPCM` | `.xsew` | — | PC (same bytes under `--layout ps4`) | Sound effects and voice waves (RIFF WAVE, Microsoft ADPCM or 16-bit PCM) | [rSoundSourceMSADPCM](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/sound/rSoundSourceMSADPCM/) |
| `rSoundSourceOggVorbis` | `.sngw` | — | PC (same bytes under `--layout ps4`) | Streamed music and ambience (ciphered Ogg Vorbis) | [Sound classes](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/sound/) |
| `rSoundBank` | `.sbkr` | `4` (`SBKR`) | `pc`, `ps4` | Sound bank programs, wave element paths and buses | [rSoundBank](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/sound/rSoundBank/) |
| `rSoundRequest` | `.srqr` | `3` (`SRQR`) | `pc`, `ps4` | Sound request elements pointing to `.sbkr` banks and speaker sets | [rSoundRequest](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/sound/rSoundRequest/) |
| `rSoundStreamRequest` | `.stqr` | `2` (`STQR`) | `pc`, `ps4` | Stream request elements pointing to `.sngw` streams and speaker sets | [rSoundStreamRequest](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/sound/rSoundStreamRequest/) |
| `rSoundMotionSe` | `.mser` | `9` ([XFS](../../reference/glossary.md#xfs)) | `pc`, `ps4` | Motion-triggered sound effect graph | [rSoundMotionSe](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/sound/rSoundMotionSe/) |
| `rSoundSequenceSe` | `.ssqr` | `1` ([XFS](../../reference/glossary.md#xfs)) | `pc`, `ps4` | Sequence-triggered sound effect graph | [rSoundSequenceSe](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/sound/rSoundSequenceSe/) |

## Parsing, resolution and round-trip rules

The diagram below answers how the explorer decodes and resolves each sound [class](../../reference/glossary.md#class) from raw client files to playable 16-bit PCM audio. Arrows show data flow and dependency resolution; node colours mark client sound files (amber), decoders (blue) and playable PCM output (green).

```mermaid
flowchart LR
  Mser["rSoundMotionSe (.mser)"]:::data --> Srqr["rSoundRequest (.srqr)"]:::data
  Ssqr["rSoundSequenceSe (.ssqr)"]:::data --> Sbkr["rSoundBank (.sbkr)"]:::data
  Srqr --> Sbkr
  Sbkr --> Xsew["rSoundSourceMSADPCM (.xsew)"]:::data
  Stqr["rSoundStreamRequest (.stqr)"]:::data --> Sngw["rSoundSourceOggVorbis (.sngw)"]:::data
  Xsew --> Adpcm["RIFF / Microsoft ADPCM Decoder"]:::framework
  Sngw --> Key["4-byte Key & Nibble-XOR Decode"]:::framework
  Key --> Vorbis["Ogg Vorbis Decoder"]:::framework
  Adpcm --> Pcm["16-bit PCM & Loop Markers"]:::application
  Vorbis --> Pcm
```

- **`rSoundSourceMSADPCM` (`.xsew`):** Reads standard RIFF `WAVE` chunks inside the RIFF size (`fmt ` as `ADPCMWAVEFORMAT` or 16-bit `PCM`, `data`, and `smpl` sampler loops) as well as the `tIME` and `ver.` trailer chunks placed after the RIFF size. Any unrecognised chunk or non-canonical chunk body is preserved verbatim so the writer reproduces the original bytes on a [round trip](../../reference/glossary.md#round-trip).
- **`rSoundSourceOggVorbis` (`.sngw`):** Stores a 4-byte cipher key in place of the first Ogg page's `OggS` capture pattern. Each subsequent byte at offset `i` decodes by XORing with `key[i & 3]` and swapping nibbles, and encodes back by swapping nibbles and XORing with `key[i & 3]`. Because the nibble swap and XOR reverse cleanly and the 4-byte key stays unchanged, any `.sngw` file of four bytes or more round-trips byte for byte. The explorer reads page CRC-32 checksums and Vorbis `LOOPSTART` and `LOOPLENGTH` comments directly from the decoded Ogg stream.
- **Containers and request tables:** `rSoundBank` (`.sbkr`), `rSoundRequest` (`.srqr`), `rSoundStreamRequest` (`.stqr`), `rSoundMotionSe` (`.mser`) and `rSoundSequenceSe` (`.ssqr`) support both PC and PS4 [layouts](../../reference/glossary.md#layout). When resolving playable clips, the explorer searches loose native files under the [client folder](../../reference/glossary.md#client-folder) first, then the selected record's own [archive](../../reference/glossary.md#archive), and then the remaining indexed archives. In `rSoundStreamRequest`, a stream entry whose `mDTIID` is `0` or `0x255d51cd` resolves as an `.sngw` file.

## Exporting, importing and editing

### Command line

Use `sound` to decode `.xsew` waves and `.sngw` streams to 16-bit PCM RIFF WAV or 16-bit FLAC, and `sound import` to write edited audio back using an original client file as a template ([Replace a sound](../how-to/replace-a-sound.md)):

```powershell
ddon-client-explorer sound sound\bgm\bgm_001.sngw --client --to wav -o work\sound
ddon-client-explorer sound work\extracted\sound --to flac -o work\flac
ddon-client-explorer sound import work\sound\bgm_001.ogg --like work\bgm_001.sngw -o work\new\bgm_001.sngw
```

- **Conversion (`sound <in…> --to wav|flac -o <dir>`):** Accepts individual files, folders (walked recursively while preserving relative paths) or archive paths when `--client [<dir>]` (and optionally `--archive <arc>`) is passed. For `.xsew`, it decodes Microsoft ADPCM (handling shorter final blocks) and 16-bit PCM. For `.sngw`, it decodes the first Ogg Vorbis audio track, trimming encoder start and end delay per packet, including multi-channel 6-channel 5.1 streams.
- **Template import (`sound import <wav|flac|ogg> --like <original> -o <file>`):**
  - **Byte-identical fast path:** If the source WAV or FLAC decodes to the exact sample rate, channel count and 16-bit PCM sample sequence as `--like` (or if an `.ogg` matches the original `.sngw` stream bytes), the original bytes are written unchanged (`unchanged`).
  - **Replacing `.xsew`:** Validates that channel count and sample rate match `--like`. Modified WAV or FLAC samples are encoded in the original's format (Microsoft ADPCM with the `fmt ` chunk's block alignment, samples per block and standard seven coefficient pairs, or 16-bit PCM). Every non-`data` chunk (`fmt `, `smpl`, `tIME`, `ver.`, and unknown chunks) is kept, and any `smpl` loop points lying past the end of a shortened sound are clamped to the last sample frame (`encoded`).
  - **Replacing `.sngw`:** Accepts an `.ogg` file beginning with `OggS`, validates every Ogg page CRC-32 checksum, verifies matching channel count and sample rate against `--like`, and wraps the stream under the original 4-byte cipher key (`rewrapped`).
- **Modding workflow:** You can pass `.wav`, `.flac` or `.ogg` replacement files directly to `mod add`, `mod build` and `mod check` ([Commands](../reference/commands.md#modding)).

### In the window

- **Objects -> Audio:** Lists stream groups and archives; clicking **Preview in Sound** opens the first playable stream, wave or bank directly in the **Sound** pane ([The window](../reference/window.md#game-objects)).
- **Export and import:** The **Sound** pane provides **Export WAV...**, **Export FLAC...**, batch **Export All WAV...** and **Export All FLAC...** when a bank or request holds multiple clips, and **Import WAV / FLAC / OGG...** when an `.xsew` or `.sngw` record is selected (staging the compiled bytes into **Changes**). Right-clicking records or folders in **Tree** also offers **Batch Export WAV...**.
- **Container editing:** Export `.sbkr`, `.srqr`, `.stqr`, `.mser` and `.ssqr` records to JSON or YAML [documents](../../reference/glossary.md#document) (`export --to json|yaml`), or edit them inline in the **Text** or **Table** panes.

## Visualisation, playback and inspection

Selecting any of the seven playable sound classes activates the **Sound** pane (`Alt+6`; [The window](../reference/window.md#the-panes)):

- **Clip list:** Lists every resolved clip with its path, encoding (`MS_ADPCM`, `PCM16` or `OGG_VORBIS`), sample rate, channel count and length in seconds, or its refusal reason if a referenced file is missing or unreadable.
- **Transport and volume:** Includes **Play**, **Pause** (`Space` toggles play and pause when no text field is focused), **Stop**, **Loop** checkbox, **Mute** / **Unmute**, **Volume** slider (`0%–100%`), **Position** scrubber slider in seconds, and playback status (**Stopped**, **Playing**, **Paused**).
- **Multi-channel Mix stem selector:** Appears automatically when a clip has more than two channels (`Mix (<N> ch):`). Offers **All / Downmix**, **Ch 1-2**, **Ch 3-4** (for 4 or more channels) and **Ch 5-6** (for 6 or more channels). In **All / Downmix**, 6-channel `.sngw` streams are interpreted in WAVE 5.1 channel order (`[FL, FR, FC, LFE, RL, RR]`) and folded to stereo using ITU-R BS.775 coefficients (`L = (FL + FC/sqrt(2) + RL/sqrt(2)) * norm`, `R = (FR + FC/sqrt(2) + RR/sqrt(2)) * norm`, where `norm = 1 / (1 + 2 / sqrt(2))`) with peak normalisation across the buffer to prevent clipping; other channel counts fold even channels left and odd channels right.
- **Waveform overview:** Draws a 512-column min/max sample envelope across the tab width with a white playhead line and click-to-seek. When loop markers are present (`smpl` chunk or Vorbis `LOOPSTART`/`LOOPLENGTH` tags), the loop span is shaded and bounded by green start and amber end markers alongside a frame/second readout.

## Limits and further reading

- **No Ogg Vorbis re-encoding:** `sound import` never re-encodes modified PCM samples from a WAV or FLAC file into `.sngw`; modified music must be supplied as an `.ogg` Vorbis file with the same channel count and sample rate as the original.
- **ADPCM encoding limits:** Microsoft ADPCM decoding and encoding support 1 or 2 channels, 4-bit samples and the standard seven predictor coefficient pairs; waves using custom coefficient tables or other RIFF format tags are refused by name.
- **`rSoundRequest` directional curves:** Because the client's `save` path writes directional curve records in fewer bytes than `load` reads, `rSoundRequest` files containing directional curves are refused.
- **Further reading:** [Replace a sound](../how-to/replace-a-sound.md), [Commands](../reference/commands.md#2d-gui-and-audio), [The window](../reference/window.md#the-panes), and [Sound classes](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/sound/) on the client data site.
