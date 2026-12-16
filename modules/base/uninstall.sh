#!/usr/bin/env bash
# base: turns earlyoom off, removes its config, and removes the AUR cooldown's
# config link. Its packages and other
# services carry the network and
# audio, so they stay even with --packages, as does NetworkManager's iwd backend
# (/etc/NetworkManager/conf.d/misu-iwd.conf) and BlueZ's AlwaysPairable
# (/etc/bluetooth/main.conf), zram swap (/etc/systemd/zram-generator.conf),
# paccache.timer and its keep-one drop-in, reflector's timer and config (/etc/xdg/reflector) and the
# ufw firewall; remove them by hand if you mean it.
# The XDG user folders are user data and stay too.
[[ ${BASH_SOURCE[0]} != "$0" ]] || { d=$(cd -- "$(dirname -- "$0")" && pwd -P); exec "$d/../../install.sh" --uninstall "${d##*/}" "$@"; }

: "${home:?}"  # set by install.sh

unlink_ours "$home/.config/paru/paru.conf"

run systemctl disable --now earlyoom || true
run rm -f /etc/default/earlyoom
