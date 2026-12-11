
Summary (five lines):
1. The catalogue has 44 corrections this repository made and kept as rules. Each row gives the date, the quoted ruling and where the rule lives today.
2. The explorer (D:/ddon-client-explorer, main 621bce9) breaks 17 of those rules. Every breach is measured and names its file.
3. The root cause is the briefs. E0 told the agent to copy `typos` and the stable toolchain and to take the topic crate list, and every later brief named an explorer AGENTS.md that has no Architecture or Writing section.
4. One rule conflicts with this repository's own practice. The user wants tests in `tests/`, but this repository keeps `#[cfg(test)]` modules in 574 `src` files (387 `tests*.rs`) against 377 files in `tests/`. EXPLORER-DESIGN-1 has to decide it explicitly.
5. The bootstrap and brief checklists below carry the rules in full, so a new repository's brief needs no other file.

The coordinator's mid-task order is done. `lessons-1/scripts/user-strings.raw.txt` is deleted, `corrections.txt` is moved to `target/scratch/lessons-1/`, and both scripts now write there. This report quotes only the user's corrections it cites.

# LESSONS-1: what this repository corrected, and what the explorer repeats (037 B25)

## Summary (300 words max)

From 2026-10-08 to 2026-11-30 the user corrected this repository's practices about 44 times in six areas:
- **Architecture:** one responsibility per crate; hexagonal ports and contract types; development tooling beside the product, never in it.
- **Code structure:** shared abstractions with DRY where sensible; 800 lines per file, split by concept; never duplicate an existing tool; never rule a workaround when the real form is known.
- **Tests:** outcomes through public entries; unit tests with fakes over integration; no flakes, sleeps or eager checks; no end-to-end run per change.
- **Tooling:** Rust, not Python; obsolete scripts deleted, since git keeps the history; typos dropped; no exact pins.
- **Process:** bundled briefs; merge, then test once; mechanisms instead of instructions.
- **Writing:** as-is state only; no history, task ids or internals in docs or code; Diátaxis and arc42 on zensical.

The explorer repeats 17 of these: a topic crate split, `docs_check` in the CLI crate, 22 `tests*.rs` files inside `src/`, 43 lines in 30 files naming the reconstructor or its harness, 46 per-class `MAGIC`/`VERSION` constants with no trait in `ddon-schema`, no binrw in `ddon-schema` though the scope chose binrw, a Python generator, `docs/research/`, a vendored crate, `typos.toml`, and a README that holds phase ids and status with no docs site behind it.

The coordinator's briefs caused most of it:
- E0, on 2026-11-28, said to carry over "`typos` config" and the "stable channel", took the scope's topic crates, and asked for an AGENTS.md that is "short … generic rules (Rust, tests, evidence, the libraries rule, shell tools)". So the architecture, writing and repository-hygiene rules were never written there.
- Every later brief said "The repository's `AGENTS.md` is the rule set" and "the architecture and engineering practices are the reconstructor's, as the explorer's AGENTS.md states them": they pointed to a file that lacked those rules.
- Briefs dated 2026-11-30 still say "target/tools/bin first on PATH for typos", a day after typos was dropped.

A brief for another repository must carry the rules themselves, quoted in full, or a bootstrap package must write them into that repository's AGENTS.md first.

## How this was measured

- **Rulings:** `rg -n 'the user, 20'` over AGENTS.md, CLAUDE.md, `.claude/rules`, `specs/orchestration.md` and `specs/*/spec.md`. Also read: the 025, 034 and 035 spec sections, `specs/025-architecture-separation/decisions.md`, retro-031 R7 and I2, 035's spec-end expansion, `test-census-2.md` §4, and the 037 briefs.
- **Memory:** 18 feedback files read whole.
- **Transcripts** (11 `*.jsonl` files, 6.1 GiB):
  - `scripts/extract.sh` used rg to pull the string-content user messages: 13,172 lines.
  - `scripts/filter.py` dropped hook feedback, notifications and agent messages, leaving 1,112 user messages (743 unique). It kept the 76 that hold both a correction word and a topic word; their text is in `target/scratch/lessons-1/corrections.txt`, outside `specs/`.
  - `scripts/dates.sh` dated 21 of the quotes from the same transcript line's `timestamp`: `scripts/dates.out.tsv`.
