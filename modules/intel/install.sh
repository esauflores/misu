#!/usr/bin/env bash
# intel: graphics drivers and firmware for Intel hardware (Iris Xe GPU, Wi-Fi,
# Bluetooth, SOF audio). Swap this module out on other hardware.
[[ ${BASH_SOURCE[0]} != "$0" ]] || { d=$(cd -- "$(dirname -- "$0")" && pwd -P); exec "$d/../../install.sh" "${d##*/}" "$@"; }

install_packages intel
# archinstall's linux-firmware pulls in every vendor's firmware (Nvidia, AMD,
# MediaTek, Realtek...: ~280 MiB); Intel's, now explicit, is all this needs. A
# USB Wi-Fi or Ethernet dongle may want one back: pacman -S linux-firmware-<vendor>.
if installed linux-firmware; then run pacman -Rns --noconfirm linux-firmware; fi

# The GPU's lowest clock while it works: 300 MHz (see gpu-min-freq.rules).
run install -Dm644 "$M/intel/gpu-min-freq.rules" /etc/udev/rules.d/80-misu-gpu-min-freq.rules
run udevadm control --reload
# Now too, without a drm change event (wm would rescan its screens).
run sh -c 'for f in /sys/class/drm/card*/gt_min_freq_mhz; do echo 300 > "$f"; done'
