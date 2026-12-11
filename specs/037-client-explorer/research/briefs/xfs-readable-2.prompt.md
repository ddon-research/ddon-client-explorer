Package 037 plan-XFS-READABLE-2 (backlog B2516). Budget 2 h 30. Your XFS-READABLE-1 was merged into explorer main as 0100478 (re-signed: 699bb36) and pushed. Thank you. Same rules as before: push nothing, no codex or agy, no key files, write only in your worktree and ~/scratch/xfs-readable-2, no system installs, no Python, one cargo build at a time with jobs = 4.

**The lead: classes editable by field.** `fields --edits` still prints 256 of 297 at 0100478 (measured on the main PC). Two reasons:
- The ledger (EDIT-LEDGER-1: `crates/ddon-export/src/edit_ledger.rs`, `ddon-cli/src/fields.rs`) judges a class from its schema alone.
- The XFS document schema keeps the `$raw` fallback.

So the 14 XFS classes whose files hold 0 raw values still count as opaque.

First reply with one line: `ack XFS-READABLE-2 <git rev-parse --short HEAD>`.

**Branch:** sync main to origin (0100478 or newer), then work in a worktree on a branch `xfs-readable-2` from main.

**Do:**
1. **The meter for XFS classes.**
   - A class whose schema has a fallback (`$raw`) is editable only when no file of that class needs the fallback. That count comes from `verify` over the client.
   - `fields --edits` (static) marks such a class `by-files`. `verify <rom>` then prints the class as editable when its files hold 0 `$raw` values and 0 graphs refused to the model's form.
   - Fail closed: a class with no files counted stays opaque.
   - Expected on this client: +14 (rBowActParamList, rCameraQuakeList, rFullbodyIKHuman2, rLoadingParam, rOmKey, rOutlineParamList, rSoundAttributeSe, rSoundMotionSe, rSoundSequenceSe, rSoundSubMixerSet, rStartPos, rTblMenuComm, rTblMenuOption, rTexDetailEdit).
2. **The values still raw.**
   - Type MATRIX, MATRIX33 (marked inferred today), QUATERNION and the struct types from the type's own width and layout. The serializer source you have (`~/scratch/xfs-readable-1/inputs/MtSerializer.cpp`) shows what each one writes.
   - Keep the rule that export re-encodes each value and falls back to `$raw` when it would not come back.
3. **The 473 graphs refused to the model's form.**
   - Tally them by cause and by class.
   - Fix the causes where a rule is clear, for example a reference to a later object (allow forward references when the target exists in the file), or a name that is not UTF-8 (escape it as a `$bytes` name).
   - Leave any cause that would need a guess, and name it.
4. **Per class, before and after:**
   - files;
   - byte-identical;
   - raw values;
   - refused graphs;
   - editable.

   The round trip over every XFS file must stay 4,681 of 4,681.

**Gates** (exit and seconds each):
- the new tests;
- the round trip over every XFS file;
- `verify` over the client;
- `cargo xtask check`. Its ddon-render coverage floor fails on this board. The main PC runs that check, so report it as before.

**Done:** commit on your branch, then reply with:
- the branch, its head and its commits;
- each gate;
- the per-class table;
- `classes editable`, both static and by verify, before and after;
- the files touched and any public API change.

Then end your turn.
