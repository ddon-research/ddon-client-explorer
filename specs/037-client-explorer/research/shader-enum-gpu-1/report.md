# SHADER-ENUM-GPU-1 (`B2485`): Enumeration Feasibility, GF(2) Structure, and `wgpu` vs CPU Design

## Five-Line Summary

1. **The `census.rs` upper bound massively overcounts 13 of the 35 left-out techniques.** Measuring the exact dependency walk in `DDOShaderPackage.mfx` reveals **7 techniques** above `census 10^12` (`TMaterialVelocity`, `TMaterialNull`, `TModelFog`, `TReCalcNormal`, `TMaterialDummyPicker`, `TMaterialOutline`, `TMaterialDummy`) total only **39,307,140 suffixes** (`10^7.59`), which runs on **CPU alone in < 10 s**.
2. **A second tier of 5 techniques** (`TMaterialConstant`, `TDeferredLighting`, `TBrowserFont`, `TGPUParticle`, `TInfParticle`) totals **34,614,754,004 suffixes** (`3.46e10`, `10^10.54`), plus `TSoftBody` passes 0–19 & 21–22 (**7,024,559,396 suffixes**, `7.02e9`). All of these have `fn_leaves` enumerable on CPU in seconds and are **tractable in ~1–3.5 minutes on CPU** (streaming, no leaf storage) or **< 5 seconds on RTX 5070 Ti `wgpu` Dx12 compute**.
3. **A `75×` structural reduction exists in `root.spkg`:** 177/177 runtime requests (`words.tsv`) and 370/370 enumerated hits (`found.tsv`) have `head.layouts == table[t].playout`. Filtering `D_n` by each table entry's own `playout` shrinks `|D_n|` from `37,723,200` (`4,800 × 7,859`, `0.878%` CRC occupancy) to `502,976` (`64 × 7,859`, `0.01171%` occupancy) and allows an L2/L3-cache-resident Bloom filter (`16 MiB`, `FP = 5.05e-8`).
4. **GF(2) nullspace solving cannot bypass enumeration, but GF(2) meet-in-the-middle (MITM) unlocks `TSoftBody` Pass 20 (`3.43e13` suffixes):** the 16 `texture_crc` values span 6 varying bits (`0x9F` mask) with only 16 valid values, and any exact method must still FNV-1 check `N_suffixes × (|D_n| / 2^32)` birthday-paradox high-half matches. For `TSoftBody` Pass 20 (`fn_leaves = 1`, `11` textures), `7+4` MITM cuts `1.76e13` probes to `3.30e10` probes + `2.06e9` FNV-1 checks (`~5–15 s` on RTX 5070 Ti).
5. **The remaining 22 techniques (`TPrimitive2D` at `~10^17–10^20` through `TDDMaterialStdEstObj` at `10^89.8` suffixes) are computationally infeasible** for offline enumeration due to dynamic function-slot branching and birthday-paradox FNV-1 explosion; they require a season 2 server / runtime capture.

---

## 1. Exact Suffix Census of the Left-Out Techniques (`> 10^12` Census Space)

### Why `census.rs` overcounted
`shader-runtime-prep/probe/src/bin/census.rs` multiplied the domain sizes over the **union** of all reachable function and texture slots across all branches, and used `27` values per texture slot. In `DDOShaderPackage.mfx`, `texture_crc(format, usage)` over `0..=255 × {DEFAULT, RENDER_TARGET}` yields **16** distinct `getCRC` values (`0x00, 0x01, 0x03, 0x05, 0x08, 0x09, 0x0a, 0x0f, 0x14, 0x15, 0x16, 0x18, 0x80, 0x88, 0x89, 0x98`) plus `unset` (`0` crc, omitted from word list) = **17** domain values per texture slot. Moreover, slots like `FWorldCoordinate` mutually exclude `tVertexNormalMap` / `tVertexPositionMap` / `tVertexTangentMap` / `tWcVtfPos` on most branches.

### Measured exact suffix counts (verified against `shader-enum-small-1/out/summary.txt`)
Parsed directly from `D:/DDON_02030004/nativePC/usershader/DDOShaderPackage.mfx` (`shader-enum-small-1` verification: `TSystem = 634,005`, `TRadialBlurFilter = 5,816,448`, `TGUI = 7,970,076`, `TSky = 9,227,499`, `TMirage = 832,322` — exact match on all five).

