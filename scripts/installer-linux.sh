#!/usr/bin/env bash
# RunnerAuto · Linux x86_64 · per-user installation.
set -euo pipefail

verify_payload() {
    local start entries expected
    start="$(LC_ALL=C awk '/^__RUNNERAUTO_DATA__$/{print NR+1; exit}' "$0")"
    [[ -n "$start" ]] || { echo 'Installer payload marker not found.' >&2; return 1; }
    tmp="$(mktemp -d)"
    trap 'rm -rf -- "$tmp"' EXIT
    tail -n +"$start" -- "$0" > "$tmp/payload.tar.gz"
    printf '%s  %s\n' '@HASH@' "$tmp/payload.tar.gz" | sha256sum --check --status || {
        echo 'SHA-256 mismatch: installer payload is damaged.' >&2
        return 1
    }
    entries="$(tar -tzf "$tmp/payload.tar.gz")"
    expected=$'runnerauto\nRunnerAuto.png\nLICENSE'
    [[ "$entries" == "$expected" ]] || { echo 'Unexpected installer payload contents.' >&2; return 1; }
    tar -xzf "$tmp/payload.tar.gz" -C "$tmp" --no-same-owner --no-same-permissions
    for item in runnerauto RunnerAuto.png LICENSE; do
        [[ -f "$tmp/$item" && ! -L "$tmp/$item" ]] || { echo "Invalid payload file: $item" >&2; return 1; }
    done
}

case "${1:-}" in
    --verify)
        [[ "$(uname -s)" == Linux ]] || { echo 'Linux is required to verify this installer.' >&2; exit 1; }
        verify_payload
        echo 'RunnerAuto installer payload: SHA-256 OK.'
        exit 0
        ;;
    ''|--uninstall) ;;
    *) echo "Usage: bash $0 [--verify|--uninstall]"; exit 2 ;;
esac

[[ "$(uname -sm)" == 'Linux x86_64' ]] || { echo 'Linux x86_64 required.' >&2; exit 1; }
[[ "$EUID" -ne 0 ]] || { echo 'Run as your desktop user, without sudo.' >&2; exit 1; }

# All real installations are per-user. Never write into system directories.
data="${XDG_DATA_HOME:-$HOME/.local/share}"
[[ "$data" == /* ]] || data="$HOME/.local/share"
[[ "$data" != *$'\n'* && "$data" != *$'\r'* ]] || { echo 'Invalid XDG_DATA_HOME path.' >&2; exit 1; }
app="$data/runnerauto-app"
appid='io.github.Kayber2.RunnerAuto'
entry="$data/applications/$appid.desktop"
icon="$app/RunnerAuto.png"

# Resolve the user's configured desktop folder; fall back to the usual names.
desktop="$(xdg-user-dir DESKTOP 2>/dev/null || :)"
if [[ -z "$desktop" || "$desktop" != /* || "$desktop" == "$HOME" ]]; then
    desktop="$HOME/Desktop"
    [[ -d "$HOME/Área de Trabalho" ]] && desktop="$HOME/Área de Trabalho"
fi
shortcut="$desktop/RunnerAuto.desktop"

owned() {
    [[ -f "$1" && ! -L "$1" ]] && grep -Fxq "X-RunnerAuto-Installer=$appid" "$1"
}

if [[ "${1:-}" == --uninstall ]]; then
    [[ ! -L "$app" && -f "$app/.runnerauto-install" && ! -L "$app/.runnerauto-install" ]] || {
        echo 'RunnerAuto installation not found or not owned by this installer.'
        exit 1
    }
    if owned "$shortcut"; then rm -f -- "$shortcut"; fi
    if owned "$entry"; then rm -f -- "$entry"; fi
    rm -f -- "$icon" "$app/runnerauto" "$app/LICENSE" "$app/.runnerauto-install"
    rmdir -- "$app" 2>/dev/null || true
else
    verify_payload

    [[ ! -L "$app" ]] || { echo "Refusing symbolic-link application directory: $app" >&2; exit 1; }
    if [[ -e "$app" ]] && [[ ! -f "$app/.runnerauto-install" || -L "$app/.runnerauto-install" ]]; then
        echo "Directory already exists and is not managed by this installer: $app" >&2
        exit 1
    fi
    for destination in "$app/.runnerauto-install" "$app/runnerauto" "$app/LICENSE" "$app/.runnerauto-new" "$entry" "$icon"; do
        [[ ! -L "$destination" ]] || { echo "Refusing symbolic-link destination: $destination" >&2; exit 1; }
    done
    if [[ -e "$entry" ]] && ! owned "$entry"; then
        echo "An unmanaged application entry already exists: $entry" >&2
        exit 1
    fi

    mkdir -p -- "$app" "$(dirname -- "$entry")"
    touch "$app/.runnerauto-install"

    # Desktop Entry quoting differs from shell quoting. Escape its reserved
    # characters once, in the order required by the Desktop Entry specification.
    exe="$(printf '%s' "$app/runnerauto" | sed \
        -e 's/\\/\\\\/g' \
        -e 's/"/\\"/g' \
        -e 's/`/\\`/g' \
        -e 's/\$/\\$/g' \
        -e 's/%/%%/g')"
    cat > "$tmp/RunnerAuto.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=RunnerAuto
Name[pt_BR]=RunnerAuto
Name[es]=RunnerAuto
Comment=Manage Linux game ports and presets
Comment[pt_BR]=Gerencie ports e presets de jogos no Linux
Comment[es]=Gestiona ports y preajustes de juegos en Linux
Exec="$exe"
Icon=$icon
X-RunnerAuto-Installer=$appid
Terminal=false
Categories=Game;
StartupWMClass=RunnerAuto
StartupNotify=true
DESKTOP

    install -m 755 -- "$tmp/runnerauto" "$app/.runnerauto-new"
    mv -fT -- "$app/.runnerauto-new" "$app/runnerauto"
    install -m 644 -- "$tmp/LICENSE" "$app/LICENSE"
    install -m 644 -- "$tmp/RunnerAuto.png" "$icon"
    install -m 644 -- "$tmp/RunnerAuto.desktop" "$entry"

    # Preserve user-created desktop launchers; update only one carrying our marker.
    if [[ "$desktop" == /* && "$desktop" != "$HOME" && ! -L "$shortcut" ]] && \
       { [[ ! -e "$shortcut" ]] || owned "$shortcut"; }; then
        if mkdir -p -- "$desktop" && install -m 755 -- "$entry" "$shortcut"; then
            if command -v gio >/dev/null 2>&1; then
                gio set "$shortcut" metadata::trusted true 2>/dev/null || true
            fi
            echo "Desktop shortcut created: $shortcut"
        else
            echo "Could not create the desktop shortcut. Use the Applications menu entry instead." >&2
        fi
    else
        echo 'Desktop shortcut preserved or unavailable; the Applications menu entry was installed.'
    fi
    echo "RunnerAuto installed for this user: $entry"
fi

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$data/applications" >/dev/null 2>&1 || true
fi
if command -v kbuildsycoca6 >/dev/null 2>&1; then
    kbuildsycoca6 --noincremental >/dev/null 2>&1 || true
fi
exit 0
__RUNNERAUTO_DATA__
