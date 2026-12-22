#!/usr/bin/env bash
# Native Linux x86_64 build (also usable through WSL2).
set -euo pipefail
root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
cd "$root"

usage() {
    printf '%s\n' 'RunnerAuto - Linux x86_64' \
        '  bash build_linux.sh                Build release' \
        '  bash build_linux.sh --install-deps Install Ubuntu/Debian development packages only' \
        '  bash build_linux.sh --check        Cargo check' \
        '  bash build_linux.sh --test         Cargo test' \
        '  bash build_linux.sh --publish      Public release build (Ubuntu 24.04, path remapping and ELF checks)' \
        'See docs/BUILD-LINUX.md for requirements and WSL instructions.'
}
fail() { printf 'ERROR: %s\n' "$*" >&2; exit 1; }
mode="${1:-build}"
[[ $# -le 1 ]] || { usage; exit 2; }
case "$mode" in
    --help|-h) usage; exit 0 ;;
    build|--install-deps|--check|--test|--publish) ;;
    *) usage; exit 2 ;;
esac
[[ "$(uname -s)" == Linux && "$(uname -m)" == x86_64 ]] || fail 'Use a Linux x86_64 environment (native or WSL2). This is not a Windows cross-compiler.'

if [[ "$mode" == --install-deps ]]; then
    [[ -r /etc/os-release ]] || fail 'Cannot identify distribution.'
    # shellcheck disable=SC1091
    . /etc/os-release
    case "${ID:-} ${ID_LIKE:-}" in
        *debian*|*ubuntu*) ;;
        *) fail 'Automatic dependency setup is limited to Debian/Ubuntu-based distributions. See docs/BUILD-LINUX.md.' ;;
    esac
    admin=()
    if [[ $EUID -ne 0 ]]; then
        command -v sudo >/dev/null || fail 'sudo is required for installing system packages.'
        admin=(sudo)
    fi
    "${admin[@]}" apt-get update
    "${admin[@]}" apt-get install -y build-essential pkg-config ca-certificates curl \
        libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev \
        libxkbcommon-x11-dev libssl-dev libgtk-3-dev libfontconfig1-dev \
        libgl-dev libegl-dev libwayland-dev
    printf '\nSystem dependencies installed. Install/update stable Rust inside Linux if needed: https://rustup.rs/\n'
    exit 0
fi

# WSL non-interactive Bash may not have sourced the Rustup environment.
if [[ -r "${CARGO_HOME:-$HOME/.cargo}/env" ]]; then
    # shellcheck disable=SC1090
    . "${CARGO_HOME:-$HOME/.cargo}/env"
fi
command -v cargo >/dev/null && command -v rustc >/dev/null || fail 'Install stable Rust inside Linux (https://rustup.rs/), then rerun this script. Windows Rust is not sufficient.'
target=x86_64-unknown-linux-gnu
host="$(rustc -vV | sed -n 's/^host: //p')"
[[ "$host" == "$target" ]] || fail "Rust host is '$host'; install the native $target toolchain inside Linux."
command -v cc >/dev/null && command -v pkg-config >/dev/null || fail 'Missing C compiler or pkg-config. On Ubuntu/Debian run: bash build_linux.sh --install-deps'
missing=()
for module in xcb xcb-render xcb-shape xcb-xfixes xkbcommon; do
    pkg-config --exists "$module" || missing+=("$module")
