Slots: none.

# Brief: plan-FX-SOUND-1: the effect and sound classes still unread, read byte for byte (9 classes, 731 files), in two packages (037 B101, B21)

Role: implementer, plan-FX-SOUND-1 (section 1) or plan-FX-SOUND-2 (section 2). Time box: 3 hours each. At 2.75 hours, commit and end with a handoff (what is done, what is left).

IDA: none.

Usage: the user, 2026-12-02, wants every season 2 client file read (B21: 93 classes unread). Section 1 takes the classes stage 200 and the events hold: stage 200 has `stage/st0200/st0200/sound/set/rv/snd_reverb_list.revr` and `stage/st0200/st0200/effect/efs/st/r_st0100_01.efs`; the event archives hold 33 `.vib` and 1 `.e2d` entries (EVENT-RESEARCH-1's extension table, `research/event-research-1/report.md`). On explorer main 1b85930 none of the nine has a reader (measured: `research/reader-briefs-refresh/b/b_unread.out.txt`).

## Where you work

A new explorer worktree from main (1b85930 or later): `git -C D:/ddon-client-explorer worktree add D:/ddon-client-explorer-wt/fx-sound-1 -b fx-sound-1 main` (section 2: from the same worktree's root after section 1 merges, `git switch -c fx-sound-2 main`). `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/explorer/fx-sound-1` in every cargo and xtask call (never a target/ on D). Scratch only under `C:/ddon-dwarf-reconstructor-rust/target/scratch/fx-sound-1/`. Work only in your worktree, with absolute paths; never push; never write into `D:/DDON_02030004` or `D:/ddon-data-s2`.

The explorer's `AGENTS.md` is binding: the domain takes bytes and reads no file; a layout cites its source by header or function (`rSoundReverb::load`); comments state what the code is now; tests in `tests/`, rstest tables, through public entries; no Python; no `unwrap`; no `#[cfg(test)]` in `src/`; no committed game file. Gate: `cargo xtask check` (with `DDON_CLIENT_DIR` unset until CHECK-CLIENT-RELEASE-1, B119, lands), then conformance: `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom cargo test --release --locked -p ddon-cli --test conformance -- --nocapture 2>&1 | rg '^conformance:'`.

How a class is added (main 1b85930): a `#[resource(class = "...", ext = "...", magic = ..., ps4 = Ps4Route::..., season2 = V..)]` version enum over binrw records with `#[derive(FieldTable)]` (as `stage_adjoin.rs` writes it; the helpers in `ddon_client::core`: `Magic`, `Version16`, `Version32`, `Word`, `Zeros`, `Bits`, `bit_field`, `count`, `RelOffset`, `RelBounds`, `Rest`, `Align`), one line in `crates/ddon-client/src/catalog.rs`'s `resources!` table, a module line in `lib.rs`, its `Ps4Route` (`Same`, `Direct`, `ViaPc(&Crossing)`, `Refused { what, why }`), its lines in the `sound` or `effect` conformance family (`crates/ddon-cli/tests/conformance/{sound,effect}.rs`, both in `families!`). Shapes to copy: `sound_bank.rs`, `sound_request.rs`, `effect_anim.rs`, and `montage.rs` with `pc32/montage.rs` for a raw image crossed to the PS4.

Facts: the loads and saves in `D:/ddon-data-s2/recompilation/src/{XFramework,DD_ONLINE/prog}/` (read only), the class pages under `D:/ddon-data-s2/docs/reference/resource-classes/{sound,effect,archive-and-container}/`, and the DWARF layouts in `C:/ddon-dwarf-reconstructor-rust/output_2026-12-02_024_merge974/` (all nine are defined there: `shared/<class>.h`, or `rSoundEQ/rSoundEQ.h` and `rLanguageResIDConverter/rLanguageResIDConverter.h`). **Three classes have a load and no save** (rSoundReverb, rSoundEQ, rLanguageResIDConverter): the writer mirrors the load's reads, said in the handoff. Most loads read raw images and move offsets in place (`fixup`): offsets are `RelOffset`, never absolute values kept. A part with no source stays bytes and is named; a width is never guessed. A version is data, plus `Unknown`.

Registry lines are append-only one-liners other reader packages also add; the coordinator resolves them at merge. **The unread ratchet:** once VERIFY-UNREAD-1 (B93, running) has merged its constant in `crates/ddon-cli/tests/conformance/main.rs`, rebase and lower it by your class count; if not, give the count in the handoff.

## The classes (measured: `research/reader-briefs-refresh/b/b_headers.out.txt`; one magic and version per class)

| Class | Ext | Files | Bytes | Magic | Version word | load (save) |
|---|---|---:|---:|---|---|---|
| rSoundReverb | revr | 354 | 1,703,448 | `REVR` | u16 1 at +4 (the u32 there is 0x004b0001: the next u16 is 0x4b in every file, read it as the header says) | `XFramework/rSoundReverb.cpp:51` (no save) |
| rVibration | vib | 165 | 248,832 | `VIB\0` | u32 0x20110824 | `XFramework/rVibration.cpp:31` (96) |
| rEffect2D | e2d | 92 | 380,032 | `E2D\0` | u32 0x20120306 | `XFramework/rEffect2D.cpp:39` (102) |
| rEffectStrip | efs | 72 | 35,552 | `EFS\0` | u32 0x20080912 | `XFramework/rEffectStrip.cpp:32` (103) |
| rSoundSubMixer | smxr | 28 | 16,484 | `SMXR` | 1 | `DD_ONLINE/prog/rSoundSubMixer.cpp:161` (204) |
| rSoundHitInfo | shi | 17 | 32,028 | `SHI\0` | 5 | `DD_ONLINE/prog/rSoundHitInfo.cpp:35` (56) |
| rSoundEQ | equr | 1 | 624 | `EQUR` | 1 (byte +4; u32 0x00090001) | `XFramework/rSoundEQ.cpp:35` (no save) |
| rSoundBossBgm | sbb | 1 | 2,764 | `SBB\0` | 1 | `DD_ONLINE/prog/rSoundBossBgm.cpp:35` (56) |
| rLanguageResIDConverter | lrc | 1 | 405,636 | none: u32 1 at +0 | 1 | `DD_ONLINE/prog/rLanguageResIDConverter.cpp:30` (no save) |

# Section 1: plan-FX-SOUND-1: reverb, vibration and the two effects (4 classes, 683 files)

## Do

1. **Measure first** (a conformance print): revr 354, vib 165, e2d 92, efs 72, 0 read today; for each, that the header's sections tile the file (no byte unread, no overlap).
2. **The readers**, each from its load and save: rSoundReverb (`ddon_client::sound_reverb`), rVibration (`ddon_client::vibration`), rEffect2D (`ddon_client::effect_2d`), rEffectStrip (`ddon_client::effect_strip`); raw images as typed headers plus named blocks, offsets as `RelOffset`.
3. **PS4:** each record's widths in DWARF (`merge974`); a `pc32` crossing where a pointer member widens, `Refused` with its reason only where no rule is measured.
4. **Tests** (`crates/ddon-client/tests/{sound_reverb,vibration,effect_2d,effect_strip}.rs`): rstest tables per class: zero entries, one, many; an unknown version; an offset outside the image refused by name; a truncated file.

## Done

- `.revr` 354 of 354, `.vib` 165 of 165, `.e2d` 92 of 92, `.efs` 72 of 72 byte for byte, crossed where the route says so; stage 200's `snd_reverb_list.revr` and `r_st0100_01.efs` named in conformance.
- The ratchet lowered by 4; `cargo xtask check` green; conformance before and after (every earlier count identical or higher); the handoff with the tip.

# Section 2: plan-FX-SOUND-2: the mixer, hit, EQ, boss BGM and language classes (5 classes, 48 files)

## Do

1. **Measure first:** smxr 28, shi 17, equr 1, sbb 1, lrc 1.
2. **The readers:** rSoundSubMixer, rSoundHitInfo, rSoundEQ, rSoundBossBgm (`ddon_client::sound_mix`, `sound_hit`, `sound_eq`, `sound_boss_bgm`), rLanguageResIDConverter (`ddon_client::language_res`: no magic, its leading u32 is the version the load tests; the resource's identity is its extension).
3. PS4 and tests as section 1.

## Done

- Each of the 5 classes N of N byte for byte (48 files), crossed where its route says so; the ratchet lowered by 5; `cargo xtask check` green; conformance before and after; the handoff.

## Files (both sections)

New modules under `crates/ddon-client/src/` (named above), their `pc32/` crossings if any (`pc32.rs` module lines), new tests under `crates/ddon-client/tests/`, registry lines in `lib.rs` and `catalog.rs`, family lines in `crates/ddon-cli/tests/conformance/{sound,effect}.rs`, the ratchet constant in `conformance/main.rs`.

## Never

- No change outside your worktree; no push; no write into `D:/DDON_02030004` or `D:/ddon-data-s2`.
- No edit to the existing sound and effect modules beyond a shared helper moved down (none copied).
- No guessed width, no name heuristic, no Python.
- No claim that every client file round-trips: say how many classes with files are still unread beside the count.

Hand back the tip; the coordinator reviews and merges.
