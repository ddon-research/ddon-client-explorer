# plan-BLENDER-LOOP-1 handoff (037 B2097; the mod route's package 1)

Implementer, 2026-12-03, 21:58Z to 22:50Z by `date -u` (52 minutes of the 3 hours).

**What moved:** cells of the mod route's table that work without a limit, 4 of 24 to 7 of 24,
by the report's definitions of the steps: the character's step 3 (edit and write back from
Blender) and step 4 (import), and the enemy's step 3. One thing stays on the character's
step 4 and is named in "The three cells". The round-trip count (260 of 291) is not touched.

Tip: explorer branch `blender-loop-1` in the lane `D:/ddon-client-explorer-wt/model-vertex-1`,
`a5da9c2` (signed, not pushed), three commits on main 2d65f6d with main 9369fe9 merged in once
(CONFORMANCE-GATE-1, as the coordinator asked):

| Commit | What |
|---|---|
| ead7bc6 | the sidecar's stored bytes, the import's kept, refused and named primitives, the three refusals with their option, the rows, the Blender test, the README |
| 979bd9c | merge of main 9369fe9 |
| 391720b | the stored bytes taken where the sidecar is built (clippy's 85 lines); the two-primitive fixture in its own test module |
| a5da9c2 | the sidecar module's page names the stored bytes |

`git merge-tree --write-tree main HEAD` gives `590cb1c8e737e58885ea4402dbf6b99eb932af0f`, the
tip's own tree: main 9369fe9 is an ancestor, the merge is a fast-forward.

## What is done

- **How the import reached the original's bytes before:** only through the sidecar (the model
  without its buffers, the gaps, the kept vertices) and the document's meshes; it never read the
  `.mod` or the client folder. A primitive the normal view does not draw was in the document as
  a mesh with no node, and Blender reads no such mesh. So the sidecar route is the one extended:
  `PrimitiveMap::stored` (`StoredBytes`: the primitive's vertices and indices as the buffers
  hold them, base64), written by the export for each exported primitive that is `hidden`. No
  second route, no new argument.
- **Nothing is dropped without a line** (`crates/ddon-cli/src/model/import/absent.rs`). A
  primitive the document has no mesh for:
  - not drawn, bytes in the sidecar: read from them through the same tables a document's mesh
    gives, so it is written in place or laid out again with the rest, and scaled again when the
    box grows. Note: `primitive N (a lower level of detail, which the normal view does not
    draw) has no mesh in the document: kept as the model stores it`;
  - not drawn, no bytes in the sidecar (a sidecar an older export wrote): refused, `primitive N
    (…) has no mesh in the document, and the sidecar holds no bytes of it: export the model
    again and import with that sidecar`;
  - drawn: `primitive N has no mesh in the document: left out of the model` (a note; the
    deletion is applied);
  - one the export refused: `primitive N was not exported (<why>): left out of the model`
    (it was dropped silently before, too).
