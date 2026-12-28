#!/usr/bin/env bash
# The licences of everything that ends up in smooth.exe, as they ask to come along with it. Prints one text.
set -euo pipefail
cd "$(dirname "$0")/.."
echo "Smooth contains the following software. Smooth itself is under the GNU GPL, version 3: see LICENSE."
line() { printf '\n%s\n%s\n%s\n\n' "$(printf '=%.0s' {1..80})" "$1" "$(printf '=%.0s' {1..80})"; }
list=$(cargo tree --locked -p smooth-shell -e normal --target x86_64-pc-windows-msvc --prefix none -f '{p}|{l}' | sed 's/ (\*)//; s/ (proc-macro)//' | grep -v '^smooth-' | sort -u)
home="${CARGO_HOME:-$HOME/.cargo}"
while IFS='|' read -r p l; do
  name="${p%% *}" version="${p##* v}"
  dir=$(ls -d "$home"/registry/src/*/"$name-$version" | head -1)
  line "$name $version ($l)"
  found=
  for f in "$dir"/*; do
    case "$(basename "$f" | tr A-Z a-z)" in licen[cs]e*|copying*|notice*|unlicense*) cat "$f"; echo; found=1 ;; esac
  done
  [ -n "$found" ] || { echo "no licence file in $name" >&2; exit 1; }
done <<< "$list"
line "The standard library of Rust (MIT OR Apache-2.0)"
echo "Copyright (c) The Rust Project Contributors. https://github.com/rust-lang/rust/blob/master/COPYRIGHT"
echo "Under the MIT licence or the Apache License 2.0, whose texts are above, for example under serde."
