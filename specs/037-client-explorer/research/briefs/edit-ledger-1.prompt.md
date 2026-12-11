Package 037 plan-EDIT-LEDGER-1 (backlog B2494). Budget 1 h 30. You run on MorphoServer for the coordinator on the user's main PC, which fetches your branch over SSH, re-signs it and merges it. This machine has none of the main PC's hooks, skills or rules, so this prompt carries them. The explorer's AGENTS.md in this checkout holds the coding rules; follow it.

**The lead (the user, 2026-12-07):** 037 is now led by "classes editable by field". Every client file already reads and writes back byte for byte (356,445 of 356,445), so the next question is what a modder can edit. A class counts as editable when each value in its document is one of:
- a named, typed field;
- a byte string that is a payload with an interchange import that writes the unedited file back byte for byte. The known routes: rBrowserFont through BMFont; rModel and rMotionList through glTF; rShader2 and rShaderPackage through `shader extract`/`replace`; rTexture's pixels through its sidecar and `texture --from`; rArchive through `extract`/`pack`.

A static scan of `crates/ddon-cli/schemas` (a base64 `contentEncoding` string or a uint8 array is a byte field; the `Text` fallback and the `Unknown` variant are skipped) estimates about 258 of 295 classes. That scan's file and output are on the main PC. This package turns the estimate into a count the explorer prints. Expected: the count measured, which may differ from 258; say why if it does.

First reply with one line: `ack EDIT-LEDGER-1 <git rev-parse --short HEAD>`.

**Branch:** work in a worktree on a branch `edit-ledger-1` from main (afcf049 or newer). If the session didn't create one, run `git worktree add .claude/worktrees/edit-ledger-1 -b edit-ledger-1 main` and work there.

**Never:**
- push (to GitHub or anywhere);
- run or sign in to codex or agy;
- read any key or credential file;
- write outside this worktree and `F:\scratch\edit-ledger-1`;
- install anything system-wide;
- use Python (the explorer's AGENTS.md forbids Python helpers; `python` here is the Store stub).

Commit with the git identity already configured globally. If a commit-signing step fails, stop and report.

**Inputs (read-only):** the client archives under `F:\DDON_02030004\Dragon's Dogma Online\nativePC` (double-quote the path).

**Do:**
1. **The ledger, from the code, not from a list typed by hand.**
   - Walk each class's document schema, the same one `crates/ddon-cli/schemas` is generated from, through the schema API. For each class, list its byte fields, each with its JSON path.
   - Give each byte field one of three kinds:
     - `payload`, naming its import route;
     - `derived`, when the writer computes it or writes it from nothing and `import` ignores the document's value;
     - `opaque`, for everything else.
   - A field is `derived` only when the writer's code shows it; otherwise it is `opaque`.
   - Where the import route is declared, find it in the code (the class's import or replace path). Never key it on a class-name string table.
2. **The count.** A class is editable when it has no `opaque` field.
   - Print the line `classes editable N of M`, with M the classes that have a schema, from a command that needs no client. Extend an existing command (`fields`, `check` or `verify`, whichever already walks the schemas) rather than adding a new one.
   - Add `--json` with each class's fields and kinds, if that command has a JSON mode.
   - In `verify <rom>`, add the same line counted over the classes that have files, beside its `lead:` line.
3. **Tests:** a table of equivalence-class rows through the command's public entry, never a private helper:
   - a class with no byte field;
   - a payload with a route;
   - a derived field;
   - an opaque field;
   - a class with both an opaque and a payload field.

   Plant one wrong kind and check that the count changes. The plant stays out of the commit.
4. **Smoke run:** `verify` over this machine's client, with its seconds. It holds only the archives, so its class count may be 293 where the main PC's full client has 295; report the line as it prints. The main PC runs the whole-client `import(export(f)) == f` audit after the merge, so don't run that here.

Out of scope: typing any field (XFS-READABLE-1 and the others come next). Fail closed: an unknown field shape is `opaque`.

**Gates** (record each command's exit and seconds):
- the new tests;
- the count command;
- `verify` on this machine's client;
- `cargo xtask check`.

**Done:** commit on your branch, then reply with:
- the branch, its head commit and the commits;
- each gate with its exit and seconds;
- `classes editable N of M`, static and over this client;
- the list of classes not editable, each with its opaque fields and file counts;
- where your count differs from the estimate of 258, and why;
- the files touched and any public API change.

Then end your turn.