#### Tier 1: CPU-trivial (`39,307,140` suffixes total; `< 10 s` on CPU)

| Technique | Census `log10` | Passes | `fn_leaves` | Tex slots `[min, max]` | Suffix lengths | Exact suffixes | Exact space (`× 4,800`) |
|---|---:|---:|---:|---|---|---:|---|
| `TMaterialVelocity` | 15.2 | 2 | 198 | `[0, 4]` | `2..=9` | `283,878` | `1.363e9` (`10^9.13`) |
| `TMaterialNull` | 15.6 | 1 | 182 | `[0, 4]` | `2..=9` | `1,147,734` | `5.509e9` (`10^9.74`) |
| `TModelFog` | 15.6 | 1 | 182 | `[0, 4]` | `2..=9` | `1,147,734` | `5.509e9` (`10^9.74`) |
| `TReCalcNormal` | 15.9 | 4 | 366 | `[0, 4]` | `2..=9` | `2,295,774` | `1.102e10` (`10^10.04`) |
| `TMaterialDummyPicker` | 16.3 | 5 | 910 | `[0, 4]` | `2..=9` | `5,738,670` | `2.755e10` (`10^10.44`) |
| `TMaterialOutline` | 16.5 | 2 | 1,456 | `[0, 4]` | `2..=10` | `9,181,872` | `4.407e10` (`10^10.64`) |
| `TMaterialDummy` | 17.1 | 1 | 182 | `[1, 5]` | `2..=10` | `19,511,478` | `9.366e10` (`10^10.97`) |
| **Tier 1 Subtotal** | — | **16** | **3,476** | `[0, 5]` | `2..=10` | **`39,307,140`** | **`1.887e11` (`10^11.28`)** |

#### Tier 2: Large-suffix tractable (`34,614,754,004` suffixes; `~1–3.5 min` streamed CPU / `< 5 s` GPU)

| Technique | Census `log10` | Passes | `fn_leaves` | Tex slots `[min, max]` | Suffix lengths | Exact suffixes | Exact space (`× 4,800`) |
|---|---:|---:|---:|---|---|---:|---|
| `TMaterialConstant` | 19.4 | 1 | 1,456 | `[1, 6]` | `2..=14` | `1,404,826,416` (`10^9.15`) | `6.743e12` (`10^12.83`) |
| `TDeferredLighting` | 15.0 | 10 | 658 | `[0, 6]` | `2..=13` | `5,003,264,018` (`10^9.70`) | `2.402e13` (`10^13.38`) |
| `TBrowserFont` | 15.1 | 2 | 2 | `[1, 8]` | `2..=10` | `6,975,757,458` (`10^9.84`) | `3.348e13` (`10^13.52`) |
| `TGPUParticle` | 16.1 | 2 | 45,505,152 | `[0, 3]` | `2..=19` | `8,982,306,432` (`10^9.95`) | `4.312e13` (`10^13.63`) |
| `TInfParticle` | 16.3 | 2 | 62,052,480 | `[0, 3]` | `2..=20` | `12,248,599,680` (`10^10.09`) | `5.879e13` (`10^13.77`) |
| **Tier 2 Subtotal** | — | **17** | **107,559,748** | `[0, 8]` | `2..=20` | **`34,614,754,004`** | **`1.662e14` (`10^14.22`)** |

#### Tier 3: `TSoftBody` split by pass (`34,278,920,867,029` total suffixes)
- **Passes 0–18 & 21–22 (21 passes):** `fn_leaves = 51`, `tex = [0, 6]`, **`48,801,955` suffixes** (`~10 s` on CPU).
- **Pass 19:** `fn_leaves = 1`, `tex = 8`, **`6,975,757,441` suffixes** (`17^8`, identical shape to `TBrowserFont` Pass 0).
- **Pass 20:** `fn_leaves = 1`, `tex = 11`, **`34,271,896,307,633` suffixes** (`3.43e13`, `17^11`, `10^13.53` suffixes, `10^17.22` total space) — **requires GPU GF(2) MITM** (tractable in `~5–15 s` on RTX 5070 Ti with `playout`-filtered `D_n`).

