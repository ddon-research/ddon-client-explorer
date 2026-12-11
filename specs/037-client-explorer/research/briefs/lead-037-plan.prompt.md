Package 037 plan-LEAD-037-PLAN (backlog B2570). Budget 1 h 15. Read-only research: no code, no commits. You run on MorphoServer for the coordinator on the user's main PC. This machine has none of the main PC's hooks, skills or rules, so this prompt carries them.

**Why:** your last two packages moved the lead 0 (EFFECT-RECORDS-2's map, then EDIT-GUI-MATERIAL-1's one derived fill), and each found its class bigger than its prompt assumed. The rule here: two packages at 0 in one place send that place back to the plan. So before any further class work, measure what each of the ten classes left would cost, and rank them. EDIT-GUI-MATERIAL-1 is merged into explorer main (5e14e1e, re-signed); the lead stays 287 of 297.

**The coordinator's ruling on rMaterial's `states.constants`:** option (a). They are typed as 32-bit words, as `rMaterial::loadEnd` copies them into the cbuffer. Confirm that copy in IDA in this read (one function, its address). `named` keeps giving each member through the effect file. A per-member type through the effect file stays a later refinement and moves no count.

**The ten classes** (`fields --edits` on main; the opaque fields per class):

| class | opaque fields |
|---|---|
| rDeformWeightMap | 13: is_sim_per_prim, lods[].soft_body_vb, tex_batch_vtx[], tex_fix_joint, tex_fix_normal, tex_fix_prim_vtx, tex_fix_weight, tex_init, tex_wind_normal, vb_byte_idx, vb_prim_idx, reduction_vertex_base, vertex_base |
| rGUI | 7: sections.extend_data, font_filters, strings, values8, values32, values128, vertices |
| rModel | 5: indices and vertices (payloads with the model import, which writes only part of the class), joint_table, rcn.triangles, rcn.vertex_to_index |
| rMotionList | 4: blocks[].KeyframeKeys, Keys (payload, motion import), Sequence, Unreferenced |
| rShaderPackage | 4 |
| rShader2 | 3 |
| rMaterial | 3 left: animation keys (your census: PARAM types 0, 1, 3, 4, 5 read; 6 and 7 not), animation.fill (inside type 4's keys), states.constants (ruled above) |
| rSoundSourceMSADPCM | 2: the smpl, tIME and ver. chunks are bytes carried from the template, not the import's payload (B2521) |
| rEffectList, rEffect2D | already mapped by you (deferred, B2563: about 5 packages before the first +1) |

**For each class except the two effect classes, measure, don't guess:**
- each opaque field: what it is, from its reader in the 2.3 client (function address), and whether it is flat (fixed-width records), nested (offsets into sub-records) or external (layout from another file, like the cbuffers);
- the file count, loose and archive;
- the sub-formats it needs, and whether the explorer already reads them;
- your estimate in packages of 2 h 30 to make the class editable, with what the estimate rests on;
- any field that a ruling could settle (a fill, a constant, a word array like the constants above), named as a ruling for the coordinator.

Use IDA 9.5 read-only on a private copy under `F:\scratch\lead-037-plan`, closed without saving. Read only as deep as an estimate needs: the entry reader and its first dispatch, not whole families.

First reply with one line: `ack LEAD-037-PLAN <git rev-parse --short HEAD>` (after syncing main to the GitHub head).

**Waiting:** wait in the foreground. End your turn only when the report is done or you are blocked.

**Never:**
- commit or push;
- run or sign in to codex or agy;
- read any key or credential file;
- write outside `F:\scratch\lead-037-plan`;
- install anything system-wide;
- use Python;
- save or change the IDA database.

**Done:** reply with one table, ranked by classes gained per package (cheapest first): class, opaque fields with their kind (flat, nested, external, ruling), files, readers (addresses), packages estimated, what the estimate rests on. Then the rulings you propose, and the order you recommend for the next three packages. Then end your turn.