- **Explorer counts:** rg and fd on D:/ddon-client-explorer at main 621bce9. The commands are in the breaches table.

## 1. The catalogue

| # | Mistake | Found (when, how) | Ruling (quoted, dated) | Rule left, where today |
|---|---|---|---|---|
| **Architecture** |||||
| A1 | The engine lived inside the CLI crate: 105,011 of the CLI's 118,497 `src` lines | 025 planning, 2026-10-10 (spec 025 US2) | User decision D1, 2026-10-10: "(a), `reconstructor-grade` for the engine and `reconstructor-harness`"; D11: a `reconstructor-domain` crate | AGENTS.md "Architecture" (the crate list, each crate's no-I/O rules, `forbid(unsafe_code)`); the layer test in `crates/reconstructor-core/tests/core/architecture_test/` |
| A2 | Components shared internals: a Python test grepped the CLI's Rust source for an enum's spelling (B279) | 2026-11-16, in a test review | "This is what hexagonal domain driven design prevents with clean ports … even if in Rust they can share an enum, is that really clean? Our crates should work independently of each other … that is just bad practices." (2026-11-16) | `reconstructor-contracts` with JSON Schemas (AGENTS.md crate list); memory `clean-ports-between-crates`; plan-ARCH-PORTS-1 (B280) |
| A3 | A trait used as a port for an oracle tool with one implementation | (provenance not traced) | (not found as a dated quote) | AGENTS.md "Signatures and types": a port needs two real implementations or a needed inversion |
| A4 | Development tooling (hooks, orchestration) written as Python scripts beside the product | 2026-10-23, hooks at 70-117 ms a call | The user ruled the port to Rust on 2026-10-23 (memory `rust-tooling-port`) | `tools/ddon-harness-orchestration` and `cargo xtask`; AGENTS.md "The development tools, beside the product" |
| A5 | A development check inside a product crate | 2026-11-30, in the explorer | "why is something like docs_check inside of a logical content crate? Why are you not upholding our separation of concerns architectural patterns? This should be in some tools crate." (2026-11-30T22:06) | memory `explorer-follows-repo-practices` (not yet in any explorer file) |
| A6 | A crate per topic | 2026-11-30, in the explorer | A separate `ddon-container` crate "makes zero sense": at most a module or folder; a crate boundary needs a reason (memory, 2026-11-30) | memory `explorer-follows-repo-practices` |
| A7 | Hand-written formats, hashes and algorithms | 025 era | "Use libraries" (the user, 2026-10-12) | AGENTS.md "Use libraries"; `cargo deny` |
| **Code structure** |||||
| C1 | Boilerplate and duplication | 025 W4b | "the goal is shared abstractions and patterns that reduce boilerplate, DRY where sensible; code lines fall organically and are measured and reported, never gated" (the user, 2026-10-12; 025 spec.md:309) | spec 028 (idioms and patterns); AGENTS.md "Size and structure" |
| C2 | Files over 500 lines, and `#[path]` | 025 D2, 2026-10-10 | "O2, 800 physical lines per file with `#[path]` banned" (2026-10-10) | xtask's pins; AGENTS.md "Guards"; split by concept, never by position |
| C3 | A line-count target (035 SC7) | 2026-11-17, plan review | "I never mentioned any SLOC limits. I just said remove useless, dead code and port things to Rust while keeping everything fast and complexity low." (2026-11-17) | 035 spec "Criteria of the expansion"; memory `no-sloc-targets` |
| C4 | Duplicating an existing tool | 2026-11-15 (Cx6), 2026-11-26 (`dis`), 2026-11-28 (LLM-SPEND-9/10) | "Why did Cx6 create a new quota script? I thought we had a feature for checking that already." (2026-11-15); "We shouldn't just add any random tool expansion." (2026-11-26) | AGENTS.md "Size and structure: find the existing one … and extend it"; retro-031 R7 class 3 and I2 (it broke while it was only an instruction) |
| C5 | A string heuristic that "works" hid a model bug (the `Mt*` partition rule) | 020s era (not dated) | (not traced) | AGENTS.md "Evidence rules" |
| C6 | A workaround spelling chosen when the real form was known | 2026-10-26 (D-S1b) | "The intent is clear, but the execution is awful." (2026-10-26) | memory `source-like-spelling`: "Never rule a workaround when the real form is known and buildable" |
| C7 | Typed identities, wide tuples and bool literals | 025 to 029 | (several rulings) | AGENTS.md "DWARF identities keep their types" and "Signatures and types"; `.ast-grep/rules/` (`no-wide-tuple-parameter`, `no-address-default`) |
| **Tests** |||||
| T1 | An overengineered tool test: `cleanup_test.py`, 28 mutation passes, 1,313 s | 2026-11-15, train 477 | "Is the cleanup test always going to be that slow? That is severely overengineered for a tool's test suite." (2026-11-15) | AGENTS.md "Tests" (speed; no mutation passes in a gate); memory `outcome-tests-only` |
| T2 | Flaky tests, real clocks and real I/O | 2026-11-15 | "make sure we have no tests that have race conditions or are flaky in any way"; "You would usually work with mocks for such cases and avoid any I/O or real clocks on unit level" (2026-11-15) | AGENTS.md "Tests" (Deterministic; Unit over integration); ast-grep `no-sleep-in-test`, `no-wall-clock-assert-in-test`, `no-env-mutation`, `no-fixed-temp-in-test`, `no-bare-tempfile` |
| T3 | Real process spawns in tests | 2026-11-20 | "But why are we not mocking the process calls, why do we have to spawn real tools? What is the value of that?" (2026-11-20T23:25) | 035 SC10 (`// Kept:` names the one behaviour a spawn alone proves) |
| T4 | Integration and end-to-end runs on every change | 2026-11-29 | "You are essentially running a full e2e test on every train … reserved for major progress milestones"; "I thought we established that we favor unit tests and mock and contract tests over integration tests." (2026-11-29T07:32) | memory `e2e-only-at-milestones`; GATE-TIER-1 (B1382); TEST-AUDIT-1 (B1383) |
| T5 | Checks that no change needed | 2026-10-18, 2026-11-07, 2026-11-15 | "I thought we agreed on using delta-aware processes" (2026-10-18); "If out of a 1000 files we change 1 file, why would we re-render everything?" (2026-11-07); "Why are tests running corpus checks? They don't edit any logic." (2026-11-15) | `cargo xtask changes`, `ci --since` (AGENTS.md "Commands") |
| T6 | Whitebox tests: items widened to `pub` for tests | 035 census | "Never widen an item to `pub` only so a test can reach it" (memory, 2026-11-16) | AGENTS.md "Behaviour, not structure"; `test-census-2.md` §4 (a test inside `mod tests` that calls only module API is not whitebox) |
| T7 | Tests inside `src/` | 2026-11-30, in the explorer | "What happened to separating tests from source code? Why are there tests macro'd inside - is this how Rust works or your own pattern?" (2026-11-30T22:13) | Memory only: "from the crate's `tests/` directory". **Conflicts with this repository today:** 574 `src` files with `#[cfg(test)]`, 387 `src/**/tests*.rs`, 377 files in `tests/` |
| T8 | Eager checks without a present use | 2026-11-07 | "We have to stop eagerly testing things in advance without any use." (2026-11-07) | memory `no-eager-testing` |
| T9 | CI on two platforms | 2026-10-11 | "Why are we running tests on both ubuntu and windows? This seems overkill to me and like wasted time." (2026-10-11T18:29) | memory `github-actions-free-tier`; `.claude/rules/github-actions.md` |
| **Tooling** |||||
| O1 | New tooling written in Python | 2026-10-24, 2026-11-17 | "Why did you create lanes in Python instead of Rust?" (2026-10-24T10:19); "Why are these kept in Python 'item.py, section.py and train_classify.py.'?" (2026-11-17T07:02) | 035 SC7 and its list of Python kept on purpose (the API SDK route, idalib only); memory `rust-tooling-port` |
| O2 | Obsolete scripts kept as an archive | 2026-10-23 | "Please remove the script yourself. In general, I hope we don't retain obsolete archived spec-specific or report-specific tools and scripts we do not use after a spec is done. Git is there for the history." (2026-10-23T12:18) | memory `judge-leftovers`; the spec-end cleanup |
| O3 | typos | 2026-11-29: 85 commits since 10-01 that only added exceptions, and no catch on record | "Drop it entirely" (2026-11-29, B1347, train 693) | `specs/031-hybrid-reconstruction/research/briefs/typos-drop-1.md`. No `typos.toml` here |
| O4 | Exact version pins | 2026-10-08, 2026-11-15 | "Why are we pinning the version? We should always just go for the newest Rust version." (2026-10-08T14:54); "Can we stop constantly pinning all our dependencies? I rather deal with breaking changes than be behind on updates." (2026-11-15) | memories `no-exact-pins` and `latest-stable-versions`; the Rust toolchain on a dated nightly ("Let's switch to the nightly toolchains", 2026-11-29); `cargo xtask update` |
| O5 | Fuzzy instructions where a mechanism fits | 2026-10-16 | "Let's make sure we are using 'everything as code' as a principle." (2026-10-16) | memory `deterministic-over-instructions` |
| O6 | A third-party crate vendored at source level | 2026-11-30, in the explorer | "Why do you not fork it separately in GitHub and apply your patch there and add it as a dependency that way? I don't like the tight coupling on source level" (2026-11-30T22:16) | memory `explorer-follows-repo-practices` |
| O7 | A Python script in a Rust repository | 2026-11-30, in the explorer | "I also have no idea why the scripts folder exists and why it's in Python" (2026-11-30T22:16) | same memory |
| **Process** |||||
| P1 | Small packages, each paying its own gates | 2026-11-15 | "a lot of it comes from you cutting things in such small chunks … Can you not bundle more changes up in one brief?" (2026-11-15) | memory `bundle-briefs` |
| P2 | Re-verifying each branch before merging | 2026-11-28 | "When I as a human developer want to merge a few branches, I trust their own individual test results, merge everything and then re-run tests. Fail fast, fix fast." (date not measured) | memories `merge-then-test` and `merge-at-once-gate-later` |
| P3 | Long checks run in the foreground | 2026-11-28 | "Why are you always running the client docs check in the foreground? … unavailable to me for almost 10min." (2026-11-28T17:16) | memory `long-checks-in-background` |
| P4 | Task-specific text in AGENTS.md | 2026-10-14 | "this file by convention should focus on important generic agent instructions … if we were to run multiple agents, they would inherit these task-specific instructions" (2026-10-14T17:21) | memory `agents-md-generic-only` |
| P5 | Goal drift into benchmarking | 2026-10-20s | "benchmarking is not the goal … we just waste time with benchmarking things for no reason" | memory `codex-after-agy` |
| P6 | Reviews spending time on theoretical issues | 2026-10-17 (029 C-18) | "Is this really worth it? Is it overly cautious?" (2026-10-17) | memory `lean-evidence-driven-work` |
| P7 | Step durations not tracked | 2026-11-16 | "keep track of how long our process steps take going forward" (2026-11-16T06:52) | memory `track-step-times` |
| **Writing** |||||
| W1 | History and status in docs | 2026-10-17 | "we shouldn't have obsolete references or historic references or status reports that provide no value … best practices on writing architectural documentation esp. in arc42-style and Diataxis" (2026-10-17T10:46) | `docs/reference/documentation-style.md` (the writing contract); `.claude/rules/docs.md`; `docs/how-to/write-documentation.md` |
| W2 | Internals leaking into docs | 2026-11-28 | "This should not happen. We don't want to leak such technical/organizational internals into our docs." (2026-11-28T20:54) | memory `client-docs-depth` |
| W3 | Goldens in prose | 2026-10-17 | "No goldens in the docs" (`docs-check` refuses them) | `.claude/rules/docs.md` |
| W4 | Generated-only docs | 2026-11-28 | "I want you as an LLM to properly audit and generate documents and don't want to have custom export logic take over." (2026-11-28T14:18) | memory `docs-three-homes` |
| W5 | The docs framework | 2026-11-28 | zensical with Diátaxis and arc42, also for ddon-data-s2 ("Apply diataxis and arc42 best practices", 2026-11-28) | `zensical.toml`; `docs/` in Diátaxis, arc42 under `docs/explanation/architecture/` |
| W6 | Outside references in code comments | 2026-11-30, in the explorer | "Just document the as-is state without referencing outside 'witnesses' - this is bad writing." (2026-11-30T22:06) | memory `explorer-follows-repo-practices` |
| W7 | A README holding task ids and status history | 2026-11-30 (the user, relayed by the coordinator) | README is a short entry point; never task ids such as E5B or E5C | the same memory; `.claude/rules/docs.md` (one Diátaxis purpose per page) |

