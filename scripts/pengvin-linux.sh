#!/usr/bin/env bash
# Invoked by the installation worker after the destination dialog is accepted.
set -euo pipefail
umask 077
root=$1
work=$2
export PATH="${RAD_HOME:-$HOME/.radicle}/bin:$HOME/.cargo/bin:$PATH"
rid=rad:z2K8fticzSEZb5PF9YDFk2GHY3V3b
seed=z6MkoD4tKh4U8QKLQi5c91QMrAPJNVKsXEmfXEWHnZN5YenP
stage(){ printf '%s\n' "$1" >&3; }
exec 3>&1 1>&2
cd "$work"
stage tools
for tool in git curl tar ssh-keygen timeout flock awk; do
    command -v "$tool" >/dev/null || { echo "RA-PENG-TOOLS · $tool"; exit 11; }
done
if ! command -v distrobox >/dev/null; then
    for tool in cc glslangValidator rustup cargo; do
        command -v "$tool" >/dev/null || { echo "RA-PENG-TOOLS · distrobox / $tool"; exit 11; }
    done
fi
stage radicle
if ! command -v rad >/dev/null; then
    prefix=${RAD_HOME:-$HOME/.radicle}
    url=https://files.radicle.dev/releases/latest/radicle-x86_64-unknown-linux-musl.tar.xz
    for suffix in '' .sig; do
        curl --proto '=https' --proto-redir '=https' --retry 2 --connect-timeout 15 --max-time 600 -fsSL "$url$suffix" -o "release$suffix"
    done
    # Allowed release signers from https://radicle.xyz/install
    cat >signers <<'KEYS'
radicle ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIL460KIEccS4881p7PPpiiQBsxF+H5tgC6De6crw9rbU
radicle ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIEFsaRqAJ1r6bBFwlcWzJKN7DdjItQDumCNc0wqw6Dvk
radicle ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIFhK7CqgIIbSthoNn8ea32krOnMzC807Z+PpBkR2YOVj
KEYS
    ssh-keygen -Y verify -f signers -I radicle -n file -s release.sig <release
    mkdir binaries
    tar -xJf release --strip-components=2 -C binaries --wildcards '*/bin/*'
    mkdir -p "$prefix/bin"
    for name in git-remote-rad radicle-node rad; do
        install -m755 "binaries/$name" "$prefix/bin/$name"
    done
fi
stage identity
if ! rad self --did >/dev/null 2>&1; then
    # Only Radicle itself reads the passphrase, in a real TTY.
    radbin=$(command -v rad)
    if command -v konsole >/dev/null; then konsole --nofork -e "$radbin" auth
    elif command -v ptyxis >/dev/null; then ptyxis --wait -- "$radbin" auth
    elif command -v gnome-terminal >/dev/null; then gnome-terminal --wait -- "$radbin" auth
    elif command -v xterm >/dev/null; then xterm -e "$radbin" auth
    else echo 'RA-PENG-AUTH · rad auth'; exit 12; fi
    rad self --did >/dev/null
fi
# Starting the node is asynchronous on some systems. Wait for readiness instead
# of starting a clone against a socket that is not accepting connections yet.
if ! rad node status --only nid >/dev/null 2>&1; then
    rad node start 3>&- || :
    for attempt in {1..15}; do
        if rad node status --only nid >/dev/null 2>&1; then break; fi
        sleep 1
    done
    rad node status --only nid >/dev/null
fi
stage clone
# A failed clone may leave a partial checkout. Each retry uses a fresh destination
# and the last error remains in the install log. Never delete the user's Radicle store.
checkout=
for attempt in 1 2 3; do
    destination="PengVIn-attempt-$attempt"
    echo "RA-PENG-CLONE · attempt $attempt/3"
    if [[ $attempt == 1 ]]; then
        rad node connect --timeout 4s "${seed}@hkm0b4ywrts.sn.mynetname.net:8776" || :
        if rad clone --seed "$seed" --scope followed --timeout 90s --signed-refs-feature-level parent "$rid" "$destination"; then
            checkout=$destination
        fi
    elif rad clone --scope followed --timeout 90s --signed-refs-feature-level parent "$rid" "$destination"; then
        checkout=$destination
    fi
    [[ -z $checkout ]] || break
    if [[ $attempt != 3 ]]; then sleep 3; fi
done
[[ -n $checkout ]] || { echo 'RA-PENG-CLONE'; exit 14; }
cd "$checkout"
[[ -f install.sh && ! -L install.sh ]] || exit 13
stage build
# Keep full diagnostics in the log, forwarding only Cargo crate names to the UI.
bash ./install.sh --update 3>&- 2>&1 | while IFS= read -r line || [[ -n "$line" ]]; do
    printf '%s\n' "$line" >&2
    if [[ $line =~ ^[[:space:]]*Compiling[[:space:]]+([[:alnum:]_-]+) ]]; then
        stage "cargo:${BASH_REMATCH[1]}"
    fi
done
stage verify
# The host validates the ELF. Distrobox can reset XDG_DATA_HOME.
