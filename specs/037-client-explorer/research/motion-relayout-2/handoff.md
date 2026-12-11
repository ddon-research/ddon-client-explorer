# Handoff: plan-MOTION-RELAYOUT-2 (037 B2076, B21)

2026-12-04, about 13:30 to 14:58 local (about 1 h 30 of the 2 h 30 box). State: **done**.

**The count.** The mod route moves from **12 to 13** of 24 cells at "works": the enemy's import
cell (step 4) works. Explorer main had 12 at the start (ENEMY-EXPORT-1 had not landed).
- **Before:** an edit of one of the goblin's 6 `D_MOTION` sharers in `em010100_co` was
  refused by name at `refuse_shared`, and `motion import` reported it `not-applied`.
- **After:** the edited sharer gets its own copy of the shared block, and the other motions keep
  theirs. `mod build` then `mod check` passes on the edited goblin list, with 0.1187 degrees
  against a 0.5 degree tolerance.

## The tip

- Lane `D:/ddon-client-explorer-wt/font-read-1`, branch `motion-relayout-2`, made from main
  `5cf66f1`. Signed commits (`%G?` = `G`):

| Commit | What |
|---|---|
| `bbde451` | B2076: an edited motion that shares its tracks gets its own copy; `motion import` lays such an edit out again |
| `fac1a16` | B21: `unread.txt` empty, the row fails both ways |
| `4c914de` | the framed level, the region-bytes column and `classes framed` removed, with the macro's `region` argument and `Resource::region`; the README's verify and motion import lines |
| `0db1334` | main (`ee70e6b`, enrich-1) merged in, no conflict |
| `6eb318d`, `5385daa` | `archives.rs` and `verify_client.rs` follow the report without its region column (the first two `check` runs failed there) |
| `c18adbd` | main (`7e043b0`, model-import-followups-1) merged in, no conflict |

- Tip `c18adbd`. `git merge-tree --write-tree main HEAD` =
  `162ed63dc659bdf5d253f34f1f0926b3e99f9c02` (main `7e043b0`), no conflict.

## B2076: a sharer's own block

**What the files hold.** I ran a probe once over every `.lmt` under
`D:/DDON_02030004/nativePC/rom`; it was not committed.
- 1,818 files hold 4,670 `MOTION_PARAM` blocks that several motions name.
- In every one of the 4,670, the first motion in table order that names the block has
  `D_MOTION` clear, and every later one has it set.
- No table entry repeats a `MOTION_INFO`.
- The PS4 crossing (`pc32/motion.rs`) relocates a block's offsets only through the motion
  without the bit. So the bit means "an earlier motion already names this block".
- The goblin's sharers are entries 5, 6, 24, 36, 37 and 38. Each has `duplicate` 1 and none
  shares sequences or key frames.

**The mechanism** (`crates/ddon-client/src/motion_list/relayout.rs`, `own_params`). Before the
edits are written, `with_edits` gives each edited motion that shares its block a copy of it:
- The copy is a field operation on the blocks REGIONS-MOTION-1 made. The copy is pushed after
  the last block, and the edited motion's `param` names it. The writer places the copy by the
  measured rule (4-byte alignment for a `MOTION_PARAM` block).
- Every other block keeps its place, so every byte before the old end stays the same, apart from
  the edited `MOTION_INFO`.
- The `D_MOTION` bits are set again by the rule:
  - the edited motion's bit is cleared;
  - among the motions that still name the original block, the first in the table is cleared and
    the rest are set;
  - editing the owner therefore makes its first sharer the owner.
