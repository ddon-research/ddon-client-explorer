# Wave 6 Adversarial Review (`WAVE6-REV-050`)

- **Ref:** uncommitted working tree on `main` (`.agents/`, `AGENTS.md`, `specs/050-complete-shader-mapping/{spec,plan,tasks}.md`)
- **Verdict:** `findings (3 block, 5 route)`
- **Baseline suite:** `python -X utf8 -I .agents/scripts/test_agy_hook_bridge.py -v` -> `Ran 17 tests in 0.046s — OK`

## Premise Check

Wave 6 refactors `AGENTS.md`, removes the 4 unused `*-ida` agent duplicates and `ddon-backlog-revalidate`, rewrites the 6 kept `.agents/agents/*.md` and 3 skills, adds 4 skills (`ddon-wave-close`, `ddon-ida-audit`, `ddon-docs-sync`, `ddon-enrich-format`), loosens/tightens `.agents/scripts/agy_hook_bridge.py` (`VALID_ROLES`, `_default_spec_code`, `_rg_targets_single_file`, `fd -d 1`, `<= 8_192`-byte logs, `rm -f`/`rm -rf` denial, `handle_pre_read` reconstructor guard), widens `BARE_SPEC_RE` in `.agents/scripts/agy_telemetry.py` to `024`–`099`, and adds `.agents/scripts/test_agy_hook_bridge.py`.

## Findings

### F1 — **block** — `_active_spec_codes()` ignores bare 3-digit codes like live `["050"]`, and `_infer_spec_and_pkg()` crashes on empty `specs/`

- **Location:** `.agents/scripts/agy_hook_bridge.py:181-225`, `.specify/active-specs.json:1`, `.agents/skills/ddon-coordinate/SKILL.md:11`
- **Detail:** Live `.specify/active-specs.json` is `["050"]`, and `ddon-coordinate/SKILL.md:11` instructs coordinators to store bare numbers (`["051"]`, reset to `[]` on close). However `_active_spec_codes()` matches entries with `SPEC_DIR_RE` (`^(\d{3})-(.+)$`), which requires a `-slug` suffix, so it returns `[]` for `["050"]` or `["042"]` and silently falls back to `max(_local_spec_codes())`. In addition, removing `or {"037"}` from `_local_spec_codes()` left `codes[-1]` unguarded on line 224, which raises `IndexError` when `specs/` has no `NNN-*` directory (silently swallowed inside `record_session_event`).
- **Reproduction:**
  ```text
  active-specs.json=[]              -> _active_spec_codes()=[] _default_spec_code()=050 _infer=('050', None)
  active-specs.json=["050"]         -> _active_spec_codes()=[] _default_spec_code()=050 _infer=('050', None)
  active-specs.json=["042"]         -> _active_spec_codes()=[] _default_spec_code()=050 _infer=('050', None)
  active-specs.json=["042-old"]     -> _active_spec_codes()=['042'] _default_spec_code()=042 _infer=('042', None)
  empty specs/ -> _default=000 _infer RAISED IndexError: list index out of range
  ```
- **Proposed fix:** In `_active_spec_codes()`, accept both bare `^\d{3}$` and `SPEC_DIR_RE`. In `_infer_spec_and_pkg()`, replace `spec = active[0] if active else codes[-1]` with `spec = active[0] if active else (codes[-1] if codes else _default_spec_code())`. Add unit tests covering `[]`, `["042"]`, `["042-old"]`, and empty `specs/`.

### F2 — **block** — `rm -f` / `rm -rf` guard uses quote-blind regex splitting and misses common bypasses

- **Location:** `.agents/scripts/agy_hook_bridge.py:1042-1047`
- **Detail:** `handle_pre_efficiency_command` splits on `re.split(r"[;&|\n]+", surface)` instead of `_split_shell_segments(surface)` and matches only `^rm(?:\.exe)?\s+-[A-Za-z]*[rf]`. Quoted strings containing `; rm -f` or `\nrm -f` trigger false-positive denials, while `rm -v -f`, `rm --force`, `rm --recursive`, `rm a -f`, and subshell-wrapped `bash -c`/`cmd /c`/`pwsh -c` calls bypass both `handle_pre_efficiency_command` and `handle_pre_run_command`.
- **Reproduction:**
  ```text
  eff=deny  run=allow | echo "a; rm -f b" (quoted!)
  eff=deny  run=allow | git commit -S -m "fix:\nrm -f blocked"
  eff=allow run=allow | rm -v -f a
  eff=allow run=allow | rm --force a
  eff=allow run=allow | rm --recursive dir
  eff=allow run=allow | rm a -f
  eff=allow run=allow | bash -c "rm -rf target/tmp"
  eff=allow run=allow | bash -c "rm -f a.txt"
  eff=allow run=allow | cmd /c "rm -rf target/tmp"
  eff=allow run=allow | pwsh -c "rm -rf target/tmp"
  ```
