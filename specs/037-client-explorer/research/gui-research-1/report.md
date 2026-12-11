
**Summary (five lines)**
1. Recommended toolkit: eframe/egui 0.37 on its wgpu backend. The 3D viewport is an `egui_wgpu` paint callback that draws through a UI-free `ddon-render` crate (wgpu + glam). I ruled out iced, Slint, Tauri and Bevy; the reasons are in §1.
2. With what the explorer already reads, the GUI can draw these: textures, rCollision meshes, model skeletons and bounding volumes, rZone shapes and rLayout positions. Drawing model surfaces needs the input layouts in the client's own shader package `usershader/DDOShaderPackage.mfx`, which names 132 `IA*` layouts. Materials and animation each need one more decode.
3. B15 lead, not yet a decoding fact. Each `.sngw` byte XORed with the word `shYF` and then nibble-swapped gives Ogg Vorbis. I checked 200 sampled files: 1,764 Ogg page CRC-32s match and 0 fail, and the first word stands where `OggS` would be. The page CRC is a deterministic check.
4. Three pieces have to exist before or with GUI-0. The archive table must be readable without the whole file (410 archives are over 20 MB). The texture and ADPCM decoders must move out of `ddon-cli`, where they are `pub(crate)`. The client-folder index (336,551 files in 176,799 folders under `rom`) must exist.
5. Proposed package cut after CRATES-1: GUI-0, MEDIA-1, TOC-1, SNGW-1, then the texture and sound viewers and RENDER-0, MAP-1, MFX-1, MODEL-VIEW-1, MATERIAL-VIEW-1, MOTION-VIEW-1, then stage, events and text. This is a scope draft for the user, not a spec.

---

# GUI-RESEARCH-1: the explorer's GUI and rendering, researched ahead (037 B31)

Read-only. Explorer `main` 20e7ab2, ddon-extractor 2da9ef0c, PC client `D:/DDON_02030004/nativePC` (build 02030004), headers `D:/ddon-data-s2/recompilation/src` (from DWARF). The scripts and their outputs are under `specs/037-client-explorer/research/gui-research-1/scripts/`.

## Measurements

| What | Command (input) | Count |
|---|---|---|
| Archive entries | `python -X utf8 -I class_counts.py` (`D:/ddon-data-s2/client/02030004.csv`) → `class_counts.out.txt` | 319,556 entries, 16,923 archives with entries, 292 classes; largest `character_edit.arc` (1,452 entries) |
| Rendering-relevant classes (entries) | same | rTexture 81,927 (40.1 GB), rModel 14,048 (3.26 GB), rMaterial 14,122, rLayout 13,648, rCollision 3,350, rZone 3,141, rScheduler 2,476, rMotionList 1,818, rObjCollision 1,383, rGUI 484, rStageInfo 293, rStageAdjoinList 297, rGUIMapSetting 232, rFieldMapData 77, rMapSpotData 13, rEventParam 1 |
| Map entries under `ui/02_map` | same | rTexture 1,138, rGUIMapSetting 232, rFieldMapData 73 |
| Sound | same | rSoundSourceMSADPCM 90,483, rSoundBank 7,175, rSoundRequest 5,811; rSoundSourceOggVorbis 0 in archives |
| Client folder on disk | `fd -e arc . rom`, `fd -t f . rom`, `fd -t d . rom`, `fd -t f . sound`, `fd -t f .` (in `nativePC`) | 18,918 `.arc`; 336,551 files and 176,799 folders under `rom` (archives plus their contents extracted beside them); 19,950 files under `sound`; 356,532 files in total |
| Large archives | `fd -e arc -S +20m . rom`, `-S +100m` | 410 over 20 MB; 7 over 100 MB (`stage/st0200/st0200.arc`, …) |
| `.sngw` obfuscation | `sngw_xor_probe.py 12` → `sngw_xor_probe.out.txt`; `sngw_xor_probe.py 6 swap` → `sngw_xor_swap_probe.out.txt` | 19,274 `.sngw`. XOR alone finds no magic. XOR then nibble swap finds `OggS` at 58, `\x01vorbis` at 28, `\x03vorbis` at 101 and `\x05vorbis` at 211/221 in 6 of 6 files |
| `.sngw` Ogg page CRCs | `sngw_ogg_crc.py 200` (first 256 KiB of 200 files sampled evenly) → `sngw_ogg_crc.out.txt` | 200 of 200 files check; 1,764 pages checked, 0 failed; one key in all 200, `73685946` (`shYF`) |
| Input layouts in the shader package | `rg -a -o 'IA[A-Z][A-Za-z0-9_]{3,40}' usershader/DDOShaderPackage.mfx` → `mfx_ia_names.out.txt` | 134 matches, 132 distinct (IASkinTB1/2/4/8wt, IANonSkinB…TBN_4M, IASkinBridge*, IASkinOTB_4WT_4M, …) |
| MFX header | `xxd -l 64 DDOShaderPackage.mfx` | `MFX\0`; the word at +8 is `0x4363cdf4`, the `shader_version` every PC rMaterial holds |
| Input-layout hash rule | `ia_hash_check.py` → `ia_hash_check.out.txt` | 10 of 10 Albam hashes: the word's high 20 bits are the low 20 bits of JAMCRC(name). A first comparison against the high 20 bits matched 0 of 10 |

