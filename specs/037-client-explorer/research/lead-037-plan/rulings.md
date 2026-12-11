# LEAD-037-PLAN: the coordinator's rulings (2026-12-07)

MorphoServer's read (B2570) measured the eight classes left (beside the effect pair, B2563) and proposed nine rulings. Lead 287 of 297. The read is read-only: IDA ran on a private copy, closed unsaved.

| Ruling | Class and field | Ruled | Rests on |
|---|---|---|---|
| R1 | rMaterial `states.constants` | 32-bit words | rMaterial::loadEnd 0x13B7FA0 hands each block to 0x131BAF0, which memmoves it whole; its per-state switch only rebases the cbuffer pointer. Nothing in the load reads a constant element by element. |
| R2 | rMaterial `animation.fill` | derived | 26 lists (13 distinct) hold 16 bytes of f32 1.0, then 0xCD, past animation_bufsize; the writer emits them. |
| R3 | rMaterial animation keys, PARAM types 6 and 7 | **superseded by EDIT-MATERIAL-2's read:** typed from the reader as KEY_TEXCOORD (frame, MtFloat4 value, rad; 24 bytes) | the key reader 0x1316890 does have a case, shared by types 6 and 7, and nDrawMaterial.h names the layout; the proposal had said it had none |
| R4 | rShader2 blend `wmask` | `[u8; 8]` masks, one per render target | a per-target value, not a byte buffer |
| R5 | rSoundSourceMSADPCM `tIME` and `ver.` | derived where a census over the 90,483 files shows them constant; else 32-bit words | 28 bytes with no source for their layout |
| R6 | rDeformWeightMap `soft_body_vb` | 32-bit words, mSoftBodyVBstride / 4 per vertex | its vertex layout is external |
| R7 | rMotionList `Unreferenced` | derived (fill) or absent, as a census over all 1,818 files shows | absent in the 609 files read |
| R8 | rModel `joint_table` | derived from the joints, where a census over the 14,049 files rebuilds it byte for byte | the census MorphoServer ran |
| R9 | rGUI value pools and `strings` | derived from the records that reach them, where a census shows every byte is reached | values.rs already resolves every parameter's pool value |

**Placement:**
- rMaterial (IDA) goes to MorphoServer: EDIT-MATERIAL-2.
- rSoundSourceMSADPCM, then rDeformWeightMap (no IDA, documented or known widths), go to the NanoPi after STARTPOS-READ-1.
- rShaderPackage and rMotionList each need one IDA read; they go to MorphoServer after rMaterial.
- rModel follows. rShader2, rGUI and the effect pair (3–5 packages each before a +1) stay deferred.

**Side finding A (not a count):** rShaderPackage's two files are in `nativePC/sa/DX9/root.arc` and `launcher.arc`, outside `rom`. Extraction names their entries by type hash (`root.02358e1a`), not `.spkg`, so `verify` over the rom reports 0 files. Filed as a small fix, so that rShaderPackage's count can be measured at all.

## R10 (2026-12-07, EDIT-MODEL-1)

rModel `rcn.triangles` and `rcn.vertex_to_index` (`nDraw::VertexBuffer*`, GPU buffers whose element format the shaders give): **payload, route model import** (ruling (a), as rMotionList's Unreferenced and the MSADPCM payload). No 2.3 file holds rcn data: triangle_num is 0 in all 14,048 loose .mod files (census by EDIT-MODEL-1). The import writes them back unedited and refuses an edit of them. Typing them here would be invented.

## R11–R13 (2026-12-07, LEAD-037-FINAL)

- **R11 (D1): yes.** A string pool (rGUI `strings`, rShader2 `string_pool`) is typed as a list of NUL-terminated texts in pool order. Each record holds its string as a typed offset that is checked to start a text. The writer keeps the pool order. This makes the pool a named, typed field. It cannot be derived: 0 of 477 GUI files rebuild in first-reference order.
- **R12 (D2): yes.** rEffect2D takes one package, not about five: its offsets derive from the kind order in 92 of 92 files, and no record is shared.
- **R13 (D3): yes.** A field no reader reads stays as read, its census stated in the doc, as rEffectStrip's `word_4` (R2, R7 standing).
