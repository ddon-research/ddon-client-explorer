#!/usr/bin/env bash
# The documentation site's check: `cargo xtask site` (the draw.io diagrams, no project-internal
# mention, the hover abbreviations against the glossary, and each link into the client data
# site), then Zensical's strict, clean build, which refuses a broken link or anchor.
#
# Zensical is a Python program: it runs here through uv from tools/docs's locked environment, a
# documentation tool outside every crate. No Python of this repository's own runs.
#
#   bash tools/docs/check.sh            the checks and the build
#   bash tools/docs/check.sh --quick    the checks alone (seconds once xtask is built)
#   bash tools/docs/check.sh --export   each stale diagram exported by draw.io Desktop and
#                                       stamped first, then the checks and the build
#
# DDON_DATA_DOCS names the client data site's docs folder (ddon-data-s2's `docs`); without it,
# and without that repository beside this one, the links into it are `unavailable`.
# DDON_DRAWIO names draw.io Desktop for --export (default: its Windows install).
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"

mode=all
case "${1:-}" in
  "") ;;
  --quick) mode=quick ;;
  --export) mode=export ;;
  *) echo "usage: bash tools/docs/check.sh [--quick | --export]" >&2; exit 2 ;;
esac
for tool in cargo uv; do
  command -v "$tool" >/dev/null || { echo "check.sh: $tool not found on PATH" >&2; exit 1; }
done

# step NAME COMMAND...: run COMMAND, print its wall time, name the step when it fails.
step() {
  local name=$1 start=$SECONDS rc=0
  shift
  "$@" || rc=$?
  if [ "$rc" -ne 0 ]; then
    echo "check.sh: $name: failed (exit $rc) after $((SECONDS - start)) s" >&2
    exit "$rc"
  fi
  echo "check.sh: $name: ok in $((SECONDS - start)) s"
}

site_args=()
data_docs="${DDON_DATA_DOCS:-$root/../../ddon-data-s2/docs}"
[ -d "$data_docs" ] || data_docs="${DDON_DATA_DOCS:-D:/ddon-data-s2/docs}"
[ -d "$data_docs" ] && site_args+=(--data-docs "$data_docs")
if [ "$mode" = export ]; then
  site_args+=(--export "${DDON_DRAWIO:-C:/Program Files/draw.io/draw.io.exe}")
fi

cd "$root"
step "site sources" cargo xtask site "${site_args[@]}"
[ "$mode" = quick ] && exit 0
step "zensical build" uv run --project "$here" --locked --quiet zensical build --strict --clean -f zensical.toml
# The theme's features must reach the built page: a TOML table in their place is silently
# reduced to its keys, which drops every feature without an error.
grep -q '"features":\["navigation.sections"' "$here/site/index.html" || {
  echo "check.sh: the built site lost zensical.toml's theme features (keep them a list)" >&2
  exit 1
}
