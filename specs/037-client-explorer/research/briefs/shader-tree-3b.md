Slots: none.

# Brief: plan-SHADER-TREE-3b: SHADER-TREE-3's lane made mergeable (ddon-cli coverage over 80%), then the materials' states harvested for pairing (037 B2186)

Role: implementer, plan-SHADER-TREE-3b. Backlog B2186 (037). Size S, then M. Time box: 2 hours. At 1 hour 45, commit and end with a handoff and receipt.

IDA: none.

## Why

SHADER-TREE-3 was cut short (handoff `specs/037-client-explorer/research/shader-tree-3/handoff.md` and receipt `research/scripts/shader-tree-3/receipt.md`, on develop once cherry-picked from branch `037-shader-tree-3`, e36d98480b; read both). It put program assembly in the library: `Effect::program_writer`, `Effect::pass_stages` and `shader programs`. Byte-identical programs stay at 10 of 3,104.

Its lane is `C:/ddon-client-explorer-wt/shader-tree-1`, branch `shader-tree-3`, at commits 3abdfb3, 6d140cb and b045ae1. The coordinator's rerun of `cargo xtask check` there failed only on coverage: **ddon-cli 79.9%** against the 80% line. Explorer main has since moved to 746da6b (GUI-RESOLVE-1).

**The count:** 037's shader lead, byte-identical programs of 3,104 (10 now). Step 1 moves 0 but makes the lane mergeable.

## Do

1. **Mergeable:** in the lane, merge explorer main (`git merge -S main`). Raise ddon-cli coverage above 80% with outcome tests of `shader programs` through its public entry: an effect with a technique, `--out` written, and `programs.tsv`'s rows. No test of a private helper. Run `cargo xtask check` (with `CARGO_BUILD_JOBS=8`) to exit 0. Commit, and tell the coordinator the commit, so the lane merges.
2. **Then the pairing key** (the handoff's next step): every program's crc in `root.spkg` is 0, so a draw's static-switch states come from its material. Harvest every `.mrl` with its textures' formats through `ddon_client` (read-only over the client), and measure how many of the 7,860 requests the materials' states then reach (270 now). Then measure byte-identical programs among those.

## Rules

- **Files:** the explorer lane only (`crates/ddon-schema/**`, `crates/ddon-cli/**`, `crates/ddon-client/**` as needed); handoff and receipt under `specs/037-client-explorer/research/shader-tree-3b/` and `research/scripts/shader-tree-3b/` on your develop branch `037-shader-tree-3b`.
- Never write to `D:/ddon-data-s2/client/` or `D:/DDON_02030004`. The explorer's practices apply: as-is comments, public-API tests, dev tooling out of the product crates.
- Run `cargo clean` in the lane at the end (its target was 68 GB).

## Gates

| Gate | Seconds |
|---|---|
| Focused explorer tests | under 60 |
| The lane's `cargo xtask check` | about 500 |

## Done

- **The handoff and receipt** give:
  - the coverage fix's commit;
  - the materials harvest;
  - requests reached;
  - byte-identical programs (before and after);
  - the next step.
- Set `done = ""` (B2186 stays open).
