# SHADER-SLOTS-4 handoff (037 B2311)

## Summary

- **Requests reached:** 10 of 7,860 before, **10 of 7,860 after** (`sa/DX9/root.spkg`). The lead count moved by 0.
- **Byte-identical programs from the 10:** **0**. The 10 requests' 17 table-proven stage programs are written as 10 files, and none compiles, so the count stays at 10 of 3,104.
- **`CBScreen` is not a key field.** Every one of the package's 6,738 shaders binds it, the 10 reached ones included. No function's `depends` lists it, and the PC code sets only its buffer pointer (`ivalue`), never its `crc`. So it adds no word to a request. SHADER-SLOTS-2's lead was a resource-list artefact.
- **`TMaterialStd` is one material in the PC client:** `rom/Human/system/fullbodyik/FBIKHuman.mrl`, of 50,270 materials in 14,122 `.mrl` files. That is a full-body-IK system file, and the game may never draw it. `TMaterialStd` reaching no request does not hide a draw rule.
- **Where the materials are:**

  | Technique | Materials |
  |---|---|
  | `TDDMaterialStdEstScr` | 29,002 |
  | `TDDMaterialStdEstVfx` | 9,409 |
  | `TDDMaterialStdEstObj` | 8,426 |
  | `TDDMaterialStdScrVtxAlpBld` | 2,191 |
  | `TMaterialNull` | 834 |
  | `TDDMaterialStdEstScrWater` | 407 |

  `EstScr` reaches none of its 21 distinct state sets. It is the gap that matters.
- **No library change.** The front-face rule and pass-17 deferred lighting are not taken: no request needs either (below). The lane's `shader-slots-4` (from explorer main f813433) has no commits, and its target is cleaned.
- **`done = ""`.** `TMaterialStd` reaches no request by a PC rule, and with one IK material it is not the place to look.

## 1. The 10 compiled and matched

`harvest.sh base materials` runs SHADER-SLOTS-3's probe as `ss4_materials.rs` in the library's rule mode, then SHADER-TREE-3's `compile.py` and `proven.py`. The output is `compile-10.txt`.

