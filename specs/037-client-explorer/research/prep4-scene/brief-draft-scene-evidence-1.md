Slots: none.

# Brief: plan-SCENE-EVIDENCE-1: the code facts STAGE-EXPORT-1 rests on: a layout record's rotation order, the backdrop and water units, the light colour (037 B81's evidence step)

Role: researcher, read-only, IDA scripted route (headless idalib on a fresh private copy of the `.i64` under `C:/ddon-dwarf-reconstructor-rust/target/ida/scene-evidence-1/`, opened with `run_auto_analysis=False`, closed without saving, its input SHA-256 checked against the ELF's; AGENTS.md, Oracles). Time box: 1.5 hours. At 1.25 hours, write what you have and end.

IDA: scripted, read-only. Facts come from the ELF's code and DWARF (the bundle `C:/ddon-dwarf-reconstructor-rust/output_2026-12-01_024_merge900`); IDA's decompiled text points to the instructions, which you cite by address.

Usage: SCENE-EXPORT-RESEARCH-1 (`research/scene-export-research-1/report.md` §5) left the export's least-sure points open. STAGE-EXPORT-1 must not fix them by sample or by name. 80 of stage 200's 648 layout records have a non-zero x or z angle (measured: §1), so a wrong order misplaces them.

## Do

For each question: the function and address range, the rule as the code reads it, the instruction lines, and a verdict (holds, correction, unproven).

1. **Rotation order of `cSetInfoCoord`'s `angle`** (radians): how a placed unit builds its rotation from the record (`cSetInfoCoord::load`, then the unit's setup: `uOm`/`uCoord::mAngle`, `MtMatrix` or `MtQuaternion` construction from an MtFloat3: which axis first). Check it against the research's three yaw-only samples (§2's placement table).
2. **Backdrops and water:** what distinguishes `lb000_00_md05` (3.6 km), `w00`/`w01` (2.7 and 10 km) from the city's scenery in data: the scheduler unit's class (water DTI `0x5fbf562b`; scenery `0x1ed52eb1`, `md30` `0x131980d4`), a draw pass, a far-clip or a flag in the unit; name the field and the classes that read it. The answer decides whether STAGE-EXPORT-1 puts them in a `backdrop` layer by data, or keeps them in scenery.
3. **Light colour and range:** for BlinkPointLight, DayNightPointLight, PointLightExt and SpotLightExt (`lb000_l00`), the members the light pass reads (colour, intensity or its scale, `mStart`/`mEnd`, `mCone`, `mSpread`) and their units; whether a photometric mapping exists or the export keeps the values in extras.
4. **`CollisionEffSbc` (`_e` meshes):** what the game uses them for (effects, cameras, projectiles) by their callers, so the export names the layer by use.
5. **The archive an object unit loads from:** whether rOmParam's `mArcTagID` decides it; only to state whether the resource id (high word DTI, low word jamcrc) is the whole lookup the game does.

Write `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scene-evidence-1/evidence.md` with an "Rules for STAGE-EXPORT-1" section, and the instruction anchors under `research/scripts/scene-evidence-1/`.

## Never

- Rename, retype, comment, patch or save the database.
- A rule from a file name or a size.
- No model call; no git state change.

## Done

Each question answered with its function, lines and verdict, or named unproven with what would decide it.
