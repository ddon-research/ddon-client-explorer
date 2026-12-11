Package 037 plan-EDIT-MSADPCM-1 (backlog B2576). Budget 2 h. You run on the NanoPi for the coordinator on the user's main PC, which fetches your branch over SSH, re-signs it and merges it. This machine has none of the main PC's hooks, skills or rules, so this prompt carries them. The explorer's AGENTS.md in this checkout holds the coding rules; follow it.

**The lead:** "classes editable by field", 287 of 297. STARTPOS-READ-1 is merged into explorer main (8a716d0, re-signed) and pushed. MorphoServer's LEAD-037-PLAN ranked the ten classes left; this is its first and cheapest (about 0.75 of a package, no IDA). MorphoServer works on rMaterial, so don't touch it.

**This package: rSoundSourceMSADPCM editable.** It has 90,483 loose `.xsew` files. Its opaque fields today are `chunks[].data` and `trailer[].data`. The class is PC-only, with no PS4 load, so its layout comes from the documented RIFF formats. Earlier, SOUND-IMPORT-1 counted rSoundSourceOggVorbis but left this class out: its `smpl`, `tIME` and `ver.` chunks were bytes carried from the template, not the import's payload (B2521).

Split the chunks by id:
- `fmt `: mmreg.h's ADPCMWAVEFORMAT (WAVEFORMATEX, then wSamplesPerBlock, wNumCoef and the coefficient pairs).
- `data`: the sound import's payload, as today.
- `smpl`: the RIFF smpl chunk, 9 u32 (manufacturer, product, sample period, MIDI unity note, pitch fraction, SMPTE format, SMPTE offset, loop count, sampler data), then the loops of 6 u32 (cue point id, type, start, end, fraction, play count), then the sampler data's bytes.
- `tIME` and `ver.` (ruling R5): run a census over all 90,483 files first. A chunk constant in every file is derived, with the census in the field's doc. Otherwise it is typed as 32-bit words.
- Any other chunk id the census finds: name it and its file count. Type it if its layout is documented; otherwise it stays opaque, and the class does not count.

The import keeps working: an unchanged `.wav` writes the original bytes, and an edited one is re-encoded as today. The typed `smpl` loops become what an edited import writes, instead of bytes carried from the template.

Expected: +1 (287 -> 288).

First reply with one line: `ack EDIT-MSADPCM-1 <git rev-parse --short HEAD>`.

**Branch:** sync main to the GitHub head first (8a716d0), then a branch `edit-msadpcm-1` from main.

**Waiting:** wait on builds, tests and exports in the foreground (a blocking command with a long timeout). End your turn only when the package is done or blocked on something only the coordinator can answer: each turn end wakes the coordinator.

**Never:**
- push;
- run or sign in to codex or agy;
- read any key or credential file;
- write outside your worktree and `~/scratch/edit-msadpcm-1`;
- install anything system-wide;
- use Python;
- run more than one build or test run at a time, or raise cargo's `jobs` above 4 (8 GB RAM).

**Commits:** they may stay unsigned here; the coordinator re-signs every commit.

**Gates** (record each command's exit and seconds):
- the new tests (a fixture per chunk kind; the census's constant derived, and a changed byte refused);
- the chunk census over the 90,483 files;
- `fields --edits` (the class's row before and after, and the total);
- the whole-client unchanged round trip of the class;
- the sound import's tests;
- `cargo xtask check` once at the end (ddon-render's coverage fails without a GPU; say so and go on);
- `cargo xtask public-api` if the public API changes.

**Done:** reply with:
- the branch, its head and its commits;
- each gate with its exit and seconds;
- the chunk census by id, with file counts;
- each field typed or derived, with the census behind each derivation;
- `classes editable` before and after;
- the files touched and any public API change.

Then end your turn.
