Package 037 plan-WAVE-CHUNKS-1 (backlog B2521). Budget 1 h 30. You run on MorphoServer for the coordinator on the user's main PC, which fetches your branch over SSH, re-signs it and merges it. This machine has none of the main PC's hooks, skills or rules, so this prompt carries them. The explorer's AGENTS.md in this checkout holds the coding rules; follow it.

**The lead:** "classes editable by field". A class counts when every value of its document is a named, typed field, or a byte string that is a payload with an interchange import writing it back. SOUND-IMPORT-1 (merged as explorer ba7a67e, re-signed) made `fields --edits` print 258 of 297. **The coordinator's ruling: 257.** rSoundSourceMSADPCM stays out. One schema path, `chunks[].data`, is declared payload for every chunk id, but only the `data` chunk's bytes come from `sound import`. `smpl` (60 B), `tIME` (8 B) and `ver.` (4 B) are bytes carried from the template, untyped. Expected: the meter first drops to 257, then +1 back to 258 when every chunk is typed.

First reply with one line: `ack WAVE-CHUNKS-1 <git rev-parse --short HEAD>`.

**Branch:** sync main to the GitHub head ba7a67e or newer first (fetch origin; your own sound-import-1 is in it, re-signed), then use a worktree on a branch `wave-chunks-1` from main.

**Never:**
- push;
- run or sign in to codex or agy;
- read any key or credential file;
- write outside this worktree and `F:\scratch\wave-chunks-1` (check every redirect's target variable is set: SOUND-IMPORT-1's empty variable wrote into `C:\Program Files\Git`);
- install anything system-wide;
- use Python.

**Commits:** they may stay unsigned here; the coordinator re-signs them.

**Do:**
1. **The meter.** `fields --edits` counts a payload route only for the chunk id whose bytes the route writes. Show it prints 257 before step 2.
2. **Type the chunks** as the schema's per-id variants (the `id` FourCC selects the variant):
   - `fmt `: WAVEFORMATEX and the MS ADPCM extension (cbSize, samples per block, the coefficient pairs). Cite Microsoft's documented layout.
   - `smpl`: the RIFF sample chunk (manufacturer … sampler data, the loop list). Cite the layout. When an import changes the sample count, update the loop points it names, or refuse when a loop would fall outside the data. Test that.
   - `tIME` and `ver.`: no public layout is known. Find how the client reads them, read-only through IDA 9.5. Open a private copy of `F:/research/IDA9.5/` PC 02030004's database with the venv `F:/tools/ida-venv`, and close it without saving. Type them from that reader. If no reader uses them, keep them opaque, name them, and leave the class out: lead 0 for this package, still a valid result.
   - Every unknown chunk id keeps an opaque variant, named, so no file fails to read.
3. **The ledger and schemas:** regenerate them. `fields --edits` prints 258 of 297 only if step 2 typed every chunk the 90,483 files hold. Count the chunk ids over the whole client first, so you know which ones occur.

**Gates** (record each command's exit and seconds):
- the new tests (case tables through the public entry);
- `fields --edits`;
- the whole-client unchanged round trip for rSoundSourceMSADPCM (the milestone row SOUND-IMPORT-1 added);
- `cargo xtask check`.

**Done:** commit on your branch, then reply with:
- the branch, its head and its commits;
- each gate with its exit and seconds;
- `classes editable` before and after;
- the chunk ids found with their file counts;
- what stayed opaque and why;
- the files touched and any public API change.

Then end your turn.
