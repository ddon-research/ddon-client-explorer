Slots: none.

# Brief: plan-EYELIDS-0: is the enemy's montage 70 (the eyelids) a run-time state or a look line? (037)

Role: researcher, plan-EYELIDS-0. Read-only. Time box: 30 minutes.

IDA: read-only, on a private copy under `C:/ddon-dwarf-reconstructor-rust/target/ida/`; never save a database.

## Why

The mod route counts 19 of 24 on explorer main a78819e (`research/mod-route-recount-1/report.md` and `ruling.md`). Enemy step 2 ("opens in Blender") waits on the colour set (DME-COLOR-1) and on montage 70, which `enemy export` prints as an `inferred` line.

ENEMY-EVIDENCE-1 (`research/enemy-evidence-1/report.md`, answer 2) found that `uEnemy::after` (0x8f59f7) applies montage 70 every frame when "the eyelids flag" is set.

## Do

1. **The flag:** find what sets the eyelids flag, and when: always, by a state such as blinking, sleep or death, or by the server.
2. **Montage 70:** what it shows or hides on the goblin (`em010100`'s `.dme`), from the explorer's montage reader on main.
3. **The ruling:**
   - if the flag is a run-time state the export cannot know, it is a permanent limit, and the line stays `inferred`;
   - if the eyes are drawn open at rest by default, `enemy export` should apply that default. Name the file and the size of the change.

## Rules

- Read-only: write only under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/eyelids-0/`, and make no git change.
- Never rename, retype, comment or save in IDA. Never write into `D:/DDON_02030004`, `D:/ddon-data-s2` or `D:/ddon-client-explorer`. Never delete files by hand.

## Done

Your final message is the report, which the hook saves as `report.md` in that folder, at most 300 words: the flag's setters with their addresses, montage 70's parts, and the ruling with its evidence.
