
**Summary**
1. **On the PC, `IEF_SCMP3N` is not 10-10-10.** It is four bytes: x, y and z in bytes 0, 1 and 2, each an unsigned byte biased by 127, so the value is `(b - 127) / 127`, exactly the S8N rule. Byte 3 is always 0xFF.
2. **Measured on every 25th PC model (562 models, 1,319,029 SCMP3N normals):** with this rule the mean |length − 1| is 0.0070 and 11.7% of corners are more than 60 degrees off their face. With the current 10-10-10 `(n − 511) / 511` rule the figures are 0.3139 and 46.0%. Byte 3 is 0xFF in 1,319,029 of 1,319,029 words.
3. **Code evidence for the PC rule (a lead, not a 02030004 fact):** the PC season 3 dump's `InputLayout::read` decodes case 11 per byte as `(u8 − 127) × 0.0078740157`, and its `write` stores `(clamp(v, −1, 1) + 1) × 127` per byte with the top byte 0xFF. The 02030004 `DDO.exe` is packed: none of its strings can be read, so its own code could not be read.
4. **The PC renders with D3D9, not D3D11.** The PC element is a `D3DVERTEXELEMENT9`, and SCMP3N (like S8N and U8N) maps to `D3DDECLTYPE_UBYTE4N` (type 8). The vertex programs unpack the normal with `mad v1, c0.x(2.0), c0.y(-1.0)`.
5. **The PS4 build really is 10-10-10, which explains the explorer's rule.** The Season 2 ELF's `read` decodes `((w >> 0/10/20) & 0x3FF) − 511` × (1/511), and `addVertexElement` maps the format to `DXGI_FORMAT_R10G10B10A2_UNORM`. The PS4 and PC data differ; the current rule is the PS4 one, applied to PC data.

---

## 1. The format in DWARF and the PS4 ELF (authoritative for the PS4 build)

**DWARF** (`output_2026-12-01_024_merge900/shared/nDrawInputLayout.h`):
- `nDraw::INPUT_ELEMENT_FORMAT::IEF_SCMP3N = 11`, `IEF_UCMP3N = 12`.
- `nDraw::InputLayout::FETCH_DECODER::FD_SCMP3N = 2`.
- `INPUT_ELEMENT` bit fields: `sindex:6`, `format:5`, `count:7`, `start:4`, `offset:9`, `instance:1`.
- `GPUINPUT_ELEMENT` is `D3D11_INPUT_ELEMENT_DESC`.

**`nDraw::InputLayout::read`** (0x115d190–0x115d7f4), case 0xB (IDA on the private copy `target/ida/scmp3n_ev0`, read-only):
```
0x115d590 vmovss xmm0, cs:dword_1F68490      ; 0x3b004020 = 0.0019569471 = 1/511
0x115d5b2 mov ebx, [psrc+rbp*4]
0x115d5b8 and ebp, 3FFh ; 0x115d5be add ebp, 0FFFFFE01h (-511) ; vcvtsi2ss ; vmulss
0x115d5cc bextr ebp, ebx, r9d (0x0A0A: bits 10..19) ; add -511 ; cvt ; mul
0x115d5df bextr ebx, ebx, r10d (0x0A14: bits 20..29) ; add -511 ; cvt ; mul
```
So on the PS4 the decode is three 10-bit fields at bits 0, 10 and 20, each `(n − 511) / 511`, with bits 30–31 unused.

**`nDraw::InputLayout::addVertexElement`** (0x115c400):
- `0x115c56f cmp r8d, 0Bh`, then `0x115c5af mov [..Format], 18h`: `DXGI_FORMAT_R10G10B10A2_UNORM` (24) for SCMP3N.
- UCMP3N gets the same format at `0x115c825`.
- S8N gets `R8G8B8A8_SNORM` (0x1F).

The PS4 fetch shaders are precompiled. `sShader2::writeFetchDecode` has no code in the ELF, and `nPS4::VertexShaderObject::getFetchShader` only returns `mpFetchShader`, so the PS4 shader-side unpack for `FD_SCMP3N` is not visible in the ELF.

## 2. The PC side (a lead)

