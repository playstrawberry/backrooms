#!/usr/bin/env bash
# Builds the pack's zips from its one source with the published pack tool, `pack-convert` (README.md, "Build"):
#   bash build.sh one <out folder>       the whole pack: 2 zips
#   bash build.sh split <out folder>     its two halves: 4 zips
# The records beside this script say what the last build held. The same input gives the same bytes;
# changed content needs the next generation, and the tool refuses it without.
# PACK_CONVERT names the tool when it is not on PATH.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
what="${1:?one or split}"
out="${2:?an out folder}"
tool="${PACK_CONVERT:-pack-convert}"

native() {
  if command -v cygpath > /dev/null 2>&1; then cygpath -w "$1"; else printf '%s' "$1"; fi
}

if ! command -v "$tool" > /dev/null 2>&1; then
  echo "build.sh: $tool not found. Install it once:" >&2
  echo "  cargo install pack-convert --version 0.1.2 --features cli --registry strawberry --config \"registries.strawberry.index='sparse+https://sdk.playstrawberry.net/index/'\"" >&2
  exit 1
fi

mkdir -p "$out"
out="$(cd "$out" && pwd)"
pack="$(native "$here")"
sep="/"
case "$pack" in *\\*) sep="\\" ;; esac
build() {
  "$tool" build "$1" --root "$pack" --out "$(native "$out")" --record "$pack${sep}$2"
}
case "$what" in
  one) build "$pack${sep}backrooms-demo-pack.json" backrooms-demo-record.json ;;
  split)
    descriptions="$(mktemp -d)"
    trap 'rm -rf "$descriptions"' EXIT
    node "$(native "$here/split.cjs")" "$(native "$descriptions")"
    for half in lobby game; do
      build "$(native "$descriptions/backrooms-demo-$half-pack.json")" "backrooms-demo-$half-record.json"
    done
    ;;
  *) echo "one or split" >&2; exit 2 ;;
esac
