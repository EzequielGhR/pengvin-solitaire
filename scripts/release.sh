#!/usr/bin/env bash
# 
# Usage: scripts/release.sh
#
# Reads the version from mod.toml (and cross-checks Cargo.toml), runs the test
# gate, builds the release .so, and writes dist/pengvin-solitaire-v<version>.tar.gz
# containing the mod plus its licence/attribution docs.

set -euo pipefail
cd "$(dirname "$0")/.."

version="$(sed -n 's/^version = "\(.*\)"$/\1/p' mod.toml)"
cargo_version="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)"
if [ -z "$version" ] || [ "$version" != "$cargo_version" ]; then
    echo "version mismatch or unreadable: mod.toml='$version' Cargo.toml='$cargo_version'" >&2
    exit 1
fi

cargo test --release
cargo build --release

stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
cp -t "$stage"/ -R target/release/libpengvin_solitaire.so mod.toml README.md NOTICE.txt LICENSE images/

mkdir -p dist
out="dist/pengvin-solitaire-v${version}.tar.gz"
tar czf "$out" -C "$stage" \
    libpengvin_solitaire.so mod.toml README.md NOTICE.txt LICENSE images/
echo "wrote $out"