The input I used is IDA's decompile of the season 3 PC dump, `D:/research/DDON-binaries/IDA9.5/PC_DDON_03040008/2022_01_29_DDO_DUMP_FIX.exe.c`. It is a different build from 02030004.

**`read`** = `sub_1538C40`, case 0xB (lines 3287525–3287540):
```
(float)((unsigned __int8)v63 - 127) * v62; (BYTE1(v63) - 127) * v62; (BYTE2(v63) - 127) * v62
```
- `v62` is `dword_20BD0B4`. In the dump's `.rdata` that is 0x3c010204 = 0.0078740157 = 1/127 (`pe_floats.py` reads it from the dump PE; image base 0x400000).
- S8N (case 9, line 3287494) is the same: `(u8 − 127.0) × (1/127)`.

**`write`** = `sub_15392C0`, case 0xB (line 3287946):
- Each value is clamped to [−1, 1] (`dword_1AE7080` = −1.0, `xmmword_1AE7068[1]` = 1.0).
- It stores `(int)((v + 1) × 127.0)` (`dword_20BD0F0` = 127.0) in bytes 0, 1 and 2, with `| 0xFFFFFF00 << 8` on the third, which makes byte 3 = 0xFF.
- The conversion truncates.

**PC UCMP3N**, for reference: bytes × (1/255), written with `clamp(0, 1) × dword_1AEE850`. No PC input layout uses UCMP3N (0 of 118 layouts).

**The PC vertex declaration** = `sub_15388D0` (line 3287049). It builds 8-byte `D3DVERTEXELEMENT9`s: Stream, Offset, Type at +4, Method, Usage, UsageIndex.
- Cases 11 and 12 set Type = 8 = `D3DDECLTYPE_UBYTE4N`.
- Cases 9, 10 and 13 also set 8; cases 7 and 8 set 5 (UBYTE4); F16 ×4 sets 16 (FLOAT16_4).
- So on the PC, SCMP3N reaches the shader as four unsigned bytes normalised to [0, 1]. Correction to the brief: this is D3D9, not D3D11 (shader-apply-research-1 also found D3D9 SM3 programs).

## 3. The shader's unpack (PC)

**Script:** `vs_normal_use.py` over the 1,692 extracted vertex programs (`target/explorer-samples/shader-apply/extract`). It looks at the first instruction that reads the input declared NORMAL0.
- **Programs without a TANGENT input (the SCMP3N "B" layouts):** in 223 programs that instruction is `mad r, vN, c0.x, c0.y` with `def c0 = (2.0, −1.0, 1.0, 0.0)`; the normal input is v1 in 196, v4 in 19 and v5 in 8. The rest start with other instructions or with constants that are not defined in the program.
- **The S8N "TB" programs:** 595 have the same `mad ×2 − 1` (579 with v1, 16 with v5).
- **Census:** `vs_defs.py` finds no constant 255/127, 127/255 or 1/127 anywhere.

So the GPU unpack is `UBYTE4N × 2 − 1 = (n − 127.5) / 127.5`. The CPU `read` and `write` use bias 127. The two differ by at most about 0.008, and the data fit bias 127 better (below).

**Tying the layouts to programs:** I linked them by the declared usages only (NORMAL without TANGENT). A primitive's program comes from `calcShaderID` (B55), which is still unproven, so this pairing is not proven either.

## 4. The check on real data

**Script:** `mod_normals.py <nativePC> 25` (every 25th of the 14,048 sorted `.mod` files under `D:/DDON_02030004/nativePC/rom`; 562 models). It uses:
- the input layouts of `usershader/DDOShaderPackage.mfx`, read by `mfx_layouts.py` (118 layouts, 17 of them with a SCMP3N Normal);
- the face normals from Position (F32, or S16N with one uniform scale);
- triangle-list primitives only (every primitive sampled was topology 3).

"Either side" means `|cos| < 0.5`, which matches the explorer's 46.4%. Output: `normals.step25.out.txt`.

