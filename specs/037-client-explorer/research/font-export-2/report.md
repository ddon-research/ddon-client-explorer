
FONT-EXPORT-2 (B1999) is done. The tip is `font-export-2` f6b9680 (2 commits, both signed G), on the font-read-1 lane `D:/ddon-client-explorer-wt/font-read-1`. `git merge-tree --write-tree main HEAD` is clean against main 188c7e5 (tree 5161a5c, exit 0). Nothing pushed.

**Gate:** the explorer's `cargo xtask check` with `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom` exited 0 on f6b9680. Every step passed: schemas, lint, deny, coverage (ddon-cli 81.0%) and conformance. Conformance took 2,652.7 s, most of it other suites. Log: `C:/ddon-dwarf-reconstructor-rust/.claude/worktrees/agent-af259714d8edd7952/target/scratch/font-export-2/check.log`.

**What it does:**
- `font export <bft> [<bft>] [--file N] [--pages] --out <dir>`, dispatched by the `.bft` extension, writes one BMFont: text `.fnt` and XML through a shared `bmfont::described`, 4 PNG pages of 1024×1024 per file (white, alpha = coverage×17), and `<name>.ddon.json`. The sidecar holds the class, version, each file's index and name, a SHA-256 of each page's coverage, the codes with no `id` (with slot and character), and the inferred `xadvance` and line.
- `font import` picks the browser path from the sidecar's `class` and writes each `.bft` into `--out`. It refuses, by name: an alpha that is not a multiple of 17 (page, x, y), a misplaced char, an `id` with no code in the files, a sidecar code away from its slot, a page count other than 4 per file, a file listed twice or past file 1, and an unknown version.

**Done counts (real files):**
- `fontjpn00.bft` and `fontjpn01.bft` come back byte-identical from both text and XML (conformance test), and from the release CLI.
- 7,482 `id`s + 575 sidecar codes = 8,057. The sidecar's 575 are 177 codes with no character and 398 that repeat an earlier code's character (396 characters); all 398 have the same glyph texels as that first code.
- **Encoding check:** `encoding_rs` 0.8 `SHIFT_JIS` (no-replacement decode) agrees with Python's cp932 on all 8,057 codes, 0 differ. Both give 7,880 one-character codes, 177 with none (166 in 0x8140-0x84be, 9 in 0x8740-0x879c, 2 in 0xed40-0xeefc), and 396 characters from 794 codes. `deny.toml` already allows BSD-3-Clause.
- **Canaries:** 'A' 0x41 (slot 32), あ 0x82a0 (439), 欺 0x8b5c (1436) and 治 0x8ea1 (2068) get `id`s. ⅰ 0xfa40 (7669) goes to the sidecar, because 0xeeef (slot 7655) decodes to ⅰ first in slot order, as the ruling says.
- **Picture check:** load-bmfont reads the text `.fnt` (7,482 chars, 8 pages); layout-bmfont-text drew "Aあ欺治ⅰ" correctly (`target/scratch/font-export-2/canaries.png`), consistent with `bft_decode.out.txt`'s ASCII art for A and あ.
- **Problem:** load-bmfont's XML parser (`parse-bmfont-xml`) reads only the first `<page>` of any multi-page XML, so drawing from the XML crashes. That bug is in the reader, not our file: bmfont_rs reads the XML identical to the text form.
- **Tests:** `crates/ddon-cli/tests/browser_fonts.rs` (28 rstest cases, about 4 s in debug, since each export handles 1024² pages), plus a browser row in `tests/conformance/font_export.rs`.

**Hooks and changes outside `font*`:**
- Workspace `Cargo.toml`: `encoding_rs = "0.8"` with its licence comment.
- Workspace `Cargo.toml`: `[profile.dev.package.*] opt-level = 3` for sha2, png, fdeflate, miniz_oxide, crc32fast, simd-adler32 and image. Measured on one font file: export went from 459 ms to 141 ms and import from 169 ms to 119 ms; the coverage loop rewrites in `pages.rs` also contributed.
- The README rows and one line of help text in `lib.rs`.

**Files:** new `crates/ddon-cli/src/font/browser.rs`; extended `font.rs` (`ExportArgs.inputs` is now a Vec, `--file`, `--pages`, new FontError variants), `font/bmfont.rs`, `font/pages.rs` and `font/sidecar.rs`.

Scratch (comparison script, real export, picture): `C:/ddon-dwarf-reconstructor-rust/.claude/worktrees/agent-af259714d8edd7952/target/scratch/font-export-2/`.
