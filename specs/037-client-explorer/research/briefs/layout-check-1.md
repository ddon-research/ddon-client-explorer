Slots: none.

# Brief: plan-LAYOUT-CHECK-1: `check` reports the two edits that pass silently: a layout record past its kind's reservation, and a collision vertex outside its stored boxes (037 B82)

Role: implementer, plan-LAYOUT-CHECK-1. Time box: 2.5 hours. At 2.25 hours, commit and end with a handoff.

IDA: none.

Usage: SCENE-EXPORT-RESEARCH-1's way back (`research/scene-export-research-1/report.md` §3) on stage 200: `check` accepts an added rLayout record whose `mSetInfoNeedNums` count was not raised, although `rLayout::load` sizes its buffer from these counts; and it accepts a moved collision vertex (y + 1000) whose BVH and part boxes stay stale. A modder's edit must fail `check` loudly instead of loading wrong in the game.

## Where you work

A new explorer worktree, disjoint from every running package: `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/layout-check-1 -b layout-check-1 main`. `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/layout-check-1`. Scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/layout-check-1/`. Never push; never write into `D:/DDON_02030004` or `D:/ddon-data-s2`.

The explorer's `AGENTS.md` is binding (domain on bytes; layouts and rules cited by function; comments as the code is now; tests in `tests/` as rstest tables; no Python). Gate: `cargo xtask check`, then conformance: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo test --release --locked -p ddon-cli --test conformance -- --nocapture 2>&1 | rg '^conformance:'`.

## The rule from the code, not from the sample

`stage_layout.rs` already says `mSetInfoNeedNums` is "the records the load reserves per `SET_INFO_ALLOC` slot, kept as the file holds them; a file may hold records of a kind whose slot is 0". The docs (`D:/ddon-data-s2/docs/explanation/resources/stage-layouts.md`, "How the load builds it"): `rLayout::load` reads the 22 counts, allocates one shared buffer, and each record takes the next free object of its kind; the six kinds without a slot (`cSetInfoOmBadStatus`, `Block`, `Ex`, `OldDoor`, `OneWay`, `BreakTarget`) are created one at a time with `newInstance`. So the counts are **not** derived on write (the research's first idea): the game's files over-reserve and hold slotless kinds. The finding is a record of a slotted kind past its slot's reservation. Take the kind → slot mapping from `rLayout::load` (`rLayout.cpp`, `SET_INFO_ALLOC`), cited.

## Do

1. **Measure first** (conformance print over the 13,648 `.lot` (measured: `research/scripts/prep4-scene/counts.sh`)): per slot, the files whose records equal, fall below and exceed `need_nums[slot]`; the records of slotless kinds. Expected: none exceeds (the game would overflow); a file that does is named, and the rule is stated as the code shows it before any finding is raised.
2. **Layout findings** (domain, `crates/ddon-client/src/stage_layout/reserve.rs`): `SetInfos::reservation_findings() -> Vec<Finding { slot, kind, reserved, records }>` for each slot whose records exceed its reservation.
3. **Collision findings** (domain, `crates/ddon-client/src/collision/bounds.rs`): every triangle's vertices inside `TotalAABB`, inside its part's stored range and box, and inside the box of the BVH leaf that holds it (`cBVHCollision`'s `NodeQuad` child boxes, `collision/records.rs`). Measure first over the 3,350 `.sbc` that every unedited file passes (a tolerance only if the stored boxes are rounded: state it from the data). The recomputation itself is B38 MOD-BYTES-1's; this package detects and refuses.
4. **`check`** (`crates/ddon-cli/src/export.rs`'s `check`, through a findings hook per class rather than class names in the CLI): a document with a finding fails with the place in the document (`records[i]`, `mSetInfoNeedNums[slot]`, `parts[p].triangles[t]`) and what to do ("raise `mSetInfoNeedNums[n]` to N"; "the collision's boxes need rebuilding: not supported yet"). `import` refuses the same documents unless `--allow-stale` names the finding class (for B38's later rebuild), so a stale file is never written silently.
5. **Tests:** rstest tables over synthetic documents: a record within, at and one past its slot's reservation; a slotless kind; a moved vertex inside its leaf box (passes), outside its leaf box, outside `TotalAABB`; an unedited file (passes).

## Files

New `crates/ddon-client/src/stage_layout/reserve.rs`, new `crates/ddon-client/src/collision/bounds.rs`, `stage_layout.rs` and `collision.rs` (their `mod`/`pub use` lines), `crates/ddon-cli/src/export.rs` (`check` and `import`'s findings), `crates/ddon-cli/tests/check.rs` (rows), new `crates/ddon-client/tests/{layout_reserve,collision_bounds}.rs`, `crates/ddon-cli/tests/conformance/stage.rs` (the measurement lines), the README's `check` row.

## Done

- Step 1's and step 3's counts: 13,648 `.lot` and 3,350 `.sbc` unedited pass with no finding (or each exception named with its rule).
- **The research's two edits, reproduced in a test on stage 200's files:** `stage/st0200/lot/` `s00`'s document with one record added and `need_nums` not raised fails `check` naming the slot; `lb000_00_h00`'s vertex 0 at y + 1000 fails `check` naming the part and the box. The same edits with the count raised (the layout) pass.
- `cargo xtask check` green, and the handoff.

Hand back the tip; the coordinator reviews and merges.
