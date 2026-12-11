Slots: none.

# Brief: plan-NEXT-037-PREP: 037's next packages, each placed on a machine (037 B2434)

Role: planner, plan-NEXT-037-PREP. Backlog B2434. Read-only: write only under `specs/037-client-explorer/research/next-037-prep/`. Time box: 40 min.

IDA: none (you only read IDA-derived research files; any IDA work goes into a package you cut).

No model call.

## Why

The user, 2026-12-06: "continue orchestrating 037".

037's lead, classes read and written back, is at its maximum. MorphoServer's `verify --entries` at explorer main a14f63b gave 293 of 293 classes on 02030004 and 292 of 292 on 02030010, with 0 failures.

The work since is the shader line. SHADER-SLOTS-5 reached 177 of the 7,860 shader requests; its next steps are in `specs/037-client-explorer/research/shader-slots-5/handoff.md` under "Next":
1. the program writer, because the 177 requests' 40 programs compile 0;
2. the deferred-lit half of the 7,860, which binds `tLightAccumulationTexture0`.

The open backlog is `specs/037-client-explorer/tasks.md` § Backlog, with B2187 GUI-SHADER-NAGA-1, B2337, B2161 CI-PUBLISH-1, B2333 and others. Its open package headings include MOD-BYTES-1, DOCS-1 and HLSL-1.

Three machines can now take explorer work, each in its own checkout and on its own client copies:

| Machine | CPU, RAM | What it has | Limits |
| :--- | :--- | :--- | :--- |
| This PC | 32 threads, 64 GB | IDA 9.5 with the PC 02030004 database; the GPU; the full client including 319,628 extracted files (conformance runs only here) | at most 4 building agents, shared with 036 |
| MorphoServer | Windows, 4 threads, 32 GB | Vega iGPU (DX12); both PC 2.3 clients' archives on F:; every explorer gate tool | no IDA, no extracted files |
| NanoPi R6C | aarch64, 8 GB | both clients' archives; every gate tool | no GPU; at most one write-heavy task; cargo jobs = 4 (a full workspace test takes about 615 s) |

## Do

1. Name 037's lead number for the shader line. Is it "shader requests reached, of 7,860", or programs that compile? Say what each next package moves in it. If the lead the roadmap names no longer fits (the classes are done), propose the next lead and say why; the user rules on it.
2. Cut the next 2 to 4 packages from the handoff and the backlog, ordered by the lead they move. For each, give:
   - the mechanism;
   - the explorer files and crates;
   - the lead change;
   - the gate as a command with its seconds;
   - its machine: IDA work here; GPU, GUI or Windows-only work on this PC or MorphoServer; CPU-only work on the NanoPi or MorphoServer;
   - whether it needs the extracted files or IDA.

   Keep each package's files disjoint from the others', so they can run side by side.
3. For each remote package, say what its brief must carry. A remote session has none of this PC's hooks, skills or receipts: its brief states never push, never run codex or agy, the folders it may write, the gates it runs there, and the reply (branch, head, commands, counts).

## Done

- `specs/037-client-explorer/research/next-037-prep/report.md`: the lead, the packages (with a draft brief for each), and their machines.
- Your final message: the lead, the packages with their machines and lead changes, and the report path. If the Write is refused, put the full report in the final message.
