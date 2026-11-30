#!/usr/bin/env bash
# One command that builds the release scripts of this checkout with no network and proves that two
# builds give the same bytes: the game, and the lobby where its folder is here.
#
#   bash tools/repro-build.sh [out-dir]          (default: ./repro-out)
#
# 1. `cargo fetch --locked` from the repository root: the only step that uses the network.
#    REPRO_NO_FETCH=1 skips it, for a builder that fetched already.
# 2. Twice, each time with CARGO_NET_OFFLINE=true and a fresh CARGO_TARGET_DIR in a temporary
#    folder: backrooms-demo/build-release.sh, and backrooms-lobby/build-release.sh where it is
#    here (they remap every local path).
# 3. The two builds are compared byte for byte (`cmp`). A difference prints the file and both
#    sha256 sums and exits 1.
# 4. On success the .wasm files and their SHA256SUMS are written to out-dir, and SHA256SUMS is
#    printed.
#
# CARGO, PYTHON, CARGO_HOME and RUSTUP_TOOLCHAIN reach the build scripts unchanged.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out_arg="${1:-$root/repro-out}"
mkdir -p "$out_arg"
out="$(cd "$out_arg" && pwd)"

files=(backrooms_demo.wasm)
scripts=(backrooms-demo/build-release.sh)
if [ -f "$root/backrooms-lobby/build-release.sh" ]; then
  files+=(backrooms_lobby.wasm)
  scripts+=(backrooms-lobby/build-release.sh)
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

cd "$root"

if [ "${REPRO_NO_FETCH:-0}" != "1" ]; then
  echo "repro-build: cargo fetch --locked (the only step with network)"
  ${CARGO:-cargo} fetch --locked
fi

for run in 1 2; do
  target="$work/target-$run"
  mkdir -p "$target"
  for script in "${scripts[@]}"; do
    echo "repro-build: build $run of 2: $script (offline)"
    CARGO_NET_OFFLINE=true CARGO_TARGET_DIR="$target" bash "$root/$script"
  done
done

failed=0
for file in "${files[@]}"; do
  a="$work/target-1/wasm32-wasip2/release/$file"
  b="$work/target-2/wasm32-wasip2/release/$file"
  if ! cmp -s "$a" "$b"; then
    echo "repro-build: DIFFERENT: $file" >&2
    sha256sum "$a" "$b" >&2 || true
    failed=1
  fi
done
if [ "$failed" -ne 0 ]; then
  echo "repro-build: the two builds are not equal; nothing was written to $out" >&2
  exit 1
fi

for file in "${files[@]}"; do
  cp "$work/target-1/wasm32-wasip2/release/$file" "$out/$file"
done
(cd "$out" && sha256sum "${files[@]}" | LC_ALL=C sort -k2 > SHA256SUMS)
echo "repro-build: the two builds are equal; written to $out"
cat "$out/SHA256SUMS"
