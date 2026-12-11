
Summary:
1. **Draw order.** Instances and objects follow the same rule. Siblings are sorted by `Priority` ascending, with a stable bubble sort, and drawn depth-first in that order. Lower priority is drawn first (behind), higher in front. The trial's object guess (higher in front) holds; its instance guess (higher behind) is wrong.
2. **Masks.** Types 1, 2, 4 and 5 are stencil masks; 3 and 6 are alpha masks. ON (1) draws the children inside the mask and REVERSE (2) outside. The `_ADD` types (4, 5) add to the enclosing mask. The mask polygon only writes the stencil and is not drawn visibly. Nothing here is a scissor.
3. **Blend.** `BlendState` is `nGUI::BlendState::BLEND_MODE`. Each value names a shader state object, proven by matching a CRC: 19 of 21 states named, including 0 BSDefault, 1 BSBlendAlpha, 3 BSAdd, 5 BSAddAlpha, 10 BSAddColor, 15 BSRevSubColor and 18 BSGUIColorBlendAlphaAdd. The actual blend factors are not in the ELF.
4. **Anchoring.** Screen origin is the top-left of the view rectangle, y down. `Alignment` 1..9 replaces the parent's translation with that point of the rectangle; 0 keeps the parent's. `ResolutionAdjust` picks one of 11 scale pairs computed from view size / `viewSize`.
5. **rBrowserFont is decoded.** The block is a 1024×1024 texture of 16-bit texels holding 4 glyph pages, one 4-bit coverage nibble each. The cells are 32×32 (glyph 30×30, offset 1), and glyph slots follow a Shift-JIS order (8,057 slots). The PC `.bft` stores each texel byte-swapped (read it big-endian). Measured: all 8,057 cells are non-empty and every one is mapped.

# GUI-ELF-EVIDENCE-1 (037 B108; for B89 GUI-RENDER-1 and B86 FONT-READ-1)

**Sources.** IDA 9.5 on a private copy, `C:/ddon-dwarf-reconstructor-rust/target/ida/guielf1/DDOORBIS.elf.i64`.
- `private_copy.sh` checked the input SHA-256 against the ELF.
- `idc.get_idb_path()` confirmed the copy; 64-bit, image base 0.
- Read-only: no rename, retype, comment or save.
- Names and field offsets come from the database's DWARF-derived types. Enum names come from the bundle `output_2026-12-01_024_merge900/shared/nGUI.h`.
- Below, "pseudo" means Hex-Rays output. It corroborates the code; it does not replace the instruction lines quoted.

## 1. Draw order

**Instances: `cGUIInstance::msgDraw` (0x106c430–).**
- When the parent's `mAttr & 0x40000` is set, its child list is bubble-sorted. The flag is set by `cGUIInstance::setPriority` (0x106c2c0–0x106c2e4): `BYTE2(mpParent->mAttr) |= 4`, with the priority clamped to 0xFFFF.
- The compare is at 0x106c4b9–0x106c4bf: `mov edx,[rdi+cGUIInstance.mPriority]; cmp edx,[rax+cGUIInstance.mPriority]; jnb` (no swap when next ≥ current). The nested copy is at 0x106c629–0x106c62f.
- Two nodes swap only when next < current, so the list ends ascending and equal priorities keep their file order.
- The walk is depth-first in list order. For each child it calls vfunc 12 (beginDraw) and vfunc 13 (draw), then the child's children, then vfunc 14 (endDraw).
- A child is drawn only when `(mAttr & 9) == 9` and its `mDrawView` bit for the current viewport is set.

**Objects.**
- `cGUIObject::setPriority` (0x107f300–0x107f359) stores a u16 at +0x60 (`mPriority`) and sets the parent's `mAttr |= 0x80000` (`or byte ptr [rax+mAttr+2], 8`, 0x107f354). `initProperty` does the same (0x107f8cc).
- `cGUIObjRoot::msgPlay` (0x1080c70–0x1080ff1) sorts every object that has 0x80000 set. The compare is at 0x1080f09–0x1080f13: `movzx edx,word [rax+60h]; movzx edi,word [rcx+60h]; cmp; jnb`. It is the same ascending, stable sort. The flag is cleared at 0x1080fb7 (`and r9d,0FFF7FFFFh`).
- `cGUIObjRoot::msgDraw` (0x1081000–0x1081157) then builds a draw list depth-first in list order: begin+draw on entry, end on exit.