- **Proposed fix:** Iterate `_split_shell_segments(surface)` (quote-aware), tokenize segments starting with `rm` / `rm.exe` via `shlex.split`, and deny if any flag token before `--` is `--force`, `--recursive`, or a short flag containing `r` or `f`. Optionally unwrap `bash -c` / `pwsh -c` / `cmd /c` payloads into the same check. Add unit tests for both false positives and bypasses.

### F3 — **block** — `ddon-docs-sync/SKILL.md` gives an unstamped draw.io export command that fails `cargo xtask site`

- **Location:** `.agents/skills/ddon-docs-sync/SKILL.md:13`
- **Detail:** Step 3 instructs: `C:\Program Files\draw.io\draw.io.exe --export --format svg --output <svg> <drawio>`. `xtask/src/site/drawio.rs` requires the SVG to be exported with `draw.io -x -f svg -t --theme auto --embed-svg-fonts false <name>.drawio` **and** stamped with the LF-normalized source SHA-256 on the SVG root. Running raw `draw.io.exe --export` produces an SVG that `cargo xtask site` rejects with `has no ... stamp (run bash tools/docs/check.sh --export)`.
- **Evidence:** `xtask/src/site/drawio.rs` (checked via `rg`) and `tools/docs/check.sh:48-50`.
- **Proposed fix:** Update step 3 to run `bash tools/docs/check.sh --export` (or `cargo xtask site --export "C:/Program Files/draw.io/draw.io.exe"`).

### F4 — **route** — `_rg_targets_single_file` splits inside quotes and misses attached `-e`/`-f` forms

- **Location:** `.agents/scripts/agy_hook_bridge.py:993-1034`
- **Detail:** Because it uses `re.split(r"[;&|\n]+", surface)` instead of `_split_shell_segments(surface)`, any single-file regex containing `|` or `;` is split mid-pattern and denied. Attached pattern flags (`-e=pat`, `-f=file`, `-efoo`, `-f<file>`) are also not recognized as `has_pattern_flag = True`, so the target file is dropped as `positionals[0]` and falsely denied.
- **Reproduction:**
  ```text
  deny  | rg -n "foo|bar" "<tmp>\a.rs"
  deny  | rg "a;b" "<tmp>\a.rs"
  deny  | rg -e=foo "<tmp>\a.rs"
  deny  | rg -f="<tmp>\b.rs" "<tmp>\a.rs"
  deny  | rg -efoo "<tmp>\a.rs"
  deny  | rg -f"<tmp>\b.rs" "<tmp>\a.rs"
  ```
- **Proposed fix:** Use `_split_shell_segments(surface)` and handle `tok.startswith(("-e", "-f"))` with `len(tok) > 2` as `has_pattern_flag = True` (advancing `i += 1`).

### F5 — **route** — `rg_bounded` and `list_bounded` check whole `surface` and match uppercase `-D 1` for `fd`

- **Location:** `.agents/scripts/agy_hook_bridge.py:1066-1089`
- **Detail:** Both bounding checks scan `surface` globally rather than per segment, so a bounded first command (or a literal `-m` / `-l` inside a pattern) exempts a later unbounded `rg` or `fd`. In addition, `re.IGNORECASE` on `list_bounded` allows uppercase `fd -D 1`. (Minor: attached `fd -d1` and `rg -m10` are denied.)
- **Reproduction:**
  ```text
  allow | rg -m 5 foo "<tmp>\sub" && rg bar "<tmp>\sub"
  allow | rg "foo -m bar" "<tmp>\sub"
  allow | rg "foo -l bar" "<tmp>\sub"
  allow | fd -d 1 . a; fd . b
  allow | fd -D 1 . crates
  ```
- **Proposed fix:** Check `rg_bounded` and `list_bounded` per `_split_shell_segments(surface)` segment and apply case-sensitivity to `-d\s+[01]\b` (or move `(?i:...)` onto PowerShell flags only).

### F6 — **route** — `BARE_SPEC_RE` matches uppercase hex `0X050` and has no production caller

- **Location:** `.agents/scripts/agy_telemetry.py:59-61`
- **Detail:** The lookbehind `(?<![:\da-fA-Fx.])` omits uppercase `X`, so `0X050` matches `050`. Also, `rg -m 20 "BARE_SPEC_RE" .agents/scripts/` shows it is only referenced by `test_agy_hook_bridge.py`.
- **Reproduction:** `telemetry.BARE_SPEC_RE.search("0X050")` -> match `'050'`.
- **Proposed fix:** Update lookbehind to `(?<![:\da-fA-FxX.])` and either wire `BARE_SPEC_RE` into `agy_telemetry.py` or remove the dead constant.

### F7 — **route** — `SPEC_CLOSED_STATUS_RE` misses `**Status:** Closed`, `**Status**: **Closed**`, and `> Status: Closed`

