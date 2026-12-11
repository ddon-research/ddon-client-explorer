Slots: none.

# Brief: plan-LESSONS-1: the architecture and efficiency lessons of this repository's history, as a checklist so the explorer (and any new repository) repeats none of them (037 B25)

Role: researcher, plan-LESSONS-1. Time box: 60 minutes. Read only: write only your report under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/lessons-1/`.

IDA: none.

## Why

The user, 2026-11-30, after finding the explorer (`D:/ddon-client-explorer`) repeating mistakes this repository already corrected: crates split by topic instead of by domain-driven design and hexagonal architecture, development tooling inside product crates, whitebox tests in `src/`, comments about the reconstructor instead of the as-is state, flat per-class code with no shared abstractions, a hand-written schema though binrw was chosen, a Python script in a Rust repository, project-history research files in the product repository, a third-party crate vendored at source level, and `typos.toml` reintroduced though this repository dropped the typos check on 2026-11-29 (B1347, "Drop it entirely"). "Please run a researcher on our previous conversations and specs related to architecture and efficiency improvements and make sure we don't repeat the same mistakes we had here."

## Read

- **The user's rulings in this repository:** `rg -n 'the user, 20' AGENTS.md CLAUDE.md .claude/rules specs/*/tasks.md specs/*/spec.md specs/orchestration.md` and the decision records (`docs/explanation/architecture/`'s decisions pages, `specs/*/research/**/decisions*.md`). Each ruling that corrected an architecture, code-structure, test, tooling or efficiency practice.
- **The specs that reshaped the code:** `specs/034-rust-modernization/spec.md`, `specs/035-engineering-workflow/spec.md` and their retrospectives (`research/retro*`), `specs/efficiency-retrospectives/`, `specs/031-hybrid-reconstruction/research/retro-031/report.md`. Use `C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe section <file> --list` and print sections; never read a 100 KB file whole.
- **The previous conversations:** the coordinator's transcripts, `C:/Users/morph/.claude/projects/C--ddon-dwarf-reconstructor-rust/*.jsonl` (large: search them with `rg -n -m N` for the user's corrections: "I told you", "again", "why did you", "why is there", "makes no sense", "waste", "I already said", "remove", "drop it"), and the memory files beside them (`memory/*.md`, the feedback type).
- The explorer as it is (main 621bce9) and its `AGENTS.md`, to say which lessons it already breaks.

## Questions

1. **The catalogue:** each mistake this repository made and corrected, in architecture (crate boundaries, layering, ports, contracts, dev tooling placement), code structure (duplication, abstractions, file size, naming), tests (whitebox, integration versus unit, speed, flakes), tooling (Python ports, pinned tools, typos, scripts), process efficiency (gates, briefs, agents' waste), and writing (history and outside references in code and docs). Each row: the mistake, when and how it was found, the ruling (quoted, dated), and the rule it left (where it lives today).
2. **The explorer's breaches:** which of those rules the explorer breaks today, with the file.
3. **A bootstrap checklist** for a new repository started from this one's practices: what to copy (rules, lints, guards, the test rules, the writing contract, the architecture), what never to copy (dropped tools such as typos, retired patterns), and the questions a brief must answer before code is written.
4. **The coordinator's own lesson:** why the explorer's briefs let these through (they named "the repository's AGENTS.md" as the rule set, and the explorer's AGENTS.md lacked the rules), and what each brief for another repository must carry.

## Report

`research/lessons-1/report.md`: the catalogue table, the explorer's breaches, the bootstrap checklist, the brief checklist, and a summary of at most 300 words. EXPLORER-AUDIT-1 (the current code's findings) and EXPLORER-DESIGN-1 (the target design) run beside you: do not redo their work; your catalogue is the history they should not repeat.
