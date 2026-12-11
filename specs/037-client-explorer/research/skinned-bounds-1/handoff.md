# SKINNED-BOUNDS-1 handoff (037 B2139)

An import now recomputes the per-joint boundaries of a skinned primitive when an edit moves its vertices past the exported extent. It also grows each `JOINT_INFO.radius` to cover the moved vertices the joint weights, in the joint's space, and never shrinks one.
- On the goblin, a vertex was moved outward to 112.02 from its joint. Joint 9's radius grew from 74.25101 to 112.01992. `mod check` passed, its largest position distance 0.0087 cm (tolerance 0.01 cm).
- **Mod route: 14 to 15 of 24.** Character step 4 (import) is now "works". Explorer main was at 14 after MOTION-RELAYOUT-2 (20dda89), not the brief's 13.

Explorer branch `skinned-bounds-1` in `D:/ddon-client-explorer-wt/stage-readers-1`, made from main 7e043b0, with main 20dda89 merged:
- `7326da2`: the change.
- `bfd67c9`: the merge of main.
- `242f878` (the tip): the test split. The first `check` failed its lint at 836 lines in `model_import.rs`, so its bounds rows moved to `tests/model_import_bounds.rs` and the shared steps to `tests/model_import_fixture/mod.rs`.
- `git merge-tree --write-tree main HEAD` gives tree `f634f6ac4c5d6a67687e927440c014b6926e27a7` with no conflict.

## The mechanism (`crates/ddon-cli/src/model/import/bounds.rs`)

- **Joint spaces.** Each joint's inverse bind matrix takes a document position: the skin's glTF matrix where the document gives one, else the stored `mImat` with the written model's position scale divided out (`export::unquantised`). This is the same space as `mImat` times the stored quantised position, so a re-quantised model gives the same joint-space values.
- **Which vertices count.** Only primitives whose positions pass their sidecar extent, as for the rigid bounds. Inside such a primitive, only the vertices outside the extent box are "moved". Every exported position lies inside that box, so an unmoved vertex never counts.
- **Per-joint boundaries.** These are the boundaries of joints other than 255 that a moved vertex weights. Each is computed again where the box of all the primitive's vertices weighted on that joint, in the joint's space, passes the stored box. The rule is the rigid one (`boundary_again`): the box, a sphere at its middle with the farthest vertex's radius, and an identity oriented box over it. A boundary no moved vertex weights keeps its bytes.
- **Radii.** Each moved vertex's distance from each joint that weights it (any non-zero weight) is its length in that joint's space. A joint's radius becomes the largest such distance where that passes the stored radius. `uModel::updateBoundary` puts the radius around the joint's world position, which is the origin of that space.
- **Notes.** `N joint boundaries are computed again from their positions`, and `joint radii grow to cover the moved positions: joint J from R0 to R1, …` (the note names the grown joint).
- The call site: `import.rs` passes the skin's inverse matrices (`SkinRead::inverse`) to `bounds::compute`, one line.

## Rows (`crates/ddon-cli/tests/model_import_bounds.rs`, rstest, through `export`/`import`)

`a_moved_skinned_vertex_grows_its_joints_boundaries_and_radii`, on the skinned fixture with a boundary of joint 1. Its expected values are written in the joints' space, so a model-space rule fails it.

| Row | Checks |
|---|---|
| `unedited` | the written model byte for byte |
| `moved_inside_the_stored_extent` | joint 1's boundary byte for byte, radii `[1.0, 1.0]` |
| `moved_past_a_joints_boundary` | the boundary's box is the joint-space box (-0.4, 0.2, 0.1) to (0.6, 1.2, 0.1); its sphere holds the three vertices; its oriented box is the identity at the middle; both joints' radii are the moved vertex's joint-space distance |

