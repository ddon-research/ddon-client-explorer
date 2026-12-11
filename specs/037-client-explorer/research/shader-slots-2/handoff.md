# SHADER-SLOTS-2 handoff (037 B2186)

## Summary

- **Requests reached:** 0 of 7,860 in all 49 runs. That is `TMaterialStd` at default states, plus each `DrawState` choice varied alone, with and without `FSkinningNone`.
- **No single choice reaches a request.**
- **The key fields cannot be compared.** A request id is a hash: CRC-32 high, FNV-1 low. `shader_package::key` can compute an id from the words, but cannot recover the words from an id. The nearest comparison the package allows is each shader's **resource list**: in the PC layout, the effect-file objects the shader binds. I compared that list with the objects each pass's walk reaches.
- **First difference:** every nearest shader binds `CBWorld` and `CBScreen`. No default walk of `TMaterialStd` reaches either.
  - Among the functions a material's request walks, only `FSkinningNone` and `FSkinningPFNone` hold `CBWorld`.
  - Setting those functions still reaches 0.
- **No library change.** I committed only the probe, under this folder. The lane's `shader-slots-2` has no commits. The lane's target is cleaned.

## The runs

The probe is `ss2_default.rs` and its runner `run.sh`, both here; `probe.log` is cut to the result lines. Its base `DrawState` sets every choice to its default:
- weights 0, Lambert, linear colour, forward lighting;
- no alpha test, default fog, ambient mask off, instancing off;
- scene pass 12.

Each run walks `TMaterialStd`'s 4 passes against the package's 75 heads × `encode_targets` 0..63. The runs, each at 0 of 7,860:
- **Defaults:** defaults with no draw; defaults with the base draw.
- **One choice varied:**
  - weights 1, 2, 4, 8; half-Lambert; sRGB; scene pass 13, 15, 17;
  - each of the 3 deferred light types and the tangent pass;
  - alpha functions 0-7 and alpha-to-coverage;
  - Uber fog, ambient mask on, instancing on.
- **The same runs with `FSkinning=FSkinningNone` and `FSkinningPF=FSkinningPFNone`:** 22 runs.

## The nearest comparison

Each pass's walk is taken with the base draw. It collects every object the reached functions list, then the closest shader by Jaccard over object indexes:

| Pass (VS / PS) | Walk's objects | Nearest shader (objects, shared) | In the shader only | In the walk only |
|---|---|---|---|---|
| 0 `VS_MaterialStd` / `PS_MaterialStd` | 24 | 6446 (12, 6) | CBScreen, CBWorld, CBHDRFactor, CBFog, SSAlbedoMap, tAlbedoMap | SSLinear, SSWrapLinear, tSpotLightTexture0-7, tPointLightTexture0-7 |
| 1 `PS_DeferredLighting_GBufferPass` | 4 | 6295 (9, 4) | CBScreen, CBWorld, CBMaterial, SSAlbedoMap, tAlbedoMap | none |
| 2 `PS_DeferredLighting_GBufferPassMRT` | 4 | 6295 (9, 4) | the same | none |
| 3 `PS_ReflectiveShadowMap` | 4 | 5202 (4, 2) | CBScreen, CBWorld | $Globals, CBShadowLight |

What the table shows:
- **Pass 0 (forward):** the default dynamic-light functions reach 16 light textures that no nearest shader binds. On the PC the forward pass either draws with its lights set to other functions, or the material draws in passes 1 and 2.
- **Passes 1 and 2 (G-buffer):** the default walk misses only what a material sets (`tAlbedoMap` through `FAlbedoMap`, and `CBMaterial` through `FDiffuse` and others) and `CBWorld` and `CBScreen`.
  - **CBWorld:** among the functions a material's request walks, only `FSkinningNone` and `FSkinningPFNone` hold it. `CBScreen` is held by 93 functions, `initMaterialContext` among them.
  - **Why all defaults reach no request:** a real request always has its material's albedo, so `TMaterialStd` at all defaults is not a request the game makes. This discriminator therefore cannot settle the question alone.

## What this points at

1. **A non-skinned draw:** it probably sets `FSkinning=FSkinningNone` and `FSkinningPF=FSkinningPFNone`, since `CBWorld` is in every nearest shader. `DrawState` (and SHADER-PICK-2's test row `no_weights`) leaves both at the slot's own function. The PS4 `uBaseModel::setPrimState` 0xe6acb0 names `None` among the choices (SHADER-SLOTS-0's table). Its weight-0 branch is the one to read.
2. **`CBScreen`:** it comes in through a function the default walk does not reach. `initMaterialContext` holds it, and the slot that leads there is not yet known.
3. **Next probe step (cheap, no IDA):** rerun SHADER-SLOTS-1's materials harvest with `FSkinningNone`/`FSkinningPFNone` for weights 0. The forward pass needs its lights set to non-default functions, or should be left out. Then compare, per material set, the walk's objects with the nearest shader's resources. Unlike all-default `TMaterialStd`, real material sets carry their albedo, so the remaining gap shows directly as object names.

## Next step

The evidence points at the slot rules, not the texture-state rule. The texture objects a material sets (`tAlbedoMap`) are the ones the nearest shaders bind; the missing objects are `CBWorld` and `CBScreen`, which the draw's functions bring in.

- **Without IDA:** the per-material resource comparison above, with skinning `None`.
- **If it stays unexplained:** read the PC draw path (`uBaseModel::setPrimState`, `MaterialStd::beginDraw`) in the PC 2.3 database. That needs an IDA role variant, so it waits for the user.
