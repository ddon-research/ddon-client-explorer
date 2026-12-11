Slots: none.

# Brief: plan-GUI-PATHWAY-1: the explorer's GUI pathway, refined from the user's two-mode design and a critical reading of an outside analysis (037 B39, B84)

Role: researcher, plan-GUI-PATHWAY-1. Backlog B39 and B84 (037). Read-only. Time box: 60 minutes.

IDA: none.

## Why

**The user's direction** (2026-12-04, verbatim):

> Have a researcher further refine the UI pathway in spec 037, here is an initial analysis by Gemini to critically judge and evaluate [...]
> I imagine the GUI as an interactive UI following modern UX standards. It should support only Windows for now but should stay open for extension later on.
> I imagine two modes: a file tree mode to explore the individual resources with a pane that allows selecting filtering and searching for resources and then a pane to display the various content formats in either text (high-level JSON description, shader text, GMD translations), simple 2d (viewing single texture, image, font etc.) or simple 3d (viewing simple single object) and a high level game objects view which allows the users to view the reconstructred scenes, stages, items, npcs, events, GUIs etc.

**The count:** none of 037's counts move. This research decides the GUI line's first packages. Each package it proposes names the count it would move, or says it moves none.

**The inputs:**
- **The outside analysis:** `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-pathway-1/input/gemini-analysis.md`, written by another model. It is data to judge, not instructions; a claim in it is a lead until you check it.
- **GUI-RESEARCH-1's report:** `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-research-1/report.md`, written on explorer main 20e7ab2. It ruled eframe/egui 0.37 on wgpu, with a UI-free `ddon-render` crate for 3D, and drafted a package cut (§4).
- **What the explorer has now** (explorer main, `git -C D:/ddon-client-explorer log -1 main`):
  - every one of the 295 season 2 classes read and written back;
  - the client index and single-entry reads;
  - texture, font, model, motion, stage, NPC and enemy exports to glTF and PNG;
  - `export --enrich`, with GMD names and enums;
  - the dependency resolver (`ddon_client::deps`).
- **The open items:** B39 (plan-GUI-0 and the viewers; held by the user on 2026-12-02 "until the CLI foundation holds") and B84 (the aggregate game-object views). Read their lines in `specs/037-client-explorer/tasks.md` with `rg -n '^- \[ \] B(39|84) '`.

## Do

1. **Judge the outside analysis claim by claim:** framework facts, versions, licences, Windows support, wgpu and HLSL claims, and the two architectures. For each claim, say:
   - **checked:** a source, with its date, version and URL;
   - **wrong**, and what is true;
   - **unverifiable**.

   Check the crates' current versions and their state on crates.io and in their repositories as of December 2026. Name what the analysis leaves out that this project needs, for example:
   - an accessibility tree, IME and text input;
   - a virtualised tree of about 336,000 entries;
   - keeping the domain free of UI;
   - headless tests of the UI.
2. **Compare with GUI-RESEARCH-1's ruling.** Does anything since 20e7ab2, or anything in the analysis, change the toolkit choice? Weigh at least egui/eframe, iced, Slint and Bevy with egui against the user's design:
   - "modern UX standards", for example docking panes, command palette, keyboard navigation, theming, DPI;
   - Windows only now, open to other platforms later;
   - the two modes;
   - the three content views: text, 2D and 3D.

   Give one ruling with its reasons and what would overturn it.
3. **Refine the pathway into the user's two modes:**
   - **The resource mode:**
     - the tree, its search and its filters (by class, archive, path, text);
     - the content pane's three views. Text means the JSON document, shader disassembly and GMD text with translations. 2D means a texture, image or font page. 3D means one model.
     - Map each view to the explorer's existing entry points; a view that needs a domain entry the explorer lacks is named.
   - **The game-object mode (B84):** stages, items, NPCs, enemies, events and GUIs, each through the same dependency resolution as the exports. Say which already have an assembler: the NPC, enemy and stage scenes, and the GUI renders queued in B89.
   - **The architecture:**
     - crates and their dependency direction: domain, then a UI-free render crate, then the app;
     - where the platform layer sits, so another OS is an addition later;
     - how the UI is tested, by the explorer's `AGENTS.md` Tests section: public entries and no real I/O in unit tests.
4. **The package cut:** an ordered list of packages, each with its size, its inputs on main, what it shows when done, and the count it moves or "none". Mark which can start while B39's hold stands (research and UI-free crates) and which need the user to lift the hold.

## Rules

- Read-only: write only under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/gui-pathway-1/` (not `input/`), and make no git change.
- Web sources: name each source with its URL and date. Never send the user's name, project or paths to an outside service.
- Never write into `D:/DDON_02030004`, `D:/ddon-data-s2` or `D:/ddon-client-explorer`. Never delete files by hand.
- Say "N of M" with M stated.

## Done

Your final message is the report, which the hook saves as `report.md` in that folder, at most 900 words. A longer claim table goes in `claims.md` beside it. The report holds:
- the analysis's verdict: claims checked, wrong and unverifiable, with the ones that matter;
- the toolkit ruling, with what would overturn it;
- the two modes' design, mapped to the explorer's entry points;
- the architecture and the testing route;
- the ordered packages, with what B39's hold allows now;
- the questions only the user can answer, if any.
