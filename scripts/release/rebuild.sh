#!/usr/bin/env bash
# Run at the root of a clean checkout, using the pinned Windows cross tools.
set -euo pipefail
export LC_ALL=C.UTF-8 TZ=UTC SOURCE_DATE_EPOCH=1704067200
export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_OPT_LEVEL=2 CARGO_INCREMENTAL=0
test "$(rustc -Vv | awk '/^commit-hash:/{print $2}')" = 20ddd01716a87c0fcf06ae4752d85a4abc15bcdf
test "$(makensis -VERSION)" = v3.11-1
dest="$PWD/dist/reproducible"
test ! -e "$dest" || { echo "Move previous dist/reproducible to a separate directory first"; exit 1; }
mkdir -p "$dest"
scratch=$(mktemp -d "$PWD/../ra-build.XXXXXXXX")
trap 'rm -rf -- "$scratch"' EXIT
unset CARGO_TARGET_DIR RUSTFLAGS CARGO_ENCODED_RUSTFLAGS
cargo fetch --locked
python3 scripts/release/audit.py > "$dest/dependencies.json"
for round in first second; do
  work="$scratch/source"
  mkdir "$work"
  tar --exclude='./target' --exclude='./dist' --exclude='./release' --exclude='./.git' -cf - . | tar -xf - -C "$work"
  (
    cd "$work"
    export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="--remap-path-prefix=$PWD=/src --remap-path-prefix=$HOME/.cargo=/cargo --remap-path-prefix=$HOME/.rustup=/rustup -C link-arg=-Wl,--no-insert-timestamp"
    cargo build --release --frozen --target x86_64-pc-windows-gnu
    python3 scripts/release/pack.py target/x86_64-pc-windows-gnu/release/runnerauto.exe "$scratch/$round"
    python3 scripts/release/audit.py "$scratch/$round" > "$scratch/$round/audit.json"
  )
  rm -rf -- "$work"
done
for f in RunnerAuto-setup-x64.exe RunnerAuto-portable.exe audit.json; do
  cmp "$scratch/first/$f" "$scratch/second/$f"
  cp "$scratch/first/$f" "$dest/"
done
{
  echo "commit=$(git rev-parse HEAD || echo local)"
  echo "run=$(printenv GITHUB_RUN_ID || echo local)"
  echo "source_date_epoch=$SOURCE_DATE_EPOCH"
  echo "two_clean_builds=identical"
  rustc -Vv
  cargo -V
  x86_64-w64-mingw32-gcc --version
  makensis -VERSION
  echo
  sha256sum Cargo.lock scripts/release/toolchain.sha256
} > "$dest/build.txt"
(cd "$dest" && sha256sum *.exe *.json build.txt > SHA256SUMS.txt && sha256sum -c SHA256SUMS.txt)