- **Location:** `.agents/scripts/agy_hook_bridge.py:25`
- **Detail:** Common Markdown variations of a closed status line bypass the retrospective gate.
- **Reproduction:**
  ```text
  match=False | '**Status:** Closed'
  match=False | '**Status**: **Closed**'
  match=False | '> Status: Closed'
  ```
- **Proposed fix:** Broaden to `re.compile(r"(?im)^\s*(?:>\s*)?\*{0,2}status\s*(?:\*{0,2}:\s*|:\*{0,2}\s*)\*{0,2}closed\b")`.

### F8 — **route** — `handle_pre_efficiency_read` denies non-existent task/step log paths

- **Location:** `.agents/scripts/agy_hook_bridge.py:1128-1144`
- **Detail:** Pre-existing behavior unchanged by the diff: when `p.is_file()` is `False`, `is_tiny_log` stays `False`, so reading a missing `task.log` or `steps/<n>/output.txt` path is denied as a ~20 KB large log instead of passing through to the normal file-not-found error.
- **Reproduction:** `missing task.log | whole=deny`, `missing step out | whole=deny`.
- **Proposed fix:** Gate the denial on `p.is_file()` (or fall through when the file does not exist).

## Ruled Out

- `handle_pre_read` reconstructor guard (`.agents/scripts/agy_hook_bridge.py:804-809`): tested forward slash, backslash, uppercase, mixed case, bare root, trailing slash — all 6 denied; `D:/ddon-client-explorer/README.md` allowed.
- `handle_pre_efficiency_read` size boundaries: `regular.log` and `regular.jsonl` allowed whole at `8192`, `8193`, `20480` B, denied whole at `20481` B (allowed with 250-line window, denied with 251); `task.log` and `steps/<n>/output.txt` allowed whole at `8192` B, denied whole at `8193`, `20480`, `20481` B (allowed with 250-line window, denied with 251); `big.rs` (25 KB non-log) allowed whole.
- `_rg_targets_single_file` core cases: single file (unquoted, double/single-quoted, relative to `cwd`, `-e`, `--regexp=`, `-e + -f`, `-g "*.rs"`, `-- -foo`, trailing `; echo done`, piped `| Format-List`, two chained single-file `rg` calls) allowed; two files, directory, missing file, positional glob `*.rs`, `-e`/`-f` with no target, `rg file && rg dir`, `rg dir && rg file` all denied.
- `fd` core bounding: `-d 1`, `-d 0`, `--max-depth 1`, `--max-depth=1`, `--max-results 50`, `-H -d 1`, `--help`, `--version`, `gci -Recurse -Depth 1`, `gci -Recurse -Directory` allowed; bare `fd`, `fd . crates`, `fd -d 2`, `fd -d 10`, `--max-depth 2`, `--max-depth=2`, `gci -Recurse -Depth 2` denied.
- `VALID_ROLES`: contains exactly the 6 kept `ddon-*` roles plus `browser` and `image-generator`; all 4 deleted `*-ida` duplicates absent.
- `BARE_SPEC_RE` range & core negatives: matched every code `024`–`099` and rejected `000`–`023`, `100`–`109`, `0x050`, `1234`, `0501`, `a050`, `f050`, `0050`, `1050`, `050a`, `050f`, `v1.050`, `12:050`.
- Residue sweep across `AGENTS.md`, `CLAUDE.md`, `.agents/`, `docs/`: only the intended reconstructor guard/policy lines and `test_agy_hook_bridge.py` fixtures appear. Zero references remain to `ddon-backlog-revalidate` or the 4 deleted `*-ida` agents outside `test_agy_hook_bridge.py`.
- `ddon-researcher-ida.md` `mcpServers`: diff confirms unchanged from `HEAD` (`save_database` and `close_database` disabled; `uv` project path exists).
- Referenced paths & CLI/xtask contracts: all 27 checked paths exist; `private_copy.py` accepts `--database` and skips `ELF_SHA256` for non-`DDOORBIS.elf.i64` DBs; `Cargo.toml` and `clippy.toml` match `AGENTS.md` (`85` lines, complexity `15`, `7` args, type complexity `250`, `expect_used = "warn"`, `allow-expect-in-tests = true`); `xtask/src/main.rs` defines `Schemas` and `Site { data_docs }`; `crates/ddon-export/tests/it/` exists; `fields_edits_non_regression_guard_has_zero_opaque_and_meets_floor` exists with `opaque_classes == 0` and `editable >= 276`.
- YAML frontmatter (ruled out by reading — PyYAML not installed): all 6 `.agents/agents/*.md` and 7 `.agents/skills/ddon-*/SKILL.md` files have matching `---` fences, consistent indentation, `name` matching file/directory stem, and no bare `: ` inside unquoted scalar values.