#### Tier 4: Computationally infeasible (`22` techniques; `10^17` to `10^89.8` suffixes)
Measured union upper bounds with 17 texture values (still exact lower-bound structure verified on `TPrimitive2D`):
- `TPrimitive2D` (1 pass, 23 function slots, 7 tex slots): 21 top-level slots already multiply to `1.98e10` `fn_leaves` (with `FPrimitiveSceneSampler` branching to 2 more slots) × up to `17^7 = 4.10e8` textures -> `~10^17–10^20` suffixes (`upper_space 10^24.04`).
- `TShadowCast` (`upper_suffix 10^26.79`), `TMaterialDebug` (`10^29.50`), `TPrimitive` (`10^30.82`), `TDDMaterialWaterDepth` (`10^31.46`), `TGrassOutsourceing` (`10^32.16`), `TShadowReceive` (`10^33.73`), `TGrass` (`10^34.62`), `TWater` (`10^40.58`), and the 13 `TMaterialStd*`/`TDDMaterialStd*` material techniques (`10^76.48` to `10^86.09` suffixes; `10^80.16` to `10^89.77` total space).

---

## 2. Mathematical Structure of the Search Space & GF(2) Analysis

### A. Head–Suffix Linearity & the `75×` `playout` Reduction
In `crates/ddon-schema/src/shader_package/key.rs`, `shader_id(words)` computes:
- **High 32 bits:** uninverted `CRC_32_JAMCRC` (`0xEDB88320`, init `0xFFFFFFFF`, no final XOR) over big-endian `u32` bytes.
- **Low 32 bits:** 32-bit FNV-1 (`basis = 0x811C9DC5`, `prime = 16_777_619`) over `(word ^ 0x14DA14DA)` little-endian bytes.

Because JAMCRC has no final inversion, for a fixed suffix length $n$ (`u32` words):
$$\text{crc}(\text{head} \mathbin{\Vert} \text{suffix}) = A_n(\text{crc}(\text{head})) \oplus \text{crc}_0(\text{suffix})$$
where $A_n$ carries the register through $n$ zero words and $\text{crc}_0$ starts from `0`. Defining $D_n = \{ A_n(r_h) \oplus \text{high}_t \}$ reduces `4,800` head checks per suffix to **1 membership probe** of $\text{crc}_0(\text{suffix}) \in D_n$.

**Measured properties of `root.spkg` (`table.tsv` & `found.tsv` & `words.tsv`):**
- All `7,859` nonzero entries in `table.tsv` have **unique** 32-bit CRC high halves (`distinct high32 = 7,859`, max collision = 1).
- `177 / 177` runtime requests in `words.tsv` and `370 / 370` enumerated rows in `found.tsv` have `head.layouts == table[t].playout` (`75` distinct layout sets in `ia_list`, `1` to `624` table entries per `playout`).
- **Implication:** Pairing each table entry `t` only with its own `playout`'s `64` `encode_targets` (instead of all `4,800` heads) cuts $|D_n|$ by **$75\times$**:
  - Unfiltered $|D_n| = 4,800 \times 7,859 = 37,723,200$ (`0.8783%` of $2^{32}$, 1 high-half candidate per `113.9` suffixes — verified by `shader-enum-small-1`: `217,519 / 24,716,576 = 0.8800%`).
  - `playout`-filtered $|D_n| = 64 \times 7,859 = 502,976$ (`0.01171%` of $2^{32}$, 1 high-half candidate per `8,540` suffixes — **$75\times$ fewer candidates**).

