
- **The cause is the asset's own bind pose.** The export is correct: it builds the bind pose from the same `.mod` data the client uses.
- In the bind pose the goblin's head mesh faces up. Every idle motion turns the head about 98° forward at frame 0.
- No fix is needed. The look line is permanent, so the enemy's "opens in Blender" cell can hold after DME-COLOR-1.
- `npc export 5` has an upright bind pose. Its scene's nodes are rotated only on facial joints and the two weapon attachments, none on the neck or head.

## Measurements
I used explorer main 3950fb3, release build at `target/explorer/main-release` (built 16:17), on client `D:/DDON_02030004/nativePC/rom`.
- `enemy export 0x010100`: exit 0 in 172 s, `completeness 24 resolved, 1 missing (1 run-time only), 38 not applied`. This also writes the model alone in `em010100/`.
- `npc export 5`: exit 0 in 15 s.

**1. The export against the `.mod` (`bind_check.py`):**
- Each joint node's matrix is `affine(mLmat)` and each inverse bind matrix is the unquantised `mImat` (`model/export.rs` `joints` and `skin`).
- The world matrix from the node chain times the inverse bind matrix is identity within 1e-5, for 25 of 25 joints. That holds for the model alone and for the scene.
- All 25 local rotations are identity. Each rest translation equals `JOINT_INFO.offset` (for example: head joint 4, no 4, offset (0,13,0) at world (0,144,0); joint 5, no 145, offset (0,9,6)).
- The bind pose is an upright T-pose.

**2. The mesh (`head_mesh.py`):**
- The feet point +z (front).
- The 801 vertices weighted mostly on joint 4 span y 136.8 to 170.2 and z −32.2 to +12.5. The skull extends 32 cm behind the neck and only 12.5 cm in front.
- The 230 jaw vertices (joint 5) sit at y 153.7 to 165.3, near the top of the head. The face points up in the bind mesh.

**3. Frame 0 of the motions (`motion_frame0.py`), world rotation against rest:**

| Joint | `co_000` and `np_000` | `co_001` |
|---|---|---|
| 2 | 41.5° | 41.4° |
| 3 | 30.3° | 30.1° |
| 4 (head) | 98.05° about (0.998, −0.042, 0.04) | 97.98° |

On joint 4 this takes model up to (−0.09, −0.14, 0.99) and front to (0.00, −0.99, −0.14). The face turns from up to forward, so every idle brings the head forward from a bind pose that leans back about 90°.

**4. The client (PS4 ELF, IDA, private copy):**
- `uModel::initJointLocalMatrix` (0xf47690) sets `mTrans = JOINT_INFO.offset`, `mQuat` from the rotation of `mLmat[i]`, and scale 1.
- `uModel::setCommonState` (0xf2ce80) multiplies the joint world matrices by `mImat` for skinning.
- The explorer uses `mLmat` for the nodes and `mImat` for the skin, and the two agree for these joints. The explorer's rest pose is therefore the client's.

**5. NPC 5:**
- Its body model alone agrees within 1e-5 for 132 of 132 joints, and its local rotations are identity for 132 of 132.
- In its scene, 32 of 132 body joints differ from the bind pose by more than 0.5°. All are facial joints (no 88 to 213, at most 10.5°). The two weapons' attachments differ by 134° and 32°. The neck and head do not differ.

**Possible extra, filed as deferred (moves no count):** pose the scene's default nodes at `co_000` frame 0, so viewers show the head forward. Blender's rest pose would still show the bind pose.

## Files
Scripts and their outputs are in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/enemy-rest-pose-0/scripts/`:
- `bind_check.py`, with `bind_check.model.out.txt`, `bind_check.scene.out.txt`, `bind_check.npc5-body.out.txt` and `bind_check.npc5-scene.out.txt`
- `head_mesh.py`, with `head_mesh.model.out.txt`
- `motion_frame0.py`, with `motion_frame0.out.txt`

The exports, for you to clear: `C:/ddon-dwarf-reconstructor-rust/target/scratch/enemy-rest-pose-0/` (`enemy-010100/`, `npc-5/` and their `.txt` logs). The IDA copy is `C:/ddon-dwarf-reconstructor-rust/target/ida/dme_color_0/`; nothing was saved or changed there.