- `a_moved_vertex_and_an_added_triangle_import_through_the_readers_invariants` now expects the radius note: joints 0 and 1 grow from 1 to 2.795085.
- In `a_moved_vertex_computes_again_the_bounds_it_passes`, the skinned row `skinned_moved_past_a_joints_boundary` (boundary kept) became `skinned_moved_inside_a_joints_boundary`. Past the extent, the new rule recomputes the boundary, and the new table covers that case.

## The real loop

The scripts and outputs are in `scripts/`: `move_vertex.py`, `reach.py`, `mod.json`, `mod_build.out.txt`, `mod_check.out.txt` and `reach.out.txt`. The debug CLI was built on `7326da2`.

1. `extract D:/DDON_02030004/nativePC/rom/EM/EM010100.arc <scratch>/ext --filter '**/*.mod'`. The model is `obj/em/em010100/model/em010100.mod`, SHA-256 `d795716a…8d78a5f53`: 44 primitives, skinned.
2. `model export --client --arc EM/EM010100.arc --out mod/em010100.gltf <the .mod>`.
3. `move_vertex.py mod/em010100.gltf 2.0` moves the first skinned mesh's vertex farthest from its box middle (mesh 0, `OBJ_EM_High__`, vertex 548 of 1770) to twice its distance from that middle. It goes from (-87.36, 126.53, 4.23) to (-174.72, 169.70, 7.14), weighted 1.0 on joint 9.
   - `reach.py` reads the skin's own inverse bind matrix and puts that vertex 112.0199 from joint 9, whose stored radius is 74.25101.
   - A move of 1.25 or 1.5 stays inside the radius: 63.58 at 1.5. Those imports grew no radius, only the joint boundary and the part sphere.
4. `mod build --client D:/DDON_02030004/nativePC/rom --out built mod`: exit 0, about 3 s. It printed these notes:
   - `the bounding box is computed again from the positions`
   - `the bounding sphere's radius is computed again from the positions`
   - `1 joint boundaries are computed again from their positions`
   - **`joint radii grow to cover the moved positions: joint 9 from 74.25101 to 112.01992`**
   - `1 part spheres are computed again from their positions`
5. `mod check --client D:/DDON_02030004/nativePC/rom mod built`: exit 0, about 4 s. **The distance:** `model EM/EM010100.arc obj/em/em010100/model/em010100.mod primitives 44 vertices 10203 largest position distance 0.0087 cm tolerance 0.01 cm`. It also printed `read-back 255 of 255 entries` and `unchanged 254 of 254 entries byte for byte`.

## Gates

| Gate | Result | Seconds |
|---|---|---|
| rows: `cargo test -p ddon-cli --test model_import --test model_import_bounds` | 31 and 7 pass | 0.2 to 0.5 (run); about 60 to build |
| clippy `-p ddon-cli --all-targets -D warnings`, `cargo fmt --check` | clean | about 60 |
| `cargo xtask conformance model model_gltf` (`DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`, on `bfd67c9`) | 3 pass (`every_ranged_file_writes_back_without_its_derived_fields` 14048 of 14048 byte for byte, the swing and deform rows); its 3 milestone rows wait for the unfiltered run | 429 by xtask (731 by the wall clock) |
| `cargo xtask check` on `242f878` | ok; coverage ddon-cli 84.4%, ddon-client 90.9%, ddon-client-derive 83.5%, ddon-client-fs 92.8%, workspace 88.1% | 532 (coverage step 490.5); a first run on `bfd67c9` failed its lint after 204.5 s (`model_import.rs` 836 lines), fixed by `242f878` |

- The conformance step is past 300 s. Almost all of it is the debug rebuild after the merge of main (5 min 52 s); the tests themselves took 50.6 s.

## Not done, and what it moves

- The radius only grows; a moved vertex inside the stored radius changes nothing.
- The boundary recomputation is conservative. It is not the authoring tool's rule, which no rule reproduces exactly (0 of 295,956). The client reads only its sphere's centre on the skinned path.
- Flag 0x40's scaling of the radius by the joint matrix's largest row is applied at run time. The import stores an unscaled distance, as the stored radii are.