**Painter's order.**
- Polygon vertices have z = 0 (`cGUIObjPolygon::draw` 0x10867e0–0x1086bea).
- `uGUI::draw2D` (0xf015a0–0xf0195f) gives the whole unit a single draw key, `(uGUI.mPriority + mScreenLayer<<20) << 5`, before `msgDraw`.
- So within one GUI, submission order is the visible order: later is in front.
- Unproven: that cDraw keeps submission order among packets with equal keys.

**Verdict.**
- Objects, higher in front: **holds**.
- Instances, higher behind: **refuted**. The ELF orders instances like objects.
- With the ELF's rule, the title's `bg00`/`bg01` (Priority 60, an opaque black 5000×5000 `BlendAlpha` polygon, one DEFAULT sequence) are drawn last and cover the screen. That is the trial's `fronthigh` picture.
- The PS4 ELF has no `bg00`/`bg01` strings, and the title (`l_uGUITitle`) is PC launcher code. The likeliest reading is that the launcher hides or fades these instances at run time. That is unproven here.
- Measured tree: `scripts/gui-elf-evidence-1/inst_table_title.out.txt`.

## 2. Masks (`nGUI::MASK_TYPE`)

The mask type is read in `cGUIObjPolygon::beginDraw` (0x10867a0–0x10867dc) and in `cGUIInstAnimation::beginDraw` (0x1072210–0x10724ea, the instance's own mask at +0xE8 low 4 bits):
- `bt 0x36` (0x10867b1/b6) selects types {1, 2, 4, 5}: `nGUI::Draw::beginStencilMask(type)`, skipped when `drawObj.mAttr & 4`, which `uGUI` sets when it uses the stencil itself (uGUI attr 0x10).
- `bt 0x48` (0x10867c9/ce) selects types {3, 6}: `beginAlphaMask(type)`.
- End: `cGUIObjPolygon::endDraw` 0x1086bf0–0x1086c29.

**Stencil masks (`beginStencilMask` 0x11bed20–0x11bf62c, `applyStencilMask` 0x11bf630–0x11bf700, `endStencilMask` 0x11bf720–0x11bf8ae).**
- **First mask of a frame:** a full-screen quad is drawn with depth-stencil state 736 and blend state 401 to clear the stencil. The stencil ref is incremented and the write state `dword_2518DB0[depth][1]` is set.
- **Mask polygon:** while the write mode (1 or 4) is set, `nGUI::Draw::setBlendState` (0x196f310–0x196f526) ignores the object's own `BlendState` and uses state 401, with alpha test on (`or rcx,180021h`, 0x196f46e). So the polygon writes the stencil where it passes the alpha test and is not drawn visibly.
- **After the polygon draws:** `applyStencilMask` (called at the end of Polygon, Texture and TextureSet draw) sets the test state for the children:
  - ON and ON_ADD (stack value 1/4): column 2, inside the mask;
  - REVERSE and REVERSE_ADD (2/5): column 3, outside.
  - Inside/outside is read from the names and from the pair structure. The comparison functions are in the `DSS*` objects, which are not in the ELF.
- **`_ADD` types:**
  - inside an active mask, types 4/5 write with the current ref, without incrementing it: they add area to the enclosing mask;
  - at top level, 4 becomes 1 and 5 becomes 2.
  - Types 1/2 nested inside a mask increment the ref (a nested mask).
- **End:** `endStencilMask` pops the stack and restores the parent's test state, or column 0 (no mask) at depth 0.

**Alpha masks.** `beginAlphaMask` (0x11bf8d0) binds an alpha-map render target, clears it with a quad (depth-stencil 440, blend 733) and pushes the type. `setBlendState` then uses blend state 733 (first level), 734 (type 3) or 735 (type 6). `applyAlphaMask` binds the map for the children (state 2353).

**Verdict.** "Mask 1 clips children to my rectangle" **holds** for a solid polygon, but it is a stencil, not a scissor. The mask's shape is its alpha-tested pixels, and the mask itself is invisible. Masks nest and combine as above.

## 3. Blend

- `cGUIObjPolygon::draw` calls `setBlendState(drawObj, (BYTE)(this[+0xF8] >> 4))`. So `BlendState` is the `BLEND_MODE` enum, read from the same word as the mask (low 4 bits).
- Modes above 20 fall back to entry 0.
- Each entry of `BLEND_DATA_TABLE` (0x1c1d150, 21 × {SO_HANDLE, alphaTest}) is a handle laid out as `(JamCRC(name) & 0xFFFFF) << 12 | index`. Names were matched by `scripts/gui-elf-evidence-1/so_handle_names.py` (output `.out.txt`, exact 20-bit match):

| Mode | State object | Mode | State object |
|---|---|---|---|
| 0 | BSDefault | 10 | BSAddColor |
| 1 | BSBlendAlpha | 11 | BSBlendColor |
| 2 | BSBlendInvAlpha | 12 | BSRevSubAlpha |
| 3 | BSAdd | 13 | BSRevSubInvAlpha |
| 4 | BSMul | 14 | BSRevSubBlendAlpha |
| 5 | BSAddAlpha | 15 | BSRevSubColor |
| 6 | BSAddInvAlpha | 16 | BSRevSubBlendColor |
| 7 | BSBlendFactor | 17 | BSRevSub |
| 8 | BSBlendFactorAlpha | 18 | BSGUIColorBlendAlphaAdd |
| 9 | BSMax | 20 | BSGUIAddInvColor |

- Mode 19 (AddRGB) is unmatched.
- Alpha test is on for every mode except 19.
- The blend factors live in the shader package's state objects, not in the ELF.

**Verdict.**
- 1 as straight alpha and 5 as additive-with-alpha **agree with the names**.
- "0, 3, 10, 15 and 18 drawn as alpha" is **wrong** for 3 (Add), 10 (AddColor), 15 (RevSubColor) and 18 (ColorBlendAlphaAdd).
- For 0, BSDefault's factors are unknown.

## 4. Anchoring

**View rectangle and alignment points: `uGUI::calcMatrix` (0xf011a0–0xf01435).**
- View rect = (0, 0, viewSize.w, viewSize.h) when uGUI attr 4 is set and a resource is loaded. Otherwise it is (pos_0) + the viewport size, with `pos_0` = (0, 0) (initializer 0xd742b0).
- `mAlignmentPosition[a]` for a = 0..9:

| a | Alignment | Point |
|---|---|---|
| 0 | NONE | (0, 0) |
| 1 | LT | (l, t) |
| 2 | CT | (cx, t) |
| 3 | RT | (r, t) |
| 4 | LC | (l, cy) |
| 5 | CC | (cx, cy) |
| 6 | RC | (r, cy) |
| 7 | LB | (l, b) |
| 8 | CB | (cx, b) |
| 9 | RB | (r, b) |

- `updateResolutionAdjustScale(defaultSize = rGUI.mViewSize, viewSize)` is then called.
- `draw2D` maps pixels to clip space with `x·2/w − 1` and `1 − y·2/h`: origin top-left, y down.

**Scale table: `uGUI::updateResolutionAdjustScale` (0xf047e0–0xf04927).**
- sx = view.w / default.w and sy = view.h / default.h (vdivss 0xf047e8, 0xf047f6).
- `mResolutionAdjustScale[RESOLUTION_ADJUST]`:

| Value | Name | Scale (x, y) |
|---|---|---|
| 0 | FOLLOW | (1, 1) (`mScale` initialised to 1,1 at 0xd73cc1) |
| 1 | NONE | (1, 1) |
| 2 | VARIABLE | (sx, sy) |
| 3 | VARIABLE_STRETCH | max(1, ·) per axis |
| 4 | VARIABLE_SHRINK | min(1, ·) per axis |
| 5 | SMALLPROP | min(sx, sy) on both axes |
| 6 | SMALLPROP_STRETCH | max(1, min(sx, sy)) |
| 7 | SMALLPROP_SHRINK | min(1, min(sx, sy)) |
| 8 | BIGPROP | max(sx, sy) |
| 9 | BIGPROP_STRETCH | max(1, max(sx, sy)) |
| 10 | BIGPROP_SHRINK | min(1, max(sx, sy)) |

**Instance matrix: `cGUIInstNull::calcMatrix` (0x106fbb0–0x107012b).** The bitfield word at +0x90 holds, from bit 0: DrawPass:4, DepthState:4, Alignment:4 (bits 8–11), ColorControl:4, ResolutionAdjust:4 (16–19), ParentResolutionAdjust:4 (20–23), ReferencePosition:1 (24), ReferenceRotation:1 (25), ReferenceScaleX/Y/Z:2 each (26–31).
- Local = RotTransXYZ(rotation, position).
- **Parent frame P:** identity, unless:
  - ReferencePosition (`test eax,1000000h`, 0x106fc53): the parent's translation, replaced by `mAlignmentPosition[Alignment]` (z 0) when Alignment ≠ 0 (0x106fc67–0x106fc78);
  - ReferenceRotation: also the parent's normalised rotation.
- **Inherited scale:** the parent's row lengths divided by `ResolutionAdjustScale[ParentResolutionAdjust]` (vdivss 0x106fe4a). ReferenceScaleN = (inherit scale << 1) | (scale translation by the parent's scale).
- **Translation:** multiplied by `ResolutionAdjustScale[RA ≠ 0 ? RA : ParentRA]` (0x106ff8b). After composing with P, rows 0 and 1 (the size) are multiplied by the same pair (0x10700e7).
- Instance `mAttr & 0x200000` skips the resolution scaling and the alignment; meaning unproven.

