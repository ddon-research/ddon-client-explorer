# GUI-DROPDOWN-SEARCH-1: drop-downs with quick search and virtualized rows

Sent to the MorphoServer session by message on 2026-12-07 (the user's GUI requests). Backlog B2670.

B2670 GUI-DROPDOWN-SEARCH-1 (the user, 2026-12-07: drop-downs need quick search once open; the archive drop-down is very laggy): one shared drop-down widget, search field focused on open, case-insensitive substring filter over a precomputed index with per-query cache, arrows/Enter/Escape, and virtualized rows (ScrollArea::show_rows), used by every picker. Moves no count. Done: smooth on the full 2.3 client's archive list, frame time in the receipt; filter test over a large synthetic list.

