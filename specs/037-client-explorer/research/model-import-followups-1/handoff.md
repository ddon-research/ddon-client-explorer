# MODEL-IMPORT-FOLLOWUPS-1: handoff (037 B61, B54)

Explorer branch `model-import-followups-1` in `D:/ddon-client-explorer-wt/stage-readers-1`:
9a5ec2f (the change), 4f479c7 (main merged at ee70e6b). Not pushed. Time: about 2.5 h.

## The mod route's character import cell (step 4 of 24)

- **Before** (062746f): an edit grew the model's box and sphere only; every primitive boundary and
  part sphere kept its stored value; 1,551,813 of 106,239,974 vertices (1.5%) kept stored bytes.
- **After**: an edit that moves a position past what the export wrote computes the model's box and
  sphere, the part spheres and the rigid (joint 255) boundaries again; 972,457 vertices (0.92%)
  keep stored bytes; 14,048 of 14,048 models still round-trip byte for byte.
- **One gap left in the cell:** a skinned primitive's per-joint boundaries (295,956 of 446,462)
  keep their stored values after an edit. No rule reproduces them exactly (below), so an edited
  character's joint culling bound can stay too small where a vertex moves past it.

## Measured (`measure.rs`, `measure.txt`, over `D:/DDON_02030004/nativePC/rom`, 14,048 models)

**Step 1, the encoder.** Each row is the vectors whose stored bytes the rule gives back from the
decoded unit vector, as misses. Normal S8N has 72,585,897 vectors, Normal Scmp3N 33,619,934 and
Tangent S8N 72,578,230.

| Rule | Normal S8N | Normal Scmp3N | Tangent S8N |
|---|---|---|---|
| round | 24,447,741 | 10,876,141 | 21,864,286 |
| truncate (B54) | 32,232,436 | 14,177,977 | 29,911,004 |
| longest-first | 5,630,663 | 3,930,074 | 13,777,832 |
| shortest-first | 18,267,725 | 8,609,874 | 23,838,922 |
| today: round where its unit is, else longest-first | 687,993 | 279,970 | 633,887 |
| truncate where its unit is, else longest-first | 888,785 | 407,231 | 783,415 |
| **round, then of it and its 26 neighbours with the unit the length nearest one, else longest-first** | **376,220** | **244,955** | **401,644** |
| the same, else shortest-first | 380,288 | 192,489 | 402,253 |
| byte-biased `(t+1)·127.5`, truncated, with its neighbours | 1,325,365 | 564,975 | 1,252,587 |

The bold rule is in `invert::direction` (`nearest_unit`). No rule leaves none, so `kept` stays.
The `replaced` normals stay too: they hold the zero-length and non-finite ones, which no encoder
covers. Most remaining misses (246,102 of Normal S8N's) lie a step from the rounded vector, with
five lattice points giving the same unit vector.

**B54.** An edit's encoder rounds. Truncation misses more in every format (table). The joint's
top bit 0x8000: no source read in this package. It stays a note, and the rule still strips it.

**Step 2, bounds.** The data has 446,462 boundaries, 70,718 parts and 3,362 skinned models.

| Value | Rule | Exact |
|---|---|---|
| boundary of joint 255 (150,506) | box = the primitive's positions' box | 147,127 |
| | sphere = (box middle, farthest from it), f32 `(min+max)*0.5` | 147,127 |
| | oriented box = identity at the middle, half sizes | 34,662 (69,693 identity at all) |
| boundary of another joint (295,956) | model space, any weight / first weight / by `no` | 0 (≤1,831 within 1e-3) |
| | the joint's space, `stored value · mImat` | 0 (94,238 within 1e-3) |
| part sphere | centre = its primitives' box middle | 60,209 of 70,718 |
| | radius = farthest from the stored centre | 812 |
| model box | drawn positions' box | 10,466 of 14,046 |
| model sphere radius | farthest from the stored centre | 10,702 of 14,046 |

The values are not all reproducible, so import computes them again only where an edit moved a
position past the exported extent and past the stored value. The model uses `Sidecar::positions`;
a primitive uses the new `PrimitiveMap::extent`, written by the export. Unedited models differ in
none (14,048 of 14,048 byte for byte).

**Step 3, RCN.** 0 of 14,048 PC models carry recalculated-normal data. With no witness, no rebuild
can be checked, so a count change on a model with RCN data is still refused by name, and a test
pins the refusal.

## Files (explorer)

- `crates/ddon-cli/src/model/invert.rs`: `nearest_unit`, the direction rule, the module table.
- `crates/ddon-cli/src/model/import/bounds.rs` (new): box, sphere, part and boundary recompute.
  `import.rs` calls it in place of `grow_bounds`.
- `crates/ddon-cli/src/model/sidecar.rs`: `PrimitiveMap::extent` (serde default, skipped when
  `None`).
- **Hook outside the brief's files:** `crates/ddon-cli/src/model/export.rs`. `gathered` writes each
  primitive's extent, and the `PrimitiveMap` literal gains `extent: None` (5 lines).
- `crates/ddon-cli/tests/model_import.rs`: the rows. A move inside the bounds, one past them and a
  skinned one past a joint's boundary. An added triangle on an RCN model is refused. The encoder
  has three rows, Normal S8N, Normal Scmp3N and Tangent S8N, with no kept vertex. The existing
  edited row's notes now read "computed again".

## Gates

- `cargo test -p ddon-cli --test model_import`: 35 passed.
- The whole-client round trip, equal to the `every_model_round_trips_through_gltf_byte_for_byte`
  row's body (`measure.rs`, `measure_round_trip`, release, 84 s): 14,048 of 14,048 byte for byte,
  972,457 of 106,239,974 kept.
- `cargo xtask check` on 4f479c7: exit 0; coverage ddon-cli 84.7%, workspace 88.2% (coverage step 450 s, cold target).

## Proposals (deferred, moving the mod route's count by none until a rule is found)

- Skinned per-joint boundaries: find the rule (the joint's space of the stored values is the
  nearest, at 1e-3, 32%). Read `rModel` boundary construction in the ELF before measuring more.
- The 972,457 kept vertices: the misses sit a step from the rounded vector with five equal unit
  vectors. A tie-break from the source tool's own normalisation would need its code.
