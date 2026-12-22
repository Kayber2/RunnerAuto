#!/usr/bin/env bash
# Integration test for the generated per-user Linux installer. Does not launch the GUI.
set -euo pipefail
root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)"
cd "$root"

shopt -s nullglob
packages=(dist/linux/RunnerAuto-*-Linux-r*-x86_64.run)
(( ${#packages[@]} == 1 )) || {
    echo 'Expected exactly one generated Linux .run installer in dist/linux.' >&2
    exit 1
}
installer="${packages[0]}"
bash "$installer" --verify

test_root="$(mktemp -d)"
cleanup() { rm -rf -- "$test_root"; }
trap cleanup EXIT
chmod 755 "$test_root"

# A quoted path with spaces exercises Desktop Entry Exec escaping.
home="$test_root/home with spaces \"quoted\""
mkdir -p "$home"
xdg_data="$home/.local/share"
xdg_config="$home/.config"
xdg_cache="$home/.cache"
# xdg-user-dir parses user-dirs.dirs as configuration syntax. A HOME path that
# literally contains double quotes can be normalized by some implementations.
# Pin the test's DESKTOP result so the test checks the exact path under test,
# rather than host-specific XDG parsing behavior.
test_bin="$test_root/test-bin"
mkdir -p "$xdg_config" "$xdg_cache" "$test_bin"
cat > "$test_bin/xdg-user-dir" <<'XDG_USER_DIR'
#!/usr/bin/env bash
set -euo pipefail
[[ "${1:-}" == DESKTOP ]] || exit 1
printf '%s\n' "$HOME/Desktop"
XDG_USER_DIR
chmod 755 "$test_bin/xdg-user-dir"

# Keep the test installer readable from /tmp even when the checkout lives in a private home.
test_installer="$test_root/installer.run"
cp -- "$installer" "$test_installer"
chmod 644 "$test_installer"

run_as_test_user() {
    if [[ "$EUID" -eq 0 ]]; then
        command -v runuser >/dev/null 2>&1 || {
            echo 'runuser is required to test the installer safely when invoked as root.' >&2
            exit 1
        }
        local test_user
        test_user="$(getent passwd 65534 | cut -d: -f1)"
        [[ -n "$test_user" ]] || { echo 'Unprivileged test account (uid 65534) not found.' >&2; exit 1; }
        chown -R "$test_user" "$home"
        runuser -u "$test_user" -- env \
            HOME="$home" XDG_DATA_HOME="$xdg_data" \
            XDG_CONFIG_HOME="$xdg_config" XDG_CACHE_HOME="$xdg_cache" \
            PATH="$test_bin:$PATH" \
            bash "$test_installer" "$@"
    else
        env HOME="$home" XDG_DATA_HOME="$xdg_data" \
            XDG_CONFIG_HOME="$xdg_config" XDG_CACHE_HOME="$xdg_cache" \
            PATH="$test_bin:$PATH" \
            bash "$test_installer" "$@"
    fi
}

run_as_test_user
app="$xdg_data/runnerauto-app"
entry="$xdg_data/applications/io.github.Kayber2.RunnerAuto.desktop"
icon="$app/RunnerAuto.png"
shortcut="$home/Desktop/RunnerAuto.desktop"
[[ -x "$app/runnerauto" && -f "$app/LICENSE" && -f "$app/.runnerauto-install" ]]
[[ -f "$entry" && -f "$icon" && -x "$shortcut" ]]
grep -Fxq 'X-RunnerAuto-Installer=io.github.Kayber2.RunnerAuto' "$entry"
exec_line="$(grep '^Exec=' "$entry")"
[[ "$exec_line" == *'\"'* ]] || { echo 'Desktop Exec path was not escaped.' >&2; exit 1; }

# The uninstaller must remove only files it owns and keep unrelated user configuration.
mkdir -p "$xdg_config/RunnerAuto"
printf 'keep\n' > "$xdg_config/RunnerAuto/preserve.txt"
run_as_test_user --uninstall
[[ ! -e "$app/runnerauto" && ! -e "$entry" && ! -e "$icon" && ! -e "$shortcut" ]]
[[ -f "$xdg_config/RunnerAuto/preserve.txt" ]]
echo 'Linux installer integration: install, menu entry, desktop shortcut, path escaping and uninstall OK.'