| Decode of SCMP3N | mean \|len−1\| | off > 60°, signed | off > 60°, either side |
|---|---|---|---|
| 10-10-10 `(n−511)/511` (PS4 ELF read, the explorer's rule now) | 0.3139 | 66.7% | 46.0% |
| 10-10-10 unorm ×2−1 | 0.3117 | 66.7% | 46.0% |
| 10-10-10 two's complement | 0.3453 | 72.9% | 53.9% |
| **bytes 0,1,2 `(b−127)/127`** | **0.0070** | **12.4%** | **11.7%** |
| bytes 0,1,2 `b/255×2−1` (shader) | 0.0113 | 12.4% | 11.8% |
| bytes 0,1,2 `(b−128)/127` | 0.0137 | 12.5% | 11.8% |
| bytes 0,1,2 signed /127 | 0.1869 | 96.9% | 58.3% |
| bytes 2,1,0 (BGRA order) | 0.0070 | 57.6% | 44.2% |
| S8N control `(b−127)/127` | 0.0061 | 8.2% | 6.4% |

**Raw words:** bits 24..31 are 0xFF in 1,319,029 of 1,319,029 normals. That is why "field 2" of the 10-10-10 reading is always ≥ 0x3E0. Bytes 0, 1 and 2 have a peak at 120..127, the expected place for a normal near 0.

**By layout, with the bias-127 rule:**

| Layout | Normals | mean \|len−1\| | off > 60°, signed |
|---|---|---|---|
| IANonSkinB | 385,093 | 0.0036 | 8.9% |
| IANonSkinBC (vertex colour) | 683,392 | 0.0089 | 16.1% |
| IANonSkinBCA | 167,960 | 0.0081 | 0.2% |

The S8N layouts with vertex colour are also high in places (IANonSkinTBC 7.6% here, 18.6% at step 200). The remaining off share follows the content class (vertex-coloured, likely foliage or cards), not the format.

**Not explained:** the IASkinBridge* primitives (432 sampled) gave 0 corners in my check, so their normals are measured for length only (0.0036–0.0039). The step-200 run (`normals.step200.out.txt`, 71 models) gives the same picture.

## 5. The rule for `format.rs`

`IEF_SCMP3N` (in the PC layout) is three unsigned bytes x, y and z at bits 0, 8 and 16 of its 32-bit unit, each read as `(n − 127) × (1/127)` exactly like `IEF_S8N`, with byte 3 (bits 24..31) 0xFF.

To write it, store `(clamp(v, −1, 1) + 1) × 127` per byte, the top byte 0xFF:
- The game truncates that value (`sub_15392C0`). Nearest rounding gives the same bytes for every value that read produced, and is safer against float error, so the round trip stays byte-identical.
- The `PACKED_TOP` (0xC0000000) and `TEN_BITS` handling stays only for a PS4 layout. There the PS4 ELF's `(n − 511) / 511` over 10-10-10 at bits 0, 10 and 20 is correct, with `R10G10B10A2_UNORM` on the GPU.

**Further PC findings:**
- If the GPU's own unpack is wanted (for rendering), it is `n/255 × 2 − 1` (UBYTE4N, then `mad ×2 − 1`).
- `IEF_UCMP3N` on the PC is likewise bytes × (1/255), with top byte 0xFF on write. It is unused by the PC layouts.
- So the explorer's `Layout::Pc` path needs a byte-wise rule for both packed formats.

**Not verified:**
- The 02030004 PC exe's own `read`/`write`: the exe is packed (`nDraw` appears nowhere in its bytes). The rule rests on the season 3 dump plus the 02030004 data.
- Which vertex program draws which primitive (B55).
- The PS4 fetch shader's unpack for `FD_SCMP3N`.
- Why the Bridge primitives give no corners.

**Files** (all under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/scmp3n-evidence-0/`):
- `mfx_layouts.py`, `layouts.out.txt`
- `mod_normals.py`, `normals.step25.out.txt`, `normals.step200.out.txt`
- `pe_floats.py`, `pe_floats.out.txt`
- `vs_defs.py`, `vs_defs.out.txt`
- `vs_normal_use.py`, `vs_normal_use.out.txt`

I made no git, code or IDA-database changes. The private IDA copy is `C:/ddon-dwarf-reconstructor-rust/target/ida/scmp3n_ev0/DDOORBIS.elf.i64`.