- **Each refusal names the Blender option:**
  - a custom attribute: `no _OCCLUSION attribute, which the input layout needs: Blender's glTF
    export writes it with export_attributes (Attributes)`;
  - the tangents: `no TANGENT attribute, … with export_tangents (Tangents)`;
  - the joints past four. This one was not a refusal before: without `export_all_influences`
    Blender writes four joints a vertex, and the import took them with exit 0 (measured on
    Leo's body: the `.mod` differs from the one imported with every influence). Now: `vertex V
    weights K joints as stored and the document has no JOINTS_1 attribute: Blender's glTF
    export writes every joint with export_all_influences (Include All Bone Influences); to
    weight four joints a vertex on purpose, remove the mesh's _JOINT attributes`. The rule: a
    document with no `JOINTS_1`, and a vertex whose joints disagree with the stored ones and
    that weights more than four as stored.
- **The README:** the three options on `model import`'s line, the stored bytes on `model
  export`'s, and on `motion import`'s the scene frame rate of 30 (`scene.render.fps`) with
  Blender's default 24 refused by name.
- **The Blender test** (`tests/model_blender.rs`): a layout with a tangent, a second primitive
  that is a lower level of detail, the skin's inverse matrices as the model stores them (the
  old fixture's bound the mesh elsewhere, which no assertion saw), `export_tangents` added. Two
  rows, unedited and one mesh moved 1.0 along x: both primitives come back, the one not drawn
  byte for byte, the drawn one's positions the original's plus the move within 1e-4.
- **The rows** (`tests/model_import.rs`, through `import`): a document lacking a primitive not
  drawn (kept, byte for byte; two reasons), the same beside an edited mesh (kept through a new
  layout), lacking it with no bytes in the sidecar (refused by name), lacking a drawn primitive
  (named and left out); `_OCCLUSION`, `TANGENT` and the second joint set absent (each refusal
  names its option), and the second joint set absent with the `_JOINT` attributes removed
  (imports).

## The measured loop (the Done lines)

`scripts/run_loop.sh <exe> <out> <options>` with the build of 391720b (a5da9c2 changes one
comment), Blender 5.3 headless, the client's files; its whole output is `out/run_loop.txt`.

With `export_attributes`, `export_all_influences`, `export_tangents`:

| Model | Export then import, no editor | Blender unedited | Blender, one mesh moved 1 cm |
|---|---|---|---|
| Leo's arm armour `aa200000_00` | identical bytes, 0 notes | 6 of 6 primitives (was 5); the 1 not drawn byte for byte | 6 of 6; bounds moved 0.9994 cm |
| Leo's body `pl000000_00` | identical bytes, 0 notes | 29 of 29 (was 19); the 10 not drawn byte for byte | 29 of 29; bounds moved 0.9993 cm |
| Goblin `em010100` | identical bytes, 0 notes | 44 of 44; the 11 not drawn byte for byte | 44 of 44; bounds moved 0.9958 cm |

Each kept primitive has its note line (1, 10 and 11). In every run the drawn primitives whose
bounds did not move have their positions equal (0.000000 cm), as in the research.

Blender's defaults and each option left out, 6 imports each (3 models, unedited and moved):

| Blender's options | Result |
|---|---|
| none (the default export) | 6 of 6 refused, `export_attributes` named |
| attributes, all influences | 6 of 6 refused, `export_tangents` named |
| tangents, all influences | 6 of 6 refused, `export_attributes` named |
| attributes, tangents | body: 2 of 2 refused, `export_all_influences` named (primitive 4, vertex 12, 6 joints); arm armour and goblin: 4 of 4 import whole, since no vertex of theirs weights more than four joints |

The default export is refused for its first lack only: one run names one option, so a modder
who reads no README meets up to three refusals in turn.

## The three cells

| Cell | Now | What stays |
|---|---|---|
| Character 3: edit and write back from Blender | **works**: three documented options, each refused by name when left out | nothing of this step |
| Character 4: import | **works** by the step's definition (every change applied or refused by name, nothing dropped without a line): every primitive back, each kept or left-out one a line | the primitives not drawn cannot be edited in Blender, which never reads them: after an edit of a drawn mesh, its lower levels of detail and shadow casters are the client's still (11 note lines on Leo's two parts say so). If that counts as a limit, the cell is "limit: the primitives not drawn keep the client's shape" |
| Enemy 3: edit and write back from Blender | **works**, measured on the goblin's model | nothing of this step; the enemy's step 4 limit (`D_MOTION` sharers) is not this package's |

## Gates

| Gate | Result | Seconds |
|---|---|---|
| the xtask's `check`, `DDON_CLIENT_DIR` unset, at a5da9c2 | exit 0: schemas, lint, deny, coverage (workspace 87.5%, ddon-cli 83.7%) | 281 (coverage 248); at 391720b 245 |
| the rows, `cargo test -p ddon-cli --test model_import` | 28 of 28, of them 9 new | 0.08 |
| the Blender test, `BLENDER=C:/Tools/blender-5.3/blender.exe`, `--test model_blender` | 2 of 2 | 1.1 to 2.1 |
| the measured loop, 5 option sets on 3 models | the tables above | 304 |
| `conformance model_gltf` | ran nothing: its 3 rows are milestone rows since CONFORMANCE-GATE-1; no row changed | 48 (the build) |

The first `check` failed in lint after 94 s (the export's `mesh` at 95 of 85 lines); a second
lint run found a fixture one test crate did not use and a `match` for `if let`. 391720b fixes
the three.

The reconstructor's receipt commands were not run: the brief's gates are the explorer's, and
this agent worktree holds only the scripts, the loop's log and this handoff.

## What is left, and not measured

- The milestone row `every_model_round_trips_through_gltf_byte_for_byte` did not run (no
  package runs it). The unedited route is unchanged code; the evidence here is 3 models.
- Leo's body sidecar grows by 58,412 characters of 763,129 (7.7%), the arm armour's by 4,160 of
  157,535. A model with many levels of detail grows more: not measured.
- Blender changes the vertex count of 1 of 5, 7 of 19 and 13 of 33 drawn primitives, and writes
  its own tangents; what that does to the look in the game is not measured (nothing ran in the
  game).
- A `COLOR_0` the document lacks is refused without an option named: Blender's option for it
  (`export_vertex_color`) was not measured on a layout with a colour, so no line claims it.
- A weight edit that leaves every vertex at four joints or fewer, on a mesh that stored more,
  is refused until the `_JOINT` attributes are removed: the document cannot tell it from
  Blender's default. The refusal says so; the way out has a row, and was not tried in Blender.
- Scratch: `.claude/worktrees/agent-ab9e43dbe95c6924d/target/scratch/blender-loop-1/` (the
  exports and Blender's files of both loop runs, game-derived, gitignored): judge and remove.
- No proposal.
