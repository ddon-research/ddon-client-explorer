Slots: none.

# Brief: plan-SHADER-ENUM-SMALL-1: the small techniques' shader requests found by enumeration on the GPU (037 B2474)

Role: implementer, plan-SHADER-ENUM-SMALL-1. Branch `037-shader-enum-small-1` from develop, in this repository; the work is a research probe. Budget: 2 h. At 1 h 45, commit what is measured, write the receipt (`cut short: …`) and end. Push nothing.

IDA: none. No model call.

## Lead

037's lead is shader requests reached, of 7,860 (177). The line is paused until a season 2 server exists, with one exception the user made, 2026-12-06: "We should pursue the quick small estimated <60s GPU work recovery though". Expected: the ids of the small techniques, an unknown number, found and verified.

## Why

SHADER-RUNTIME-PREP (`specs/037-client-explorer/research/shader-runtime-prep/report.md` §4) measured enumerating the `.mfx` slot product against `root.spkg`'s table. It is hopeless for the material techniques (10^92 and up) but small for a few. Its estimates (`scripts/out/census.txt`):

| Technique | Space | Time |
|---|---|---|
| TSystem | 10^10.3 | about 2 s on a GPU, 4.3 min on 32 threads |
| TSky | 10^11.6 | about 40 s on a GPU, 85 min on 32 threads |

Its inputs and tools are in `scripts/`:
- `out/table.tsv`: the 7,859 nonzero ids.
- `out/words.tsv`: the 177 reached requests with their words.
- `probe/`: SHADER-SLOTS-5's probe with a words and table dump, and `src/bin/census.rs`, which sizes each technique's space. It builds against `D:/ddon-client-explorer`'s crates in a scratch target directory.
- `solve.py`: the GF(2) solver.

Its candidate rule was an estimate: a slot's candidates are the run of functions whose names extend the slot's name, because `sname` is empty in the `.mfx`.

## Do

1. **The exact space.** For each technique the census puts at or under 10^12, build each pass's word template:
   - the head: layouts and encode_targets, from what the technique's passes accept;
   - then each stage's states over each slot's candidate values.

   Use the effect's own structure (the depends lists, the function objects) and the explorer's `shader_package::key` functions (`request_words`, `shader_id`) unchanged. Where a slot's domain is only the census's name estimate, say so per slot.
2. **Enumerate:**
   - **On the CPU** (rayon, at most 16 threads: other agents build beside you) for every technique under about 10^10.
   - **On this PC's GPU** for the larger ones: a compute kernel (wgpu is in the explorer's tree; another API only with a reason) that builds each candidate's words, hashes them with CRC-32 (reflected 0xEDB88320, init 0xFFFFFFFF, no final xor, each word's bytes from the most significant) and FNV-1 (basis 0x811C9DC5, each word xored with 0x14DA14DA, from the least significant byte), as `key.rs`'s module doc states, and tests membership in a hash set of the table's ids.
   - Recheck every GPU hit on the CPU with `shader_id`. A hit counts only after that recheck.
   - Time each run.
3. **Report per technique:** the space size, the time, the ids found (new, and already among the 177), and for each new id its slot choices and words.
   - Write `found.tsv` (id, technique, pass, the slot choices, the words), sorted.
   - Give the new reached total: 177 plus the new ids.
4. Keep everything under `specs/037-client-explorer/research/shader-enum-small-1/`: the probe, the kernel, and the outputs (no large files; a table over 1 MB stays out of git). Change nothing in `D:/ddon-client-explorer`.

## Gates

| Gate | Seconds |
|---|---|
| the probe's round-trip on the 177 known requests (each hashes to its id) | record them |
| a planted check: a known id's words with one choice changed must not count as a hit | record them |
| each enumeration run | record them |

No `xtask check`: no product code changes. Commit the research files.

## Done

- The receipt names each technique enumerated, its exact space and time, the new ids with their slot choices, and the new reached count.
- It names every technique left out, with its space size.
- `done = "B2474"`.