## 2. The explorer's breaches (main 621bce9)

| Rule | Breach and file | Measured |
|---|---|---|
| A6, domain-driven and hexagonal crates | `Cargo.toml` members: `ddon-schema`, `ddon-container`, `ddon-explorer`, `ddon-cli`, split by topic. The schema crate has no ports; I/O sits in the CLI and explorer | 4 product crates plus xtask |
| A5, tooling out of product crates | `crates/ddon-cli/src/docs_check{.rs,/diff.rs,/pages.rs,/sources.rs,/tests.rs,/tests_read.rs}`, wired as the `DocsCheck` subcommand (`crates/ddon-cli/src/lib.rs:18,62,157`) | 6 files. The workspace also takes `pulldown-cmark` and `regex` for it |
| T7, tests outside `src` | `crates/ddon-schema/src/*/tests.rs` (17 such files), `crates/ddon-cli/src/docs_check/tests*.rs`, `xtask/src/tbl2/tests*.rs` | 22 `tests*.rs` files in `src`; 37 `src` files with `#[cfg(test)]` |
| C1, shared abstractions | `ddon-schema` has no trait. Each class defines `MAGIC`/`VERSION` constants and free `read`/`write` functions (for example `crates/ddon-schema/src/motion_list.rs`) | 46 `MAGIC`/`VERSION` constants in 24 files; 48 `pub fn read`/`write` in 24 files; 0 traits |
| C6 and A7, binrw chosen but not used | The scope table in `explorer-scope-0/scope.md` lists binrw 0.15.2 for the schema. `crates/ddon-schema/Cargo.toml` has no binrw: the readers are hand-written | 0 binrw mentions in `ddon-schema`, `ddon-explorer` and `ddon-cli`; 17 in `ddon-container` |
| W6, outside references | For example `crates/ddon-container/src/cipher_key.rs:3-4` ("reconstructor's harness … the user ruled on embedding it on 2026-11-28"), `crates/ddon-schema/src/pc32.rs:6-7`, `xfs.rs:7-8,36,81,96,111`, `lib.rs:22`, `crates/ddon-cli/src/lib.rs:60`, `xtask/src/tbl2/source.rs:1` | 43 lines in 30 files match reconstruct, harness, translator, golden or witness |
| W6 and W7, task ids in code | `crates/ddon-schema/src/catalog.rs:76`, `lib.rs:3,27`, `effect_list.rs:17` ("037 E3F-BYTES"), `pc32.rs:1`, `pc32/motion.rs:49`, `crates/ddon-explorer/src/lib.rs:5`, `crates/ddon-cli/tests/conformance.rs:23-24` | 7 files |
| W7, README | `README.md`: "What works today: … (E1), … (E2), rTexture (E5), the first E3 classes, … (E5B) and `sound` (E5C)", plus counts and a "Planned, in this order of phases" block | 5 phase-id hits; most of the page is status |
| W1 and W5, docs site | No `zensical.toml`, no Diátaxis tree, no arc42. `docs/` holds only `docs/research/` | 0 docs pages |
| O2, history in the product repository | `docs/research/e4/disagreements.md` (625 lines), `recompression.md` (32), `kept-streams.tsv`, `verify-recompress.tsv` | 4 files |
| O7 and O1, Python | `scripts/dti_table.py` writes `crates/ddon-explorer/src/dti_table.rs` from a Markdown table by regex | 1 script |
| O6, vendored crate | `vendor/zlib-bitexact-rs/` (5 `.rs` files), as a path dependency in `Cargo.toml` | 1 crate |
| O3, typos | `typos.toml`; typos in `.github/workflows/ci.yml:41,44`; `AGENTS.md` tells agents to install `typos-cli`; README; and the latest commit 621bce9: "chore: typos knows …'s DWARF spelling pading" | the same exception treadmill B1347 measured |
| P4 and the briefs, AGENTS.md coverage | `AGENTS.md` has Commands, Rust, Tests, Evidence and Shell tools: no Architecture, Writing or repository-hygiene section | 0 of A1-A7, W1-W7 or O2/O6/O7 written there |
| A2 and C5, cross-component text | `xtask/src/tbl2/` generates `crates/ddon-schema/src/tbl2/classes.rs` (1,908 lines, exempt from the pin) by regex over the reconstruction's C++ "by their shapes" (`Cargo.toml` comment). `docs_check` reads header declarations by regex | Lead only, not a written rule breach: reading another component's source text is what A2 forbade |
| T9, CI platforms | `ci.yml`: an MSVC job and a GNU build job, both on `windows-latest` | Question only: the GNU job only builds |
| O4, toolchain | `rust-toolchain.toml` `channel = "stable"`, where this repository runs a dated nightly since 2026-11-29 | Question: whether the nightly ruling extends to the explorer is not on record |

