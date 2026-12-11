Slots: none.

# Brief: plan-SHADER-SLOTS-1: the draw-time slot rules as DrawState choices, so materials pair with program requests (037 B2186)

Role: implementer, plan-SHADER-SLOTS-1. Backlog B2186 (037). Size M. Time box: 2 hours. At 1 hour 45, commit and end with a handoff and receipt.

IDA: none.

## Why

037's shader lead is byte-identical programs, 10 of 3,104. SHADER-TREE-3b's harvest of 50,270 materials (handoff `specs/037-client-explorer/research/shader-tree-3b/handoff.md`) reached **0 of 7,860 requests**, because about 40 slots are set by the draw at runtime. SHADER-SLOTS-0 (`specs/037-client-explorer/research/shader-slots-0/report.md`; read it whole) recovered those rules from the PS4 ELF's `nDraw` code. There are 655 crc stores, each verified by the formula `((jamcrc(slot) ^ jamcrc(fn)) & 0xfffff) << 12 | fn_index`. Its last section is your package, "Ready-to-brief package (explorer, 037): SHADER-SLOTS-1".

**The count:** requests reached of 7,860 (0 now; at least 1 confirms both the slot and the texture-state rules), then byte-identical programs among those reached.

## Do

1. **Add the report's seven choices** to `shader_package::key` as `DrawState` choices, beside skinning, encoding and colour space:
   - lighting by pass, plus the tangent pass;
   - the encode parameter by pass and material flag bit 63, with FBRDF;
   - the alpha test through the `0x1C1CC50` table (ALWAYS is the default), with alpha-to-coverage;
   - fog {default, Uber};
   - ambient mask on passes 12 and 13;
   - instancing {off, on}, with its four slots;
   - dynamic lights 0.

   Every other slot the report names stays at its default. Each rule cites its PS4 address in a comment, stated as what the code does. Give each choice an outcome test row through the library's public entry.
2. **Rerun SHADER-TREE-3b's `harvest.sh`** (its probe `st3b_materials.rs`, in `research/shader-tree-3b/`) in materials mode over the product of the choices, and measure the requests reached. Then measure byte-identical programs among them, through the compile route SHADER-TREE-2 and 3 used.
3. **If it stays at 0,** follow the report's fallback: read `nDraw::DDMrlStdEstObj::setDrawState` 0x5b5960, `DDMrlStdEstScrWater::setDrawState` 0x5b72c0 and `setTechniqueState` 0x11691f0 in the decompiles under `research/shader-slots-0/scripts/decomp/` (local and untracked; ask the coordinator if they are gone). Report what is missing.

## Rules

- **Where:** the C: explorer lane, `C:/ddon-client-explorer-wt/shader-tree-1`, with `git switch -C shader-slots-1 main` (main is b7b2e0b). Your handoff and receipt go on branch `037-shader-slots-1` in your own worktree, under `specs/037-client-explorer/research/shader-slots-1/`.
- The explorer's practices apply: as-is comments, public-API tests, dev tooling out of the product crates. Never write to the client folders. `CARGO_BUILD_JOBS=8`; `cargo clean` in the lane at the end.

## Gates

| Gate | Seconds |
|---|---|
| Focused explorer tests | under 60 |
| `harvest.sh` | as SHADER-TREE-3b measured |
| The lane's `cargo xtask check` | about 500 |

## Done

- **The handoff and receipt** give:
  - the choices added;
  - requests reached (before 0);
  - byte-identical programs (before 10);
  - the lane commit;
  - the next step.
- Set `done = ""`.