- **Written and matched:** 10 programs written; 17 stage programs proven by the table; byte-identical 0, instruction-identical 0.
- **No file compiles.** The first errors (SHADER-TREE-3's open causes 4, plus one new one):
  - `FDissolve`: a void function with a semantic (5);
  - `FViewProj`: overload arity (2);
  - `FVertexDisplacement`: a void function with a semantic (2);
  - `PS_MaterialNull`: the input `isfrontface` has no semantic (1). This one is new: `VFACE` is not written.

  These are the writer's causes, not the key's. The count can move only through the program writer, which is SHADER-TREE's area.

## 2. CBScreen (PC 2.3 `DDO_v2.3.0_unpacked.exe`, private copy, read-only)

| Fact | Where | Evidence |
|---|---|---|
| `CBScreen` (object 368, a constant buffer) is in the resource list of all 6,738 shaders, the 10 reached included. | package | `near.txt` (`ss4_near.rs`) |
| No function lists `CBScreen` in its `depends`. 93 functions hold it in their `objects` list (`initMaterialContext` among them). A walk that pushes non-function dependencies' `crc` therefore never meets it. | effect | `graph.txt` (`ss4_graph.rs`) |
| The viewport setter computes `fScreenOffset`/`fScreenScale`, copies the buffer and stores its pointer into `states[368].ivalue` (`+0xD78`). The same pattern is at `sub_12B2E40` 0x12b30fe. No `cDraw` function stores to `states[368].crc` (`+0xD7C`). | `sub_12B3970` 0x12b3bb8 | disassembly; the `+0xD7C` stores are listed by `pc_crc_stores.py`'s displacement scan |

**The rule:** a constant buffer's state `crc` stays 0, so `addShaderCRC` appends no word for it. This rule is what the library already does (`request_words` skips a 0 `crc`), so the library needs no change.

## 3. The two PC rules not taken

Both rules are SHADER-SLOTS-3's, at `setupDraw` 0x12b402c (`FFrontFaceNormal=FFrontFaceNormalTwoSidedLH` when the cull is off) and `setDeferredLightingState` 0x13ef560 (pass 17).
- **Front face:** SHADER-SLOTS-3's `frontface` run reaches the same 10. The variation search below sets every slot the walk reaches to each other function, and reaches none. That covers `FFrontFaceNormal` only where the walk reaches it; I did not check which passes reach it.
- **Pass 17:** I did not test it. The PC rule needs scene attribute 0x2000, material bit 28 and a transparent sampling-light function. `DrawState` has no choice for those, so taking the rule means adding a choice no request has yet asked for.

Neither rule is taken: no request shown here needs either one, which is the brief's condition.

The PC `DDMrlStdEstObj::setDrawState` equivalent is `sub_8E22E0` (`pc_stores_by_function.py`). It does the PS4's resets, and adds `FDDMaterialAlbedo/Bump/Specular = …Freeze`. No `EstScr` function stores a constant slot.

## 4. The first differing key field

A request id is a hash, so a field can only be found by a search. The search is `ss4_materials.rs`'s `vary` mode (`vary-results.txt`).
- **What it varies:** each set of the technique, deduplicated by its base suffixes, has one key element changed at a time:
  - every slot the walk reaches, set to another function: name-prefixed candidates, a lead; `all` takes every function in the effect;
  - each slot set back to its own function;
  - each non-zero non-function state set to 0.
- **What it hashes against:** the draws that reached a request (4; `fulldraws` takes the whole product) and the input layouts of the reached requests (5; `allheads` takes all 75), each with `encode_targets` 0..63.

| Run | Technique | Sets | Candidates | Draws × heads | Reached |
|---|---|---|---|---|---|
| vary1 | `TMaterialStd` | 1 | prefix | 4 × 5 | 0 |
| vary2 | `TMaterialStd` | 1 | prefix | 1,200 (full) × 5 | 0 |
| vary3 | `TDDMaterialStdEstScr` | 21 | prefix | 4 × 75 | 0 |
| vary4 | `TDDMaterialStdEstScr` | 4 | every function | 4 × 5 | 0 |

**What the runs show:**
- No single key element reaches an `EstScr` or `TMaterialStd` request.
- **For `TMaterialStd` (B2311's question):** with one IK material, no first differing field can be named; the base walk reaches nothing at any draw or head.
- **For `EstScr`:** at least two elements differ together, or the difference is in the head or draw, which `vary` holds fixed.
  - `EstScr`'s 29,002 materials collapse to 21 distinct state sets. Their states are few: `tAlbedoMap`, `FUVAlbedoMap`, `FAlbedo`, `FAmbient`/`FDiffuse`, `FSpecular`, sometimes `FTransparency` and `FUVTransformPrimary`.
  - The `EstObj` and `EstVfx` materials reach through passes 1-2 with comparable sets.
  - That low distinct count is itself a lead: either `rMaterial`'s PC `.mrl` states carry more than the V34 reader returns (5,116 texture states name a missing file), or the `EstScr` draw sets slots of its own at draw time through a non-constant store.

## Next

1. **`EstScr`'s gap (29,002 materials, the largest class):**
   - Read the PC draw of a `DDMrlStdEstScr` material: its `setDrawState`/`beginDraw` vtable entries, found from `sub_8E22E0`'s class neighbours. Look for non-constant slot stores (register values, tables). The constant-store scan finds none for `EstScr`.
   - Check the `.mrl` V34 state count of an `EstScr` material against the PC loader.
   - This moves the reached count; B2311's `TMaterialStd` target moves nothing.
2. **The program writer (step 1's count):** `VFACE` for `isfrontface`, void-function semantics and `FViewProj` arity. These are SHADER-TREE causes 4, plus `VFACE`.

## Files here

- `harvest.sh`: the probe and the compile/match.
- `ss4_materials.rs`: SHADER-SLOTS-3's probe plus the `vary` and `count` modes.
- `ss4_graph.rs` and `ss4_near.rs`: the effect's holders of `CBScreen`, and the reached shaders' resources.
- `pc_stores_by_function.py`: the IDA scan grouped by function.
- `compile-10.txt`, `graph.txt`, `near.txt`, `vary-results.txt`: the outputs, cut to their result lines.
