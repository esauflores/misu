# Module: games

## Purpose

Steam with GE-Proton and the Intel GPU's 32-bit drivers.

## Packages

`steam`, `proton-ge-custom-bin`, `lib32-mesa`, `lib32-vulkan-intel`.

## Installs

| Source | Target | How |
|---|---|---|
| — | `/etc/pacman.conf`: `[multilib]` enabled | sed, then `pacman -Syu` |

## Services

None.

## Uninstall

With `--packages`: removes the packages, then comments `[multilib]` out
again when no `lib32-` package is left. `~/.local/share/Steam` (games and
saves) stays.

## Notes

- Steam is an X11 app; wm runs it through xwayland-satellite.
- The 32-bit drivers are in the list so that `--noconfirm` picks Intel's
  `lib32-vulkan-driver`, not the first provider.
- Pick GE-Proton for each game (Properties > Compatibility) or for all
  (Settings > Compatibility). paru updates it.
- Enable multilib with a full `-Syu`, never `-Sy` alone (a partial upgrade).