### B. Why GF(2) Linear Nullspace Solving Does Not Bypass Enumeration
1. **Constrained 16-value texture words:** A texture slot takes only `16` distinct `getCRC` values (spanning bits `0x9F`, 6 bits total) or `unset` (which changes suffix length $n$ across $2^T$ subsets). It is not an affine subspace of $\mathbb{F}_2^{32}$.
2. **Underdetermined for $k \ge 6$ active textures:** With $k$ active textures, $6k \ge 36 > 32$ input bits map into 32 CRC bits, so GF(2) linear inversion yields $16^k / 2^{32}$ spurious solutions per `(head, table_id)` instead of a unique solution.
3. **Invariant birthday-paradox FNV-1 floor:** Any exact algorithm matching $\text{crc}_0(\text{suffix}) \in D_n$ must FNV-1 check every matching `(suffix, head, table_id)` tuple:
   $$E[\text{FNV-1 checks}] = N_{\text{suffixes}} \times \frac{|D_n|}{2^{32}}$$
   - For Tier 2 (`3.46e10` suffixes): `4.05M` FNV-1 checks (`playout`-filtered) or `304M` (unfiltered).
   - For `TSoftBody` Pass 20 (`3.43e13` suffixes): `4.02B` FNV-1 checks (`playout`-filtered) or `301B` (unfiltered).
   - For `TPrimitive2D` (`~10^17+` suffixes): `>= 10^13` FNV-1 checks — physically impossible regardless of GF(2) algebra.
4. **Dynamic function slots (`TGPUParticle`, `TInfParticle`, `TPrimitive2D`):** Changing a function slot changes downstream `depends` and suffix lengths dynamically, breaking fixed-length linearity across branches.

### C. Where GF(2) Meet-in-the-Middle (MITM) *Does* Win
On passes with `fn_leaves ≈ 1` and many texture slots ($k \ge 8$, e.g. `TBrowserFont` Pass 0 with $17^8$, `TSoftBody` Pass 19 with $17^8$, `TSoftBody` Pass 20 with $17^{11}$):
- Fixing the subset $S$ of $k$ active (non-unset) texture slots (`2^k` subsets, `2,048` for $k=11$) fixes all word positions in the suffix.
- Splitting $k = a + b$ splits $\text{crc}_0(\text{suffix}) = \text{crc}_{\text{const}} \oplus \text{crc}_L(a\text{ slots}) \oplus \text{crc}_R(b\text{ slots})$.
- For `TSoftBody` Pass 20's largest subset ($k = 11$, $16^{11} = 1.759 \times 10^{13}$ combinations), splitting $a = 7, b = 4$ gives:
  - Left table size: $16^7 = 268,435,456$ entries (`512 MiB` exact bitset + `~2.1 GiB` open-addressed hash map `crc_L -> l_idx` in 16 GB VRAM / 62 GB RAM).
  - Probe count against `playout`-filtered $D_n$: $16^4 \times |D_n| = 65,536 \times 502,976 = \mathbf{3.296 \times 10^{10}}$ probes (**$534\times$ fewer probes than $1.759 \times 10^{13}$**!).
  - Note: expected FNV-1 checks remain $2.06 \times 10^9$ (for $|S|=11$; `~4.02e9` across all $2^{11}$ subsets), which takes only seconds on GPU.

---

## 3. Hardware Baselines & Throughput Analysis (CPU Streamed vs RTX 5070 Ti `wgpu` Dx12)

### Measured Hardware & Existing CPU Baselines
- **GPU (`nvidia-smi`):** `NVIDIA GeForce RTX 5070 Ti`, `16,303 MiB` VRAM, `3,090 MHz` max SM clock, driver `621.40` (Blackwell GB203; workspace `wgpu 30.0.2` configured with `dx12`, `vulkan`, `wgsl`).
- **Existing CPU probe (`ses1-probe`, 16 threads, `shader-enum-small-1`):**
  - Enumeration: `24,716,576` suffixes in `1.61 s` (`15.4M suffixes/s`).
  - Join (binary search in `301 MiB` sorted `Vec<u64>`): `24.7M` suffixes in `6.34 s` (`3.9M probes/s`).
  - Brute-force `shader_id` (`TSystem`, ~8 words): `3,043,224,000` hashes in `41.45 s` (`73.4M hashes/s` on 16 threads; `2.36–3.07M/s` single-threaded on 30 words in `census.rs`).
  - **Critical existing bottleneck:** `ses1-probe`'s `recheck` step ran single-threaded `replay + key_words + shader_id`, taking `76.57 s` for `217,519` candidates (`2,840 candidates/s`). At that rate, `304M` candidates would take `30 hours`! Fix: inline FNV-1 check over the suffix words + `fnv_head[h]` first (rejects `99.999%+`), calling `key::request_words + shader_id` only on confirmed 64-bit hits.

