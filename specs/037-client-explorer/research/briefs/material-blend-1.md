Slots: none.

# Brief: plan-MATERIAL-BLEND-1: a material's blend and depth states read by id and exported as the game draws them (037 B1970, for B55)

Role: implementer, plan-MATERIAL-BLEND-1. Backlog B1970 (037). Size S-M. Time box: 2 hours. At 1.75 hours, commit and end with a handoff.

IDA: none.

Usage: Leo (n0005) must look right. PREP12-037-MAKEUP-BLEND (`C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep12-037-makeup-blend/report.md`; read §2 to §4 whole) decoded the states: `MATERIAL_INFO.bsstate` (PC +0xc) names a BLEND object by its 20-bit id (`remapObjectHandle`), and only three occur over all 50,271 PC materials: BSSolid (39,405), BSBlendAlpha (10,849: SrcAlpha, OneMinusSrcAlpha, Add) and BSAddAlpha (17: SrcAlpha, One). The explorer's `crates/ddon-cli/src/model/materials.rs` (l. 137-193) writes BLEND whenever the object at `bsstate & 0xfff` has `blend_enable`, so it would export the 17 additive materials as BLEND, and it indexes by the low bits instead of the id (right on every file today, by luck).

## Where you work

The explorer's core lane (by reuse, or a worktree the coordinator names), a new branch from main. Files: `crates/ddon-client/src/shader.rs` and a new `shader/states.rs`; `crates/ddon-cli/src/model/materials.rs`; their tests. The explorer's `AGENTS.md` is binding. Never push; never write into `D:/ddon-data-s2/client/` or `D:/DDON_02030004`.

## Do

1. **Typed state objects:** BLEND (16 bytes; PC `wmask` at bytes 8-15, PS4 at 7) and DEPTHSTENCIL (8 bytes) as records with the DIE's field names and the constructor's factor and op mappings (§2), written back byte for byte; a lookup of a handle by its id as `remapObjectHandle` does (refuse an id that resolves to nothing).
2. **The export:** BLEND only for (SrcAlpha, OneMinusSrcAlpha, Add); any other enabled blend (BSAddAlpha) in `not_applied` with its factors; the depth state (test `<=`, no write) and the draw pass in the material's `extras`; `fTransparency` into `baseColorFactor`.a.
3. **Rows:** Leo's `pl000000_00.mrl`: materials 14-17 BLEND (0x23baf188, BSBlendAlpha), 0-12 and 18 OPAQUE, 13 MASK at 96/255; `mk120000.mrl` material 0 BLEND with DSZTest; one BSAddAlpha `.mrl` from the census `not_applied`; a handle whose id resolves to nothing refused.
4. Import Leo's re-export in Blender headless (`C:/Tools/blender-5.3/blender.exe -b`, render with EEVEE, `DDON_ENGINE=BLENDER_EEVEE`) and compare with the current sample's look before handing back.

Out of scope (the handoff names them): `mk120000` in Leo's export with the makeup and scar baked into one RGBA (after his makeup and scar choice is read), PASS_OVERLAP's G-buffer question, gamma.

## Gates

The explorer's `cargo xtask check` with the client folder set; conformance unchanged.

## Done

The typed states, the export rule, the rows, the Blender check, the handoff, and the tip.
