Slots: none.

# Brief: plan-UNPACK-PC23-0: an unpacked dump of the PC 2.3 client for analysis (037 B2190)

Role: researcher (IDA variant), plan-UNPACK-PC23-0. Backlog B2190. Time box: 90 minutes.

## Why

**The user (2026-12-04):**

> We can also try to unpack the PC 2.3 binary. We should have all necessary tools to perform the necessary analysis and work for it. Spawn a researcher. Have it look into things like: https://github.com/TopSoftdeveloper/UnpackThemida https://github.com/x86rc/unthemidator https://github.com/Hendi48/Magicmida As far as I know all you have to do is find the OEP and from the seek to end of the memory unpacked at runtime.

**The user, again (2026-12-04):**

> I think using x64dbg along with ScyllaHide should help achieve it as well: https://github.com/x64dbg/scyllahide Though permutations of the correct configuration might have to be found, I might have an old config lying around. C:\Users\morph\Downloads\ScyllaHide

They also named these guides and a tool: https://dplastico.github.io/sin%20categor%C3%ADa/2022/04/21/packed-binaries.html, https://medium.com/@0x8080/how-to-manually-unpack-a-binary-e56e18732b3b, https://www.reverseengineering.app/en/learn/manual-unpacking, https://dev.to/almahmudkhalif/from-packed-binary-to-readable-code-a-hands-on-walkthrough-of-unpacking-shellcode-analysis-and-27bd, and https://github.com/caprinux/uupx ("someone I know also used this before").

So the by-hand route is x64dbg with ScyllaHide.
- Read the user's ScyllaHide folder (read-only: copy what you need into `target/unpack-pc23/tools/`), and find its config (`scylla_hide.ini` or similar) and which profile it holds.
- Try the user's config first. Then permute its options one at a time, recording each run's result.
- Judge uupx beside the three projects.

**The context:**
- SHADER-SOURCE-0 found the PC 2.3 client's `DDO.exe` packed: two `.text` sections, only import names readable. Its sha256 prefix is `b36a542d314e`; `D:/research/DDON-binaries/PC/DDO_v2.3.0.exe` is the same file.
- The only unpacked PC binary at hand is the season 3 dump `D:/research/DDON-binaries/IDA9.5/PC_DDON_03040008/2022_01_29_DDO_DUMP_FIX.exe`. It is someone's earlier dump of build 03040008; compare against it.
- An unpacked 2.3 binary is the PC build the server work targets (season 2, PC 2.3). It may keep code the PS4 build stripped, such as the HLSL writer. It also lets the season 2 PC layouts be read from the PC's own code.
- This is interoperability and preservation research on the user's own copy of a client whose service has ended. The dump is for analysis only and is never published.

**The count:** moves none now. It decides whether a 2.3 dump exists, and how it is made.

## Do

1. **Identify the protector:** Themida or WinLicense, and its version (the section names, the overlay and the entry stub; tools such as Detect It Easy if one is on the machine). Say what each of the user's three projects supports and whether it fits:
   - TopSoftdeveloper/UnpackThemida
   - x86rc/unthemidator
   - Hendi48/Magicmida

   Read their sources on GitHub; give each one's licence, method, supported versions, and whether it runs the target.
2. **The plan:** the route that gives a dump IDA reads with its imports rebuilt.
   - Either a tool's route, or by hand: run under a debugger to the original entry point (OEP), dump the unpacked image, and fix the imports (Scylla or similar).
   - Name each tool, where it comes from, and whether it is built from source or a release binary.
   - Name the anti-debug checks the protector uses and how the route handles them.
3. **Try it, if the plan holds,** under these rules:
   - **The working copy:** work only on a copy of the exe under `C:/ddon-dwarf-reconstructor-rust/target/unpack-pc23/`, with the game folder's files it needs to start copied beside it, never in `D:/DDON_02030004`.
   - **Downloaded tools:** each goes in its own new folder under `target/unpack-pc23/tools/<name>/`. Prefer building from source; a release binary only from the project's own GitHub release page, with its sha256 recorded.
   - **Starting the client:** the client must not reach the network. Block the copy's outbound traffic with a Windows Firewall rule scoped to that copy's path, and remove the rule when you are done. If you cannot block it, stop and say so.
   - **No system changes:** no driver install, no kernel-mode tool, no change to system settings beyond that one firewall rule. If a route needs any of those, stop at the plan and say what it needs.
4. **Verify a dump:**
   - It opens in IDA as a PE with its imports named.
   - Its code at a few known functions matches the season 3 dump's shape: the strings, the RTTI and nDraw's tables.
   - Count the functions IDA finds.
   - Search for the HLSL writer's strings (`CB__packed`, `SS__t`, `convertToHLSL`), and say whether `sShader2`'s writer code is there.
   - Record the dump's sha256.

## Rules

- Write only under `C:/ddon-dwarf-reconstructor-rust/target/unpack-pc23/` (scratch, never committed) and `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/unpack-pc23-0/` (the report and scripts; no binary, no dump, no game data). Make no git change.
- Never write into `D:/DDON_02030004`, `D:/research` or `D:/ddon-data-s2`. Never delete files by hand. Never publish or upload the dump or any part of the client.
- IDA: headless on a private copy of each database, never saved.

## Done

- Your final message is the report, saved as `report.md` by the hook, at most 600 words. It holds:
  - the protector and its version;
  - the three projects judged;
  - the route, tried or planned, with each step;
  - the dump's path and sha256, its function count and the writer's presence, or the step that stopped it;
  - what only the user can do.
