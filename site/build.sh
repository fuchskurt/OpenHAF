#!/bin/sh
# Puts the pages of the site and the simulations of the devices together: sh site/build.sh [folder], by default target/site.
set -eu
[ "$#" -le 1 ] || { echo "error: sh site/build.sh [folder]" >&2; exit 1; }
root="$(cd "$(dirname "$0")/.." && pwd)"
mkdir -p "${1:-$root/target/site}"
out="$(cd "${1:-$root/target/site}" && pwd)"

cp -R "$root/site/index.html" "$root/site/style.css" "$root/site/de" "$root/site/pictures" "$out/"

# coffee/ecam452: the display with a simulated machine, one file.
cd "$root/devices/coffee/ecam452"
version="$(sed -n 's/^version = "\([0-9.]*\)"$/\1/p' Cargo.toml | head -n 1)"
mkdir -p target/browser "$out/coffee/ecam452"
cargo run --quiet --locked --release --manifest-path tools/pictures/Cargo.toml -- target/browser/pictures.update "$version"
cargo display-page "$out/coffee/ecam452/index.html" target/browser/pictures.update

echo "$out"
