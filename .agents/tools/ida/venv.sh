#!/usr/bin/env bash
# Sourced by export.sh and private_copy.sh: sets `python` to the
# ida-domain-scripting skill's venv Python, the newest plugin version's, which
# has idalib's `idapro`. IDADIR must name the IDA 9.5 installation (the user's
# environment sets it).
for command in dirname ls sort tail; do
    command -v "$command" >/dev/null || { echo "${0##*/}: $command not found" >&2; exit 1; }
done
[ -n "${IDADIR:-}" ] || { echo "${0##*/}: IDADIR is not set (the IDA 9.5 installation)" >&2; exit 1; }
cache="$HOME/.claude/plugins/cache/HexRaysSA/reverse-engineering-with-code-eval-and-ida-domain"
python=$(ls -d "$cache"/*/skills/ida-domain-scripting/.venv/Scripts/python.exe 2>/dev/null | sort -V | tail -n 1)
[ -n "$python" ] || { echo "${0##*/}: no ida-domain-scripting venv under $cache (run its setup.py)" >&2; exit 1; }
unset VIRTUAL_ENV
