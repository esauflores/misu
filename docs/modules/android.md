# Module: android

## Purpose

Android apps through Waydroid: LineageOS 20 (Android 13) with Google Play,
in a container on the stock kernel's binder. ARM apps run through Intel's
libhoudini.

## Packages

`waydroid`, `e2fsprogs` (debugfs reads the keyboard layout from the image),
`python-pyclip` (shared clipboard), `waydroid-script-git`
(`waydroid-extras`).

## Installs

| Source | Target | How |
|---|---|---|
| `waydroid init -s GAPPS` | `/var/lib/waydroid/images/` (about 1 GB) | once |
| `waydroid-extras -a 13 install libhoudini` | `/var/lib/waydroid/overlay/system/lib64/libhoudini.so` | once |
| `android/keylayout.sh install` | a key layout for Waydroid's virtual keyboard, from the stock image | script |

Firewall: on `waydroid0`, DNS (53) and DHCP (67/udp) in, and routing.

## Services

`waydroid-container.service`.

## Uninstall

Disables the container, removes the key layout and the ufw rules. With
`--packages`, removes the packages. `/var/lib/waydroid` and
`~/.local/share/waydroid` stay; `waydroid init -f` starts over.

## Notes

- `waydroid-script-git` supports only Android 11 and 13 images; Misu uses 13.
- **Play Store.** Register the device once. With Waydroid running, run
  `sudo waydroid-extras certified`, enter the Android ID it prints at
  <https://www.google.com/android/uncertified>, then restart Waydroid.
