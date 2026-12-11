Slots: none.

# Brief: plan-EDIT-COLOR-EVIDENCE-1: how the game applies a character's edit colours to its model (037 B123)

Role: researcher (IDA), plan-EDIT-COLOR-EVIDENCE-1, read-only. Backlog B123 (037). Time box: 45 minutes. At 40 minutes, write what you have and end.

IDA: the PS4 database of build 02020005 through the MCP server, on a private copy under `C:/ddon-dwarf-reconstructor-rust/target/ida/` (never the original; never rename, retype, comment, patch or save). Load the `ida-tooling` skill's notes through your role file; `reference(query)` before an ida-domain call.

Usage: the user wants Leo (NPC n0005) exported correctly (chains, belt, armour colour and alpha are done; his hair, skin and brow colours are B120's leftovers). EDIT-DATA-1 (B105) reads `rNpcEditData`/`cEditParam` and exposes the 7 colour indices (`mColorSkin`, `mColorHair`, `mColorBeard`, `mColorEyebrow`, `mColorREye`, `mColorLEye`, `mColorMakeup`), but nothing shows how the game turns an index into the model's look: the coordinator's ruling E1 holds the colours `NotApplied` until this evidence lands. Never choose a palette row, a material or a shader input by a sample's look.

## Do

1. **Find the readers of the colour fields** in the ELF (DWARF names; IDA corroborates only): the functions that read `cEditParam::mColor*` (or the `rNpcEditData` copy of it) and the palette rows `rCharacterEditColorDef` (read on the explorer's main in `tbl2/classes.rs`, about lines 1279-1323: name its fields as the ELF uses them). Start from xrefs to the fields' offsets in the functions that hold a `cEditParam`, and from the palette's accessors.
2. **Follow each colour to the model:** which object receives it (a `uModel` material, a shader constant by name or index, a texture swap, a part's colour), at which step (load, `setup`, each frame), and whether it is per part (`.mod` parts, montage parts) or for the whole model. For each of the 7 fields, one row: the ELF function(s) with addresses, the palette lookup (table, row index from the field, the colour's fields), and the target (material parameter or constant, by its name in the code).
3. **What the PC client data needs:** say which files hold the palette and the target materials in the PC 2.3 data (`D:/DDON_02030004/nativePC/rom`, read-only; the explorer's catalog names them), as far as the ELF's names show it. Never read or write `D:/ddon-data-s2/client/`.

## Never

Never change git state or a `tasks.md`; never save an IDA database. Write only under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/edit-color-evidence-1/` (report and scripts).

## Done

`report.md`: the 7-row table (field, functions and addresses, palette lookup, target), the rule for the Rust export in the explorer's terms, what stays unread, and your handback (first line `Report: …`).
