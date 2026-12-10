# Module: intel

## Purpose

Drivers and firmware for Intel hardware: the Iris Xe GPU (mesa, Vulkan ANV,
VA-API iHD), Wi-Fi, Bluetooth, SOF audio, and CPU microcode. On other
hardware, replace this module.

## Packages

`mesa`, `vulkan-intel`, `intel-media-driver`, `linux-firmware-intel`,
`sof-firmware`, `intel-ucode`.

## Installs

| Source | Target | How |
|---|---|---|
| `intel/gpu-min-freq.rules` | `/etc/udev/rules.d/80-misu-gpu-min-freq.rules` | copy |
| — | `/sys/class/drm/card*/gt_min_freq_mhz` = 300 | written now, without a drm event |

It removes archinstall's `linux-firmware` (every vendor, about 280 MiB).

## Services

None.

## Uninstall

Removes the udev rule and sets the GPU's minimum clock back to the
hardware's (`RPn_freq_mhz`). With `--packages`, removes the drivers that
nothing else needs. `linux-firmware` stays removed.

## Notes

- **GPU floor 300 MHz.** At the i915 floor of 100 MHz, the GPU ramps up too
  slowly for wm's short frames. wm never waits on the GPU, so the i915 wait
  boost does not start. Under load, 2% of frames missed; with 300 MHz,
  0.7%. Idle power is the same (the GPU sleeps in RC6). 450 MHz did no
  better.
- A USB Wi-Fi or Ethernet dongle can need another vendor's firmware:
  `pacman -S linux-firmware-<vendor>`.