- **Refused by name:**
  - a motion marked `D_MOTION` whose block no other motion names ("its D_MOTION bit is set while
    no other motion names its MOTION_PARAM block");
  - a motion that shares its sequences or key frames (`D_SEQUENCE`, `D_KEYFRAME`), as before;
  - an edit of a table entry with no motion ("the list has no motion at that index").
- **`motion import`** (`crates/ddon-cli/src/motion/import.rs`). Some edits of keys at their own
  frames could not be written alone before: a `D_MOTION` motion, or keys or a range that another
  track names. They are now laid out again at the track's key frames through `with_edits`, and
  reported `relaid` where they were `not-applied`. A motion that shares sequences or key frames
  stays `not-applied`.

**Rows.** The goblin rows are conformance rows, because the tests may not commit a game file.

| Row | Where | What it shows |
|---|---|---|
| `an_edited_motion_that_shares_its_tracks_gets_its_own` (owner, first sharer, second sharer) | `crates/ddon-client/tests/motion_relayout.rs` | the other two motions keep the first block and their tracks byte for byte; the `D_MOTION` bits follow the rule; the list crosses to the PS4 layout and back |
| `a_list_whose_motions_share_their_tracks_with_no_edits_is_its_own_bytes` | same | the unedited list, byte for byte |
| `a_motion_an_edit_cannot_own_is_refused_by_name` (sequences shared; `D_MOTION` with no motion naming its block) | same | the refusals by name |
| `no_such_motion` (in `an_edit_it_cannot_write_is_refused_by_name`) | same | an edit of a block no motion owns: refused by name |
| `an_edited_motion_that_shares_its_tracks_imports_with_its_own` (owner, sharer) | `crates/ddon-cli/tests/motion.rs` | through `motion import`: the edited track is `relaid`, the other motion's keys are byte for byte, two blocks |
| `an_edited_goblin_motion_that_shares_its_tracks_gets_its_own` | `crates/ddon-cli/tests/conformance/motion_relayout.rs`, on `EM/EM010100/obj/em/em010100/motion/em010100_co/em010100_co.lmt` | details below |

The goblin row checks:
- the unedited list's `with_edits(&[])` is its bytes;
- the sharers are entries 5, 6, 24, 36, 37 and 38;
- entry 5's keyed rotation, turned 0.2 radians, is written;
- the other 56 motions keep their `duplicate`, `param` and `MOTION_INFO` offsets and their key
  bytes, so the other 5 sharers are byte for byte;
- every byte before the old end that differs lies in entry 5's `MOTION_INFO`;
- the run prints: `em010100_co motion 5 track 4: 1168 bytes appended, its MOTION_PARAMs at
  0x39120, duplicate 0, 56 other motions unchanged`.

`a_motion_sharing_its_tracks_is_refused_by_name` (em030105_co) and
`a_motion_sharing_its_tracks_is_refused` are gone: the refusal they proved is now the copy.

**The real loop.** I ran it first on the tip before the framed removal, then again with the
debug CLI of `5385daa` into a new folder, with the same output both times. The script, the
manifest and both outputs are in `scripts/` (`turn_key.py`, `mod.json`, `mod_build.out.txt`,
`mod_check.out.txt`).

1. `extract D:/DDON_02030004/nativePC/rom/EM/EM010100.arc <scratch>/ext --filter '**/em010100_co.lmt'`.
   The entry's SHA-256 is `513e26ad…cbb8`.
2. `motion export --model none --root in-place --out mod/em010100_co.gltf <the .lmt>` printed:
   `list em010100_co motions 57 tracks 1431 d_motion 6`.
3. The edit is `scripts/turn_key.py`. It turns every key of `em010100_co_005`'s first keyed
   rotation channel (node 13, 40 keys) by 10 degrees about x. Motion 5 is a `D_MOTION` sharer.
4. `mod build --client D:/DDON_02030004/nativePC/rom --out built mod` exited 0, with `note
   mod\em010100_co.gltf em010100_co_005 track 4 relaid: 40 keys of POLAR3KEY_32 appended` and
   `built 1 archives 1 files`.
5. `mod check --client D:/DDON_02030004/nativePC/rom mod built` exited 0. **The distance:**
   `motion EM/EM010100.arc obj/em/em010100/motion/em010100_co/em010100_co.lmt animations 57
   channels 1431 largest rotation 0.1187 degrees tolerance 0.5 degrees largest translation
   0.0000 cm tolerance 0.01 cm`. Also `read-back 255 of 255 entries` and `unchanged 254 of 254
   entries byte for byte`.

## B21: the unread ratchet at 0

- `crates/ddon-cli/tests/conformance/unread.txt` is empty.
- The row is renamed `the_classes_with_files_and_no_reader_are_the_listed_ones`, and xtask's
  listing fixture follows the new name. It fails on an unlisted class with files and no reader,
  as before, and now also on a listed class that has a reader or no file.
- On the client it passes: `classes with files and no reader: 0 (0 files); extensions with no
  class: 3 (71 files)` (`.dds` 12, `.tags` 2, `.txt` 57: no class, so no reader is owed).
- **The plant:** I listed `rGUIIconInfo` and ran the row. It failed with: `classes with files
  and no reader that unread.txt does not list: []; classes it lists that have a reader or no
  file: ["rGUIIconInfo"]`. Then I restored the empty file.

## The framed level: removed

The level, the `region bytes` column, the lead's `classes framed` count, the macro's `region`
argument, `Resource::region` and `AnyResource::region` are all gone.
- **Why not keep them:** every class with files has a reader (the ratchet above). After
  REGIONS-MATERIAL-1 and REGIONS-MOTION-1 no reader keeps a region, so no class can reach the
  level. A class that later wants a byte region would have to add it back with its reader. No
  check that a future class needs depends on it.
- **For the coordinator:** the verify report loses one column, and the lead line now ends at
  `files carried N`. A script that reads `classes framed` or the column by position must change.
  The tests in `src/lib.rs`, `verify_levels.rs` and `verify_entries.rs` follow the narrower
  report.

## Gates

| Gate | Result | Seconds |
|---|---|---|
| rows: `cargo test -p ddon-client --test motion_relayout` | 37 pass | 0.2 (run) |
| rows: `cargo test -p ddon-cli --test motion --test mod_check` | 35 and 18 pass | 0.2 (run) |
| rows: `cargo test -p ddon-cli --lib --test verify_levels --test verify_entries` | 29, 22, 15 pass | 0.1 (run) |
| `cargo clippy --workspace --all-targets -D warnings` | clean | — |
| `cargo xtask conformance motion pose` (`DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`) | 54 passed, 4 milestone rows ignored | 156.9 (with its build; the run 77) |
| the unread row, and its plant | pass; the plant fails as above | 16 and 9 |
| `cargo xtask check` on `5385daa` (main `ee70e6b` merged) | ok; coverage workspace 88.2%, ddon-cli 84.6%, ddon-client 91.0%, ddon-client-derive 83.5% | 334 (two earlier runs failed in coverage's tests on the report's old column: `archives.rs`, then `verify_client.rs`; both fixed) |
| after main `7e043b0` merged: `cargo clippy --workspace --all-targets`, `cargo test --workspace` | clean, all pass | 193 |
| the real loop: `mod build`, `mod check` | exit 0, exit 0 | 1 and about 5 |
