#!/usr/bin/env bash
# base: build tools, network, Bluetooth, power, audio, fonts, XDG user folders.
# Sourced by ../../install.sh, which defines the helpers; run alone, it delegates there.
[[ ${BASH_SOURCE[0]} != "$0" ]] || { d=$(cd -- "$(dirname -- "$0")" && pwd -P); exec "$d/../../install.sh" "${d##*/}" "$@"; }

: "${home:?}"  # set by install.sh

install_packages base

# NetworkManager owns the network, with iwd as its Wi-Fi backend (the bar talks
# to it over nmcli). archinstall can leave systemd-networkd configuring the same
# links; it would fight NetworkManager, so it goes. Applies from the next boot.
run install -Dm644 "$M/base/NetworkManager/misu-iwd.conf" /etc/NetworkManager/conf.d/misu-iwd.conf
run systemctl disable systemd-networkd.service systemd-networkd.socket systemd-networkd-wait-online.service
# BlueZ bonds (stores a device's keys) only while it's pairable, and without
# AlwaysPairable that's only while an agent is registered; Misu runs none, so
# devices paired but never bonded, and each connect had to pair again.
if (( DRY_RUN )); then
  echo "+ set AlwaysPairable = true in /etc/bluetooth/main.conf"
elif ! grep -qx 'AlwaysPairable = true' /etc/bluetooth/main.conf; then
  sed -i 's/^#\?AlwaysPairable *=.*/AlwaysPairable = true/' /etc/bluetooth/main.conf
fi

# zram swap, half the RAM by default, zstd-compressed; applies from the next boot.
run install -Dm644 "$M/base/zram-generator.conf" /etc/systemd/zram-generator.conf

# earlyoom: when free RAM and free swap both fall under 5% and 10%, it kills
# the biggest process, before the laptop freezes. The session's core is never
# picked (base/earlyoom). systemd-oomd would act per cgroup, but every app
# that wm starts shares the login's session scope with wm.
run install -Dm644 "$M/base/earlyoom" /etc/default/earlyoom

# Firewall: nothing comes in unless it answers a connection this machine made,
# except over Tailscale's interface (the tailnet has its own ACLs). Loopback
# stays open, so the VM's SSH forward on 127.0.0.1:2222 still works.
# A kernel upgrade (the install's -Syu) removes the running kernel's modules,
# and iptables can't load the ones ufw needs until the reboot; then the
# firewall is only marked enabled, and ufw.service starts it at boot.
run ufw default deny incoming
run ufw default allow outgoing
run ufw allow in on tailscale0
if [[ -d /usr/lib/modules/$(uname -r) ]]; then
  run ufw --force enable
else
  run sed -i 's/^ENABLED=.*/ENABLED=yes/' /etc/ufw/ufw.conf
fi

run install -Dm644 "$M/base/reflector/reflector.conf" /etc/xdg/reflector/reflector.conf
run install -Dm644 "$M/base/paccache.conf" /etc/systemd/system/paccache.service.d/misu.conf
# paru reads /etc/paru.conf (the package's defaults) and then this file, so only
# the cooldown option goes here.
link "$M/base/paru/paru.conf" "$home/.config/paru/paru.conf"

run systemctl enable NetworkManager iwd bluetooth upower power-profiles-daemon paccache.timer ufw reflector.timer earlyoom
user_bus systemctl --user enable --now pipewire.socket pipewire-pulse.socket wireplumber.service

# Desktop, Documents, Downloads, Music, Pictures, Public, Templates, Videos in
# ~/.config/user-dirs.dirs, created if missing; entries already set are kept.
as_user env HOME="$home" xdg-user-dirs-update
