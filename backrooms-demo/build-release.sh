#!/usr/bin/env bash
# The release build of Backrooms Demo: a wasm32-wasip2 component in which every local path is
# replaced by a fixed name, so the file says nothing about the machine that built it.
#
#   bash build-release.sh [more cargo arguments]
#
# Paths end up in a component through panic messages (`file:line`): the Rust standard library's
# sources, the plugin SDK's, those of the crates in the cargo home, and generated files in the
# target folder. Each of those folders is remapped:
#   the source tree (the workspace, one up)   -> /strawberry
#   this crate                                -> /backrooms-demo
#   Rust toolchain (`rustc --print sysroot`)  -> /rust
#   CARGO_HOME (default ~/.cargo)             -> /cargo
#   CARGO_TARGET_DIR (default ./target)       -> /target
#   the script SDK (its folder in CARGO_HOME) -> /strawberry-plugin-api
# Uses CARGO_HOME, CARGO_TARGET_DIR and RUSTUP_TOOLCHAIN as cargo does. `CARGO` runs another
# command instead of `cargo` (it gets the same arguments).
set -euo pipefail
crate="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$crate/.." && pwd)"
# The script SDK comes from the Play Strawberry registry: cargo unpacks it under CARGO_HOME. Its folder gets a name of
# its own (after CARGO_HOME, so that it wins).
sdk="$(${CARGO:-cargo} metadata --format-version 1 --locked --manifest-path "$root/Cargo.toml" \
  | ${PYTHON:-python3} -c 'import json,sys,os; print(next(os.path.dirname(p["manifest_path"]) for p in json.load(sys.stdin)["packages"] if p["name"]=="strawberry-plugin-api"))')"

# The form rustc sees: a Windows path under Git Bash or MSYS, the path itself elsewhere.
native() {
  if command -v cygpath > /dev/null 2>&1; then cygpath -w "$1"; else printf '%s' "$1"; fi
}

sysroot="$(rustc --print sysroot)"
cargo_home="${CARGO_HOME:-$HOME/.cargo}"
target="${CARGO_TARGET_DIR:-$crate/target}"

sep=$'\x1f'
flags=""
add() { flags="${flags:+$flags$sep}--remap-path-prefix=$1=$2"; }
# rustc applies the last matching prefix, so the source tree comes first and the folders inside
# it after it. Two spellings of each folder (as given and in the native form): cargo passes
# registry paths under CARGO_HOME exactly as CARGO_HOME is written.
for pair in "$root|/strawberry" "$crate|/backrooms-demo" \
  "$sysroot|/rust" "$cargo_home|/cargo" "$target|/target" "$sdk|/strawberry-plugin-api"; do
  from="${pair%%|*}"
  to="${pair##*|}"
  add "$from" "$to"
  [ "$(native "$from")" = "$from" ] || add "$(native "$from")" "$to"
done
export CARGO_ENCODED_RUSTFLAGS="$flags"
unset RUSTFLAGS

${CARGO:-cargo} build -p backrooms-demo --manifest-path "$crate/Cargo.toml" \
  --release --target wasm32-wasip2 --locked "$@"
