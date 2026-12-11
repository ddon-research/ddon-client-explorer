
Summary:
1. The chains and belt cut out cleanly in the Rust export at main 79c2df6, with no black rectangles. One correction: the chains belong to the accessory **ac260000** (the cloak with the crests), not to the body armour ab210000.
2. Look at this first: `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/npc-n0005/rust-export/render/compare-accessory-chest.png`. The left half is the hand-made sample, with black rectangles behind the hanging chains. The right half is the Rust export, where the chains are cut out.
3. A new defect shows on the face. The eyebrow, eye-shadow and hair alpha cards have `alphatest` set with `alphatest_ref` 0, so the exporter writes them as MASK at cutoff 0.0. Blender drops the alpha at that cutoff and draws them opaque, leaving a dark band over the eyes (`render/compare-head.png`).
4. The other checks pass: no orphan nodes, no shadow or bridge meshes drawn, and the normals shade smoothly (47 of 55 mesh objects have custom normals; the other 8 are the importer's Icosphere bone shapes).
5. Still different from the sample, as expected: no armour colour, hair or skin tint, and every part variant and every body region is drawn.

# LEO-PREVIEW-1: Leo's armour from the Rust `model export`, previewed in Blender

## Commands
- **Build:** `cargo build --release --locked -p ddon-cli` in `D:/ddon-client-explorer` (HEAD `79c2df694b09cad52d8720329432a03cdff8c96c`), with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/main-release`. It finished in 5m 25s.
- **Export:** `research/scripts/leo-preview-1/export_parts.sh` runs, once per part, `ddon-client-explorer.exe model export <root>/<model>.mod --mrl <root>/<model>.mrl --effect D:/DDON_02030004/nativePC/usershader/DDOShaderPackage.mfx --tex-root <root> --out rust-export/<folder>/<name>.gltf`.
  - `<root>` is NPC-SAMPLE-1's merged extraction `C:/ddon-dwarf-reconstructor-rust/target/scratch/npc-n0005/root/`, read only.
  - Parts: ab210000_00, pl000000_00, ac260000_00, aa200000_00, al230000_00, wb240000_00, wl250000_00, hr101003. All exited 0.
  - The only `missing` lines are `scr\sky\DDCube0_CM`, the run-time cube map the sample's README already explains: 4 in ab, 3 in aa, 3 in al, 1 in ac.
- **glTF structure:** `python -X utf8 -I research/scripts/leo-preview-1/gltf_summary.py <gltf>…`. Logs: `gltf_summary.log`, `gltf_summary_parts.log` and `gltf_summary_sample.log`.
- **Renders:** `blender.exe -b --factory-startup --python research/scripts/leo-preview-1/render_leo.py -- <prefix> <views> <gltf>…`.
  - Blender 5.3, EEVEE, world 0.8 grey at strength 1, sun 2.0 with no shadow.
  - The camera is NPC-SAMPLE-2's `render_views.py`: orthographic, front, back and side at (0,0,92) size 200, head at (0,-2,158) size 44. I added a chest close-up at (0,-2,128) and a belt close-up at (0,-2,100), both size 56.
  - The script also prints each material's render method, where its alpha comes from, and the alpha histogram of its base-colour image.
  - Logs: `render_*.log`.
- **Side-by-side sheets:** `research/scripts/leo-preview-1/side_by_side.py`.
- **Material bits:** `ddon-client-explorer.exe export --to json` on `pl000000_00.mrl` and `hr101003.mrl`. The extract is in `material_alpha_bits.log`; I deleted the raw documents.

All scripts and logs are in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/leo-preview-1/`.

## Renders
All are in `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/npc-n0005/rust-export/render/`. I overwrote none of the sample's files.

- **Comparison sheets** (left is the sample, right is the Rust export):
  - `compare-accessory-chest.png`: look at this first.
  - `compare-armour-belt.png`
  - `compare-armour-chest.png`
  - `compare-front.png`: the sample's `tinted-front` beside the Rust export.
  - `compare-head.png`: three panels: the sample's `tinted-head`, the Rust export, and a Blender test with the cutoff-0 cards blended.
- **Every look-00 part together** (body, hair, wear-body, wear-leg, ab, aa, al, ac): `leo-front`, `leo-back`, `leo-side`, `leo-chest`, `leo-belt`, `leo-head`, `leo-head-side`.
- **One part alone:** `armour-{front,back,chest,belt,chest-back}` and `accessory-{front,back,chest}`.
- **The sample's same parts at the same camera:** `sample-armour-{front,back,chest,belt}` and `sample-accessory-{front,chest}`.
- **Test only, not the export:** `test-alfa-blend-leo-{head,front}`.

The exported glTF files and textures are in `rust-export/<part folder>/` (44 MiB in all, 23 MiB of it renders).

## Checks
- **Chains cut out: pass.**
  - All 3 accessory materials are MASK at cutoff 0.4706 (`alphatest_ref` 120/255), and Blender wires each through an alpha-clip math node.
  - 7.9% of the base map's (`ac260000_NUKI`) texels are below the cutoff.
  - The sample wrote these materials OPAQUE (Blender takes no alpha from them), which is where the black rectangles came from.
- **Belt cut out: pass.** All 8 ab210000 materials are MASK at 0.4706 (texels below the cutoff: 31.3% in `_0_NUKI`, 19.7% in `_2_NUKI`, 6.6% in `_3_NUKI`). In `compare-armour-belt.png`, the black behind the woven belt and the side straps in the sample is gone.
- **No orphan nodes: pass.**
  - Every node is reached from the scene in every exported file (ab 46/46, pl 151/151, ac 28/28, hr 29/29, wb 72/72, aa 57/57, al 16/16, wl 14/14).
  - Blender's only extra collection is `glTF_not_exported`, which holds its own Icosphere bone shape, one per import.
- **No shadow meshes drawn: pass.**
  - The body's `OBJ_Shadow__` and its lower-LOD meshes have no node, so Blender creates no object for them.
  - In ab210000, the 6 mesh-only primitives are the `IASkinBridge4wt` ones (`bridge: true`, draw_mode 4128, `hidden: not_in_default_pass`). The sample drew them as black untextured panels, which caused most of its dark chest (`compare-armour-chest.png`).
- **Smooth normals: pass.** The cloak, chest plate and belt shade smoothly in every view.
- **Metallic 0: pass.** Every exported material has `metallicFactor` 0.

## Defect found: alpha cards with `alphatest_ref` 0 render opaque
The cause is in `D:/ddon-client-explorer/crates/ddon-cli/src/model/export.rs:696-706` (`fn alpha`): any material with `alphatest` set becomes MASK at `alphatest_ref/255`, and the blend state is only checked when `alphatest` is off.

**The affected materials** (from `material_alpha_bits.log`, the `.mrl` MATERIAL_INFO): all have `alphatest` true, `alphatest_ref` 0, `alphatest_func` 4 and `bsstate` 599454088.
- In `pl000000_00.mrl`: materials 14-17, i.e. `OBJ_Alfa__` (eyebrows), `OBJ_Alfa__shadow`, `OBJ_Crack__pawn` and `OBJ_Crack__pL`.
- In `hr101003.mrl`: material 0, `OBJ_Alfa__10`.

**The other alpha materials:** the opaque ones and the MASK ones that work (`OBJ_Hair__` at ref 95, `OBJ_Hair__10` at ref 100) use `bsstate` 1655886214.

**What happens in Blender:** these become glTF MASK with `alphaCutoff` 0.0, every texel passes, and the importer connects no alpha (`alpha_from=None` in `render_leo.log`). Yet 97.8% of the eyebrow map's texels and 88.8% of the crack map's are below 0.47.

**Result:** a dark band over the eyes and forehead, plus dark hair-card strands (`leo-head.png`). Linking each card's texture alpha and blending it in Blender removes the band (`test-alfa-blend-leo-head.png`).

**Possible fixes** (proposals only; neither is verified):
- choose BLEND when the blend state blends, even with `alphatest` set; or
- treat ref 0 under a strict "greater" test as cutting alpha 0.

## Still differs from the sample (expected)
- No armour colour (ColorNo 20 through `_CMM`): the armour is the untinted grey. The sample's tinted render has no armour colour either.
- Hair and skin tints are not applied: the hair is the grey map, where the sample's tinted file has blond hair.
- Part variants: every variant of ab210000 is drawn (parts_no 130-140), and so is every body region. NPC-SAMPLE-2 used the game's part and hide rules instead.
- The face-shape sliders and the eyebrow colour are not applied.
- The Pawn crack cards (`OBJ_Crack__*`) are still drawn. They sit under the armour, so they don't show here, and with cutoff 0 they would render opaque if visible.

## Not verified
- That `alphatest_func` 4 means "greater" (alpha > ref). No source I found names the enum.
- That `bsstate` 599454088 enables blending: `blends()` is private and I did not evaluate it on this handle. The only evidence is that it is the one state the cutoff-0 materials share.
- How many of the 14,048 models have `alphatest` with ref 0. MODEL-IBM-1's conformance check counts this (`tests/conformance/model_gltf.rs:286`), but I did not run it.

## Not done
- The hook refused my Write of `rust-export/README.md` (my role may edit only `specs/*/research/*`). Its intended text: open `render/compare-accessory-chest.png` first; the chains are in ac260000; `render/compare-head.png` shows the open cutoff-0 defect; `test-alfa-blend-*` are Blender-side tests only.
- No git state changed in either repository, and no model call was made.
