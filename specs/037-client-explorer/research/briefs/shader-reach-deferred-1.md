Slots: none.

# Brief: plan-SHADER-REACH-DEFERRED-1: the deferred-lit shader requests reached from the PC code (037 B2462)

Role: implementer (IDA), on MorphoServer. Branch `shader-reach-deferred-1` from explorer origin/main (0a52a56 or later). Budget: 2 h 30. At 2 h 15, commit, write the receipt (`cut short: …`) and end. Push nothing: the main PC fetches, signs and merges.

IDA: the PC 02030004 database (season 2.3, `DDO.exe`), on a private copy under `F:/tools/ida-work/`, opened read-only through idalib (`F:/tools/ida-venv`), closed without saving. Never rename, retype, comment or save.

## Lead

The count is **shader requests reached, of 7,860** (root.spkg's request table). It stands at 177 at explorer a14f63b. It is the planner's proposed 037 lead; the user rules on it. This package moves it if a rule from the code is found, else 0 with the walls named.

## Why

SHADER-SLOTS-5 reached 177 requests from TDDMaterialStdEstScr's materials. Its handoff names the rest:

- 3,279 shaders bind `tLightAccumulationTexture0`, so deferred-lit draws make up about half the package.
- The deferred lights' draws (`Lighting::Deferred`) still reach only through the existing rules.
- Leads to follow:
  - dissolve combined with `setPrimState`'s light mask and the scene's `tLightMaskMap`;
  - the 0x4000 two-pass path of `sub_13EFE90` (technique pass 3), which also needs a measure.

## Do

1. **Measure first.** List the requests that bind `tLightAccumulationTexture0` (the explorer's shader request table) and the state values each would need. Name the slots no current rule sets.
2. **Read the PC code** for where the deferred lighting pass sets those slots:
   - `setPrimState`'s light mask;
   - the scene's `tLightMaskMap`;
   - `sub_13EFE90`'s 0x4000 two-pass path.
   Cite each fact by address.
3. **Add each rule the code shows** in `shader_package/key/**` (the explorer's ddon-schema), marked `// inferred:` with its address. SHADER-SLOTS-5 landed that inference kind; a new kind stops and asks. Each rule fails closed. Rows: the rule's case, a draw without the flag (unchanged), and a planted wrong value that reaches nothing.
4. **Count:** requests reached before and after, with the same command as SHADER-SLOTS-5's count. No request reached before may be lost.

## Gates

| Gate | Seconds |
|---|---|
| the key module's focused tests (`cargo test -q --locked -p ddon-schema` filtered to the key tests) | record them |
| the reach count | record them |
| `cargo xtask check` | record them |

- Conformance is a milestone run: do not run it.
- If CHECK-DOC-MILESTONE-1 has landed on main, `check` no longer runs `doc`.

## Done

- The receipt names the count's move, each rule with its addresses, the rows, and the walls left.
- Structure: split by concept, with the 800-line pin.
