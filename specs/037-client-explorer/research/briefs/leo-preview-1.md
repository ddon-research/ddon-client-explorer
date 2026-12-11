Slots: none.

# Brief: plan-LEO-PREVIEW-1: Leo's armour from the Rust `model export`, previewed in Blender beside the hand-made sample (037 B63's leftover)

Role: researcher, plan-LEO-PREVIEW-1, read-only on both repositories. Time box: 45 minutes. At 40 minutes, write what you have and end.

IDA: none.

## Why

The user, 2026-12-02, on the hand-made NPC n0005 (Leo) sample: "if you look closely there are still some alpha/transparency issues with Leo. The chains across his armor have black rectangular backgrounds. Same for his belt." MODEL-IBM-1 (explorer main 79c2df6, pushed) now writes alpha MASK at `alphatest_ref/255` where `alphatest` is set, biased S8N normals, metallic 0, the emissive texture, and hides shadow and lower-LOD primitives (no node), with a Rust conformance check over all 14,048 models. Every sample is checked in Blender before the user sees it; Blender is a preview, never a gate.

## Do

1. Build the explorer's release CLI at main 79c2df6 (`cargo build --release --locked -p ddon-cli` in `D:/ddon-client-explorer`, `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/main-release`) and export Leo's armour piece `ab210000` (the body armour with the chains and belt; the sample's README in `C:/ddon-dwarf-reconstructor-rust/target/explorer-samples/npc-n0005/` names its files) and his body with `model export`, textures included as the CLI writes them.
2. Import each into Blender 5.3 headless (`C:/Tools/blender-5.3`, `-b`, a Python driver under `research/scripts/leo-preview-1/`), and render front, back and a close-up of the chest at the same camera as the sample's renders (`target/explorer-samples/npc-n0005/game-parts/render/`), EEVEE with a world light.
3. Compare: the chains and belt cut out (no black rectangles), no orphan nodes, no shadow meshes drawn, the normals shading smoothly. Note what still differs from the sample (the armour colour is B70/B71's, not this export's: expected colourless).
4. Write the renders beside the sample as `target/explorer-samples/npc-n0005/rust-export/` (new folder; never overwrite the sample's files: they are the baseline, `target/explorer-samples/KEEP.md`).

## Never

- Never change git state or code in either repository. No model call.
- Write only under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/leo-preview-1/`, `research/scripts/leo-preview-1/` and `target/explorer-samples/npc-n0005/rust-export/`.

## Done

Your handback's first line is `Report: specs/037-client-explorer/research/leo-preview-1/report.md`. The report holds the commands, the renders' paths, each check's verdict, and what still differs, with the render a user should look at first.