## 3. Bootstrap checklist for a new repository

**Copy, adapted:**
1. **AGENTS.md with every section:** Architecture, Code structure, Tests, Tooling, Writing, Evidence, Shell tools. Use this repository's wording for: the crate rules (domain without I/O, adapters at the edge, a boundary needs a reason, contracts for exchanged formats); "Signatures and types"; "Size and structure"; "Use libraries"; Tests (all seven bullets); and the writing contract (as-is state, no history, task ids, internals or outside project references in code, comments or docs).
2. **Architecture:** one domain library with formats as modules, plus adapter crates (file system, CLI, later GUI). Development checks go in `xtask` or `tools/*` only. Add an architecture test that fixes the allowed crate edges and forbids `std::fs` in the domain, copied in idea from `crates/reconstructor-core/tests/core/architecture_test/`.
3. **Shared abstractions from day one:** a trait for what every resource shares (magic, version, layout-generic read and write as associated constants and methods), and binrw derives for the schema. ddon-extractor's architecture is the reference, in Rust idioms.
4. **Lints and guards:** `[workspace.lints]` with reasons; clippy at `-D warnings` with `#[expect(…, reason)]`; the 800-line pin with `#[path]` banned; the test ast-grep rules (`no-sleep-in-test`, `no-wall-clock-assert-in-test`, `no-env-mutation`, `no-fixed-temp-in-test`, `no-bare-tempfile`, `no-wide-tuple-parameter`); `cargo deny`; coverage at 80% per crate.
5. **Tests:** outcome tests through the public API, rstest case tables, fakes for I/O, process and clock, one integration test per behaviour that needs the real thing. Settle the placement first: the user asked for the crate's `tests/` directory, which is stricter than this repository's `test-census-2.md` reading.
6. **Docs:** `zensical.toml`; `docs/` in Diátaxis with arc42 under `docs/explanation/architecture/`; the writing contract (`docs/reference/documentation-style.md`, `docs/how-to/write-documentation.md`); a README that says what the project is and how to start, and nothing more.
7. **Dependencies:** no exact pins, lockfile refreshed by an `update` command, newest stable releases. Patched third-party code goes in a GitHub fork named as a git dependency.

