Slots: none.

# Brief: plan-SHADER-PICK-2-PREP: the shader request's three unknown inputs, found in the code (037 B2066)

Role: researcher, plan-SHADER-PICK-2-PREP, read-only. Backlog B2066 (037). Time box: 45 minutes. At 40 minutes, write what you have and end.

IDA: yes. Use the `-ida` role's MCP on a private copy of a database under `C:/ddon-dwarf-reconstructor-rust/target/ida/`, never the original; read-only, never save. The PS4 ELF's database is `D:/research/DDON-binaries/IDA9.5/PS4_DDON_02020005_2016_12_21/DDOORBIS.elf.i64`. The PC client's database (`PC_DDON_03040008`, season 3; the `ida-tooling` skill's table) is the same engine for the PC files. Say which one each fact comes from. A PC fact is the PC files' fact; a PS4 fact needs its PC counterpart before it binds the PC.

## Why

Leo (n0005) must look right, and his makeup layer (`mk120000`, material 0, id 10, technique `TDDMaterialStdEstObj`) is drawn by a program the explorer has not proven. SHADER-PICK-1 (merged as explorer main 7050c64) typed the shader package and walks `sShader2::requestShader`'s word list (`key::request_words`, `Package::shader(id)`). For the makeup, every pass misses at the table lookup because three inputs are unknown (PREP11-037-SHADER-PICK, `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep11-037-shader-pick/report.md` §2-§3; read both whole):

1. **Texture states:** a texture state's word is `(slot & 0xfffff000) | texture->getCRC()`. `getCRC` reads `nDraw::Resource::mCRC` at +0x10, and `setCRC` has no inlined copy in the ELF. What sets `mCRC` for a texture loaded from a `.tex` file, and from which bytes or name?
2. **Draw-time slots:** pass 1 reaches 15 slots the material does not set, and pass 0 many more (FWorldCoordinate, FDynamicLight0-7, FLightMask, FFog…), listed in PREP11's `reached_slots.mk120000.pass{0,1}.out.txt`. Which code sets each one for a character model's draw, and to which function for a plain lit character in daylight? A per-scene choice is named as such, with its default.
3. **`encode_targets`:** its value for each of the technique's passes on a character model's draw.

Candidates from PREP11 and PREP12: programs 1835, 2007 and 1879 (input layout 17).

## Do

1. For each input, the function and instruction addresses that set it, with the decompiled lines. Say whether a fixed value, a value from a file field, or a run-time state decides it.
2. For the makeup material, the value each input takes in the canonical case: the town in daylight, no dynamic lights, no fog override. Name any choice you make.
3. If the inputs are found, compute the request id for the makeup's three passes: with SHADER-PICK-1's tool (`D:/ddon-client-explorer`, `key::request_words` through a test or the CLI, read-only, no commit), or with PREP11's `scripts/walk_core.py` as a reference. Say whether `Package::shader` finds each one, and which program.
4. If an input cannot be settled in the box, give the one question that would settle it, and where to look.

## Files

Write only your report and scripts under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/shader-pick-2-prep/`. Never write into the explorer repository, `D:/DDON_02030004` or `D:/ddon-data-s2`.

## Done

- the report: each input's code, value and evidence;
- the makeup's program per pass, or the exact step that still misses;
- a draft line for SHADER-PICK-2's package: what to build in `key.rs`, with its canary.
