---
name: ddon-recorded-bodies
description: Writing, trying, placing and admitting recorded bodies with ddon-recorded (select, show, try, place, inline-gate, empty-body-check, check, admit-root). Use when a brief has you write or re-admit recorded bodies outside the scribe role.
---

# Recorded bodies

A recorded body is the text of a method the renderer refuses, written by hand in DWARF names and source-like spelling (`.agents/rules/bodies.md` holds the workaround catalog). It is evidence only when the body oracle proves it Equivalent to the ELF; your own compile is a lead, never a fact. The scribe role preloads this skill; an implementer reads it before recorded work (031 plan-SKILLS-1).

## The tools

The looks, `check`, `try` and `place` are one executable, run from any directory by its literal path, with nothing to set up (033 plan-H10, H10b). `R=C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-recorded.exe`; every subcommand takes `--timing`, and `$R <subcommand> --help` prints its whole form.

```
$R select --bundle <golden bundle> --golden-tag <tag> --dump <objdump .zst> --out <dir> [--first <file>] [--unit <unit>] [--limit N] [--reasons R] [--per-reason N] [--per-unit N] [--exclude <items.json>] [--exclude-proven <records>]   # refused methods into items files
$R select-named <the same options>               # select, keeping a --first-named stub the baseline reads unavailable
$R lane setup --tag <golden tag> --queue <file> [--out <dir>] [--bundle <planted copy>]   # a lane's exe (the tag's kept build), toolchain.txt, items (select-named over the queue) and inputs.toml; idempotent; write no setup.sh
$R show <items.json> <0xADDR> [KEY ...]          # the item: definition, symbols, parameters, locals, layout, offered, ELF disassembly
$R structs <bundle>/<unit>.h NAME [NAME ...]     # each named struct's member lines
$R where <bundle>.body-diff.json SYMBOL|0xADDR ... [--items <items.json>]   # where the symbol stands in the body diff
$R check <items.json> <0xADDR|index> <body.cpp> --inputs <inputs.toml> [--out <dir>]   # splice, compile (12.000 + 2.500), diff with the ELF; exit 0 unless a tool error
$R try <items.json> <0xADDR|index> <body.cpp> --inputs <inputs.toml> --parent <dir> [--harness <report>]... [--root R]...   # the admission gate; exit 0 only when admitted (or awaiting only its harness)
$R place <batch.toml|dir> --store <dir> [--gate <inline-gate answer>]...   # a batch's records into a store's files, in symbol order
$R inline-gate <store file> --golden <golden body-diff.json> --candidate <run body-diff.json> [--inputs <inputs.toml>] [--seal] [--answer <file>]   # a store file's [[inline]] members; exit 0 when every one is admitted
$R empty-body-check [<bundle>] [--inputs <inputs.toml>] [--store <dir>] [--out <report.json>] [--parent <dir>]   # exit 1 with each record no named caller's code depends on, unless it says it is unproven
$R admit-root <manifest.toml> --stack <lead stack's --out> --bundle <golden bundle> --identity <file> --out <dir>   # a root's admitted plant set; exit 1 with the reason when refused
$R drop-superseded <set.toml> --bundle <bundle> --golden <golden bundle> --symbol <mangled>...   # drop the set's [[approximate]] records a rule now renders, reseal; exit 1 with the reason when refused
$R reanchor --bundle <bundle of every other set> [--write] [--replace <name> --old <the line it now renders> --golden <golden bundle>]   # move the sets' broken include anchors, and re-key a [[replace]] whose old a renderer change re-spelled where the golden's bytes prove the region; reseal; exit 1 with each kept
```

