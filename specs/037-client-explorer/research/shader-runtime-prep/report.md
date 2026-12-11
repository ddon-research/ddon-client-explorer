
Summary (five lines):
1. The 2026-12-03 address is wrong for this build. In the 02030004 database, 0x1571560 sits inside the particle function `sub_1570DF0`. calcShaderID is **`sub_12E2330`**, found by its constants 0x14DA14DA, 0x811C9DC5 and 0x01000193, and **`sub_12E59A0`** (sShader2's request) is the function to hook. Neither the retail exe nor the dump uses ASLR: both load at image base 0x400000 with the same section layout. The dump reaches the title screen (its README, verified 2026-12-04).
2. Tools: the June 2010 SDK's PIXWin is installed. The modern PIX 2612.02 is installed and captures D3D12 only. x32dbg, Frida and apitrace are absent, and there is no d3d9 PDB in C:/symbols. On this machine there is already ReShade 6.4.1 (32-bit) and a "DDON Hook v0.1.0" dinput8 proxy with fixed-RVA hooks and JSONL evidence output, both in the season 3 C:/DDON folder.
3. The hash offline: 177 of 177 reached requests round-trip. Hiding one word recovers 2,776 of 2,776 positions in 0.09 s. Hiding two words recovers 231 of 231 pairs (meet in the middle, FNV-1 confirms) in 0.08 s. A search of all 7,859 ids at one word away found **0 new ids**.
4. Brute force over the .mfx product is hopeless (10^100.4 in all, 10^92.2 for EstScr). The measured hash rate is 2.4–3.1e6 per second on one thread. GF(2) wins only where a slot's value is an arbitrary 32-bit word.
5. Recommended route: capture the request words at run time with an in-process hook on `sub_12E59A0` in the dump, and add the GF(2) solve to the probe for single arbitrary-value words. The capture moves the lead by itself only through the rules it reveals.

---

# plan-SHADER-RUNTIME-PREP (037 B2465): reading the shader requests from the running PC client, and solving the hash offline

## 1. The capture by hook

**The function to hook in 02030004** (`scripts/ida_find.py` → `ida_find.out.txt`, `ida_callers.py` → `ida_callers.out.txt`):
- **How the database was opened:** a private copy of `DDO_v2.3.0_unpacked.exe.i64`, read through idalib with `run_auto_analysis=False` and closed with `save=False`; the copy was deleted afterwards. The database's input SHA-256 is 493f5385…796b, which is the unpacked exe the README names. It is 32-bit with image base 0x400000.
- **The old address is wrong here:** `sub_1571560` (shader-pick-2-prep §5) is not a function start in this database. 0x1571560 lies inside `sub_1570DF0`, a particle function of size 0xb6b (`ida_calc.out.txt`). That address probably came from another build's `.exe.c`.
- **calcShaderID = `sub_12E2330`**, `__thiscall` with `ecx` = sShader2 and five stack arguments:
  - `a1`: the pass's six stage handles, walked in the order [0],[3],[4],[2],[1],[5];
  - `a2`: the states;
  - `a3`: the four layouts, each `&0xFFFFF000 | slot`;
  - `a4`: `encode_targets`;
  - `a5`: an out-pointer that receives the CRC high half.
  - It builds the words in a 0x400-byte stack buffer (256 words), returns the FNV-1 low half (`sub_12E22C0`), and walks the dependencies with `sub_12E1ED0`.
  - Prologue: `81 ec 00 04 00 00 53 55 8b e9 8b 8c 24 14 04 00 00 56`.
- **The request = `sub_12E59A0`** (`__thiscall`, seven arguments: the technique handle, the pass index, the states, the layouts, `encode_targets`, and a fallback technique). It calls calcShaderID, then the lookup `sub_12E48F0`.
  - On a miss it builds `sprintf("sc\\%s\\%s\\%08x%08x", …, low, high)` and loads that file, falling back to `sub_12E40D0`.
  - Its callers are `sub_12AF6E0`, `sub_12B0270` and `sub_12B3C50`, the draw side.
  - The second caller of calcShaderID, `sub_12E5EF0` (called by `sub_1614920`), is a verify path.
- **The log line.** A wrapper on `sub_12E59A0` gets everything at once:
  - the technique and pass;
  - the words, rebuilt by calling the game's own `sub_12E1ED0` into the wrapper's buffer, or a mid-hook at the buffer's end;
  - the id;
  - the return address.

  Proposed form: `tech=%08x pass=%u layouts=… et=%u words=… id=%08x%08x caller=%08x model=%s`, logged once per distinct id.
- **Tying each request to its draw:** a second hook on `uBaseModel::setCommonState` `sub_12BD520` would set a thread-local "current model" (the model's resource path). The caller and pass index give the pass. Material: not read; this needs one more IDA read of the callers' arguments.

**Addresses at run time** (`scripts/pe_head.py` → `pe_head.out.txt`):
- The retail `D:/DDON_02030004/DDO.exe` (SHA-256 b36a542d…) and the dump have the same image base, 0x400000, and the same DllCharacteristics, 0x8100: DYNAMIC_BASE is off, so there is no ASLR.
- Their section VAs and sizes are identical, so the dump's addresses are the running image's.
- The dump itself reaches the title screen (README, 2026-12-04), so the hook can target the dump directly.

**Tools on this PC** (checked; nothing installed):

| Tool | Status here | What it would take |
|---|---|---|
| x32dbg | absent | a download, then logging breakpoints with `{mem}` formatting. Slow at thousands of hits per frame. |
| Frida | absent (not in PATH, no Python module) | a pip or npm install. 32-bit inject works. |
| Injected hook DLL | **present:** "DDON Hook v0.1.0 – DInput8 Proxy" | It ran in `C:/DDON` (season 3 client, `ddon_hook.log`, `ddon_hook_artifacts/*.jsonl`) and in `D:/DDON_03040008`. It has fixed-RVA and signature hooks at module base 0x400000 and JSONL evidence output. Its source location was not found in a short search. Adding a `sshader2.request` hook is the cheapest route. |
| ReShade 6.4.1, 32-bit | present in `C:/DDON` as DXGI.DLL, with ShaderToggler addons, behind dgVoodoo (D3D9→D3D11) | An addon is an in-process DLL: it could host the same hook, and its `bind_pipeline` events give the per-draw programs. |

## 2. The graphics tools

Read from knowledge; the documentation pages were not fetched.

- **PIXWin, June 2010 SDK:** present at `…/DirectX SDK (June 2010)/Utilities/bin/x86/PIXWin.exe`. It gives D3D9 single-frame captures: each draw's SetVertexShader/SetPixelShader, the constants, render states and textures. Gaps:
  - It is widely reported to fail on Windows 8+ after the platform update (KB2670838). Not tested.
  - The 02030004 folder has SweetFX's `d3d9.dll` proxy, which sits in the way.
- **Modern PIX 2612.02:** installed. GPU capture is D3D12 only, so it cannot open D3D9. Through dgVoodoo's D3D12 output it would see translated shaders, not the package's programs.
- **apitrace:** absent. It traces D3D9 and dumps each draw's shader bytecode.
- **d3d9 public PDBs:** not in `C:/symbols`. They name the runtime's own functions and add nothing about the request words.
- **What all of these give:** at most a material→program mapping (VS/PS per draw). That is worth little for the lead, because the table maps id→shader, and one program pair serves many ids: 48 unreached ids share a reached request's layout, VS and PS. They do not give the state words that decide the id.

## 3. What the client draws without a server

- **Without a server:** the dump reaches the title screen. Character creation and the world need a lobby and game server.
  - No 2.3 server exists today: [[server-targets-pc-2-3]] makes one future S0 research.
  - The launch commands in `C:/DDON` connect the season 3 client (RVer 3040008) to local or remote servers.
- **Techniques a title screen could plausibly use** (unverified; no run): TGUI, TPrimitive2D, TSystem, TBloomFilter, TRadialBlurFilter, and any 3D backdrop's TMaterialStd/TDDMaterialStd* with TDeferredLighting and TSky. I could not split the 7,860 ids by technique: the table holds only id→shader.

## 4. The hash offline, and brute force

**How it was run:**
- `scripts/make_probe.py` adds a words and table dump to SHADER-SLOTS-5's probe (`probe/`). It was built against `D:/ddon-client-explorer`'s ddon-client in a scratch target dir, since deleted, and run with 8 threads.
- Output: `out/words.tsv` (177 requests with their words) and `out/table.tsv` (7,859 nonzero ids; the brief's 7,860 includes one zero entry).
- `scripts/solve.py` → `out/solve.txt`:
  - **Round trip:** 177 of 177 reached requests hash to their id (word counts 5–25).
  - **Hide one word:** every position of every reached request, 2,776 of 2,776 recovered exactly and confirmed by FNV-1, none singular, 0.09 s. The high half is affine, and M_k depends only on the number of words after the hidden one, so a 32×32 inverse always exists.
  - **Hide two words:** EstScr request d155548c288f05b7, pass 1, 25 words. Meet in the middle over the 62 distinct words of the reached requests: 231 of 231 pairs recovered uniquely, with 1.0 high-half candidates per pair, 0.08 s.
  - **One-word search:** every reached request × every non-head position × every table high half, solved and FNV-checked where the solved word is among the 62. That made 2,397 checks in 8.8 s and found **0 new ids**.
  - **Templates:** of 7,682 unreached ids, 3,264 share an input layout with a reached one, 97 share layout and VS, 98 share layout and PS, and 48 share all three.

**Brute force** (the coordinator's addition; `probe/src/bin/census.rs` → `out/census.txt`):
- The space is read from the `.mfx`: 471 function slots are named by depends lists. A slot's candidates are estimated as the run of functions after it whose names extend its name: FSkinning has 8, FDissolve 3. `sname` is empty on all 1,815 functions, so this is an estimate, never a library rule.
- Each texture slot counts 27 values. The head counts 75 layout sets × 64 `encode_targets` = 4,800.
- The product over the union of slots is an upper bound.
- Hash speed: key.rs's `shader_id` on 30 words, single thread, 5M calls: 326–424 ns, which is 2.4–3.1e6 per second.

The times below use 2.4e6/s for one thread, 7.7e7/s for 32 threads (ideal scaling) and 1e10/s for a GPU.

| Space | log10 | 1 thread | 32 threads | GPU, 1e10/s |
|---|---|---|---|---|
| All 70 techniques | 100.4 | — | — | ~10^83 years |
| TDDMaterialStdEstObj (largest) | 100.4 | — | — | ~10^83 years |
| TDDMaterialStdEstScr | 92.2 | — | — | ~10^75 years |
| TWater | 49.9 | — | — | ~10^32 years |
| TMaterialNull | 15.6 | 52 years | 1.6 years | 4.6 days |
| TDeferredLighting | 15.0 | 13 years | 150 days | 28 h |
| TSky | 11.6 | 1.9 days | 85 min | 40 s |
| TSystem | 10.3 | 2.3 h | 4.3 min | 2 s |
| Today's material-constrained search (200,610 suffixes × 4,800 heads) | 9.0 | 400 s | 12.5 s | 0.1 s |

- **Where GF(2) beats enumeration:** a slot whose value is an arbitrary 32-bit word.
  - Examples: a texture crc of an unread format, or a sampler state's crc, which the probe sets to 0 and SHADER-SLOTS-5 did not measure.
  - Enumeration costs 2^32 hashes per request and position (about 56 s at 32 threads). The solve costs microseconds.
  - Because a state of crc 0 is omitted, a nonzero sampler crc inserts a word. The solve handles an inserted word at any position the same way.
  - Two arbitrary words cost 2^64 by enumeration. By meet in the middle they need only candidate sets.
- **Where neither helps:** a function slot's choice also changes the words after it. Those need the rule, which is what the run-time capture gives.

## 5. Recommendation

- **Route:** a run-time capture on the dump's title screen, by an injected hook on `sub_12E59A0` (0x12E59A0). Two hosts fit: the existing dinput8 hook framework, or a ReShade addon.
  - **What it gives:** each issued request's exact words, together with its model and pass.
  - **What moves the lead:** the slot rules read off those words. A rule moves the lead when the static probe reproduces it across the 50,270 materials, as SHADER-SLOTS-5's dissolve rule moved it by +167.
  - **Alongside it:** add the GF(2) solve for sampler and texture words to the probe now (no run needed). It moves a count only if near-misses exist; the first search found 0.
- **First package (outline):** SHADER-CAPTURE-1.
  - (a) Add the `sshader2.request` hook (signature above) to the hook framework, logging JSONL once per distinct id.
  - (b) The user runs the dump to the title screen. Character creation needs a 2.3 server.
  - (c) An offline script matches the log against `table.tsv` and diffs each captured word list against the library's for the same technique and pass.
  - (d) The library takes each slot rule found, with the static probe as the measure.
- **Lead change:**
  - from the title screen alone: probably tens of ids directly (unmeasured);
  - through rules generalized over the materials: the SHADER-SLOTS-5 pattern of +167 per rule;
  - the world (about half the package is deferred-lit draws) needs a 2.3 server.

## Decisions for the user

1. Whether to run the client, and which one: the dump (`DDO_v2.3.0_unpacked.exe`, which reaches the title screen) is the one the addresses fit.
2. Which host for the hook: the existing dinput8 "DDON Hook" (where is its source?) or a ReShade addon. Either means placing a DLL in `D:/DDON_02030004`, where SweetFX's `d3d9.dll` already sits.
3. Whether to install anything (x32dbg, Frida, apitrace). None is needed for the recommended route.
4. Whether a 2.3 server reaching the world is in scope: it decides how much of the package a capture can see.

## Not verified

- PIXWin on this Windows build; PIX's and apitrace's documentation was not fetched.
- What the title screen draws.
- The `sname`-less slot candidate rule; it is used only for the size estimate.
- The material argument in `sub_12E59A0`'s callers.
- The source location of the dinput8 hook.

## Files

Under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/shader-runtime-prep/scripts/`:
- the IDA reads: `ida_calc.py`, `ida_find.py`, `ida_callers.py`, with their `.out.txt`;
- the PE headers: `pe_head.py` and `pe_head.out.txt`;
- the probe: `make_probe.py`, `probe/` (the probe, `src/bin/census.rs`, `Cargo.lock`);
- the solve: `solve.py`;
- the outputs: `out/words.tsv`, `out/table.tsv`, `out/solve.txt`, `out/census.txt`.

The private IDA copy (`target/ida/srp-pc`) and the scratch build (`target/scratch/srp`) are deleted. I ran no git command that changes state.

---

**Hand-back:**
- **Route:** an in-process hook on `sub_12E59A0` (calcShaderID is `sub_12E2330`; the old 0x1571560 is wrong for 02030004) in the unpacked dump. The dump reaches the title screen and has no ASLR, so its addresses are the running image's. The host is the existing dinput8 "DDON Hook" framework or a ReShade addon. Add the GF(2) solve to the probe alongside it.
- **Measured:**
  - GF(2) recovers 2,776 of 2,776 single hidden words and 231 of 231 pairs (FNV-1 confirmed) in under 0.1 s each run;
  - a one-word search found 0 new ids;
  - brute force over the `.mfx` is 10^100 hashes. Only small techniques are feasible on a GPU: TSystem in about 2 s, TSky in about 40 s, TMaterialNull in about 4.6 days.
- **Decisions for the user:**
  - running the dump to the title screen, and which hook host (where is the DDON Hook's source?);
  - no install is needed;
  - whether a 2.3 server is in scope, since that decides how much of the package the capture can see.
- **Lead change:** the capture moves none directly. Each slot rule it reveals moves the lead the way SHADER-SLOTS-5's rule did (+167). The title screen alone is probably tens of ids.
