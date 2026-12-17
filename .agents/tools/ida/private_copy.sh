#!/usr/bin/env bash
# Makes an agent's private copy of the user's IDA database for IDA's MCP
# server (026 P30b): runs tools/ida/private_copy.py with the
# ida-domain-scripting skill's venv Python (venv.sh), which checks the
# copy's input SHA-256 through idalib.
#   bash D:/ddon-client-explorer/.agents/tools/ida/private_copy.sh <name> [database|--database <path>]
# prints the copy's path, e.g. D:/ddon-client-explorer/target/ida/<name>/DDOORBIS.elf.i64.
set -euo pipefail
here=$(dirname "$0")
. "$here/venv.sh"
exec "$python" -X utf8 -I -W ignore "$here/private_copy.py" "$@"
