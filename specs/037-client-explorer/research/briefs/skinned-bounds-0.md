Slots: none.

# Brief: plan-SKINNED-BOUNDS-0: where a skinned primitive's per-joint boundary comes from (037 B2139)

Role: researcher, plan-SKINNED-BOUNDS-0. Backlog B2139 (037). Read-only. Time box: 45 minutes.

IDA: read-only, on a private copy under `C:/ddon-dwarf-reconstructor-rust/target/ida/` (this variant's MCP server or scripted idalib); never save a database.

## Why

The mod route's character import cell (step 4 of 24) has one wall left. When an edit moves a skinned primitive's vertices, its per-joint boundaries (`BOUNDARY_INFO`, 0x90 bytes) keep their stored values.

MODEL-IMPORT-FOLLOWUPS-1 (handoff `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/model-import-followups-1/handoff.md`, with `measure.txt` and `measure.rs` beside it; read them):
- matched 0 of 295,956 exactly with every rule it tried;
- found the joint's space matching within 1e-3 in 94,238.

The rule may live only in the tool that built the files, not in the client.

## Do

1. In the PS4 ELF (IDA 9.5, `D:/research/DDON-binaries/IDA9.5/PS4_DDON_02020005_2016_12_21/DDOORBIS.elf.i64`), find every reader and writer of a model's boundary records:
   - `rModel`'s load and its fields for the boundaries;
   - culling and visibility code;
   - any code that computes a boundary from vertices.
   - Name each function and address.
2. Answer:
   - Does the client ever compute a per-joint boundary, or only read it?
   - In which space does it use the stored box and sphere (joint, bind, model)?
   - What would a wrong boundary do at run time (culling only, or more)?
3. From the 94,238 near matches and the 0 exact ones, say which of these the evidence supports:
   - (a) a rule from the tool that can be inferred (name its candidate form);
   - (b) a conservative recomputation the client accepts, given how it uses the boundary;
   - (c) refuse an edit past the stored boundary, by name.

## Rules

- Read-only: no repository change outside `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/skinned-bounds-0/`, no git change.
- Never rename, retype, comment or save in IDA.
- Never write into `D:/research`, `D:/DDON_02030004` or `D:/ddon-data-s2`. Never delete files by hand.
- Say "N of M" with M stated.

## Done

Your final message is the report, which the hook saves as `report.md` in that folder, at most 500 words:
- the functions and addresses;
- the three answers;
- the route, (a), (b) or (c), with its evidence;
- the size of the package that takes it.
