
Summary:
1. The eye band is gone. At explorer main 062746f, the five cutoff-0 cards (`OBJ_Alfa__`, `OBJ_Alfa__shadow`, `OBJ_Crack__pawn`, `OBJ_Crack__pL` in pl000000_00 and `OBJ_Alfa__10` in hr101003) export as BLEND. Blender blends each one with the texture's alpha, and the head now matches LEO-PREVIEW-1's Blender-side blend test to under 0.005% of pixels.
2. Look at this first: `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/npc-n0005/rust-export-2/render/compare-face.png`. It shows the sample, LEO-PREVIEW-1 and this run side by side.
3. The chains and belt still cut out: every armour, accessory and wear material is MASK, now at 121/255 (0.4745) instead of 120/255. Outside the head and side views, under 0.005% of pixels changed in any view. I see no sorting artefacts at these cameras.
4. The normals shade smoothly, but B112 changed nothing that is drawn on Leo. Every normal it moved (1,453) is in a mesh with no node: shadow, LOD or bridge meshes. The drawn normals are the same as LEO-PREVIEW-1's.
5. These differences from the sample remain: armour colour (B69 and B71), hair, skin and eyebrow colour and the face sliders (B105, applied by B62), and every part variant, body region and Pawn crack card still drawn (B104's rules, applied by B62). None is unowned.

# LEO-PREVIEW-2: Leo re-exported at explorer main 062746f, after the alpha rule and the PC normals

## Commands
- **Build:** `cargo build --release --locked -q -p ddon-cli` in `D:/ddon-client-explorer`, which was on `main` at HEAD `062746fb09b99089cd07f591172a8763d49b0b67` with a clean tree. `CARGO_TARGET_DIR` was `C:/ddon-dwarf-reconstructor-rust/target/explorer/main-release`. It exited 0; the log is `build.log`.
- **Export:** `research/scripts/leo-preview-2/export_parts.sh` is LEO-PREVIEW-1's script with only the output folders changed.
  - It runs `ddon-client-explorer.exe model export <root>/<model>.mod --mrl <root>/<model>.mrl --effect D:/DDON_02030004/nativePC/usershader/DDOShaderPackage.mfx --tex-root <root> --out rust-export-2/<folder>/<name>.gltf`.
  - `<root>` is `C:/ddon-dwarf-reconstructor-rust/target/scratch/npc-n0005/root/`, read only.
  - It exported the same 8 parts: ab210000_00, pl000000_00, ac260000_00, aa200000_00, al230000_00, wb240000_00, wl250000_00 and hr101003. All exited 0.
  - The `missing` lines match LEO-PREVIEW-1's (the run-time `scr\sky\DDCube0_CM`): ab 4, aa 3, al 3, ac 1.
- **glTF structure:** `python -X utf8 -I gltf_summary.py <8 gltf>`, logged to `gltf_summary.log`. No orphan nodes in any file (ab 46/46, pl 151/151, ac 28/28, hr 29/29, wb 72/72, aa 57/57, al 16/16, wl 14/14).
- **Renders:** `C:/Tools/blender-5.3/blender.exe -b --factory-startup --python render_leo.py -- <prefix> <views> <gltf>…`, logged to `render_leo.log`, `render_armour.log`, `render_accessory.log` and `render_face_*.log`.
  - The cameras and lights are LEO-PREVIEW-1's: front, back, side, chest, belt, chest-back, head and head-side.
  - I added two things:
    - a `face` close-up: orthographic at (0,-2,167), size 18;
    - per-mesh `NORMALS` lines counting the corners whose custom normal faces away from their face (dot < 0) or sits below 0.5.
  - The script also prints, for each material, its render method, whether its transparency overlaps and whether it culls back faces.
- **Normals between the two exports:** `python -X utf8 -I normals_diff.py <old.gltf> <new.gltf>` (logged to `normals_diff.log`) and `normals_drawn.py` (logged to `normals_drawn.log`).
- **Pixel diffs:** `blender -b --python pixel_diff.py -- <old dir> <new dir> <names>` counts pixels whose RGB changed by more than 4/255. Logs: `pixel_diff.log`, and `pixel_diff_vs_test.log` for the comparison with LEO-PREVIEW-1's `test-alfa-blend-*` renders.
- **Sheets:** `side_by_side.py`, logged to `side_by_side.log`.

All scripts and logs are in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/leo-preview-2/`.

## Renders
Everything is in `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/npc-n0005/rust-export-2/render/`. The glTF files are in `rust-export-2/<part folder>/`; the folder holds 48 MiB, 27 MiB of it renders. No file of LEO-PREVIEW-1's or the sample's was written.

- **Sheets** (left the sample, middle LEO-PREVIEW-1, right this run):
  - `compare-face.png`: look at this first.
  - `compare-head.png`, `compare-head-side.png`, `compare-front.png`, `compare-back.png`, `compare-side.png`: the sample panel is `game-parts/render/tinted-*`.
  - `compare-accessory-chest.png`, `compare-armour-chest.png`, `compare-armour-belt.png`, `compare-armour-back.png`: the sample panel is LEO-PREVIEW-1's `sample-*`.
- **Every look-00 part together:** `leo-{front,back,side,chest,belt,head,head-side,face}.png`.
- **One part alone:** `armour-{front,back,chest,belt,chest-back}.png` and `accessory-{front,back,chest}.png`.
- **The face camera's other panels:** `sample-face.png` (from `n0005_00_combined_game_tinted.gltf`) and `preview1-face.png` (the LEO-PREVIEW-1 export).

## Checks
- **The eye band is gone: pass.**
  - `compare-face.png` and `compare-head.png` show no dark band over the eyes and forehead, and no white rims round the eyes.
  - In `leo-head`, 2.75% of the pixels changed from LEO-PREVIEW-1, inside the box (205,9)-(501,324), which is the face and hair.
  - Against LEO-PREVIEW-1's Blender-side test (`test-alfa-blend-leo-head`), under 0.005% of pixels differ: the exporter now produces what that test made by hand.
- **The eyebrow, eye-shadow and hair cards are blended: pass.**
  - `gltf_summary.log` shows pl000000_00 with 4 BLEND materials (`OBJ_Alfa__`, `OBJ_Alfa__shadow`, `OBJ_Crack__pawn`, `OBJ_Crack__pL`) and hr101003 with `OBJ_Alfa__10` as BLEND.
  - In `render_leo.log`, each of the five is `render=BLENDED alpha_from=TEX_IMAGE`; in LEO-PREVIEW-1 they were `DITHERED alpha_from=None`.
  - `OBJ_Hair__` stays MASK at 96/255 (0.376) and `OBJ_Hair__10` at 101/255 (0.396), both GREATER with refs 95 and 100.
  - The hair strands no longer draw dark (`compare-head-side.png`). The brows are now faint and grey, close to the sample's light brows, apart from the colour (see below).
- **The chains and belt are still cut out: pass.**
  - All 8 ab210000, 3 ac260000, 4 aa200000, 6 al230000, 2 wb240000 and 1 wl250000 materials are MASK at 0.4745 (121/255, GREATER at ref 120), none BLEND.
  - `compare-accessory-chest.png` and `compare-armour-belt.png` show no black rectangles, as in LEO-PREVIEW-1.
  - Pixel change from LEO-PREVIEW-1 (`pixel_diff.log`):
    - `armour-*`, `accessory-*`, `leo-chest` and `leo-belt`: 0.0000 of 600k-640k pixels each (a few edge texels at the cutoff);
    - `leo-front`: 0.26%, all inside the head box (263,81)-(342,160);
    - `leo-side`: 0.20%, head and shoulder.
- **No new sorting artefacts: pass at these cameras.**
  - In this scene the only BLEND surfaces are the 5 face and hair cards. In `compare-face`, `compare-head` and `compare-head-side` I see no card drawn over the hair or face in the wrong order, and no hair showing through the head.
  - Caveat: EEVEE sorts blended surfaces per object, and transparency overlap is on, so other cameras or another renderer may order them differently. Only these views were checked.
- **Normals shade smoothly: pass, but B112 changed nothing drawn on Leo.**
  - Blender reads the same numbers as for LEO-PREVIEW-1's export: 47 of 55 mesh objects have custom normals (the other 8 are the importer's Icosphere bone shapes). Of 52,365 corners, 144 (0.27%) face away from their face and 601 (1.15%) sit below 0.5. LEO-PREVIEW-1's export gives exactly the same counts (`normals_preview1.log`).
  - The vertex bytes did change (7 of 8 `.bin` files differ; wl250000 is identical). `normals_diff.py` finds 1,453 normals moved by more than 1 degree, nearly all by more than 10 degrees and up to 176.9 degrees.
  - `normals_drawn.log` shows 0 of the moved normals in meshes a node draws, and all of them in meshes with no node (the shadow, LOD and `IASkinBridge4wt` bridge primitives):
    - pl 186 of 1,203;
    - ab 492 of 492;
    - al 398 of 398;
    - hr 133 of 133;
    - aa 120 of 120;
    - wb 94 of 94;
    - ac 30 of 30.
  - So on Leo, B112 fixed only primitives that are never drawn, and the drawn normals were already right.

## Still differs from the sample
| Difference | Material / piece | Owner |
|---|---|---|
| Armour is colourless (ColorNo 20 through `_CMM`); the sample has no colour either | every `OBJ_EQ_*` in ab210000, aa200000, al230000, ac260000 and wb240000 | B69 MATERIAL-STATES-1 (running) and B71 MATERIAL-TRANSLATE-1; B70 (done) supplies colour set 20 |
| Hair is the grey map, where the sample is blond | `OBJ_Hair__10` and `OBJ_Alfa__10` in hr101003 | the NPC's edit data, B105 EDIT-DATA-1 (`.ned`), applied by B62 NPC-EXPORT-1; the colour-mask translation is B71 |
| Skin tint and eyebrow colour not applied (the brows are faint grey) | `OBJ_Skin__*` and `OBJ_Alfa__` in pl000000_00 | B105, applied by B62 |
| Face-shape sliders not applied | the pl000000_00 face | B105 (`.edt`/`.ned` slots), applied by B62 |
| Every ab210000 part variant (parts_no 130-140) and every body region drawn | ab210000_00, pl000000_00 | the rules are B104 PARTS-DISPLAY-1 (done, in ddon-client); `model export` applies none of them; B62 NPC-EXPORT-1 does |
| Pawn crack cards drawn (now blended, under the armour, not visible) | `OBJ_Crack__pawn` and `OBJ_Crack__pL` in pl000000_00 | B104's scar and crack rules, applied by B62 |
| The run-time cube map `scr\sky\DDCube0_CM` is missing | ab, aa, al, ac | not a defect: run-time only, as the sample's README explains; B107 RESOLVE-1 will report it as Missing (RunTimeOnly) |

The sample's black collar, black chest panels and black hem edge are the sample's own defects (OPAQUE materials and bridge meshes drawn), not differences to fix in the export.

## Not verified
- Blended-surface ordering beyond these 10 cameras, and in renderers other than EEVEE.
- The 144 drawn corners whose normal faces away (largest shares: ab210000 `OBJ_EQ_High__4` mesh `primitive_2.002` at 7.4% and ac260000 `OBJ_EQ_Mid__4` at 6.7%). They were the same before B112, they cause no visible shading fault in the renders, and I did not check whether the game's data stores them that way.
- That `OBJ_Alfa__shadow` (eye shadow, `pl000000_inside_BM`, 95.9% of its texels at alpha 1) looks as it does in game: blended at this alpha, it is nearly opaque. It shows no fault at the face camera.

## Not done
- No git state changed in either repository. No model call was made. Nothing was written under `D:/DDON_02030004` or `D:/ddon-data-s2/client`.
- The only writes were under `specs/037-client-explorer/research/scripts/leo-preview-2/` and `target/explorer-samples/npc-n0005/rust-export-2/`. A scratch copy of two LEO-PREVIEW-1 test PNGs went to `rust-export-2/render/tmp-diff/` for the pixel diff and was deleted afterwards.
