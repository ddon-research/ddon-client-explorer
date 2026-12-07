# Risks and technical debt

What is open in the explorer and why it matters: for each risk or debt, what it is, its consequence for a reader or a contributor, and what would settle it.

The figure shows each one on a row, from the risk on the left through its consequence to what would settle it on the right. An arrow means "leads to".

![Risks and what settles them](../../diagrams/architecture-risks.svg)

## R1: classes not yet editable { #r1 }

Every class's files round-trip, but some classes still have [opaque fields](../../reference/glossary.md#opaque-field): bytes the [document](../../reference/glossary.md#document) keeps whole, with no named values and no import. `ddon-client-explorer fields --edits` lists them ([the edit ledger](../reference/edit-ledger.md)). They are:

| Class | Opaque bytes | What blocks them |
| --- | --- | --- |
| rModel | The joint table, and the recalculated normals' triangles and vertex-to-index map (`RECALCNORMAL_INFO`). | No layout typed for them yet. |
| rGUI | The key values (8-, 32- and 128-bit), the vertices, the strings, the classes' own data (`pExtendData`) and the font filters. | The classes' own data and the font filters are read by each object's or filter's class, so their layout depends on the class at each offset; the other sections have no layout typed yet. |
| rShader2 | The string pool, the render targets' write masks, and the bytes kept per object. | No layout typed for them yet. |
| rShaderPackage | The parameters. | No layout typed for them yet. |
| rEffect2D, rEffectList | The parameter buffer (`mpParamBuff`), which the four unit offsets point into. | The buffer holds the parameters of each unit, whose layouts are not typed yet. |

**Consequence:** a modder can export, import and write these files back, and edit their named values, but cannot change the opaque bytes in a document; a model's joints or a screen's animation keys stay as the client has them.

**What settles it:** each field typed from its layout's source, as [Add a typed field](../how-to/add-a-typed-field.md) shows, until the ledger counts the class [editable](../../reference/glossary.md#editable-class). The classes' meaning is on the [client data site's list of classes](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/).

## R2: rMotionList's import leaves the old keys behind { #r2 }

rMotionList is editable: a document names each motion's sequence entries (two 32-bit words each) and keyframe keys (a 24-bit head and three words), kept as the file holds them because no reader of their meaning has been found, so the words have no names yet. `motion import` builds each motion list again from the glTF animations and the list's [sidecar](../../reference/glossary.md#sidecar): it lays the original image down and appends an edited track's new keys after the file's end, so the old keys stay as bytes no offset reaches. Read back, those bytes form an `Unreferenced` block, which the document carries as the import's payload. No client file holds such a block.

**Consequence:** an edited motion list is larger than it needs to be, and its unreachable old keys travel with it through every later edit.

**What settles it:** an import that writes the list again from the model, so no unreachable bytes remain and a document can refuse an `Unreferenced` block; and a reader of the sequence entries and keyframe keys, so their words get names.

## R3: drawing on a machine without a GPU { #r3 }

The [drawing tests](../../reference/glossary.md#drawing-tests) need a graphics adapter. CI's runner has no GPU, and its software adapter crashes on them, so `coverage --no-gpu` skips them by name (`xtask::check::DRAWING_TESTS`) and reports them *unavailable*; `ddon-render`'s own drawing tests report *unavailable* and check nothing on a machine where no adapter opens.

**Consequence:** a change to the drawing code that CI alone checks is not checked at all, and `ddon-render`'s share of covered lines differs between a machine with a GPU and one without, so the 80% floor can pass on one and fail on the other.

**What settles it:** a drawing change runs a local `cargo xtask check` on a machine with a GPU, which runs every test; or a software adapter the drawing tests run on in CI, so the drawing tests run there too.

## R4: the client's shader programs are not drawn with { #r4 }

`shader naga` translates the client's Direct3D 9 shader programs to WGSL and validates them, refusing an instruction it does not translate. The window and `render` draw a model with their own shading (its material and vertex colours under a light, or its normals as colours), not with the programs its materials name. Work on drawing with the client's programs is paused.

**Consequence:** what the window shows is the model's geometry, textures and colours, not the game's look: the game's own lighting, effects and anything else a program computes are missing.

**What settles it:** a material drawn through its translated programs, compared with frames of the game drawing the same model.

## R5: checks outside the gate { #r5 }

`cargo xtask check` runs `schemas --check`, `lint`, `deny` and `coverage`, and `coverage` leaves `xtask` out. CI runs `lint`, `coverage --no-gpu` and `deny`. Some checks this site relies on are in neither:

- the architecture tests and xtask's own tests run only in `cargo xtask test` ([Q7](quality.md#q7));
- `cargo xtask docs-check`, which compares the field tables with the data site ([Q6](quality.md#q6)), is its own command;
- CI does not run `schemas --check`;
- nothing compares the edit ledger's count with the one before ([Q5](quality.md#q5)).

**Consequence:** a change can pass `check` and CI and still break a layer rule, leave a document schema stale on the main line, or make a class less editable.

**What settles it:** those checks made steps of `check`, and of CI, so the gate a change passes is the whole of what these pages call held.
