Slots: none.

# Brief: plan-NPC-EXPORT-PREP-1: cut NPC-EXPORT-1 into packages, with one dependency resolver for every export (037 B62)

Role: planner, plan-NPC-EXPORT-PREP-1, read-only. Time box: 45 minutes. At 40 minutes, write what you have and end.

IDA: none.

Usage: the user, 2026-12-02, on the hand-made NPC n0005 sample: "I hope in the future when we have the model export feature complete we don't have to create any ad-hoc scripts to discover dependency trees. I would expect that to be a built in behavior and warnings about exporting unclean/incomplete model requests." Balance: read-only work prepares the next 037 wave while the implementers run.

## Never, first

Read-only: never change git state in either repository, a `tasks.md` or any code; no build of the explorer beyond what its release binary already does (`C:/ddon-dwarf-reconstructor-rust/target/explorer/main-release/release/ddon-client-explorer.exe`); never write under `D:/DDON_02030004` or `D:/ddon-data-s2/client/`; no model call.

## Evidence

- NPC-SAMPLE-1's report `specs/037-client-explorer/research/npc-n0005-export.md`: the part-id-to-model chain (`.ned` item id → `itemlist.ipa` `ModelTagId` → `wepResTable.wrt` `ArcTag`; `.edt` `mHair` → `npc_one_hair.edt_mod_pal` → resource id `0x58a15856<<32 | jamcrc(path)`), the joint merge by MT joint number, what is missing and why. Its output `target/explorer-samples/npc-n0005/`.
- 037's backlog item B62 (NPC-EXPORT-1) and the queued briefs it depends on or overlaps: `research/briefs/texture-resolve-1.md` (B59, the client archive index, TOC-1), `research/briefs/arc-manifest-1.md` (B58), `research/briefs/model-import-followups-1.md` (B61), `research/briefs/crates-1.md` (B29, running: ddon-schema becomes ddon-client, ddon-container folds in, ddon-explorer splits; draft against the new names).
- The explorer's checkout `D:/ddon-client-explorer` (main) and its `AGENTS.md` (Architecture, Tests, Never); its `model export` command and sidecar; the schema readers it has (rItemList, the wepResTable, rModel, rMaterial).
- The client docs `D:/ddon-data-s2/docs/` (rNpcEditData, rCharacterEdit, the edit palettes, rPlPartsInfo, rEquipPartsInfo pages) and the reconstruction's headers for those classes (`C:/ddon-dwarf-reconstructor-rust/output_2026-12-01_024_merge900/`; a search names the bundle: `rg PAT output_2026-12-01_024_merge900`).

## Do

1. **The resolver.** One dependency resolver that every export uses: from a requested resource (a model, an NPC, later a stage or an effect) to every file it needs (mrl, effect, textures, parts, palettes, joints), through the client's archive index (TEXTURE-RESOLVE-1's TOC-1). Say whether TEXTURE-RESOLVE-1 should build it (its index and texture lookup as the resolver's first two edge kinds) or a package after it, and what its result type is: a tree of resolved, missing (with why: run-time only like `DDCube0_CM`'s `.rtex`, absent, unreadable) and not applied (a face preset, a palette tint, a part variant) nodes.
2. **The completeness report.** Its shape on stderr and in the sidecar, and a `--strict` rule (fail on any missing or not-applied node that is not run-time-only). Which existing exports (`model export`, `texture`, others) take it in the first package.
3. **The readers.** rNpcEditData (`.ned`), rCharacterEdit (`.edt`, the `cNetSerializer` stream; is the reconstruction's reader a usable source, or is a structural decode with a round trip over the 610 files the route), the edit palettes; what each needs and its round-trip check.
4. **`npc export`.** The single-rig merge, LOD0, `ModelParts` and the hide bits, weapon attachment (which joint: find the evidence, or say what is missing), metres; what n0005 and n1013 need.
5. **Cut** into packages by mechanism with files disjoint from the running and queued 037 briefs, each with its first measurable step and its acceptance, in dependency order; draft each ready one as `specs/037-client-explorer/research/npc-export-prep-1/brief-draft-<name>.md` in the shape of `research/briefs/texture-resolve-1.md`.

## Output

Your handback's first line is `Report: specs/037-client-explorer/research/npc-export-prep-1/report.md` (the hook saves it); scripts under `specs/037-client-explorer/research/scripts/npc-export-prep-1/`; the drafts beside the report. The coordinator commits them.

## Done

The report (the resolver's design and owner, the report format, the cut with dependencies, what you are least sure of) and the drafts.
