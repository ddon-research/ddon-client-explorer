# EDIT-MODEL-1 receipt (B2682)

Explorer `edit-model-1` at dc37db4, merged into explorer main as c0276ba (pushed). Lead 293 -> 294 of 297.

- 0f57bd8: rModel's joint table derived from the joints: read refuses a table other than each joint's index at its number and 0xff elsewhere (`JOINT_TABLE_NOT_DERIVED`, replacing `JOINT_TABLE_SIZE`); write computes it, refusing a repeated joint number or more than 256 joints.
- dc37db4: under ruling R10, `rcn.triangles` and `rcn.vertex_to_index` carried as read (a payload of model import).
- `fields --edits rModel`: classes editable 1 of 1. `fields --edits`: classes editable 273 of 297, by files 21 (lead 294).
- `cargo xtask conformance model`: 14,048 of 14,048 .mod files byte for byte with the table computed (144.7 s). The brief's 14,049 was wrong; the census and the walk both count 14,048. No file kept its table as read; no 2.3 file carries recalculated-normal data. The row now refuses an unreadable version-210 model instead of skipping it.
- `cargo xtask check` exit 0, about 335 s (lint 119.5 s, coverage 214.4 s; workspace 87.3%, every crate at least 80%). The first run failed on D: full (os error 112), rerun with the target on C.
- A mutation check proved the read refusal's test once.
