
All five brief drafts are written, but in the scratchpad rather than the research folder: the planner hook refused the repository write ("Planners write no repository files: put the plan in the scratchpad"). Copy them into `specs/037-client-explorer/research/prep13-037-ready/`.

**Drafts** (scratchpad folder `C:/Users/morph/AppData/Local/Temp/claude/d03955774534e206/6a2a98c5-f93b-44a1-8b9f-a32a43e14c8b/scratchpad/prep13-037-ready/`):
- `brief-draft-edit-color-apply-1.md`
- `brief-draft-verify-dti-ext-1.md`
- `brief-draft-event-list-1.md`
- `brief-draft-class-alpbld-1.md`
- `brief-draft-font-export-2.md`

Scripts and their outputs are in `scripts/` under that folder: `bft_codes.py`/`.out.txt`, `bft_cells.py`/`.out.txt`, `evp_list.py`/`.out.txt`, `event_list.json/`, `ptc.txt`, `exp.txt`, `ptc_named.txt`, `exp_named.txt`, `event_arcs.txt`, and `body_ids.py` with `body/` (an unused probe). Before the refusal I had written three script files to the research folder; I moved them to the scratchpad and removed the folder. No git state, `tasks.md` or committed file changed. Nothing was built and no conformance ran. I ran the existing release binary twice, `export --to json` of `event_list.evp` and `pl000000_00.mrl`, writing only to the scratchpad. All five package ids are free: no `### plan-<ID>` heading in 036's or 037's `tasks.md`, and no `research/briefs/<id>.md`.

## Per item (explorer main 827796e, PC client `D:/DDON_02030004/nativePC`)

### 1. B1931 EDIT-COLOR-APPLY-1 (M, 3 h)
**Measured on main:**
- EDIT-DATA-1 exposes the edit through `EditParam::colors()`: the 7 colour indices as `i32`, plus the part numbers (hair, beard, makeup, scar, eyebrow texture). `values()` and `EditValues::get` give the 63 edit values, which include `mWrinkle`, `mWrinkleAlbedoBlendRate`, `mMuscle` and `mMuscleAlbedoBlendRate`.
- The palettes read as `CharacterEditColorDef::V34`, colour in `records[i].color_x..w`. The files are in `rom/character_edit_common.arc` and also loose under `rom/character_edit_common/`.
- The material id at `material.rs:341-345` is already `pub` in Rust; it is only skipped from the field table. Nothing in `model/` reads it.
- The only albedo bake is `model/colors.rs`, and it runs only for `FAlbedoMapAddColorMask`. So no other material gets `fAlbedoColor` today.
- Leo's body, from the research dumps: ids 3/4 (10 materials) use `FEditSimpleAlbedoMapAlphaMap`, the eyes (ids 1/2) use `FAlbedoMapAdd`, and ids 0/6/7 use `FAlbedoMap`. The hair and beard shader choice was never dumped.

**What the draft assumes:**
- A measure-first step decompiles the `FAlbedoMap`, `FAlbedoMapAdd` and hair formulas before anything is baked with them. Only the skin and colour-mask formulas are proven so far.
- The game's rule lives in the library (`character_edit/colors.rs`, reusing the montage's `ConstantMember`). `model export` gets `--edit`, `--edit-part body|hair|beard|makeup` and `--palettes`.
- The skin blend map is baked even without an edit, which ends today's silent drop of that map.
- **Split:** the makeup model (id 10, its program not proven), the eyebrow texture and UV offset, the `mPartsDisp` bits and one variant per palette row go to EDIT-COLOR-APPLY-2. All of B1931 does not fit in 3 h.

**Overlap:**
- MATERIAL-BLEND-1 changes the same file (`model/materials.rs`) for the same Leo export. This package starts after it lands.
- TEXTURE-RESOLVE-1 also edits `model.rs` and the archive index. This package changes only `model.rs`'s arguments, and uses TEXTURE-RESOLVE-1's index if that has landed, otherwise the existing archive reader.
- TABLES-REST-1 regenerates `tbl2/classes.rs`; this package only reads it, and the palette class is not in TABLES-REST-1's diff.

### 2. B2007 VERIFY-DTI-EXT-1 (S, 1.5 h)
**Measured:**
- 84 files end in `.5362A636` and 1 in `.2EA55F30`. `PlayerExpTable.2EA55F30` has the same SHA-256 as `PlayerExpTable.exp` beside it.
- The 84 parts-control files start with version 256, the version the reader takes.
- Under their class extensions the client has only 1 `.ptc` and 1 `.exp`.
- `verify.rs:159-164` counts the 85 as read, while the read loop at `:203` skips them. `export.rs:126-130` and the conformance helper `support.rs:55-58` have the same gap.