**Never copy:**
- typos (B1347);
- Python helpers or generators: use xtask;
- `docs/research/` or any project-history folder: research stays in the coordinating repository's `specs/`;
- receipts, trains, corpus, goldens or orchestration;
- mutation passes in gates;
- line-count targets;
- a second CI platform without a need;
- vendored sources;
- generated docs.

**Questions a brief must answer before code is written:**
1. Which crate, by domain role (domain, port, adapter, tool), owns each new type? Why a new crate rather than a module?
2. What do the resources share (trait, generic, derive)? Which library describes the format (binrw)?
3. Where do the tests live? Which public entry do they drive? What are the case-table classes?
4. Which comment and doc texts describe the as-is state? Does any line name another project, a task id or how a fact was found?
5. Does any file belong in the coordinating repository instead: research, history, a script?
6. Is the dependency patched? Then where is the fork?

## 4. The coordinator's lesson, and what each brief must carry

**Why these got through:**
- **E0 on 2026-11-28 encoded several of the mistakes:**
  - it asked to carry over "`typos` config" and the "stable channel";
  - it took the scope's crate list (`ddon-schema`, `ddon-container`, `ddon-explorer`, `ddon-cli`);
  - it limited AGENTS.md to "short … generic rules (Rust, tests, evidence, the libraries rule, shell tools)", which left out architecture and writing;
  - it asked for a README "saying plainly what works today", which invited the status list.
