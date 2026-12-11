# Handoff: plan-REGIONS-MONTAGE-1 (037 B2094, plan-P6, rDDOModelMontage)

2026-12-04, about 09:10 to 10:30 local (about 1 h 20 of the 2 h 30 box). State: **done**.
rDDOModelMontage's byte region is now fields. The lead number moves by 0, as briefed;
plan-P6's count, **classes framed, moves 3 → 2**.

## The tip

- Lane `D:/ddon-client-explorer-wt/font-read-1`, branch `regions-montage-1`, made from main
  `c35d511`. Tip `a4bb01c`, two signed commits (`%G?` = `G`):

| Commit | What |
|---|---|
| `52903a1` | rDDOModelMontage: PARTS, mindex, MONTAGE, color, hide, se, body and expression are fields |
| `a4bb01c` | the schemas, regenerated (`cargo xtask schemas`) |

- Main moved to `592b9fa` (m-295-1) during the package. `git merge-tree --write-tree main HEAD`
  = `318e4deca67d4b52fa80428ee7335e566c34bc21`, no conflict.

## The layout, measured

`scripts/dmt_rule.py` (output `scripts/dmt_rule.out.txt`) checks every `.dmt` under
`D:/DDON_02030004/nativePC/rom` against one rule: `parts` at 0x50 (the 16-byte boundary after the
0x44-byte header), `mindex` (`montage_max` words) and `montage` (`montage_num` × 0x28) straight
after, `color` (`color_num * material_num` × 0x60) at the next 16-byte boundary, then `hide`
(`montage_max` words), `se`, `body` and `expression` (`montage_max` bytes each) straight after
one another, ending at the file's end.

- `rule ok 2038` of `files 2038`; no null offset.
- Every gap byte, `MONTAGE::dummy`, `COLOR_INFO`'s `specular` and `reflective` `w` words and its
  `padding` are zero in every file.
- Every non-null `mindex` entry points to a whole `MONTAGE` (3,720 null entries).
- The one file the earlier order count listed with `body` and `expression` before `hide` and
  `se` has `montage_max` 0. Its four tables are empty at one offset, so it follows the same rule.

## The fields

`crates/ddon-client/src/montage.rs`:

- **The header:** `parts_num`, `montage_num` and `montage_max` are computed from `parts`,
  `montages` and `mindex`. The eight offsets are computed from the layout above.
- **The tables:** `parts: Vec<Part>`, `mindex: Vec<Option<u32>>` (each entry is the number of
  the `MONTAGE` it points to), `montages: Vec<MontageRecord>` and `color: Vec<ColorInfo>`.
- **The per-entry tables:** `hide: Vec<u32>` (`HIDE_INFO` words), and `se`, `body` and
  `expression: Vec<u8>` (`SE_INFO::soundType`, and the `BODY_INFO` and `EXPRESSION_INFO` bytes).
- **What is refused:**
  - a file whose offset names another layout (`Unexpected`, by the offset's name);
  - a non-zero padding byte;
  - a `mindex` entry that points to no `MONTAGE` (`NO_MONTAGE`);
  - a trailing or missing byte.
- **What is not written:** `color` records of another number than `color_num * material_num`
  (`COLOR_COUNT`), and a `hide`, `se`, `body` or `expression` table of another length than
  `mindex` (`per_entry("hide")` and the others, by name).
- **Shared with rDDOModelMontageEm:** `MontageRecord`, `NO_MONTAGE`, the `mindex` reader and
  writer and the montage pick moved to `montage/parts.rs`. `montage_em` re-exports
  `MontageRecord` and `NO_MONTAGE`, and its schema changed only in `MontageRecord`'s
  description.
- `montage::color::ColorInfo` has its binary form: `specular`, `reflective`, `colormask1..3`,
  `index`, with `ColorInfo::new` and `color_mask()`.

### The three readers, moved onto the fields

- `montage/parts.rs`: `Tables`, `bytes_at`, `montage_at` and `parts()` are gone.
  `montage()`, `hide()` and `visible()` read the fields.
- `montage/color.rs`: `colors()` returns `Vec<&[ColorInfo]>`. `color_set()` returns
  `ColorChoice`, and `model_color()` reads the picked `MONTAGE`. None of them can fail any more.
- `crates/ddon-cli/src/model/colors.rs` (the glTF colours): `sets()` and `baked()` read
  `colors()`, `color` and `color_set()`. The warning "the colour sets do not read" is gone,
  since a file whose sets do not read is refused when it is read.
- The conformance rows' byte reads (`montage_color.rs`, `parts.rs`) read `montages`. The
  `parts` warning "hide block holds fewer than montage_max words" is gone: the read refuses
  such a file.

## Rows

- `crates/ddon-client/tests/montage.rs` (38 rows):
  - the round trip and the crossing to the PS4 layout, with no table, one of each and many;
  - the header's offsets for the one-of-each file (0x50, 0x5c, 0x60, 0x90, 0xf0, 0xf4,
    0xf5, 0xf6, end 0xf7);
  - 22 read refusals, one per offset out of place and one per malformed table;
  - 7 write refusals, among them **a table of another length than its count, refused by name**
    (`COLOR_COUNT`, `per_entry` for `hide`, `se`, `body` and `expression`);
  - the field table.
- `montage_color.rs` (20 rows), `montage_parts.rs` (32), `parts_display.rs` (27) and the CLI's
  `model_materials.rs` (38) now build their montages from the fields.
- **The fields of a named file:** the conformance rows `montage_color::` over Leo's six pieces
  and `parts::` over Leo's look 00. They read `colors()`, `color_set()`, `hide()` and
  `montages` from the named `.dmt` files, with the same sets, slots, parts and hide word
  (0xbd600) as before.

## Gates

| Gate | Result | Seconds |
|---|---|---|
| `cargo xtask check` | exit 0. The first run stopped at `schemas` (regenerated, `a4bb01c`). Coverage: workspace 87.8%, ddon-client 90.4%, ddon-cli 84.6% | 434 wall (schemas 3.9, lint 150.5, deny 10.6, coverage 264.4) |
| `cargo xtask conformance montage_color parts`, `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` | 3 passed, 2 milestone rows left | xtask's run 62.4, after a debug build of 3 min 17 s while other agents held the package cache |
| release `verify D:/DDON_02030004/nativePC/rom` | exit 0; `rDDOModelMontage class 2038 2038 2038 load-deep 0` | 138 |
| `npc export 5`, before (main `c35d511`'s release build) and after (tip) | same exit (0), same report line for line, and `diff -r` of the two output folders shows no difference (297 files, 12 glTF) | 19 before, 32 after |
| release build, before / after | exit 0 | 514 / 723 |
| clippy `--workspace --all-targets -D warnings`, `cargo fmt --check` | clean | |

The unfiltered `conformance` was not run.

## The lead line

- Before (main `c35d511`): `classes framed 3`.
- After (tip `a4bb01c`): `lead: classes read 285 of 291; classes writing back 285; files
  carried 0; classes framed 2`. The two left are rMaterial (14,122 files) and rMotionList
  (1,818 files).

No proposal. The two framed classes left are plan-P6's next ones.
