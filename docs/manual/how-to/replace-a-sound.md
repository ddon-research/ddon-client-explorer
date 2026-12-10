# Replace a sound

This guide replaces one of the game's sounds with your own recording and writes an archive that holds it. The game's sound effects and voices are `.xsew` files (Microsoft ADPCM waves) and its music `.sngw` files (Ogg Vorbis streams); what each kind holds is on the client data site's [sound classes](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/sound/) page.

You need the sound's file (extracted with `extract` as in [your first edit](../tutorials/first-edit.md#2-take-the-files-out-of-an-archive), or named by its archive path with `--client`) and an audio editor such as Audacity.

## 1. Convert the sound to WAV

```powershell
ddon-client-explorer sound work\files\<archive>\<entry>.xsew --to wav -o work\sound
```

`--to flac` writes FLAC instead. Given a folder, `sound` converts every sound file under it and keeps their paths, which helps when you are still looking for the right one; pass `--client` (and optionally `--archive <arc>`) to convert an archived sound directly without extracting first.

## 2. Edit or replace it

Open the WAV in your editor, make your change, and export it as WAV (16-bit PCM) or FLAC. For a `.sngw` stream you may also give an Ogg Vorbis file.

## 3. Write it back in the game's form

```powershell
ddon-client-explorer sound import work\sound\<entry>.wav --like work\files\<archive>\<entry>.xsew -o work\new\<entry>.xsew
```

`--like` names the original file, whose format, chunks and key the new file keeps. If your samples are the original's, the original's bytes are written unchanged; otherwise the samples are encoded in the original's format. Loop points past the new end of a shortened sound are moved to its last sample.

## 4. Put it into the archive

You can add your edited `.wav`, `.flac` or `.ogg` file directly to a [mod's](../../reference/glossary.md#mod) [manifest](../../reference/glossary.md#manifest) (`mod init` / `mod add`) and build with `mod build` and `mod check`, or replace the `.xsew` / `.sngw` inside an archive directly:

```powershell
ddon-client-explorer replace "$env:DDON_CLIENT_DIR\rom\<archive>.arc" <entry path in the archive> work\new\<entry>.xsew -o work\built\<archive>.arc
```

`replace` writes a copy of the archive with that one entry's content replaced, enciphered as the original archive is. To replace several sounds of one archive, write each new file over its original in the folder `extract` wrote, and build the archive from that folder and its [manifest](../../reference/glossary.md#manifest):

```powershell
ddon-client-explorer pack work\files\<archive> --manifest work\files\<archive>.arc.json -o work\built\<archive>.arc
```

`pack` compresses each changed file afresh and keeps every other entry's stored bytes, so an unchanged entry stays byte for byte the client's. [The commands](../reference/commands.md#2d-gui-and-audio) list the options of `sound` and `sound import`, and [their modding section](../reference/commands.md#modding) those of `mod`, `replace` and `pack`.