### Throughput Comparison

| Method | Probe Structure & Memory | Probe Rate (est./obs.) | Tier 1 (`39.3M`) | Tier 2 (`34.6B`) | `TSoftBody` Pass 20 (`3.43e13`) |
|---|---|---|---:|---:|---:|
| Current `ses1-probe` | Stored `Vec<Leaf>` + `301 MiB` binary search | `3.9M/s` (obs.) | ~10 s + recheck | **OOM** (`830 GB` leaves) | OOM |
| **Optimized CPU Streamed (Exact)** | Streamed DFS + `512 MiB` exact bitset (`37.7M` unfiltered `D_n`) | `~200–400M/s` (DRAM latency bound) | **< 2 s** | **~90–180 s** (+ ~10–30 s FNV) | ~24–48 h (infeasible) |
| **Optimized CPU Streamed (`playout`-filtered)** | Streamed DFS + `16 MiB` L3-resident Bloom (`502,976` `D_n`, `k=4`, `FP=5e-8`) | `~1–3B/s` (L3 cache bound) | **< 2 s** | **~15–40 s** (+ ~5–8 s `fn_leaves` DFS) | ~3–9 h (infeasible) |
| **`wgpu` Dx12 GPU (`512 MiB` VRAM bitset)** | GPU inner texture loop + `512 MiB` bitset in GDDR7 | `~15–40B/s` (random VRAM reads) | Overkill (CPU faster) | **~1–2.5 s** GPU (+ ~5–8 s CPU `fn_leaves`) | ~14–38 min |
| **`wgpu` Dx12 GPU (`16 MiB` L2 Bloom, `playout`-filtered)** | GPU inner texture loop + `16 MiB` Bloom inside RTX 5070 Ti L2 + GPU FNV-1 check | **`~80–150B/s`** (L2 cache bound) | Overkill (CPU faster) | **< 0.5 s** GPU (+ ~5–8 s CPU `fn_leaves`) | **~4–7 min** (brute) / **~5–15 s** (via `7+4` MITM) |

*Note on GPU throughput bounds:* Pure CRC-32 XOR evaluation (`base_crc ^ M_a[t0] ^ M_b[t1] ^ ...`) is `~3–6` INT32 ops per suffix (`> 1,000B ops/s` on RTX 5070 Ti), so GPU kernel speed is strictly set by the lookup table's cache residency (`512 MiB` GDDR7 random access at `~15–40B/s` vs `16 MiB` L2-resident Bloom at `~80–150B/s`).

---

## 4. Concrete Architecture Design & Recommendations

### Recommended Hybrid Pipeline (Two Incremental Stages)

#### Stage 1: CPU Streamed Probe (Unlocks Tier 1 + Tier 2 + `TSoftBody` except Pass 20 in ~1–2 min; zero WGSL complexity)
Modify `ses1-probe` (~150–200 lines) with four targeted improvements:
1. **Separate `fn_leaves` from texture product:** Walk only function slots in `dfs_fn`. At each `fn_leaf`, compute the base `crc_0` of the function words, the list of reachable texture slots $T$, and their exact suffix word positions for each active subset $S \subseteq T$ (for $|T| \le 8$, at most 256 subsets).
2. **Stream without storing `Vec<Leaf>`:** Inside the leaf loop, precompute `M_{n-1-p}[v]` (16 `u32`s per active texture slot) and evaluate the last 2–3 texture slots via single `XOR`s (`leaf_crc = prefix_crc ^ table[v]`).
3. **`16 MiB` L3-resident Bloom filter per suffix length `n` (`playout`-filtered `D_n`):**
   - For each length `n ∈ 2..=20`, build `D_n` from `(table[t].playout, et ∈ 0..64)` (`502,976` entries) into a sorted `Vec<u64>` (`4.0 MB` per length) plus a `16 MiB` (`2^27`-bit, `k=4`) Bloom filter (`FP = 5.05e-8`).
   - Run an unfiltered `512 MiB` bitset pass separately on Tier 1 (`39.3M` suffixes, `< 1 s`) as a gate verifying whether `head.layouts == table[t].playout` misses any IDs.
