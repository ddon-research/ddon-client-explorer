Slots: none.

# Brief: plan-CLASS-ALPBLD-1: material class 0x17ebebb4 named from its `newInstance` technique link (037 B121)

Role: implementer, plan-CLASS-ALPBLD-1. Backlog B121 (037). Size S. Time box: 1.5 hours. At 1.25 hours, commit and end with a handoff.

IDA: none.

Usage: PREP11-037-SHADER-PICK §4 (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep11-037-shader-pick/report.md`; disassembly `scripts/out/alpbld_newInstance.disasm.txt`) proved the name: dti 0x17ebebb4 is `nDraw::DDMrlStdEstScrVtxAlpBld` (`MtCRC::getCRC(name, 0xffffffff) & 0x7fffffff`). Its `MyDTI::newInstance` (0x5b6d60) runs `movl $0xf5c0bb53,0x14(%rbx)` at 0x5b6da6, the inlined `nDraw::Material::setTechnique`; the handle's top 20 bits 0xf5c0b are `JAMCRC("TDDMaterialStdScrVtxAlpBld") & 0xfffff`. The class name has "Est" and the technique has not, so the explorer's technique-name rule cannot reach it. The siblings follow the same link: `DDMrlStdEstScr` sets 0x67026b52 (TDDMaterialStdEstScr), `DDMrlStdEstObj` 0xd8325b56 (TDDMaterialStdEstObj).

On explorer main 827796e: `EffectNames::new` (`crates/ddon-client/src/material/named.rs:66-86`) names a class only from a technique `T<name>` as `nDraw::<name>` or with `DDMaterial` shortened to `DDMrl`; `EffectNames::class` (l. 91-97) gives `MaterialClass::Unnamed(0x17ebebb4)`. The conformance census row `crates/ddon-cli/tests/conformance/material.rs:33` is `("dti 0x17ebebb4", 3581, 775)`: 3,581 primitives in 775 models, the fifth class by count.

## Where you work

An explorer lane the coordinator names; a new branch `class-alpbld-1` from main. The explorer's `AGENTS.md` is binding (the comment cites the function, `nDraw::DDMrlStdEstScrVtxAlpBld::MyDTI::newInstance`, never the research or a count). Never push; never write into `D:/ddon-data-s2/client/` or `D:/DDON_02030004`.

## Do

1. **Measure first:** run the material conformance on main and record its `class id … is no technique's class` warnings and the `class ids unnamed` total, so the handoff shows the class leaving that list and nothing else moving.
2. **The link, as data the code cites:** in `material/named.rs`, a table of classes whose `newInstance` sets a technique handle, each `(class name, handle)` cited to its `MyDTI::newInstance`: `nDraw::DDMrlStdEstScrVtxAlpBld` 0xf5c0bb53, and the two siblings as agreement rows (`DDMrlStdEstScr` 0x67026b52, `DDMrlStdEstObj` 0xd8325b56). `EffectNames::new` adds each: its id is the class name's hash `& DTI_BITS`; its technique is the effect file's technique object whose name hash `& 0xfffff` equals `handle >> 12`. A class is named only where both hold; a handle no technique matches leaves the class unnamed (never a name edited from a technique's). Where both rules name one id, they must agree (a sibling row proves it); a disagreement is a refusal in the test, not a silent pick.
3. **Rows** (rstest, `crates/ddon-client/tests/material_named.rs` through `EffectNames::new`/`class` on a synthetic effect file): the AlpBld technique present (named, with `TDDMaterialStdScrVtxAlpBld`); absent (unnamed); a sibling named by both rules (same name); a handle whose top 20 bits match no technique; an id no rule names (unnamed as today).
4. **Conformance:** `conformance/material.rs:33` becomes `("nDraw::DDMrlStdEstScrVtxAlpBld (TDDMaterialStdScrVtxAlpBld)", 3581, 775)`; the unnamed class-id warning for 0x17ebebb4 is gone.

## Files

`crates/ddon-client/src/material/named.rs`, `crates/ddon-client/tests/material_named.rs`, `crates/ddon-cli/tests/conformance/material.rs` (one row). Overlap: MATERIAL-BLEND-1 edits `shader.rs`, `shader/states.rs` and `model/materials.rs`, not `material/named.rs`; a material's `extras.ddon.states.class` in `model export` and the `.mrl` document's named view change for these materials (expected, listed in the handoff). No overlap with TEXTURE-RESOLVE-1, LAYOUT-GROUP-1 or TABLES-REST-1.

## Gates

The explorer's `cargo xtask check` with the client folder set; release conformance (the material family).

## Done

Class 0x17ebebb4 named `nDraw::DDMrlStdEstScrVtxAlpBld` with technique `TDDMaterialStdScrVtxAlpBld` (3,581 primitives, 775 models); the unnamed class-id count one lower than step 1's; the rows; a handoff with the tip.
