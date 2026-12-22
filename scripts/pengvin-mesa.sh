#!/usr/bin/env bash
# Executed via distrobox enter, only in the official pengvin Arch box.
set -eu
if [[ -f /etc/arch-release && ( -f /run/.containerenv || -f /.dockerenv ) ]]; then
    if ! (command -v c++ && command -v ninja && command -v glslangValidator &&
        command -v meson && command -v bison && command -v flex &&
        python3 -c "import mako, yaml, packaging" && pkg-config --exists xcb xcb-randr x11-xcb \
        'xcb-dri3 >= 1.13' 'xcb-present >= 1.13' xcb-shm xcb-sync \
        'xshmfence >= 1.1' xcb-xfixes 'xrandr >= 1.3' \
        'wayland-client >= 1.18' 'wayland-server >= 1.18') >/dev/null; then
        echo 'PengVIn · Distrobox · Mesa' >&2
        /usr/bin/sudo -n /usr/bin/pacman -S --needed --noconfirm gcc ninja glslang \
            meson pkgconf bison flex python-mako python-yaml python-packaging libdrm libxcb libx11 libxshmfence libxrandr wayland
    fi
    if ! compgen -G "/usr/share/vulkan/implicit_layer.d/*[Mm]ango*[Hh]ud*.json" >/dev/null; then
        /usr/bin/sudo -n /usr/bin/pacman -S --needed --noconfirm mangohud || echo "RunnerAuto: RA-MANGO-LAYER (mangohud)" >&2
    fi
fi
exec "$@"
