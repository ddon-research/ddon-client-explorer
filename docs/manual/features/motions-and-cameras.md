# Motions and cameras

The explorer decodes, plays back, exports and rebuilds skeletal motion lists (`rMotionList`, `.lmt`) and cutscene/event camera lists (`rCameraList`, `.lcm`). You can bind `.lmt` animations onto any `.mod` skeleton in the **3D** viewport, step through `.lcm` camera cuts with live frustum overlays or from the cut's own viewpoint, edit animations in Blender at 30 frames per second, and rebuild `.lmt` and `.lcm` files with byte-identical preservation for unedited tracks.

## At a glance

| Item | Details |
| --- | --- |
| Classes and extensions | [`rMotionList`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/animation-and-motion/rMotionList/) (`.lmt`), [`rCameraList`](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/event-and-camera/rCameraList/) (`.lcm`) |
| Supported versions and layouts | `.lmt` version `67` (`LMT\0`), `.lcm`; `pc` (32-bit offsets) and `ps4` (64-bit offsets) [layouts](../../reference/glossary.md#layout) |
| Interchange format | glTF 2.0 / GLB animations at `30` fps + `.ddon-motion.json` or `.ddon-camera.json` [sidecar](../../reference/glossary.md#sidecar) |
| CLI commands | `motion export`, `motion import`, `camera export`, `camera import` ([Commands](../reference/commands.md#3d-and-scenes)) |
| Window panes | **3D** viewport (clip player, skeleton binder, camera cut player and frustum overlay) ([The window](../reference/window.md#the-panes)) |

How do `rMotionList` tracks, skeleton joints and `rCameraList` cuts map between client binaries, glTF animations and rebuilt files? Solid arrows show export and import paths; dashed arrows show tolerance checks in `mod check`.

```mermaid
flowchart LR
  LMT[".lmt motion list"]:::data -->|"motion export"| MGLTF["glTF / GLB + .ddon-motion.json"]:::external
  MOD["Model glTF / .mod rig"]:::foundation -->|"--model"| MGLTF
  MGLTF -->|"motion import"| LMT_OUT["Rebuilt .lmt"]:::data
  LCM[".lcm camera list"]:::data -->|"camera export"| CGLTF["glTF / GLB + .ddon-camera.json"]:::external
  CGLTF -->|"camera import"| LCM_OUT["Rebuilt .lcm"]:::data
  LMT_OUT -.->|"mod check"| MGLTF
  LCM_OUT -.->|"mod check"| CGLTF
```

## Parsing, resolution and round-trip rules

### Motion track codecs (`rMotionList`)

An `.lmt` file (`LMT\0`, version `67`) indexes `MOTION_INFO` blocks (`frame_num`, `loop_frame`, `attr`, `duplicate` flags and track tables). Each track carries a joint number (`jnt_no`, mapped via the skeleton's `mJointTable`), a usage code (joint rotation, translation, scale, or root rotation and translation), and a `MOTION_PARAM::TYPE` track codec.

The explorer implements all 12 keyed track codecs and both constant track types from `nMotion::MotKeyFuncList`:

| Kind | Track types | Key size and encoding |
| --- | --- | --- |
| Constant (no key stream) | `T_VECTOR3_CONST` (1), `T_QUATERNION3_CONST` (2) | `0` bytes; value stored inline in `MOTION_PARAM::value` |
| Keyed vectors | `T_LINEARKEY` (3), `T_LINEARKEY_16` (4), `T_LINEARKEY_8` (5), `T_VECTOR3` (8) | `16` B (`f32×3 + u32` frames), `8` B (quantised `u16×3 + u16` frames), `4` B (quantised `u8×3 + u8` frames), and `12` B (`f32×3` per frame) |
| Keyed rotations (nlerp) | `T_POLAR3KEY` (6), `T_POLAR3KEY_32` (7), `T_QUATERNION4` (9), `T_QAXIS_X_32` (11), `T_QAXIS_Y_32` (12), `T_QAXIS_Z_32` (13), `T_QUATKEY_48` (14), `T_QUATKEY_40` (15) | `8` B (14-bit signed polar), `4` B (7-bit polar), `16` B (`f32×4` per frame), `4` B (single-axis 14-bit `x/y/z + w`), `6` B (11-bit quaternion), and `5` B (9-bit quaternion) |

Quantised codecs decode components with `bottom + range * (v - 8) / S` from their `MOTION_PARAM_EX` bounds. Four type slots without a key decoder in `nMotion::MotKeyFuncList` (`T_UNKNOWN` 0, `T_POLAR3` 10, `T_HERMITE3` 16 and `T_SMALLEST3` 17) are refused by name if encountered as keyed streams.

### Two-bone IK and relayout rules

- **Two-bone IK solving:** Pose evaluation runs at `30` frames per second (`1 / 30` s per frame), matching `uModel::updateMotionParam`. Joints with track joint types `23..=28` form three-joint limbs (`N`, `N + 1`, `N + 2`) solved toward the end joint's model-space target (`uModel::calcBuiltInIK`). Because limb targets depend on all three joints together, `motion import` either writes every edited track of a limb or holds all of them back (`not-applied`) if any track in that limb fails.
- **Relayout on import:** Unedited tracks return `kept` byte for byte. Constant tracks edited in place overwrite their 16-byte value; keyed edits within existing key frames re-encode in place (`re-encoded`); added, moved or removed keys—or edits to motions sharing `MOTION_PARAM` via `D_MOTION` (`duplicate` bit `0`)—trigger compact relayout (`relaid`), aligning `MOTION_PARAM_EX` blocks to 16 bytes, aligning key blocks to 4 bytes, and splitting frame gaps that exceed a codec's frame-count field width. Constant tracks given new keys automatically promote to the motion's dominant keyed type for that usage (defaulting to `T_LINEARKEY_16` for vectors and `T_QUATKEY_48` for rotations). Motions sharing sequences or key frames (`D_SEQUENCE`, `D_KEYFRAME`) are reported `not-applied`.

### Camera lists (`rCameraList`)

Each cut in an `.lcm` file holds `frame_num`, `aspect`, an up vector, and four animated tracks (`mot_pos` eye, `mot_target` target, `mot_quat` roll/orientation and `mot_fov` vertical field of view). `camera export` creates one perspective camera per cut on an eye node oriented toward a target node at `30` fps (`1 / 30` s per frame), storing per-frame `yfov` (in radians) in the animation's `extras`. `camera import` keeps unedited tracks byte-identical (`kept`) and re-encodes modified `pos`, `target`, `quat` or `fov` curves (`re-encoded` or `not-applied`).

For binary structure and client animation behaviour, see [character animation](https://ddon-research.github.io/ddon-data-s2/explanation/resources/character-animation/), [rMotionList](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/animation-and-motion/rMotionList/) and [rCameraList](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/event-and-camera/rCameraList/) on the client data site.

## Exporting, importing and editing

### Motions (`motion export` and `motion import`)

Export one or more `.lmt` files onto a `.gltf` or `.glb` model skeleton (from `model export`), or pass `--model none` to animate one node per joint number without a mesh:

```powershell
ddon-client-explorer motion export obj\pl\pl000\motion\pl000.lmt --client --model work\pl000.gltf -o work\pl000_motions.gltf
```

| Flag | Purpose |
| --- | --- |
| `--model <gltf\|glb\|none>` | Target model glTF/GLB whose skeleton is animated, or `none` for raw joint-number nodes |
| `--motions <i,j,…>` | Comma-separated table indices to export (all motions by default) |
| `--root travel\|in-place` | Apply `root_motion` displacement from frame 0 (`travel`, default) or keep the root at the origin (`in-place`) |
| `--layout pc\|ps4` | Binary layout of input `.lmt` files |
| `--client [<folder>]` / `--archive <arc>` | Read `.lmt` entries directly from the client's archives (`--archive` checked first) |
| `-o, --out <gltf\|glb>` | Output `.gltf` (with `.bin`) or `.glb` plus `<name>.ddon-motion.json` sidecar |

Animations are named `<list>_<index>` (zero-padded to three digits, with `-2`, `-3`, … appended on duplicate list stems). After editing keyframes in Blender on the `30` fps grid (`1 / 30` s), rebuild each `.lmt`:

```powershell
ddon-client-explorer motion import work\pl000_motions.gltf --sidecar work\pl000_motions.ddon-motion.json --out-dir work\new
```

### Cameras (`camera export` and `camera import`)

Export one or more `.lcm` files (from disk or `--client`) and rebuild them after editing eye, target or `yfov` curves:

```powershell
ddon-client-explorer camera export ev\ev001\cam.lcm --client -o work\cam.gltf
ddon-client-explorer camera import work\cam.gltf --sidecar work\cam.ddon-camera.json --out-dir work\new
```

Each cut is named `<list>_<slot>` in three digits. You can add both `.gltf`/`.glb` motion and camera exports to a `mod.json` [manifest](../../reference/glossary.md#manifest) for `mod build` and `mod check` (which verifies rotations within `0.5` degrees and translations within `0.01` cm).

## Visualisation, playback and inspection

Selecting an `rMotionList` or `rCameraList` entry in the **Tree** opens interactive playback in the **3D** pane:

- **Motion playback (`rMotionList`):** Pick any motion from **Clip**, toggle **Play** / **Pause** and **Loop**, scrub **Frame**, switch root placement between **Root Travel** and **In-Place**, and flip clips laterally with **Mirror**. Expand **Bind .mod skeleton** to filter and bind any `rModel` from the tree for posed skinned mesh playback, or click **Use synthetic** to revert to the bone-only stick skeleton.
- **Camera playback (`rCameraList`):** Pick any cut from **Cut**, toggle **Play** / **Pause** and **Loop**, scrub **Frame**, inspect live `eye`, `target`, `up`, `fov` and look-at quaternion `q` coordinates, and toggle **View from cut** to snap the 3D orbit camera directly to the active cut's eye, target and FOV. When **View from cut** is off, the viewport overlays the camera's eye trajectory, eye/target/up gizmo and viewing frustum wireframe.
- **Exports and screenshots:** Run **Export Motion glTF + Sidecar…**, **Export Motion GLB + Sidecar…**, **Import Motion glTF / GLB…**, **Export Camera glTF + Sidecar…**, **Export Camera GLB + Sidecar…**, **Import Camera glTF / GLB…**, and **Save 3D Screenshot PNG…** straight from the **3D** toolbar.

## Limits and further reading

- **30 fps key grid:** `motion import` refuses added or moved keyframes that do not land on the `30` frames-per-second grid (`1 / 30` s per frame).
- **Shared sequences and keyframes:** Motions whose `duplicate` flags share sequences or key frames (`D_SEQUENCE` or `D_KEYFRAME`) report `not-applied` on edit and exit `1`.
- **Ambiguous PS4 translation:** Writing a PC `.lmt` to `--layout ps4` is refused (`PS4_AMBIGUOUS`) when four zero bytes in a motion cannot be distinguished from PS4 pointer padding.
- **Further reading:** Follow [Export and import a motion](../how-to/export-a-motion.md) and [Export a camera, collision or navmesh to glTF](../how-to/export-camera-and-collision.md) for step-by-step Blender guides, [Commands](../reference/commands.md#3d-and-scenes) for every flag, and [The window](../reference/window.md#the-panes) for 3D controls.
