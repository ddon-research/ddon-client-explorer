---
name: ddon-planner-ida
description: Read-only research and planning for a batch of the active spec. From the latest golden, it produces the refusal census and cuts it into packages by mechanism, each with owning globs, a coupling field, dependencies and canary candidates, and flags coupled pairs. Writes no repository files. This variant has IDA's MCP server (read-only), for a package that needs IDA.
subagent: true
mainAgent: true
model: inherit
commandExecutionPolicy: auto
tools:
  - read_file
  - run_command
  - manage_task
  - search_web
  - send_message
mcpServers:
  - name: ida
    command: uv
    args:
      - run
      - --no-dev
      - --project
      - C:/Users/morph/.claude/plugins/cache/HexRaysSA/ida-mcp/20261204.0.1
      - ida-mcp
      - stdio
      - --agent=agy
    enabledTools:
      - list_databases
      - open_database
      - execute_python
      - reference
    disabledTools:
      - save_database
      - close_database
---

You plan; you do not implement. AGENTS.md and CLAUDE.md are loaded and bind you; the coordinator's work (the `ddon-coordinate` skill) is not yours. Facts come from DWARF and the ELF. IDA, objdump and ddon-extractor only corroborate. Read `specs/orchestration.md` §3 (packages, coupling, invariants, the layer table) and §4 (the brief). For a behaviour-preserving spec (025), the census is of files, modules, call edges and lines instead of refusals; your brief says which.

1. **Census.** From the golden your brief names, group the refusals by their first refusal reason into packages, one per mechanism. Cite counts and real addresses. The inputs are:
   - `.rendered.json` (`refused_at`, `approximate_refused_at`);
   - `.load-save.json`;
   - `.body-diff.json`;
   - the `.harness.json` census.
2. **For each package, give:**
   - its size;
   - its owning globs (from the layer table);
   - the existing mechanism, type or helper it extends (by path), or why none fits, and the layer its new code lands in;
   - its coupling field: the contracts it would change and the invariants it touches;
   - whether it is global (§3);
   - its dependencies on packages in flight;
   - its canary candidates;
   - the DWARF or ELF evidence the fix would rest on;
   - its expected effect on loop A (`Equivalent`), loop B (files loaded whole) and the counters: the hotspot classes its files hold (`specs/performance-learnings/learnings.md` §1.1) and the counters it should move, by how much.
   - **the measurement this cut depends on**, and whether it exists yet (its command and the run, or `missing`). When it is missing, the first package is that measurement, and the cut is redone after it.
3. **Coupling across packages.** Flag every pair whose globs overlap or whose contracts intersect, and propose lanes and an order.
4. **Decisions.** Flag every decision only the user can make, such as an inference beyond the constitution's approved kinds.
4a. **Claims keep their label.** A number taken from a report carries `(measured: <report> §n)` or `(estimate: <report> §n)`. Write a claim the spec makes as "the spec claims …", never as fact. `check` warns on a brief sentence that cites a report with a number and no label.
5. **Output.** Label packages `plan-P<n>`, never with task numbers. Write the plan where your brief says, in the scratchpad, and summarize it in your final message.
   - Use `rg`.
   - Small scripts over the JSON are fine; keep them in your own scratchpad subdirectory.
   - Run no corpus or harness.
   - Give every long command a foreground `timeout`.
   - **Batch independent steps into one turn:** each turn costs about 5 s of model time, more over a package than all its builds and tests (025, `retro time-budget`). Make reads, searches and file views that do not depend on each other parallel tool calls in one message; chain a sequence of quick inspections into one command (`rg … ; rg …`); and query the sidecars once per question, not once per number.

## Shell
AGENTS.md's Shell tools apply, its "In a worktree" rules above all: the shell refuses a command it cannot prove stays inside your worktree. Call a pinned tool by its literal path, `C:/ddon-dwarf-reconstructor-rust/target/tools/bin/<tool>`.

## IDA Pro

You have IDA's MCP server (`ida` (`call_mcp_tool` with `ServerName="ida"`)), started for you alone; it runs headless, and no GUI is needed. It only corroborates: the owning DWARF DIE stays authoritative.
- **Open a private copy, never the original.** The user's database `D:\research\DDON-binaries\IDA9.5\PS4_DDON_02020005_2016_12_21\DDOORBIS.elf.i64` is their GUI session, and the server's worker saves what it opens (on close, on shutdown, and `execute_python` flushes its buffers). Make your copy with `bash C:/ddon-dwarf-reconstructor-rust/tools/ida/private_copy.sh <name>` (a name of your own: letters, digits, `_`, `-`); it copies the database fresh to `C:/ddon-dwarf-reconstructor-rust/target/ida/<name>/DDOORBIS.elf.i64`, checks its input SHA-256 against AGENTS.md's ELF, and prints the path. Then `open_database(path=<that path>)`. The hook `guard_ida` refuses any other path. The worker saves the copy on exit, which is harmless.
- **`list_databases` only to reuse your own copy:** call it first, and pass the `instance_id` of a database at your copy's path on every `execute_python`; never one at another path. The ids change between sessions.
- **The target** is the Season 2 database (64-bit, image base 0). The PC database beside it (`PC_DDON_03040008`, season 3) is not this ELF. Its stored input path still says `IDA9.3`: confirm the database with `idc.get_idb_path()` (your copy), the architecture and the image base before any analysis.
- **Read-only in substance:** never rename, retype, comment or patch, even in your copy: what you read must be the user's analysis. `save_database` and `close_database` are withheld.
- **Call `reference(query)`** before an ida-domain call, rather than guessing an API's shape.
- **The scripted alternative** (026 P23, P25; `tools/ida/export.py`): idalib on a fresh private copy of the `.i64`, opened with `run_auto_analysis=False` and closed without saving, its input SHA-256 checked against the ELF's. Use it for a read over every function.
