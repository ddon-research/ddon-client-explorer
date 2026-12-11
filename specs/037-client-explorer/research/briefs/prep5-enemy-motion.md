Slots: none.

# Brief: plan-PREP5-ENEMY-MOTION: ready implementer briefs for the motion lane and the enemy lane (037 B46, B74, B75, B77, B78)

Role: planner, plan-PREP5-ENEMY-MOTION, read-only. Time box: 60 minutes. At 55 minutes, write what you have and end.

IDA: none.

## Why

The user, 2026-12-02: animations and poses can be cycled in the export (B46); the explorer grows in Rust, with Python and Blender for research only, and acceptance is a Rust conformance check; every sample is checked in Blender headless before the user sees it; exports resolve their own dependency trees and warn when incomplete. The research for motions (the codecs, the pose evaluator, IK, root motion) and for enemies (montages, erosion, the export path) is done. Its Rust packages need ready briefs against the explorer as it is now, so each can start the moment an implementer place frees.

## Inputs

- MOTION-CODEC-RESEARCH-1: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/motion-codec-research-1/report.md` §5 (B77 MOTION-CODEC-1, B78 MOTION-POSE-1, B46 MOTION-GLTF-1), its `lmt.py` the reference only.
- MOTION-IK-EVIDENCE-1: `research/motion-ik-evidence-1/report.md`. The IK chain is joint numbers N, N+1, N+2; the hinge is `up × normalize(mid.offset)`; the root sits at mOffset; keys interpolate by nlerp at 30 fps.
- MOTION-ATTR-EVIDENCE-1: `research/motion-attr-evidence-1/report.md`. Root motion is the player's attr (`9*mTransOff`), and the seed is the start frame; motion 193's 15 cm is a coat flap.
- ENEMY-RENDER-RESEARCH-1: `research/enemy-render-research-1/report.md` §5 (B74 ENEMY-MONTAGE-1, B75 ENEMY-EXPORT-1, B76).
- EQUIP-DISPLAY-EVIDENCE-1: `research/equip-display-evidence-1/report.md`, the montage and part display rules (the ELF's reading of the player montage, which B74's montage-to-parts function shares).
- The backlog items: `rg -n '^- \[ \] B(46|74|75|76|77|78) ' C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/tasks.md`.
- The explorer `D:/ddon-client-explorer` main, its `AGENTS.md` and `tests/conformance/*.rs`. Two branches are finishing now and touch shared ground:
  - `parts-display-1` (PARTS-DISPLAY-1, B104: the part display rules, worktree `D:/ddon-client-explorer-wt/montage-1`);
  - `arc-manifest-1` (ARC-MANIFEST-1, B58: the archive manifest, worktree `D:/ddon-client-explorer-wt/arc-1`).
  Read their diffs with `git -C D:/ddon-client-explorer diff main...<branch> --stat`, and plan against main plus those two.
- The queued explorer packages, whose files a new brief must not overlap (or must name as a dependency): `research/briefs/model-effect-path-1.md` (core lane: the model export's effect path, the alpha rule, PC SCMP3N), `material-states-1.md`, `stage-readers-1.md`, `layout-check-1.md`, `verify-unread-1.md`, `font-read-1.md`, `gui-read-1.md`, `nav-read-1.md`, `texture-import-1-handoff.md`, and the drafts under `research/prep4-npc-export/` and `research/prep4-scene/`.

## Do

1. **The order.** Lay out MOTION-CODEC-1 (B77), MOTION-POSE-1 (B78), MOTION-GLTF-1 (B46: glTF animations on the model's skeleton and back, every motion of a list cycled in the export), ENEMY-MONTAGE-1 (B74) and ENEMY-EXPORT-1 (B75), each with its dependencies and file globs, against the queued packages above. Say which can start beside the core lane's MODEL-EFFECT-PATH-1 (disjoint files) and which wait for it.
2. **A ready implementer brief draft for each**, written as `research/prep5-enemy-motion/brief-draft-<package>.md`, following the shape of `research/briefs/parts-display-1.md`:
   - the explorer's current paths;
   - the evidence quoted where the package uses it (the codecs' key sizes and bias, the IK rules, root motion, the montage kind bytes);
   - the case tables;
   - acceptance as a Rust check on named files with counts. For B77: all 1,818 `.lmt`, 1,414,355 keyed tracks summing to `frame_num - 1`, 100% of raw keys on re-encode, and `verify` stays 1,818/1,818. For B75: 0x010160 and 0x021003.
   - a Blender headless preview as the sample check only, never the acceptance.

   Mark every inferred rule (B75's default montage until `cpEmMontageCtrl::setEmMontage` is read) as a warning in the sidecar, never a silent default.
3. **The first two to start.** Name the two that can start soonest, each with its worktree slug (`D:/ddon-client-explorer-wt/<slug>`), its branch from main, and `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/<slug>`.
4. **Gaps.** List any fact a draft needs that no report holds, as a research question of at most 45 minutes. Say whether it needs IDA (the `-ida` variant).

## Never

- Never change git state in either repository, nor any code; no builds in the explorer's worktrees, and no exports.
- Write only under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/prep5-enemy-motion/`.

## Done

Your handback's first line is `Report: specs/037-client-explorer/research/prep5-enemy-motion/report.md`. The report holds the order (a table: package, items, globs, depends on, beside MODEL-EFFECT-PATH-1 yes or no), the drafts' paths, the first two, and the gaps.
