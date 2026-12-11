STAGE-RESOLVE-1 (B80) handoff, cut short by the machine restart: tip `stage-resolve-1` 87d6da7 (signed G) in the lane `D:/ddon-client-explorer-wt/font-read-1`, one WIP commit on main 9ac99eb. `git merge-tree --write-tree main stage-resolve-1` against main 7050c64: clean, tree a934ed0.

**Done (on 87d6da7):**
- `ddon_client::deps`: `ResourceKey::Record { table, id }` (a record of a table resource), `Need::NotApplied(&'static str)` (placed, not walked), `Reading.objects: Option<&om_param::Table>`, `ReferenceError::{UnknownClass, NoTable}`, the stage `Edge` variants (`Scheduler { role }`, `Collision { role, index }`, `NaviMesh`, `WayPoint`, `Occluder`, `StartPos`, `Camera { role }`, `Zone { role, index }`, `Weather { role }`, `EffectProvider`, `Location`, `SoundArea`, `SchedulerUnit { name, prop }`, `LayoutFile { archive }`, `LayoutUnit { id }`, `Npc { id }`, `Enemy { id }`, `Condition { id }`, `OmModel`, `OmCollision`, `OmResource { member }`), `OM_PARAM`, `record_references`. New `deps/stage.rs`: references of rStageInfo, rScheduler (each resource key of a unit's resource track) and rLayout (object units once per file as `Record` of `obj\om\pmparam`; NPC and enemy records and quest flags `NotApplied`).
- `ddon_client_fs`: `Resolver::tree_with(key, more, reading)`; the walk handles `Record` keys (absent where the table has no record), `NotApplied` needs, `Id` keys walked through the found entry's path, and marks a found class with no catalog reader `no reader`. `ArchiveIndex::entries()`. New `stage.rs`: `stage_infos`, `layouts` (every entry of the archives in `lot` beside the stage's archive), `object_table`.
- CLI `stage deps <number> [--client] [--json] [--strict | --strict-applied]` (`crates/ddon-cli/src/stage.rs`; `model::lookup`'s `client`/`report` made `pub(crate)`, `report` takes the root label). README row.
- Tests: `crates/ddon-cli/tests/stage_deps.rs` (5 rows, pass), conformance `stage_deps.rs` + its `families!` line (2 tests, pass in release, 225 s).

**Counts:** `stage deps 200`: 86 scenery models, 83 object models, 4 collision meshes Resolved; the 5 model-less units (511150, 511151, 511158, 522570, 522590) have no model edge; 53 NPC records NotApplied; `scr\sky\DDCube4_CM.rtex` RunTimeOnly. Completeness: 3703 resolved, 1 missing (1 run-time only), 90 not applied (53 npc, 3 mpGrass and the swing/soft-body records `no reader`). All 293 stage infos: 0 unread, 0 Unreadable, 4 Absent (2 object units with no rOmParam record, 2 `mrCollision[1][0]` ids no archive holds), 103 textures run-time only; the per-edge counts are in `C:/ddon-dwarf-reconstructor-rust/.claude/worktrees/agent-a0e56bf0d0e9bd091/target/scratch/stage-resolve-1/conf1.log`.

**Gates on 87d6da7:** focused tests pass (`stage_deps` 5, `resolve` 24, `deps` 14); the conformance `stage_deps` family passes (release). Not passed: `cargo xtask lint`'s clippy `-D warnings` has 6 test-file lints left: `tests/stage_deps.rs:130` bool-to-int `if` (`u32::from`), `:313` `format!` collected (fold with `writeln!`), `:347`, `:350` useless `format!` (`.to_owned()`), `tests/conformance/stage_deps.rs:84` too many lines (split the per-stage tally into a fn), `:267` `map(..).unwrap_or_default()` (`map_or_else`). `cargo xtask check` not run.

**Left:** those lints; `cargo xtask check` with `DDON_CLIENT_DIR`. Not built: the ala route (rule 8; object ids resolve through the index's key holders, 83 of 83 on stage 200), `.gpl` layout groups as edges (conditions are quest flags only), rOccluderEx's `.occ` and the NPC files.

**Next commands** (in the lane):
```
git switch stage-resolve-1
CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/font-read-1 cargo clippy -q --workspace --all-targets --locked -- -D warnings
DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/font-read-1 cargo xtask check
```
