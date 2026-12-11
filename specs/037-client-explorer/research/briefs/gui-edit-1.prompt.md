# GUI-EDIT-1: rGUI editable by field

Backlog B2698. LEAD-037-FINAL package P1. Read the plan first: `specs/037-client-explorer/research/lead-037-final/report.md` in ddon-dwarf-reconstructor-rust, develop (the rGUI row), and rulings R9 and R11 in `lead-037-plan/rulings.md`.

B2698 GUI-EDIT-1 (LEAD-037-FINAL P1, rulings R9 and R11): rGUI editable by field: values8/32/128 derived from the references (477 of 477 rebuilt), strings as a NUL-terminated text list with checked offsets (R11), font_filters typed from createFontFilter 0x12154c0 (GradationOverlay, Border, Shadow), extend_data per owner (TextureSet 0x1089e60, ChildAnimationRoot 0x1085340, Hermite curves), vertices as nGUI::VERTEX. Moves 037's lead +1. Done: 484 of 484 .gui round-trip; fields --edits counts rGUI.

In the explorer, from main 267c4cb or later. The public-API snapshot changes (Value no longer holds pool offsets). Gates: unit tests, the gui conformance family against the client, then cargo xtask check. Commit signed on branch gui-edit-1; push nothing; reply with the head.