**Verdict.**
- "Origin at the centre" is not a rule. It holds for the title only because its root `Null` has Alignment 5 (CC) (measured, `inst_table_title.out.txt`).
- Pinning to the 3×3 points **holds**, on top-left / y-down coordinates.
- `ResolutionAdjust` is not ignorable once the screen differs from `viewSize`. At 1280×720 = `viewSize` every factor is 1, so the trial's pictures are unaffected.

## 5. rBrowserFont (.bft)

**Readers.** In the PS4 ELF no code reads `rBrowserFont::mpFontData` (+0x78).
- `rBrowserFont::load` (0x648d90–0x648e57) reads version 0x20140000 and `mFontSize`, then the block.
- Only its own vtable and DTI reference `dti__3832`. `save` writes nothing.
- On PS4 the same fonts are loaded as textures: `sBrowser::loadFontData` (0x7309e0–0x730c7a) loads `browser_font_ps4` `RES_ID_FONTJPN00_DDS`/`01_DDS`, copies the mapped pixels and builds a GNM texture descriptor.
- `cBrowserPS4::initialize` (0x17bb0–0x17f44) passes them to the SNJ browser as `sysinf.d3dfnt[0..1]` with `d3dfntfmt` 131.
- The PC client also ships `fontjpn00_NOMIP.tex` as 1024×1024 `FORMAT_B4G4R4A4_UNORM` (`D:/ddon-data-s2/client/02030004/browser_font_win/etc/browser/fontjpn00_NOMIP.tex.json`).