4. **Immediate inline FNV-1 check before `key::request_words`:**
   - Precompute `fnv_head[h]` (`4,800` `u32`s). On a Bloom hit, binary-search the `4.0 MB` `D_n` (`< 1` suffix in `8,540` hits `D_n`), verify `(fnv_head[h] -> suffix words) == table[t].id & 0xFFFFFFFF`, and only push confirmed 64-bit hits to `key::request_words + shader_id` verification.

#### Stage 2: `wgpu` Dx12 Compute Kernel (Only if pursuing `TSoftBody` Pass 20's `3.43e13` suffixes, or sub-second Tier 2 runs)
Using `wgpu = "30.0.2"` (`Backends::DX12`, matching `crates/ddon-render`):
- **Buffer layout (fits easily in `16,303 MiB` VRAM):**
  - `template_buf`: batch of CPU-enumerated `(base_crc: u32, fnv_prefix: u32, suffix_len: u32, tex_count: u32, fn_words: [u32; 20], tex_crc_xor_tables: [[u32; 16]; 8], tex_raw_words: [[u32; 16]; 8])`. Even `100,000` templates/dispatch = `~90 MiB`.
  - `bloom_buf`: `16 MiB` `array<u32>` (`2^27` bits, 4-hash Bloom of `playout`-filtered `D_n` for the active length `n`, reused across dispatches; upload cost `< 0.5 ms`).
  - `dn_buf` & `head_fnv_buf`: `502,976 × u64` (`4.0 MiB`) sorted `(crc32_target, head_idx | table_idx)` + `4,800 × u32` `fnv(head)` (`19 KiB`).
  - `hit_buf`: atomic counter + `u32` ring buffer of `(template_idx, tex_combo_idx, head_idx, table_idx)` confirmed by **both** CRC-32 and FNV-1 inside the WGSL shader.
- **Dispatch strategy:**
  - Each WGSL workgroup (`256` threads) processes `1` template (or chunks of `17^T` texture combinations), computing `crc_0` in `XOR`s, testing the `16 MiB` L2-resident `bloom_buf`, and on the `1`-in-`8,540` true `D_n` match running a binary search on `dn_buf` + 32-bit FNV-1 loop in WGSL before writing to `hit_buf`.
  - For **`TSoftBody` Pass 20** (`1` `fn_leaf`, `11` textures): add a `7+4` MITM kernel per active subset `S` (`|S| >= 8`): GPU builds `16^7` (`268M` `u32` hashes in a `512 MiB` bitset + `2.1 GiB` open-addressed hash table in VRAM), then dispatches `16^4 × 502,976` (`3.30e10`) `(R, D_n)` probes, checking FNV-1 on the `~2.06e9` matches directly in WGSL (`~5–15 s` total on RTX 5070 Ti).
- **Mandatory Gates:**
  - Round-trip all `177 + 329 = 506` known IDs (`words.tsv` + `found.tsv`) through the GPU XOR + FNV-1 kernel.
  - Planted negative test (flip 1 bit on known requests -> `0` hits).
  - Cross-check GPU Tier 1 (`TMaterialVelocity`, `TMaterialNull`, `TModelFog`) against CPU streamed output (must produce identical ID sets).
  - Re-verify every GPU `hit_buf` entry on CPU with `ddon_schema::shader_package::key::{request_words, shader_id}` unchanged.

### Bottom-Line Verdict
- **Run immediately (no `wgpu` kernel needed):** Tier 1 (`7` techniques, `39.3M` suffixes, `< 10 s` CPU) + Tier 2 (`5` techniques, `34.6B` suffixes) + `TSoftBody` passes 0–19 & 21–22 (`7.02B` suffixes) via **CPU streamed Bloom join** (`~1–3.5 min` total).
- **Optional `wgpu` Dx12 kernel (`B2485`):** Only justified if we also want `TSoftBody` Pass 20 (`3.43e13` suffixes via `7+4` MITM, `~5–15 s` GPU) or sub-5-second re-runs of Tier 2.
- **Do not attempt offline enumeration (`> 10^17` suffixes):** The remaining `22` techniques (`TPrimitive2D` through `TDDMaterialStdEstObj`) remain computationally infeasible without runtime capture / a season 2 server.
