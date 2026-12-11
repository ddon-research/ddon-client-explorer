# Coordinator's ruling on MOD-ROUTE-RECOUNT-1 (2026-12-04)

- **The count is 19 of 24 on explorer main a78819e.** The merges' 17 counted character step 4 twice (BLENDER-LOOP-1 and SKINNED-BOUNDS-1). Motion steps 3 and 4 and enemy step 5 work by their handoffs: motion at 2d65f6d, enemy at 48ed3f3. ROUTE-RECHECK-1 (B2149) re-runs them on a current build.
- **Enemy step 2 ("opens in Blender") is a look bar.** Its 36 `does not follow it` lines name resources that are never drawn: collision, AI, sound, effects and motion parameters. They are outside that cell. The other steps own them where an edit touches them.
- **What enemy step 2 still waits on:** the colour set (DME-COLOR-1), and the eyelids' montage 70. EYELIDS-0 decides whether montage 70 is a run-time state or a look line.
- **Stage step 2 stays counted.** Its group offset is unmeasured, so it is proven only once STAGE-GROUP-OFFSET-1 (B2148) counts and applies it.