**Layout, from the readers `snj_browser_font_load` (0x1388320–0x138855b) and `snj_browser_font_put1code` (0x138ca50–0x138da13).**
- **Font info:** `s_fntinf[0]` (0x1c20de0) = {filsiz 0x200080, imgw 1024, imgh 1024, fntw 30, fnth 30, fntmgn 2, fntdatidx {0, 1}}.
- **Texels:** a 1024×1024 block of 16-bit texels, pitch 2048 bytes (2,097,152 bytes = `mFontSize`).
- **Glyph slots:** each code range of the u16[9][2] table at 0x1c20db0 is walked in order: 0x21–0x7E, 0xA1–0xDF, 0x8140–0x84BE, 0x8740–0x879C, 0x889F–0x9872, 0x989F–0x9FFC, 0xE040–0xEAA4, 0xED40–0xEEFC, 0xFA40–0xFC4B.
  - A code gets the next slot when `is_sjis(c) || c <= 0xFF` and c ∉ {0, 0x0A, 0x8140}.
  - `is_sjis` = lead byte 0x81–0x9F or ≥ 0xE0, and trail byte 0x40–0x7E or 0x80–0xFC.
  - This gives 8,057 slots.
- **Slot to cell:**
  - file = slot / 4096 (fontjpn00, fontjpn01);
  - page = (slot % 4096) / 1024;
  - cell k = slot % 1024, at (1 + 32·(k % 32), 1 + 32·(k / 32)), 30×30.
