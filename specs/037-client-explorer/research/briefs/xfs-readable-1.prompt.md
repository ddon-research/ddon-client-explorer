Package 037 plan-XFS-READABLE-1 (backlog B2123). Budget 2 h 30. You run on the NanoPi for the coordinator on the user's main PC, which fetches your branch over SSH, re-signs it and merges it. This machine has none of the main PC's hooks, skills or rules, so this prompt carries them. The explorer's AGENTS.md in this checkout holds the coding rules; follow it.

**The lead (the user, 2026-12-07):** 037 is led by "classes editable by field", about 258 of 295 by a static estimate. A class counts when every value in its document is a named, typed field, or a byte payload with an import route back.

The 21 XFS classes are opaque today: rAIFSM, rQuestList, rStartPos and 18 more, 4,681 files together. Each property value is `Raw { count, bytes }` (`crates/ddon-schema/src/xfs/values.rs:55`). The user lifted their 2026-12-04 "Not now" on this package on 2026-12-07. Expected: +21 classes, the lead's largest single gain. A package on MorphoServer (EDIT-LEDGER-1) is building the meter in `ddon-client-fs/src/verify.rs` and `ddon-cli`'s verify and fields commands. Don't touch those.

First reply with one line: `ack XFS-READABLE-1 <git rev-parse --short HEAD>`.

**Branch:** work in a worktree on a branch `xfs-readable-1` from main (afcf049 or newer). If the session didn't create one, run `git worktree add .claude/worktrees/xfs-readable-1 -b xfs-readable-1 main` and work there.

**Never:**
- push (to GitHub or anywhere);
- run or sign in to codex or agy;
- read any key or credential file;
- write outside this worktree and `~/scratch/xfs-readable-1`;
- install anything system-wide;
- use Python (the explorer's AGENTS.md forbids Python helpers).

Commit with the git identity already configured globally. If a commit-signing step fails, stop and report.

**Machine limits:** one cargo build at a time, `jobs = 4` as configured; never raise it. Run anything over a minute in the background and log it under `~/scratch/xfs-readable-1`.

**Inputs (read-only):** the client at `~/DDON_02030004/Dragon's Dogma Online/nativePC/rom` (double-quote the path).

**What the user asked (2026-12-04):** why XFS documents carry numbers. The document copies the serializer's bookkeeping:
- `dti` hashes;
- `object` type indexes;
- instance `id`s;
- positional `raw` property bytes.

**Do:** a readable form, in `crates/ddon-schema/src/xfs.rs`, `xfs/values.rs`, `xfs/database.rs`, `ddon-schema/src/document.rs`, and the 21 XFS schemas they generate.
1. Each object carries its class name as `$class`.
2. Properties are by name, with typed values from the file's own type table:
   - integers, floats, bools, strings, vectors and colours as their types;
   - arrays as arrays;
   - references as the target's id.
3. Ids are left out where they follow write order. In the sample `n0002.fsm`, ids run 0..n and max_object_id = n. They are kept only for `reference` targets, or for files that break the rule.
4. A value whose type the table doesn't resolve stays `Raw`, and that class stays opaque. That is fail-closed, never a guess. Count these.
5. `import` still accepts today's documents, so the old form stays readable.

**The check that matters:** `import(export(f)) == f`, byte for byte, over every XFS file in the client (about 4,681). Test through the public entries (`export`/`import` or the schema API), with table rows for:
- each value type;
- an array;
- a reference;
- ids in write order and out of it;
- an unresolved type that stays Raw;
- an old-form document that still imports.

Plant one wrong type mapping and check that the round trip refuses. The plant stays out of the commit.

**Gates** (record each command's exit and seconds):
- the new tests;
- the round trip over every XFS file, before and after: files, byte-identical, and Raw values left, per class;
- `cargo xtask check` (in the background; it took about 10 minutes here).

**Done:** commit on your branch, then reply with:
- the branch, its head commit and the commits;
- each gate with its exit and seconds;
- per XFS class: files, byte-identical, and Raw values left (0 means the class becomes editable);
- one before/after excerpt of a document (a few lines of `n0002.fsm`);
- the files touched and any public API change.

Then end your turn.
