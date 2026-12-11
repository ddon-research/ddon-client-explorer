# SHADER-SLOTS-3 handoff (037 B2186)

## Summary

- **Requests reached:** 0 of 7,860 before, **10 of 7,860 after** (`sa/DX9/root.spkg`): 10 of 6,738 shaders, 10 of 1,692 vertex and 7 of 1,412 pixel programs.
- **The rule that moved it** comes from the PC code. A model whose primitive has no weights draws with `FSkinning=FSkinningNone`. Only `FSkinning` changes: `FSkinningPF` keeps its own function.
- **Lane commit:** 39f758d on `shader-slots-3` (from explorer main a28898e), in `C:/ddon-client-explorer-wt/shader-tree-1`. Signed.
- **The probe (step 1)** was the cheap run, with `FSkinningNone`/`FSkinningPFNone` at weights 0 and no IDA. It reached the same 10. The PC database then showed the rule: `FSkinningPFNone` is never stored, and the probe with `FSkinning` alone reaches the same 10. So the library takes the rule as the PC code states it.

## The PC rules (PC 2.3 `DDO_v2.3.0_unpacked.exe`, private copy, read-only)

The method is SHADER-SLOTS-0's crc-store scan, ported to the 32-bit client (`pc_crc_stores.py`, here):
- The context's states are 8 bytes, `{ivalue, crc}`. State i's crc is at disp `508 + 8*i`.
- **The scan's counts:** 654 verified constant crc stores and 349 resets, over 213 slots. The PS4 had 655 verified stores.
- **Compared with the PS4's list:** the PC adds 5 (slot, function) pairs, and the PS4 has 7 the PC lacks. Every draw rule `DrawState` holds has the same literal on both clients.

| PC rule | PC address | Value | Taken |
|---|---|---|---|
| `uBaseModel::setCommonState` (PC equivalent, `sub_12BD520`): with the model's flag word's sign bit clear, `FSkinning=FSkinningNone` and the world matrix into `CBWorld`. With it set, `FSkinning`'s own function (1290). | 0x12bd695 (store), 0x12bd520 (function) | 0xD3D3750B | **Yes:** `DrawState::placement` (`Placement::World` / `Fixed`) |
| `setPrimState` (`sub_12BF980`): weights 1, 2, 3/4, else 4 on layout 0x2f55c03d or 8. Weight 0 returns with `FSkinning` untouched. | 0x12c0154 … 0x12c0530 | the PS4 literals | Already in the library (unchanged) |
| `FSkinningPF=FSkinningPFNone` | no store anywhere in the PC code | 0x58971513 | No: the rule leaves `FSkinningPF` as it is |
| `cDraw::setupDraw` (`sub_12B3C50`): the request (`sub_12E59A0`) takes the technique, the pass, the states at +504, the layouts at +444 and `encode_targets` at +352. The second technique is `TMaterialDummy`. | 0x12b4650 | — | Confirms `RequestHead` and `request_words` (the walk `sub_12E1ED0`, ids `sub_12E2330`/`sub_12E22C0`) |
| `setupDraw`: `FFrontFaceNormal=FFrontFaceNormalTwoSidedLH` when the rasterizer has no cull (`desc & 0x38 == 0`: `RSMeshCN`, `RSPrim`, `RSDefault`, the scissor/GUI ones), unless context bit `+260 & 0x100`. The rasterizer is the pass's (`(states >> 10) & 0x3FF`), else the material's `rsstate`. PC only: the PS4 only resets it. | 0x12b402c | 0xF4391403 | No: the probe's `frontface` mode adds 10,080 suffixes and reaches the same 10. Next candidate |
| `MaterialStd::beginDraw` (`sub_13EEA90`): the tangent pass and its resets, the encode parameter by pass, `FLighting` reset on the other passes | 0x13eed50, 0x13ef28d, 0x13ef378 | the PS4 literals | Already in the library |
| `MaterialStd::setDeferredLightingState` (`sub_13EF560`): see below | 0x13efa99, 0x13efdde, 0x13efe6e | the PS4 literals | Not changed |
| `Material::setDrawState` (`sub_131A730`): ambient mask, `FBRDFHalfLambert`, brute-force lighting | 0x131a836, 0x131ac1f | the PS4 literals | Already in the library |
| Alpha test (`setupDraw`): the table `dword_1E803AC` ^ 0x84F11FFF, alpha-to-coverage | 0x12b3c50 | the PS4 literals | Already in the library |

**`setDeferredLightingState` on the PC:**
- On pass 17 it also lights deferred, but only where:
  - scene attribute 0x2000 is set;
  - material dword +24 bit 28 is set;
  - and one of the transparent `FDeferredLightingSamplingLight*` functions applies.
- The library's `DEFERRED_PASSES` leaves pass 17 out. It is not taken here: no request needed it.

**The render targets' texture crc:** `tex+12 | slot id` (for example `0x225B6000` for `tLightAccumulationTexture0`). That is the same form as the library's inferred rule.

**Inferred:** the flag `setCommonState` tests is named `mFixPosition` from bit counting in the IDA 9.3 header. That header lists the fields without offsets. The PS4 test reads the 64-bit word at +312, the PC test the 32-bit word at +288, and both test the sign bit. The name is marked `inferred:` in `Placement::Fixed`'s doc. The rule's effect does not depend on the name.

## The reached requests

The same 10 ids appear in every run, with and without SHADER-SLOTS-1's `estobj` resets, the front-face rule or `Fixed` (`probe-results.txt`):
- **TMaterialNull** pass 0: 3 requests.
- **TDDMaterialStdEstVfx** passes 1 and 2: 4 requests.
- **TDDMaterialStdEstObj** passes 1 and 2: 3 requests.

`TMaterialStd` itself reaches none yet. The next gap is its own: SHADER-SLOTS-2 showed its nearest shaders also bind `CBScreen`. The programs of the 10 are written (`programs.tsv`, `proven.tsv` in the lane's `target/scratch/ss3/lib-materials`, cleaned with the target). I did not run SHADER-TREE-3's fxc compile and match (byte-identical count) for them.

## Next

1. Compile and match the 10 requests' programs (SHADER-TREE-3's `compile.py`/`proven.py`, as `ss1`'s harvest did): the byte-identical count can move from 10 of 3,104.
2. **`TMaterialStd`'s gap:** the per-material resource comparison of SHADER-SLOTS-2, now with `FSkinningNone`. The front-face rule and pass-17 deferred lighting are the PC rules found here that the library lacks.
