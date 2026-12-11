Package 037 plan-SOUND-IMPORT-1 (backlog B2508). Budget 2 h 30. You run on MorphoServer for the coordinator on the user's main PC, which fetches your branch over SSH, re-signs it and merges it. This machine has none of the main PC's hooks, skills or rules, so this prompt carries them. The explorer's AGENTS.md in this checkout holds the coding rules; follow it.

**The lead:** "classes editable by field". EDIT-LEDGER-1 measured it at 256 of 297 (`fields --edits`, explorer 4da46ff).

Not editable today:
- rSoundSourceMSADPCM (90,483 files): `chunks[]` and `trailer[]` `id` and `data` are opaque.
- rSoundSourceOggVorbis (19,274 files): `key` and `stream` are opaque.

Expected: +2 classes, 109,757 files, the most files of any class.

**The user's decision (2026-12-07):** an edited WAV may be re-encoded to MSADPCM lossily. An unchanged input keeps the stored bytes exactly, as textures do.

First reply with one line: `ack SOUND-IMPORT-1 <git rev-parse --short HEAD>`.

**Branch:** sync main to the GitHub head 4da46ff or newer first, then use a worktree on a branch `sound-import-1` from main (`git worktree add .claude/worktrees/sound-import-1 -b sound-import-1 main`).

**Never:**
- push;
- run or sign in to codex or agy;
- read any key or credential file (the files' own Ogg obfuscation keys are data, not credentials);
- write outside this worktree and `F:\scratch\sound-import-1`;
- install anything system-wide;
- use Python.

**Commits:** they may stay unsigned here; the coordinator re-signs them. Use the configured git identity.

**Inputs (read-only):** the client archives under `F:\DDON_02030004\Dragon's Dogma Online\nativePC` (double-quote the path). Extract only the samples you need into `F:\scratch\sound-import-1`.

**Do:**
1. **The import.** Extend `sound` (`crates/ddon-cli/src/sound.rs`, `crates/ddon-export/src/sound.rs` and `sound/`), or add the import subcommand the existing export suggests, so a `.wav` or `.flac` (and for Ogg sources, an `.ogg`) comes back into the class's file with the original as its template (`--like <original>`).
   - **Unchanged input:** decoding it gives the same samples the export wrote, so the original bytes are written back exactly. Prove this over every file of both classes on this client.
   - **MSADPCM, changed samples:** encode Microsoft ADPCM with a maintained crate if one exists. Otherwise implement the published algorithm (Microsoft's ADPCM block format: the coefficient table, the block header, the nibbles), with the reason written beside it, as AGENTS.md's "use libraries" asks. Keep the original's block size, channel count and coefficients.
   - **Ogg Vorbis, changed:** no re-encoding. The user's `.ogg` stream is wrapped as the file's stream and obfuscated with the file's own key, the inverse of how the reader removes it. Keep the original's key unless the format says otherwise.
2. **The chunks and trailer.** Give `id` its typed form, a FourCC as text, if the reader shows it is one, and declare `data` a payload whose route is the new import. Where a chunk's data is not audio (a cue or loop list, for example), type its fields, or keep it opaque and name it.
3. **The ledger.** Mark each payload with `x-edit` and its route, the way EDIT-LEDGER-1 did (`schemars(extend)`, regenerated schemas). The ledger counts a payload only when its route is a real subcommand. Confirm that `fields --edits` counts both classes and prints 258 of 297.
4. **Tests,** as case tables through the public entry:
   - an unchanged round trip for each class;
   - a changed MSADPCM block (decode it back and check the samples within a stated tolerance);
   - a mono and a stereo source;
   - an Ogg rewrap that the reader opens;
   - a refused input: wrong channel count, or a sample rate the class can't hold.

**Gates** (record each command's exit and seconds):
- the new tests;
- `fields --edits`;
- the unchanged round trip over every file of both classes on this client;
- `cargo xtask check`.

**Done:** commit on your branch, then reply with:
- the branch, its head and its commits;
- each gate with its exit and seconds;
- `classes editable` before and after;
- the crates added, with their licences;
- what stayed opaque and why;
- the files touched and any public API change.

Then end your turn.
