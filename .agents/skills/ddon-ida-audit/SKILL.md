---
name: ddon-ida-audit
description: Safe read-only IDA Pro audit procedure for PC (02030004.expanded.pe.i64) and PS4 (DDOORBIS.elf.i64) databases in ddon-client-explorer using private copies.
---

# Read-Only IDA Audits in `ddon-client-explorer`

Use `ddon-researcher-ida` for any IDA MCP lookup. Never open the user's GUI `.i64` directly — the MCP server saves buffers on close/shutdown.

## Procedure
1. **Create a fresh private copy:**
   - PS4 Season 2 (`DDOORBIS.elf.i64`, default):
     ```bash
     bash D:/ddon-client-explorer/.agents/tools/ida/private_copy.sh <name>
     ```
   - PC Season 2 (`02030004.expanded.pe.i64`):
     ```bash
     bash D:/ddon-client-explorer/.agents/tools/ida/private_copy.sh <name> --database "D:/research/DDON-binaries/.../02030004.expanded.pe.i64"
     ```
2. **Open only the copy:** call `list_databases`, then `open_database(path="D:/ddon-client-explorer/target/ida/<name>/<db>")`. Pass its `instance_id` on every `execute_python` call. Verify `idc.get_idb_path()`, architecture, and image base before reading layouts.
3. **Stay read-only:** never rename, retype, comment, or patch. Call `reference(query)` before using `ida-domain` APIs.
4. **Document cleanly:** write findings to `specs/<spec>/research/<topic>.md` with exact addresses, struct offsets, constants, and defining function/header names (`rShader2::load`, `sShader2::request`). When transferring facts to Rust code or `docs/`, cite only the header/function name — zero provenance wording.
5. **Clean up:** delete the private copy after writing the report:
   ```powershell
   Remove-Item -Recurse -Force -ErrorAction SilentlyContinue target/ida/<name>
   ```
