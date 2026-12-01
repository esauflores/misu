#!/usr/bin/env bash
# intel: with --packages, removes the drivers and firmware nothing else needs.
# The other vendors' firmware (linux-firmware) stays removed.
[[ ${BASH_SOURCE[0]} != "$0" ]] || { d=$(cd -- "$(dirname -- "$0")" && pwd -P); exec "$d/../../install.sh" --uninstall "${d##*/}" "$@"; }

# The GPU's lowest clock back to the hardware's.
run rm -f /etc/udev/rules.d/80-misu-gpu-min-freq.rules
run udevadm control --reload
run sh -c 'for f in /sys/class/drm/card*/gt_min_freq_mhz; do cat "${f%min_freq_mhz}RPn_freq_mhz" > "$f"; done'

remove_packages intel