- **Coverage** = (texel >> 4·page) & 0xF. The renderer averages the centre texel with its 4 neighbours × 255/15 and writes RGB555.
- **PC byte order:** the PC `.bft` stores each texel byte-swapped relative to the ELF's native little-endian read. Reading big-endian makes page p nibble p. Read little-endian, pages 0..3 land in nibbles 2, 3, 0, 1 (`bft_code.out.txt`, `bft_pages.out.txt`).
- **Measured** (`bft_decode.py` on `D:/DDON_02030004/nativePC/rom/launcher/ui/l_uGUITitle/etc/browser/fontjpn0{0,1}.bft`, output `bft_decode.out.txt`):
  - both files have version 0x20140000;
  - every page has 1,024 of 1,024 non-empty cells, except file 1 page 3 with 889 non-empty for 889 mapped slots;
  - 8,057 non-empty = 8,057 slots;
  - ASCII art shows 'A' (0x41), あ (0x82A0), 欺 (0x8B5C), 治 (0x8EA1) and ⅰ (0xFA40) at their computed slots.
- **For FONT-READ-1:** export as 4 coverage pages per file, or as BMFont with 8,057 chars, code → Unicode through cp932. The round trip is exact by construction (byte-swap back).

## Corrected rules (spec for GUI-RENDER-1)

1. **Order.**
   - Before drawing, sort each sibling list (instances and objects alike) by `Priority` ascending, stable.
   - Walk depth-first, a parent before its children.
   - Later draws go in front. No per-kind reversal.
2. **Coordinates.**
   - Top-left origin, y down. The view rect is (0, 0, viewSize) of the rGUI, or the target size.
   - Instance with ReferencePosition and Alignment a ≠ 0: its translation origin is the a-point of the rect. Otherwise the parent's origin.
   - Apply ReferenceRotation/ReferenceScale as in §4, and the ResolutionAdjust table, where FOLLOW = inherit the parent's mode.
3. **Masks.**
   - Mask 1/4: render children only where the mask polygon's alpha-tested pixels are. Mask 2/5: only outside.
   - Nested 1/2 intersect. 4/5 nested union with the enclosing mask.
   - The mask polygon itself is invisible.
   - 3/6: alpha-map mask (children modulated by the mask's alpha; the exact modulation is unproven).
4. **Blend.** Map by the state-object names in §3. Never fall back to alpha for 3, 10, 15 or 18.
5. **Fonts.** rBrowserFont as in §5.

## Unproven

- **Blend factors:** the actual factors of each `BS*`, and the meaning of blend 401 and blend 733–735 and depth-stencil state 736/440. They need the shader package's state objects.
- **cDraw:** whether cDraw keeps submission order among packets with equal keys.
- **Title `bg00`/`bg01`:** what the launcher does to them. No launcher code is in this ELF.
- **Initial sort:** that an instance's initial `Priority` goes through `setPriority`, which sets the parent's sort flag at load; the object path (`initProperty`) is proven.
- **Inside/outside:** stencil column 2 = inside and column 3 = outside is inferred from the ON/REVERSE pairing, not read from the DSS.
- **Mode 19:** the state-object name of mode 19 (AddRGB).
- **Instance `mAttr` 0x200000:** what the flag means.
- **PS4 texel order:** whether the PS4 DDS stores the same texel bytes the ELF reads. The PC byte swap is measured; the PS4 file was not read.

## Files

All under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/gui-elf-evidence-1/`:
- `bft_decode.py`, `bft_pages.py`, `bft_code.py` and their `.out.txt` files;
- `so_handle_names.py` and `so_handle_names.out.txt`;
- `inst_table.py` and `inst_table_title.out.txt`.

The private IDA copy is `C:/ddon-dwarf-reconstructor-rust/target/ida/guielf1/`.
