
The client only reads per-joint boundaries and never computes them. On a skinned model, the stored `BOUNDARY_INFO` is used for nothing except the transparency sort depth.
Skinned culling comes from the joints' positions plus `JOINT_INFO.radius` (`uModel::updateBoundary`), not from `BOUNDARY_INFO`.
A wrong per-joint boundary therefore changes only the draw order of transparent "sort" primitives. Edited vertices can cause wrong culling through `JOINT_INFO.radius`, which import does not compute again.
Route (b): a conservative recomputation. (a) has no exact witness, and (c) is not needed.
Package: small, about half a day.

## Functions (IDA 9.5, private copy `C:/ddon-dwarf-reconstructor-rust/target/ida/skinned_bounds_0/DDOORBIS.elf.i64`, 64-bit, base 0; nothing renamed or saved)

I found every place that names the fields by text search in two sources: the IDA 9.3 `.elf.c` dump, and IDA 9.5 decompiles of 245 rModel/uModel/uBaseModel functions. The 14 functions that touch the field are listed in `.../skinned-bounds-0/scripts/owners.txt` (script `owners.py`).
- **Writer:** `rModel::load` 0x11d7a80 only reads the array from the file and sets `PRIMITIVE_INFO.boundary` pointers. `rModel::clear` 0x11d85a0 frees it. Nothing else writes it.
- **Skinned path (uses the sphere centre only):** each multiplies `boundary[0].sphere.pos` by `mJoint[boundary.joint].mWmat` to get the depth of the sort key. This happens only for primitives with the `sort` bit, in passes 15 and 17.
  - `uModel::drawModel` 0xf2c730
  - `uSimSoftBody::callDrawModel` 0xf97cb0
  - `uSwingJointModel::drawModel` 0xfa5020
  - `cBakeModel::setTransparencySortPolymorphic` 0x314e0
  - `cBakeModel::issueBakedModel` 0x31e00
  - `cBakeModelEx::issueBakedSoftModel` 0x32360
- **Rigid path (uses the model's `mWmat`):**
  - `uBaseModel::cullingNonSkin` 0xe693a0 tests the sphere, aabb and obb.
  - It is called from `uBaseModel::drawModel` 0xe6b910, `uSwingModel::drawModel` 0xfa3460 and `uModelSymmetry::drawModel` 0xf45600.
  - `uOmSwingModelInstancing` 0xcadb80 and 0xcae290 also read it.
  - `uModel::drawModel` hands over to `uBaseModel::drawModel` only when `mJointNum == 0`.
- **Skinned culling:** `uModel::updateBoundary` 0xf2a610 builds the instance's sphere and box from each joint's world position ± `JOINT_INFO.radius`. With flag 0x40, the radius is first scaled by the joint matrix's largest row length. `uBaseModel::cullingModel` 0xe692d0 culls with that result. No `BOUNDARY_INFO` is involved.

## The three answers

1. **Compute or read?** Read only. No code builds a boundary from vertices.
2. **Which space?** Joint space: the stored centre is multiplied by that joint's world matrix. The skin envelope is `mImat · Wmat` (`uModel::setCommonState` 0xf2ce80), so the joint space is a bind position · `mImat`. Joint-255 boundaries are in model space.
3. **Effect of a wrong value:** on a skinned primitive, only the sort order of transparent "sort" primitives. Its aabb, obb and radius are never read on the skinned path. The culling risk after an edit sits in `JOINT_INFO.radius`, which `import/bounds.rs` does not compute again (rg "radius" finds only the part and model spheres).

## Route: (b)

- **(a) is not supported.** 0 of 295,956 match exactly. The nearest form, the AABB of the stored (quantised) positions · `mImat` over the vertices with any weight on the joint, comes within 1e-3 in only 94,238 of 295,956. That fits a tool that worked from its own source positions, not from the file.
- **(c) is not needed,** because the client never culls with this value.
- **(b) is safe:** after an edit, compute that AABB, a sphere at the box's middle with the farthest radius, and an identity OBB. The client reads only the centre, for sorting.

## Package (small, about half a day)

- In `bounds.rs`, compute again the boundaries of joints other than 255, only past the stored extent, the same way the rigid ones are done now.
- **Grow `JOINT_INFO.radius`** so it covers each edited vertex's distance from its joint. This is the real culling bound, and it moves the import cell's culling safety.
- Add two `model_import.rs` rows.

## Not verified

- That the file's `mImat` carries the position quantisation (`mQuantPosScale`/offset). It would explain why only the stored-value form comes near. The CPU never folds it in, and the quantisation constant is written only under flag 0x400 (`uBaseModel::setCommonState` 0xe6c960).
- Reads that the decompiler shows as raw offsets rather than field names would be missed by the search.
- The ELF is the PS4 build 02020005; the data measured is the PC build (02030004).
