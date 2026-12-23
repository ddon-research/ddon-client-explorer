# Risks and technical debt

What is open in the explorer and why it matters: for each risk or debt, what it is, its consequence for a reader or a contributor, and what would settle it.

The figure shows each one on a row, from the risk on the left through its consequence to what would settle it on the right. An arrow means "leads to".

![Risks and what settles them](../../diagrams/architecture-risks.svg)

## R2: rMotionList's import leaves the old keys behind { #r2 }

rMotionList is [editable](../../reference/glossary.md#editable-class): a [document](../../reference/glossary.md#document) names each motion's sequence entries (two 32-bit words each) and keyframe keys (a 24-bit head and three words), kept as the file holds them because no reader of their meaning has been found, so the words have no names yet. `motion import` builds each motion list again from the glTF animations and the list's [sidecar](../../reference/glossary.md#sidecar): it lays the original image down and appends an edited track's new keys after the file's end, so the old keys stay as bytes no offset reaches. Read back, those bytes form an `Unreferenced` block, which the document carries as the import's payload. No client file holds such a block.

**Consequence:** an edited motion list is larger than it needs to be, and its unreachable old keys travel with it through every later edit.

**What settles it:** an import that writes the list again from the model, so no unreachable bytes remain and a document can refuse an `Unreferenced` block; and a reader of the sequence entries and keyframe keys, so their words get names.

## R3: drawing on a machine without a GPU { #r3 }

The [drawing tests](../../reference/glossary.md#drawing-tests) need a graphics adapter. CI's runner has no GPU, and its software adapter crashes on them, so `coverage --no-gpu` skips them by name (`xtask::check::DRAWING_TESTS`) and reports them *unavailable*; `ddon-render`'s own drawing tests report *unavailable* and check nothing on a machine where no adapter opens.

**Consequence:** a change to the drawing code that CI alone checks is not checked at all, and `ddon-render`'s share of covered lines differs between a machine with a GPU and one without, so the 80% floor can pass on one and fail on the other.

**What settles it:** a drawing change runs a local `cargo xtask check` on a machine with a GPU, which runs every test; or a software adapter the drawing tests run on in CI, so the drawing tests run there too.

## R4: incomplete static shader parity in the viewport { #r4 }

In the **Native SPKG** shading tier, the window and `render` translate the client's Direct3D 9 shader programs to WGSL. They draw resolved materials through either the forward path or the three-stage Light Pre-Pass (`pass=1/2` G-buffer, fullscreen accumulation, and `pass=0` shading), with `SHADER::playout` co-packing, `tMatrixMap` skinning, and `encode_targets` decoding. Materials whose shader request cannot be resolved statically from the client's files alone, or whose program uses a construct the translator refuses, fall back to technique-mapped or standard shading. Frame-by-frame visual parity against the game is not automated.

**Consequence:** models that fall back or depend on runtime-only scene states do not show the game's exact lighting and effects, and regressions against live frames can go unnoticed.

**What settles it:** resolving the unresolved shader requests (including runtime captures passed via `--solved`), extending translator coverage for any refused constructs, and comparing rendered frames against frames of the game drawing the same models.

## R5: checks outside the gate { #r5 }

`cargo xtask check` runs `schemas --check`, `lint`, `deny`, `xtask-tests` and `coverage`, and CI runs `cargo xtask check --no-gpu`. Three checks this site relies on sit outside `check` and CI:

- `cargo xtask docs-check`, which compares the field tables with the [client data site](https://ddon-research.github.io/ddon-data-s2/) ([Q6](quality.md#q6)), needs a checkout of that site's repository and runs on its own;
- `cargo xtask doc` (the API documentation at `-D warnings` and `public-api --check`, [Q8](quality.md#q8)) runs in `release-check` and the milestone run rather than in `check`;
- nothing compares the [edit ledger's](../../reference/glossary.md#edit-ledger) count with the commit before ([Q5](quality.md#q5)).

**Consequence:** a change can pass `check` and CI and still drift from the data site's layouts, alter a public API item until `release-check` runs, or make a class less editable.

**What settles it:** those checks added to `check` and CI where they do not need an external checkout, so the gate a change passes holds every check these pages name.
