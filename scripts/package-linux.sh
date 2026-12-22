#!/usr/bin/env bash
set -euo pipefail

root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)"
cd "$root"

binary="${1:-dist/linux/RunnerAuto-linux-x86_64-Experimental}"
[[ -f "$binary" && ! -L "$binary" ]] || { echo "Linux binary not found or is a symbolic link: $binary" >&2; exit 1; }

version="$(awk '
    /^\[package\]$/ { in_package=1; next }
    /^\[/ { in_package=0 }
    in_package && /^version[[:space:]]*=/ { gsub(/"/, "", $3); print $3; exit }
' Cargo.toml)"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo 'Cannot read a valid package version from Cargo.toml.' >&2; exit 1; }
revision="${RUNNERAUTO_LINUX_REVISION:-25}"
[[ "$revision" =~ ^[0-9]+$ ]] || { echo 'RUNNERAUTO_LINUX_REVISION must contain digits only.' >&2; exit 1; }

out="dist/linux/RunnerAuto-${version}-Linux-r${revision}-x86_64.run"
mkdir -p dist/linux
tmp="$(mktemp -d)"
trap 'rm -rf -- "$tmp"' EXIT

install -m 755 -- "$binary" "$tmp/runnerauto"
install -m 644 -- assets/icons/runnerauto-dark-512.png "$tmp/RunnerAuto.png"
install -m 644 -- LICENSE "$tmp/LICENSE"
tar -C "$tmp" --mtime='@0' --owner=0 --group=0 --numeric-owner -czf "$tmp/payload.tar.gz" runnerauto RunnerAuto.png LICENSE

digest="$(sha256sum "$tmp/payload.tar.gz" | awk '{print $1}')"
sed "s/@HASH@/$digest/g" scripts/installer-linux.sh > "$tmp/installer"
cat "$tmp/payload.tar.gz" >> "$tmp/installer"
chmod 755 "$tmp/installer"

# Verify the exact self-extracting artifact before replacing the previous build.
bash "$tmp/installer" --verify
mv -f -- "$tmp/installer" "$out"
name="${out##*/}"
(
    cd dist/linux
    sha256sum "$name" > "$name.sha256.tmp"
    mv -f -- "$name.sha256.tmp" "$name.sha256"
)
printf 'Linux installer created: %s\n' "$out"