## 1. The toolkit ruling: eframe/egui with wgpu

| | egui/eframe | iced | Slint | Tauri | Bevy |
|---|---|---|---|---|---|
| Version, licence | 0.37.0, 2026-10-15, MIT OR Apache-2.0 | 0.14.0, 2025-12-07, MIT | 1.19.1, 2026-11-24, GPL-3.0-only OR Royalty-free-2.0 OR commercial | 2.13.0, 2026-11-28, Apache-2.0 OR MIT | 0.20.1, 2026-10-28, MIT OR Apache-2.0 |
| Large tables | `egui_extras` `TableBody::rows` / `heterogeneous_rows` lay out only the visible rows (docs.rs) | no built-in virtualization (vendor comparison) | rows virtualized, columns not | needs a JS virtual-scroll library | through bevy_egui, the same as egui |
| Trees for about 340k nodes | `egui_ltreeview` 0.10 (MIT), or a flattened list of expanded nodes through `ScrollArea::show_rows` | hand-built | hand-built | JS | as egui |
| 3D viewport | `egui_wgpu::CallbackTrait` (`prepare`, `finish_prepare`, `paint` inside egui's render pass) | `widget::shader` (feature `wgpu`) | `unstable-wgpu-29/30` features only | WebGL/three.js across IPC | native: skinning, animation, PBR |
| Fit | one language, immediate mode suits inspector panels, one wgpu device shared with the renderer | yearly releases (no stable release in the year since 0.14) | the royalty-free licence requires an AboutSlint widget or a badge and forbids exposing its APIs; cargo-deny would need a LicenseRef exception | two toolchains (npm), large buffers across IPC, against "Rust" | an ECS game loop for a data browser, breaking releases about every 3–4 months, heavy builds; its UI is egui anyway |

**Ruling: eframe (wgpu backend) + egui_extras + `ddon-render` (wgpu + glam).** egui is the only candidate that meets all four needs together:
- virtualized rows;
- a supported route to draw custom wgpu inside a panel;
- a licence like the project's;
- one language.

The renderer stays a separate crate that does not know egui. It takes `wgpu::Device` and `Queue` and draws into a target. That keeps it usable for headless thumbnails and PNG export, and for a later move if the UI changes. Use the wgpu that `egui_wgpu` re-exports (`egui_wgpu::wgpu`) so the versions cannot drift apart.

Known cost: egui rebuilds its UI every frame. An extensive row view must stay virtualized, and the model behind it is built once (a flattened index), never per frame.

## 2. Rendering MT Framework assets, per class

What each class needs in order to be drawn, what the explorer has today (`ddon-schema` at 20e7ab2), and what is missing.

| Class | What drawing needs | Has today | Missing |
|---|---|---|---|
| rTexture (81,927) | upload each mip and array layer; BC1/2/3/5/7 natively (wgpu `TEXTURE_COMPRESSION_BC`); RGBA8 and B4G4R4A4 expanded on the CPU; cube maps (type 6); the BCX transforms as a fragment step | the header, subresources per layer and mip, `MtFormat` (21 formats) and transforms in `ddon-cli/src/texture/format.rs` (`pub(crate)`) | move the format table and transforms into a library (MEDIA-1). The BCX layouts are still inferred (B10). PS4 pixel data is not drawn (PC first) |
| rCollision (3,350) | f32 xyz vertices (`Vertex`, 0x10) and `vert_index u16[3]` triangles (`Triangle`, 0x20); parts give ranges | all of it is decoded (`Collision::{triangles, vertices, parts}`, as generic `Record`s) | typed accessors, or `Record` field reads. **The first mesh the viewport can draw** |
| rModel (14,048) | the skeleton from `JOINT_INFO` (parent, local and inverse matrices); bounding sphere, box and OBB; then the vertex buffer by `inputlayout`, indices (u16) by `topology`, LOD (`lod` bits), parts | joints, matrices, `mJointTable`, parts, primitives (`vertex_stride`, `inputlayout`, `topology`, offsets), boundaries. Vertices and indices are kept as bytes | the input layouts: `nDraw::INPUT_ELEMENT` (DWARF: `sname`, `sindex:6`, `format:5`, `count:7`, `start:4`, `offset:9`, `instance:1`; `INPUT_ELEMENT_FORMAT` has 14 kinds: F32, F16, S16N, U8N, SCMP3N, …). The names are in `DDOShaderPackage.mfx` (132 `IA*`), and the hash rule is in Measurements. Position dequantization for the S16 skinned formats (by the model's bounding box, per Albam; not verified for DDON). Skinning: indices and weights per layout |
| rMaterial (14,122) | per material, its textures by role (albedo, normal, specular), alpha test, blend | `TEXTURE_INFO` (`dti`, `rpath`), `MATERIAL_INFO` (`dti`, `alphatest_ref`, `fog`, `tangent`, …). The state blocks are kept as bytes | decoding `nDraw::Material::STATE` (DWARF: `type:4` ∈ {FUNCTION, CBUFFER, SAMPLER, TEXTURE, PROCEDURAL}, `group:16`, `index:12`, `SHADER_STATE`). Group names come from the MFX. Resolving `rpath` to a `.tex` across files is the first real `FileSource` port (design-1 §4 deferred it to such a feature). The original shaders are B32's question; the viewer uses its own WGSL (albedo × Lambert, NM2/BC5 normal, alpha test) |
| rMotionList (1,818) | per motion: tracks (`MOTION_PARAM` `type`, `usage`, `jnt_type`, `jnt_no`), keys by the 17 `MOTION_PARAM::TYPE`s (DWARF `nMotion.h`: VECTOR3_CONST, LINEARKEY_16, POLAR3KEY, QUATKEY_48/40, HERMITE3, SMALLEST3, …), joint mapping through rModel's `mJointTable`, then skinning | the header and the offset table; motions are bytes in the PC layout | a motion decode in the domain (MOTION-DECODE, read-only first), the key decoders, and a timeline |
| rZone (3,141) | shapes as wireframes (`ShapeKind`), groups | read (PC layout) | nothing beyond typed shape accessors |
| rLayout (13,648) | set-info positions (cSetInfoCoord) as markers; real models need the OM, enemy and NPC resource tables | read | resolving a model per set-info (later) |
| Stage (`stage/stXXXX/*.arc`, 786 entries in st0200) | the stage's models and their placement | models, collision, zones and layouts each read | how stage parts are placed (scr models, rStageInfo 293 files, unread). Unknown |

**Drawable with today's formats:** textures, collision meshes, model skeletons and bounding volumes, zone shapes and layout markers.

**What each further piece adds:**
- **MFX input layouts:** untextured, unskinned model surfaces.
- **MATERIAL STATE + `FileSource`:** textured models.
- **MOTION decode + skinning:** animation.
- **Stage placement:** whole areas. Godbert's "game areas" are only partial too.

**Prior art:**
- **Albam** (github.com/Brachi/albam), a Blender add-on in Kaitai `.ksy`:
  - `mod-21.ksy` handles header versions 210, 211 and 212; DDON's is 210.
  - `tex-157` matches rTexture's version 157.
  - `lmt.ksy` handles versions 51 and 67; DDON's is 67.
  - `mfx.ksy` describes entries whose attributes carry `comp_type`, `comp_count` and `base_off`.
  - These are leads for byte layouts only. The DWARF headers above are the authority.
- **ddon-extractor (JavaFX desktop):** a file tree plus a deserialized view, and a map viewer (`MapMenuViewImpl.java`). It tiles `<field>_mNN_YYXX_FF00.arc` textures (512² each, `TextureNumX/Y` from rGUIMapSetting, `_ID.arc` fallback) and supports pan and zoom. It handles one floor only and leaves a TODO for rFieldMapData.
- **SaintCoinach/Godbert (WTFPL):** data display, plus renderers for equipment, monsters and areas (areas partial).
- **Not found:** a Noesis plugin for DD:DA or DDON `.mod`/`.lmt` (one search; Gibbed.MT and Riftstone cover archives and parameters).

## 3. Sound playback and 2D maps

**Playback:**
- **rodio 0.23.0** (2026-10-11, MIT OR Apache-2.0), with `default-features = false` and `playback` (cpal). Play a `SamplesBuffer` of the PCM the explorer already decodes.
- **MSADPCM** (90,483 `.xsew`): `ddon-cli/src/sound/decode.rs` (symphonia-codec-adpcm 0.6), moved to MEDIA-1.
- **`.sngw`** (19,274, loose under `nativePC/sound` only): with the transform above, it decodes through symphonia-format-ogg and symphonia-codec-vorbis 0.6.1 (MPL-2.0, the licence `deny.toml` already allows for symphonia).
- **Loops:** smpl loop points are not carried yet (E5C). Playing loops needs them.
- **Sound bank and request view:** sound IDs to waves, a browse view.

**B15 (SNGW-1):**
1. Model the file as key word + body, where the body is `swap_nibbles(byte ^ key[i & 3])`, and the decoded stream is Ogg with its first word replaced by the key.
2. Prove it with a round trip of all 19,274 files byte for byte, plus every Ogg page CRC.
3. The PS4 ELF has no such class (E5C), so the RFC 3533 CRC is the oracle, not a cited load. Whether that suffices as B15's "cited source" is a question for the user.

**Maps (MAP-1):**
- rGUIMapSetting (232 `.gmp`; the extractor's fields: `Center`, `FloorBaseId`, `FloorBaseSizeId`, `TextureNumX/Y`, `Rect`, `FoundationScale`, `OffsetPosX/Y`, `UseIdTex`, and shapes per floor) plus the 1,138 tile textures.
  - They give the map image per floor.
  - `FoundationScale` and `OffsetPos` are the likely world-to-map transform; unverified.
- **Overlays:** rLayout positions, rZone shapes, rMapSpotData (13) and rFieldMapData (77).
- The explorer reads none of rGUIMapSetting, rFieldMapData, rMapSpotData or rStageInfo today (`git grep` over `crates`: only `dti_table.rs` names them).
- **Drawing:** egui's painter suffices (a textured quad per tile, pan and zoom). No wgpu is needed.

## 4. The package cut (scope draft, after CRATES-1)

| Package | What | Crates | After |
|---|---|---|---|
| TOC-1 (domain) | read an archive's table from a prefix of its bytes (ARC/ARCC/ARCS), and one entry by its range; `ddon-client-fs` builds the folder and archive index as a sorted tree | none new | CRATES-1 |
| MEDIA-1 | move `texture/format.rs` and `sound/decode.rs` out of `ddon-cli` into a library (`ddon-media`), shared by CLI and GUI; no output change | image_dds, symphonia (existing) | CRATES-1 |
| SNGW-1 (domain) | rSoundSourceOggVorbis byte for byte, PCM through symphonia ogg+vorbis (B15) | symphonia-format-ogg, -codec-vorbis 0.6 | CORE (any time) |
| GUI-0 | new bin crate `ddon-gui`: eframe shell, open a client folder, virtualized tree, filter (globset), and a generic resource view: `AnyResource` through serde as a value tree beside `ClassInfo::field_table(layout)` ("schema beside values"), a hex view, export buttons calling the CLI's paths | eframe/egui/egui_extras 0.37, egui_ltreeview 0.10, a native file dialog | TOC-1 |
| GUI-TEX-1 | texture viewer: mips, layers, cube faces, transforms on and off, PNG/DDS export | — | GUI-0, MEDIA-1 |
| GUI-SOUND-1 | player for xsew and sngw; sound bank and request browse | rodio 0.23 (playback only) | GUI-0, MEDIA-1 (SNGW-1 for `.sngw`) |
| RENDER-0 | `ddon-render`: camera, grid, gizmos; rCollision meshes, model skeletons and bounds, zone shapes; `egui_wgpu` callback | wgpu (via egui_wgpu), glam, bytemuck | GUI-0 |
| MAP-1 | rGUIMapSetting and rFieldMapData in the domain; tiled map per floor; overlays | — | GUI-TEX-1 |
| MFX-1 (domain) | rShaderPackage `.mfx` read: input layouts (`INPUT_ELEMENT`), state and parameter names; shares the reading with B32 | — | CORE |
| MODEL-VIEW-1 | vertex decode by input layout, dequantization, topology, LOD; untextured surfaces | — | RENDER-0, MFX-1 |
| MATERIAL-VIEW-1 | STATE decode, the `FileSource` port (loose and archive), BC textures on the GPU, WGSL approximation | — | MODEL-VIEW-1 |
| MOTION-VIEW-1 | motion decode (17 key types), joint mapping, GPU skinning, timeline | — | MODEL-VIEW-1 |
| Later | stage assembly; events and scenes (`event/stXXXX/*.arc`); text boxes (rGUIMessage, rGUI 484 unread); AI FSM state graphs (rAIFSM) | node-graph widget (not evaluated) | — |

**What the domain must expose before GUI-0:**
1. table-only archive reads and single-entry reads;
2. the client index (fs adapter);
3. `AnyResource` + serde and `field_table` (design-1 §4 items 3–5, already planned);
4. the media decoders as a library;
5. later, byte spans per field for hex highlighting.

## Risks
- **The GPU in tests:** a viewer test needs a GPU. On Windows CI, wgpu's DX12 WARP adapter exists but is unproven here. Keep `ddon-render`'s logic (vertex decode, key decode, dequantization) CPU-testable, and the draw itself a thin layer.
- **Version coupling:** egui, egui_wgpu and wgpu move together. Pin through the re-export.
- **Input-layout data:** the IA rule is proven only on Albam's hashes. DDON's own `inputlayout` values in its 14,048 models are unmeasured, so the low 12 bits may not be an MFX index.
- **The BCX transforms are inferred (B10).** A viewer shows them as a reading aid, toggleable.
- **Scope:** stages and events have no researched placement data. Their cost is open.
- **`.sngw` coverage:** the key was checked on 200 of 19,274 files only.

## Open questions for the user
1. Is egui an acceptable look for the GUI? It is functional and tool-like, not native widgets.
2. Should the GUI be a separate executable (`ddon-gui`) or a `gui` subcommand of the CLI?
3. Is the Ogg CRC oracle (plus a byte-for-byte round trip) enough to close B15 without a cited load?
4. Viewer order after GUI-0: maps and sound first (cheap, visible), or the 3D path first?
5. Is PS4 rendering wanted? The PS4 textures may be tiled, and only PC is planned.

## Not verified
- That every `.sngw` uses the key `shYF`, and that whole files (past 256 KiB) decode. Not checked: a full playback through symphonia.
- That rGUIMapSetting's `FoundationScale` and `OffsetPos` are the world-to-map transform.
- The meaning of the `inputlayout` low 12 bits. The position dequantization rule for DDON. Whether `topology` means strips or lists.
- iced's lack of table virtualization (the source is a vendor page). Godbert's UI and 3D libraries (the README does not name them).
- The versions of egui_ltreeview's egui dependency, a file-dialog crate and glam (not fetched).

## Sources
- crates.io API, read 2026-12-01: egui, iced, slint, bevy, wgpu, tauri, rodio, symphonia-codec-vorbis, egui_ltreeview (`https://crates.io/api/v1/crates/<name>`).
- https://docs.rs/egui-wgpu/latest/egui_wgpu/trait.CallbackTrait.html; https://docs.rs/egui_extras/latest/egui_extras/struct.TableBody.html; https://docs.rs/iced/latest/iced/widget/shader/index.html; https://docs.rs/slint/latest/slint/; https://slint.dev/terms-and-conditions.
- https://gpui-kit.com/docs/comparison/ (a vendor page); https://www.ruststudio.org/rust-gui-framework-comparison; https://www.pistack.xyz/posts/2026-08-25-rust-gui-frameworks-egui-iced-slint-comparison/ (search results, background only).
- Albam: https://github.com/Brachi/albam (README; `albam/engines/mtfw/structs/` with `mod-21.ksy`, `mfx.ksy`, `lmt.ksy`).
- https://github.com/xivapi/SaintCoinach (Godbert); https://github.com/gibbed/Gibbed.MT; https://www.nexusmods.com/dragonsdogma/mods/1174 (Riftstone).
- RFC 3533 §6 (the Ogg page CRC).
- Local:
  - the explorer at 20e7ab2: `crates/ddon-schema/src/{model,material,texture,collision,zone,motion_list,stage_layout}.rs`, `crates/ddon-cli/src/{texture/format.rs,sound.rs,sound/decode.rs}`, `crates/ddon-container/src/archive.rs`;
  - ddon-extractor: `desktop/.../view/map/MapMenuViewImpl.java`, `lib-season2/.../entity/ui/GUIMapSetting*.java`;
  - `D:/ddon-data-s2/recompilation/src/XFramework/{nDrawInputLayout.h,nMotion.h,nDrawMaterial.h}`.

**Files (all under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-research-1/scripts/`):** `class_counts.py` and `.out.txt`, `sngw_xor_probe.py` with `sngw_xor_probe.out.txt` and `sngw_xor_swap_probe.out.txt`, `sngw_ogg_crc.py` and `.out.txt`, `ia_hash_check.py` and `.out.txt`, `mfx_ia_names.out.txt`.
