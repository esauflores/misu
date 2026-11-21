#!/usr/bin/env bash
# intel: graphics drivers and firmware for Intel hardware (Iris Xe GPU, Wi-Fi,
# Bluetooth, SOF audio). Swap this module out on other hardware.
[[ ${BASH_SOURCE[0]} != "$0" ]] || { d=$(cd -- "$(dirname -- "$0")" && pwd -P); exec "$d/../../install.sh" "${d##*/}" "$@"; }

install_packages intel
# archinstall's linux-firmware pulls in every vendor's firmware (Nvidia, AMD,
# MediaTek, Realtek...: ~280 MiB); Intel's, now explicit, is all this needs. A
# USB Wi-Fi or Ethernet dongle may want one back: pacman -S linux-firmware-<vendor>.
if installed linux-firmware; then run pacman -Rns --noconfirm linux-firmware; fi
