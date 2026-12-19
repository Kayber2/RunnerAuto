#!/usr/bin/env bash
set -euo pipefail
# Run in a temporary directory. No system installation or sudo.
tools=$(mktemp -d)
while read -r hash rel; do
  [[ "$rel" == pool/main/* && "$rel" != *..* ]]
  pkg="$tools/$(basename "$rel")"
  curl --retry 3 --proto '=https' --proto-redir '=https' -fsSL "https://deb.debian.org/debian/$rel" -o "$pkg"
  echo "$hash  $pkg" | sha256sum -c -
  dpkg-deb -x "$pkg" "$tools"
done < scripts/release/toolchain.sha256
ln -s x86_64-w64-mingw32-gcc-posix "$tools/usr/bin/x86_64-w64-mingw32-gcc"
export NSISDIR="$tools/usr/share/nsis" PATH="$tools/usr/bin:$PATH"
bash scripts/release/rebuild.sh