done
if (( ${#missing[@]} )); then
    fail "Missing development libraries: ${missing[*]}. On Ubuntu/Debian run: bash build_linux.sh --install-deps"
fi

# Keep Windows and Linux artifacts separate. In WSL, compile into the Linux
# filesystem rather than the slower mounted Windows drive. Cargo manages its lock.
target_dir="$root/target/linux"
if grep -qi microsoft /proc/sys/kernel/osrelease 2>/dev/null; then
    project_id="$(printf '%s' "$root" | cksum | cut -d ' ' -f 1)"
    target_dir="${XDG_CACHE_HOME:-$HOME/.cache}/runnerauto/build-$project_id"
fi
target_dir="${RUNNERAUTO_LINUX_TARGET_DIR:-$target_dir}"
mkdir -p -- "$target_dir"
target_dir="$(cd -- "$target_dir" && pwd -P)"
out="$root/dist/linux"
mkdir -p -- "$out"
# Public releases have a fixed ABI baseline and no local build paths.
if [[ "$mode" == --publish ]]; then
    . /etc/os-release
    [[ "${ID:-}" == ubuntu && "${VERSION_ID:-}" == 24.04 ]] || fail 'Public builds must use Ubuntu 24.04 (native or WSL).'
    for tool in readelf strings sort; do
        command -v "$tool" >/dev/null || fail "Missing $tool (install binutils/coreutils)."
    done
    # Rust uses the last matching prefix; specific paths are appended last.
    remaps=("--remap-path-prefix=$HOME=/build-user" "--remap-path-prefix=$root=/runnerauto"
        "--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo-home"
        "--remap-path-prefix=${RUSTUP_HOME:-$HOME/.rustup}=/rustup-home"
        "--remap-path-prefix=$target_dir=/build-target")
    unset RUSTFLAGS
    export CARGO_ENCODED_RUSTFLAGS
    CARGO_ENCODED_RUSTFLAGS="$(IFS=$'\x1f'; printf '%s' "${remaps[*]}")"
    # Test the same source before building the public binary.
    cargo test --locked --target "$target" --target-dir "$target_dir" 2>&1 | tee "$out/test.log"
fi
printf 'RunnerAuto - Linux build\nTarget: %s\n' "$target"
rustc --version
cargo --version
case "$mode" in
    --check) cargo check --locked --target "$target" --target-dir "$target_dir" 2>&1 | tee "$out/check.log"; exit 0 ;;
    --test) cargo test --locked --target "$target" --target-dir "$target_dir" 2>&1 | tee "$out/test.log"; exit 0 ;;
esac
if ! cargo build --release --locked --bin runnerauto --target "$target" --target-dir "$target_dir" 2>&1 | tee "$out/build.log"; then
    printf '\nBuild failed. See dist/linux/build.log; any previous binary was not updated.\n' >&2
    exit 1
fi
binary="$target_dir/$target/release/runnerauto"
[[ -f "$binary" ]] || fail 'Cargo reported success but the expected Linux binary is missing.'
if [[ "$mode" == --publish ]]; then
    header="$(LC_ALL=C readelf -h "$binary")"
    [[ "$header" == *ELF64* && "$header" == *'Advanced Micro Devices X86-64'* ]] || fail 'Expected an ELF64 x86-64 executable.'
    abi="$(LC_ALL=C readelf --version-info "$binary" | grep -oE 'GLIBC_[0-9]+(\.[0-9]+)+' | sort -Vu | tail -n1)"
    [[ -n "$abi" ]] || fail 'Cannot determine glibc requirement.'
    [[ "$(printf '%s\n' "$abi" GLIBC_2.39 | sort -V | tail -n1)" == GLIBC_2.39 ]] || fail "Incompatible glibc requirement: $abi (maximum GLIBC_2.39)."
    # Scan without printing private values; distinguish scan failure from no matches.
    scan="$(mktemp)"
    trap 'rm -f -- "$scan"' EXIT
    LC_ALL=C strings -a "$binary" > "$scan" || fail 'Cannot inspect Linux binary strings.'
    # Report categories and counts only. No private string is printed or saved.
    alerts=0
    audit_category() {
        local label="$1" pattern="$2" count rc
        if count="$(LC_ALL=C grep -Eic -- "$pattern" "$scan")"; then
            printf 'Privacy audit: %s (%s matching strings).\n' "$label" "$count" >&2
            alerts=1
        else
            rc=$?
            [[ "$rc" == 1 ]] || fail 'Linux binary privacy scan failed.'
        fi
    }
    audit_category 'Windows path via WSL' '(/mnt/[a-z]/Users/[^/[:space:]]+)'
    audit_category 'Linux home path' '(/home/[^/[:space:]]+)'
    audit_category 'Windows user path' '([a-z]:\\+Users\\+[^\\[:space:]]+)'
    audit_category 'Possible GitHub credential' '(gh[pousr]_[a-z0-9]{20,}|github_pat_[a-z0-9_]{20,})'
    if (( alerts )); then
        fail 'Possible private build path or credential remains in Linux executable; review locally. No release was approved.'
    fi
    rm -f -- "$scan"
    trap - EXIT
    printf 'Public ELF checks passed. Maximum required glibc symbol version: %s\n' "$abi"
fi

# Publish a complete file, never a partial copy.
tmp="$(mktemp "$out/.runnerauto.XXXXXX")"
trap 'rm -f -- "$tmp"' EXIT
install -m 755 -- "$binary" "$tmp"
mv -f -- "$tmp" "$out/RunnerAuto-linux-x86_64-Experimental"
printf '\nBuild complete: dist/linux/RunnerAuto-linux-x86_64-Experimental\nLog: dist/linux/build.log\n'
bash scripts/package-linux.sh
if [[ "$mode" == --publish ]]; then
    # Publisher builds must exercise the actual self-extracting installer before release.
    bash scripts/test-linux-installer.sh
fi
