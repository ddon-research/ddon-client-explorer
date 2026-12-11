---
trigger: glob
description: "Rules for writing ast-grep, architecture-test, and xtask guards with planted spellings."
globs: "**/.ast-grep/**, **/xtask/src/architecture.rs, **/xtask/src/guards.rs, **/xtask/src/sizes.rs, **/xtask/tests/it/architecture.rs, **/clippy.toml, **/Cargo.toml"
---

# Writing a guard that holds

Every ast-grep rule, architecture rule, clippy limit, or xtask gate is verified with planted spellings so edge cases do not bypass it silently.

- **Plant every spelling in `.ast-grep/rule-tests/` (`invalid` and `valid`):**
  - aliases (`use std::process::Command as C`), renamed/glob imports (`use Key::*`), raw identifiers (`std::r#fs`), wrappers (`Option`, `Box`), and nested tuples;
  - macro token trees, multi-line attributes (`#[expect(..., reason = "...")]` wrapped by rustfmt), and inner attributes (`#![cfg(test)]`, `#![allow]`);
  - `== false` or parenthesized negations, multiple findings on one line, and module paths (`ops::Deref`).
  - Include near misses as `valid` cases so the rule does not false-positive.
- **No suppression comments:** never add `// ast-grep-ignore`. Exceptions stay in `.ast-grep/allow/<rule>.txt` with explicit reasons; `cargo xtask lint` fails both on new findings and on stale allowlist entries so allowlists only shrink.
- **Keep ast-grep rules self-contained:** put constraints inside each rule branch (`utils`, `has`, `all`) rather than relying on global metavariable filters across alternatives.
- **Enforce architecture boundaries (`xtask/tests/it/architecture.rs`):** every new workspace crate goes into `xtask/architecture/crates.tsv`, every heavy external dependency goes into `xtask/architecture/externals.tsv` and `deny.toml` (`wrappers`), and every new architecture rule ships with a planted-violation test row that fails it.
- **Maintain the 800-line ceiling:** split `.rs` files by concept before exceeding 800 lines (`xtask/src/sizes.rs`).
- **Verify fail-closed behavior:** before finalizing a new guard or architecture test, confirm via a temporary mutation that removing/inverting the guard makes the check fail, then restore cleanly.
