# Wave 1 Live Season 1 Verification (`01010004`)

Verified using release `target\release\ddon-client-explorer.exe` against `D:\DDON_01010004\nativePC` (temporary output under `target\s1_w1_test` deleted after verification; no game files committed):

| Command | Exit | Result |
| --- | ---: | --- |
| `stage deps 202 --client D:\DDON_01010004\nativePC` | `0` | `958 resolved, 0 missing (0 run-time only), 48 not applied` |
| `stage export 202 --client D:\DDON_01010004\nativePC -o <tmp>` | `0` | glTF scene written; `958 resolved, 0 missing (0 run-time only), 48 not applied` |
| `map export field000_m00 --client D:\DDON_01010004\nativePC --markers -o <tmp>` | `0` | `4608x5632`, `tiles 99`, `markers 0` |
| `stage events 202 --client D:\DDON_01010004\nativePC` | `1` | `event\event_list: an event register: its version has no layout here` (`rEventParam` S1 variant not handled in `stage_events.rs` — follow-up item for Wave 3/4) |

Note: `map export` returned `markers 0` for `field000_m00`; verify whether `rFieldMapData` v9 holds markers on another floor/map during Wave 4 conformance expansion.