**What the draft assumes:** one resolver in `catalog` (by extension first, else through the DTI id spelled in the extension), used in all four places.

**Expected result:** rPartsCtrlTable goes from 1 to 85 files and rPlayerExpTable from 1 to 2. The unread ratchet stays at 60.

**Risk:** the 85 files now enter the round-trip conformance. I did not check that they round-trip.

**Overlap:** none on its files.

### 3. B2009 EVENT-LIST-1 (S, 1.5 h)
**Measured** (the explorer's export of the `.evp` plus `evp_list.py`):
- 235 records: 35 cutin, 12 movie, 188 FSM. No two records share a (stage, event) pair, and every `mFname` names its own event.
- 239 event archives. 234 records have one; `st0100ev155` has none.
- 5 archives have no record: st0200ev109, st0201ev109, st0570ev000, st0570ev005, st0920ev000.
- An event's id is its record index (the game's `getEventID` takes the first match). The type and flag names come from `cEventParam::EVENT_TYPE` and `EVENT_FLAG` in `rEventParam.h`.

**What the draft assumes:**
- The command finds the archives by listing `rom/event` with the existing file walker, so the CLI's `Context` gets no new field (10 files build it).
- **Split:** `stage events <no>`, B2009's second command, becomes STAGE-EVENTS-1. EVENTS-PREP-1 never decoded the parameters of the FSM call that names the event, so that command has nothing proven to print yet.

**Overlap:** one line each in `ddon-cli/src/lib.rs` and `ddon-client/src/lib.rs` (LAYOUT-GROUP-1 edits the second), and the `mod` line in the conformance `main.rs`.

### 4. B121 CLASS-ALPBLD-1 (S, 1.5 h)
**Measured on main:** `named.rs:66-97` names a class only from a technique's name, so dti 0x17ebebb4 stays unnamed. Its conformance row (`material.rs:33`) is `("dti 0x17ebebb4", 3581, 775)`, i.e. 3,581 primitives in 775 models.

**What the draft assumes:**
- A small table of (class, technique handle), each cited to the class's `MyDTI::newInstance`: AlpBld with 0xf5c0bb53, plus the two named sibling classes as rows that must agree with the existing rule.
- A class is named only when its name's hash matches the dti **and** the effect file has a technique whose name hash matches the handle's top 20 bits. If the two rules disagree, the package refuses rather than picking one.

**Not measured:** the material conformance's current count of unnamed class ids. That is the draft's first step.

**Overlap:** none. Side effect to expect: the class shown for those 3,581 primitives changes in `model export` and in the `.mrl` document's named view.

### 5. B1999 FONT-EXPORT-2 (M, 3 h; the original queued estimate was 2 h)
**Measured** (`bft_codes.py`, `bft_cells.py`, with Python's cp932 as a stand-in for the `encoding_rs` crate the package will use):
- The font has 8,057 glyph slots, and every one has a glyph.
- 7,880 codes decode to one character. **177 decode to none** (166 in 0x8140-0x84be, 9 in 0x8740-0x879c, 2 in 0xed40-0xeefc), yet they still have glyphs.
- **396 characters are each decoded from more than one code** (794 codes, the NEC/IBM duplicates). In all 396 groups the glyphs are identical.
- So BMFont's char id cannot be both Unicode and unique per code.
- `encoding_rs` is not yet a dependency; `deny.toml` allows its BSD-3-Clause licence.

**What the draft assumes:**
- A character's id is its Unicode from the first code in slot order. Duplicate and undecoded codes go in the sidecar with their slot; their glyphs stay on the pages, so the round trip is exact. No made-up code points.
- The file index (0 or 1) comes from the resource name, or `--file N`.
- It reuses FONT-EXPORT-1's BMFont writer, page and sidecar code. The new code goes in `font/browser.rs`, since `font.rs` is already 525 lines.
- I raised the estimate to 3 h for the measure step and the duplicate rule.

**Overlap:** none (the lockfile regenerates).

## Suggested order
1. **B2007**, then **B121**: small, no overlap, can run beside the running packages.
2. **B1931**: Leo's top item; queue it directly behind MATERIAL-BLEND-1 in the model lane.
3. **B2009**: any free lane, before EVENT-RESOLVE-1 (B1983).
4. **B1999**: the font lane.

Every item except B1931 can run in parallel now.

## Decisions for you (none needs the user)
- Whether to file the two splits now: EDIT-COLOR-APPLY-2 and STAGE-EVENTS-1.
- FONT-EXPORT-2's id rule (first code in slot order, the rest in the sidecar). It is a choice about the export format, not a claim about the game.
- Copying the drafts into the research folder, since the hook kept me out of it.