- `try` judges the body on its own unit in seconds when the body only fills the stub's braces, and runs `validate --elf` (minutes) when it needs a friendship, a complete class, an SDK header or a member list (033 plan-H11a).
- **Two folders, two writers:** an Equivalent body's record goes to its unit's store file, `resources/recorded-bodies/<unit>.toml` (`place`, and `admit-root` for a set's Equivalent bodies), so a package that places records owns `resources/recorded-bodies/**`; a root's plant set is `resources/recorded-roots/<root>.toml`, which only `admit-root` writes and `drop-superseded` reseals (`place` refuses the sets' folder).
- `admit-root`'s `--identity` holds `root`, `elf_sha256`, `golden`, `run`, `admitted` and `[provenance]`.
- `drop-superseded` drops a set's `[[approximate]]` record only when the bundle's `rendered.json` lists its symbol in `recorded_store.retired` and the bundle's harness of the set's root holds the golden's counts; a set whose seal is not its text's is refused (admit it again). It keeps the admission's counts and names the drop in `evidence.run`.
- The rest of the tool (`admit`, `approximate`, `mutate`, `generic-seal`, `inline-recheck`, `spelled`, `grade`, `routes`) is named in `$R --help`.

## The body file

It holds only the body's text:
- `//@claim <kind>` goes right above each `// inferred: <why>`;
- an optional `//@names a b` line may follow;
- `//@headers <name>` names an SDK header a body needs (`strlen` comes through `<string.h>`, never `__builtin_*`).

## The loop, per item

0. **Set up the lane** with `$R lane setup --tag <golden tag> --queue <addresses>`: its `inputs.toml` and `items/` are what `check` and `try` take. **Choose the items** when the brief names none: `select` or `select-named` on the golden's bundle; `where` for a single method.
1. **Read the stub's own entry** with `where`. If the stub is `unavailable` with `too many paths` or a loop reason, read the verdict's side: on `elf` or `both` no body can pass, so record the item as oracle backlog and go to the next one; on `comparison` the ELF was summarized and only the stub's shape disagrees, so write the body. Step 6's stop at an `unavailable` verdict for a written body still applies.
2. **Read the item** with `show`: its disassembly, jump tables and constants, and the unit's declarations (`structs`), private access included.
3. **Write the body in DWARF names.**
   - Locals are the ones DWARF lists, or fresh `t<N>`: `p<N>` and `i<N>` collide with closure names.
   - Reach a member by its DWARF name, never by a byte offset, where a member covers the bytes.
   - Mark every inferred statement with `// inferred: <kind>` and its `//@claim`. Use only a listed kind.
4. **Compile and diff** with `check` until the code matches the ELF: the stores and their widths, the order of side effects, null tests, loop bounds, and each callee (virtual slot or direct).
5. **Then one `try`.** If the oracle answers Equivalent and the gate admits the body, it is admitted.
6. **Stop an item** at any of:
   - an `unavailable` verdict;
   - a name the unit cannot declare: record it as context backlog, with the class the unit lacks;
   - 6 tries.

## The plant loop, for a root's whole stack

When your brief has you close a root (its stubs and the header members they call, run in the harness after each body), one command does the round; write no driver of your own:

```
C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe lead stack <scripts folder>/manifest.toml --out C:/ddon-dwarf-reconstructor-rust/target/llm/<your run>/stack [ROOT ...] [--group G]
```

- `manifest.toml` lists each `[[stub]]` (its body under `bodies/`), each `[[add]]` (a header member's text under `header/`) and each `[[replace]]`; `lead stack --help` has the fields.
- It applies every plant to a private copy of the golden's bundle with the golden's own executable, and prints each body's verdict by symbol and, per root, its files, `ok` and round trips with the first walls. All of it is a lead.
- It keeps `judge.json` and `harness.log` under `--out`, and writes the items file (`items/walls-items.json`) and the inputs there, so you name neither the executable nor the selection.
- A body that calls a planted header member: `$R check <out>/items/walls-items.json <0xADDR> <body.cpp> --inputs <out>/inputs-headers.toml`; `try` takes `<out>/inputs.toml`.
- A root's set is admitted with `admit-root` on that manifest and `--stack <out>`.

## Placing and admitting (a package's work, never the scribe's)

1. **Place** the admitted records: `$R place <batch> --store resources/recorded-bodies`. Inline records go in only as `inline-gate --answer` admitted them (`place --gate <answer>`, one per batch file); a single-`ret` body's record passes `empty-body-check` or says it is unproven.
2. **Run a bundle with the records in place, over the cohort golden's roots** (036 B2067: `receipt gates`' early step judges it against the newest cohort golden, and a cohort a1 shares its empty-body answers with the corpus and the trains): `bash C:/ddon-dwarf-reconstructor-rust/tools/orchestration/heavy.sh <exe> bundle <out> --golden cohort`, then `inline-gate` with `--candidate <out>.body-diff.json`. No standalone `empty-body-check`: `receipt gates`' early-gates runs it on this worktree's store, and its row is the judged a1 the landing reads (036 B1915: the standalone run doubled the check, a median 614 s, and from a worktree without `--store` judged the main checkout's store; `empty-body-check` now refuses that).
3. **The gates:** `receipt record focused --label recorded -- inline-gate …`, then `receipt gates --output-change` (the implementer role's gates; paste `cargo xtask classify`'s counts in the receipt).
4. **When a step fails,** follow the tool's own message: each names what to do.