- **Later briefs (E1-E5C, E3A-E3G, E4-E4C):** all say "The repository's `AGENTS.md` is the rule set". Some add "the architecture and engineering practices are the reconstructor's, as the explorer's AGENTS.md states them", but that file never stated them.
- **typos survived its own drop:** E3E, E3F, E3G and E4C, briefed on 2026-11-30, say "target/tools/bin first on PATH for typos", after typos was dropped here on 2026-11-29.
- **No review before merging:** no explorer branch got a read of its changed files, so prose like "the third witness" and the in-`src` tests landed unseen. Retro-031 I2 already showed that rules held only as instructions break; this is the same mechanism across repositories.

**Each brief for another repository must carry:**
1. The rules quoted whole: architecture, tests, writing and hygiene, in this report's §3 wording. Never "the repository's AGENTS.md" until a bootstrap package has written those rules into it and the coordinator has checked that.
2. A list of what this repository dropped or retired (typos, Python helpers, research folders, vendoring, pins), re-read on each brief against the newest rulings.
3. The answers to §3's six questions for the package's scope.
4. A merge check: the coordinator reads one changed file of each branch for those rules (memory `explorer-follows-repo-practices`). Better still is a mechanism in the explorer itself, such as an architecture test and an ast-grep rule against outside-project words in comments, rather than a brief line (memory `deterministic-over-instructions`).

## Not verified

- **No dated quote found:** the A3 port rule and the C5 heuristic rule.
- **Date not measured:** the P2 merge quote, and the request that started spec 028.
- **Whether the nightly toolchain ruling (2026-11-29) and the "two platforms" ruling (2026-10-11) extend to the explorer:** not on record.
- **The test-placement conflict (T7):** whether the user's 2026-11-30 question means "move every unit test to `tests/`" or "no whitebox tests in `src`" is not settled by any ruling. This repository keeps 574 `src` files with `#[cfg(test)]`.
- **The explorer's breaches** are from text search at 621bce9; EXPLORER-AUDIT-1 owns the code-level findings.

## Files

- Scripts and dated quotes:
  - `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/lessons-1/scripts/extract.sh`
  - `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/lessons-1/scripts/filter.py`
  - `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/lessons-1/scripts/dates.sh`
  - `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/lessons-1/scripts/dates.out.tsv`
- Raw extracts, outside `specs/` (gitignored target): `C:/ddon-dwarf-reconstructor-rust/target/scratch/lessons-1/corrections.txt`. The raw dump that held the key-shaped prefix is deleted.
