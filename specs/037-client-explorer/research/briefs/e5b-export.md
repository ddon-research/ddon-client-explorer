Slots: none.

# Brief: plan-E5B-EXPORT: `export` and `import` (JSON, YAML) giving the same bytes, and E5's texture follow-ups (037 B7)

Role: implementer, plan-E5B-EXPORT. Time box: 3 hours. At 2.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

## Where you work

- **Only** in the explorer worktree `D:/ddon-client-explorer-wt/e5b-export` (branch `e5b-export`, from the explorer's `main` at 35ce18e). Never modify `C:/ddon-dwarf-reconstructor-rust` or the explorer's main checkout. Never push: the coordinator merges.
- The repository's `AGENTS.md` is the rule set. Its gate is `cargo xtask check`; put `C:/ddon-dwarf-reconstructor-rust/target/tools/bin` first on PATH if a gate tool is missing.
- No receipts, trains or corpus (the user, 2026-11-30). Unit tests plus conformance tests on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`. The architecture and engineering practices are the reconstructor's.
- Another agent (E3B-CLASSES) adds classes to `ddon-schema` at the same time: keep your changes to the CLI and to the schema's shared traits, and add no class.

## The work

1. **`export <in…> --to json|yaml --out <dir> [--layout pc|ps4]` and `import <in…> --out <dir> [--layout pc|ps4]`** in their own CLI module, over every class the schema reads (serde is already on every type, E2). The user's priority: byte-for-byte round trips and JSON/YAML export come before meta information and translations.
   - The exported document names its class and layout, so `import` needs no flag to know them.
   - YAML through a maintained crate (name it, its version and licence; `serde_yaml` is unmaintained, so check `serde_yml`, `serde_norway` or another and say which you took and why).
   - Values keep their exact bits: floats round-trip through the text form (check NaN payloads and negative zero, and refuse a value the text form cannot hold rather than change it).
   - **Conformance:** `import(export(f)) == f` byte for byte for every loose file of every class the schema reads (rTbl2, XFS, rTexture at least), in both formats; each class's count. A texture's pixel data may go out as a sidecar file rather than inline text: say which you chose.
2. **E5's texture follow-ups** (from its handoff):
   - `texture --layout ps4` must not decode GRAYSCALE and NM2 as the PC's BC1/BC3 layouts: the PS4 maps them to Gnm BC4 and BC5 (`getGPUFormatType`). Map them to BC4 and BC5 if the PS4 files show it, otherwise refuse them with the reason.
   - Several inputs that share a file name into one `--out` folder: refuse or keep the input's relative path, never overwrite silently.
   - Uncompressed mips with rows padded to four bytes: unpad them if the row pitch is known from the header, otherwise keep the refusal.

## Done

- The two commands with their round-trip counts per class and format.
- The texture follow-ups, each done or refused with its reason.
- `cargo xtask check` passes, with signed commits.
- Your final message: the counts, the crates added (version and licence), and what is left.
