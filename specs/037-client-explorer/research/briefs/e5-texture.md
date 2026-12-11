Slots: none.

# Brief: plan-E5-TEXTURE: rTexture byte for byte, and `texture` to DDS and PNG (037 B5)

Role: implementer, plan-E5-TEXTURE. Time box: 3 hours. At 2.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

## Where you work

- **Only** in the explorer worktree `D:/ddon-client-explorer-wt/e5-texture` (branch `e5-texture`, from `main` at fe6d8b4). Never modify `C:/ddon-dwarf-reconstructor-rust` or the explorer's main checkout. Never push: the coordinator merges.
- The repository's `AGENTS.md` is the rule set. Its gate is `cargo xtask check`; put `C:/ddon-dwarf-reconstructor-rust/target/tools/bin` first on PATH if a gate tool is missing.
- No receipts, trains or corpus (the user, 2026-11-30). Unit tests plus conformance tests on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`, where the `.tex` files are loose. The architecture and engineering practices are the reconstructor's.

## The work

Read the scope's texture notes first: `C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe section C:/ddon-dwarf-reconstructor-rust/specs/031-hybrid-reconstruction/research/scripts/explorer-scope-0/scope.md 'The CLI's modes and crates'`, and `'The prototype's results'`. The prototype (`…/explorer-scope-0/proto/`, our own code) round-tripped 2,000 of 2,000.

1. **rTexture in `ddon-schema`,** on E2's conventions:
   - `Layout`, serde, field table;
   - `TEX\0`, the three bit-field words, the SH factors for a cube, and the offsets at the PC or PS4 width;
   - the writer's layout pass for the PS4 width, which moves each offset by the table's growth, as the reconstructor's harness `pc32/texture.rs` does.

   Conformance: every `.tex` file round-trips (81,927 on disk), and PC → PS4 → PC round-trips.
2. **`texture <in…> --to dds|png [--mip 0]`** in its own CLI module:
   - DDS through `ddsfile` (MIT).
   - PNG through `image` with `png` only, and BCn decoding through `image_dds` with `default-features = false` (decode only; MIT).
   - The MT format codes map to DXGI. The BCX variants need their channel transforms: GRAYSCALE 25, NM2 31, NH 37, YCCA 43. Cite ddon-extractor's `Texture.java` (`D:/ddon-extractor`, MIT since E0) for each transform.
   - Rows: one synthetic texture per format class. Conformance: a sample of real files converts without error, with each format's count.

## Done

- The round-trip counts, and the formats with their conversion counts.
- `cargo xtask check` passes, with signed commits.
- Your final message: the crates added (version and licence), and what is left.
