Slots: none.

# Brief: plan-PARTS-DISPLAY-1: which parts of a body and its equipment show: montages, hide bits, part lists (037 B62)

Role: two steps. (a) a researcher, read-only, IDA scripted route, for the evidence, in 1 hour. (b) an implementer, after (a), in 2.5 hours. At 90% of a step's time box, commit what is done and end with a handoff.

IDA: (a) only, read-only, scripted idalib on a private copy (AGENTS.md, Oracles). Facts come from the ELF's code; IDA corroborates.

Usage: `npc export` (B62) must show what the game shows. That covers:
- the armour's part variant (`ModelParts`);
- the body under the armour (the hide bits);
- the body's own default (the coordinator, 2026-12-02: the Pawn crack parts `OBJ_Crack__*`, body parts 13 and 14, showed on an NPC).

Each is decided from data and code, never from names.

## Evidence so far

From NPC-EXPORT-PREP-1, the probe `specs/037-client-explorer/research/scripts/npc-export-prep-1/montage_probe.py`:

- **The montage bytes.** A montage's 32 `kind` bytes (DWARF: `u32 kind[8]`) act as one byte per `PARTS.type`. The value v selects the `PARTS` row with `group == 1 << v`, and 0xff means none. In the sample's 13 files, 40 of 40 montages fit, with the last two bytes always 0.
- **ModelParts as the montage id.** It fits Leo's pieces: `ab210000` montage 2 shows parts 130-135, 137 and 140, not 136.
- **The part lists.** `pl_parts.psi` holds 21 lists and `equip_parts.epi` holds 7. On the PC, the table offset is a `u32` at 0xc. List 0 is 65-69.
- **The enum.** `rPlPartsInfo`'s enum names lists 13 and 14 `PARTS_ARISEN_SCAR` and `PARTS_PAWN_SCAR`.
- **The crack parts.** Body parts 13 and 14 are in no list.

## Do

**(a) The evidence.** For each function below, give the address range, the rule as code reads it, and the ELF lines it rests on:
- `uArmor::setParts` and `uWeapon::setParts` (`partsPatern`), and `uArmor::createArmorModel`: how `ModelParts` picks a montage, and how a montage's `kind` is read, as bytes or as `u32`. This resolves the DWARF conflict.
- The callers of `rPlPartsInfo::setParts` (0x6cc280 region) and `rEquipPartsInfo::setEquipPartsDispFlag` (0x670cd0 region): which hide bit or slot drives which of the 21 and 7 lists.
- Where a body model's `uModel::mPartsDisp` starts, and which code sets parts 13 and 14, the scars: the default display.
- `rDDOModelMontage::getHideInfo`: the masks by `modelType`. The docs list 0x3340, 0xf8000, 0x4600, 0x8340, 0x38000, 0x1880 and 0x3877f; check them.

Write it as `specs/037-client-explorer/research/parts-display-1/evidence.md`. Then the coordinator redoes step (b)'s cut if a rule is code-only.

**(b) The implementation.**
1. **Measure first:** over the 2,038 `.dmt` files, count the montages whose bytes fit (a)'s rule, and the pieces whose items' `ModelParts` name a montage id the file has.
2. Add accessors on `ddon_client::montage::Montage` over its kept `data`: `parts()`, `montage(id)`, `hide(id)` masked as `getHideInfo` masks it, and `visible_parts(id)`. There is no change to the write: 2,038 still byte for byte.
3. Add readers for rPlPartsInfo (`.psi`) and rEquipPartsInfo (`.epi`), in binrw. The header and lists come from `load` (0x6cc280, 0x670cd0); the write is derived (the game has no `save`); 2 and 1 files byte for byte.
4. Add a function `display(body_parts, pieces) -> BTreeSet<PartNo>` per model: the body's default, minus the lists the pieces' hide bits name, and each piece's montage parts. It is tested on synthetic montages and lists, one rstest row per hide class and the crack-part default.

## Files

(a) only the evidence file. (b):
- `crates/ddon-client/src/montage.rs`: accessors only. B38 MOD-BYTES-1 decodes the same bytes, so whichever goes second keeps the other's API.
- new `crates/ddon-client/src/parts_info.rs`;
- `crates/ddon-client/src/lib.rs`;
- the registry lines;
- new `crates/ddon-client/tests/{montage_parts,parts_info}.rs`;
- `crates/ddon-cli/tests/conformance/` (a family line).

## Done

- (a)'s rules, each with its function and lines.
- (b)'s counts over 2,038 montages.
- The readers byte for byte.
- `display` gives Leo's look 00: the parts above, with the body's parts under the hide words 0x1000, 0x4400, 0xa0000, 0x200 and 0x38000 off, and parts 13 and 14 off.
- `cargo xtask check` green, and the handoff.
