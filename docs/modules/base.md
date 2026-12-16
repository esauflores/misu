# Module: base

## Purpose

The system under the desktop:

- build tools and paru, the AUR helper;
- network, Bluetooth, power, PipeWire audio;
- Quickshell, fonts, XDG user folders;
- zram swap, a firewall, a memory guard (earlyoom);
- firmware updates, the package-cache and mirror timers;
- the 7-day AUR cooldown;
- man pages, and archive, transfer, drive and hardware tools.

## Packages

See `modules/base/packages.txt`; it has a comment for each group. Notable:
`iwd` (NetworkManager's Wi-Fi backend), `wireless-regdb` (without it,
cfg80211 falls back to the world domain's narrow channels and low power),
`python-gobject` (the `powerprofilesctl` command needs it; the bar talks to
the daemon over D-Bus), `earlyoom`.

## Installs

| Source | Target | How |
|---|---|---|
| `base/NetworkManager/misu-iwd.conf` | `/etc/NetworkManager/conf.d/misu-iwd.conf` | copy |
| (edit) | `/etc/bluetooth/main.conf`: `AlwaysPairable = true` | sed |
| `base/zram-generator.conf` | `/etc/systemd/zram-generator.conf` | copy |
| `base/earlyoom` | `/etc/default/earlyoom` | copy |
| `base/reflector/reflector.conf` | `/etc/xdg/reflector/reflector.conf` | copy |
| `base/paccache.conf` | `/etc/systemd/system/paccache.service.d/misu.conf` | copy |
| `base/paru/paru.conf` | `~/.config/paru/paru.conf` | link |
| — | `~/.config/user-dirs.dirs` and the folders | `xdg-user-dirs-update` |

Firewall (ufw): incoming denied, outgoing allowed, everything allowed in on
`tailscale0`. Loopback stays open, so the VM's SSH forward works.

## Services

- System: `NetworkManager`, `iwd`, `bluetooth`, `upower`,
  `power-profiles-daemon`, `paccache.timer`, `ufw`, `reflector.timer`,
  `earlyoom`.
- Disabled: `systemd-networkd` (service, socket, wait-online). archinstall
  can leave it on, and it fights NetworkManager.
- User: `pipewire.socket`, `pipewire-pulse.socket`, `wireplumber.service`.

## Uninstall

Turns earlyoom off, removes `/etc/default/earlyoom` and removes the AUR
cooldown's config link (`~/.config/paru/paru.conf`). Everything else
stays, even with `--packages`, because the network and audio depend on it.
Remove the rest by hand if you mean it.

## Notes

- **The AUR cooldown.** `paru` installs every package and upgrades the system,
  so the AUR is the one place a hijacked push lands with no review: `core` and
  `extra` have `[testing]`, the AUR has nothing. `base/paru/paru.conf` sets
  `MinimumReleaseAge = 7d`, so paru refuses an AUR package whose AUR entry
  changed less than 7 days ago and names the packages. The AUR count in the
  bar includes them. It applies to upgrades and to new installs, dependencies
  included; devel packages (`-git`) are exempt. Override one run with
  `paru … --nominimumreleaseage`. A plain `paru -Syu` is not stopped: paru
  upgrades the repositories first (that is its default, not the
  `CombinedUpgrade` mode), then refuses the AUR part and exits 1, so the
  packages wait while the rest of the system moves. `install.sh` and the module
  installs pass `--nominimumreleaseage` themselves, so a fresh install never
  fails on the cooldown. `~/.npmrc` has the same idea for npm, at 7 days
  (apps module).
- **earlyoom** kills the biggest process when free RAM is under 5% and free
  swap under 10% (`-m 5 -s 10`). It never picks the session's core: wm, the
  bar, PipeWire, Xwayland, greetd, cage, sshd, systemd, D-Bus.
- systemd-oomd is not used. It acts per cgroup, and every app that wm starts
  shares the login's session scope with wm. It waits until wm starts each
  app in its own scope.
- **Bluetooth** bonds only while pairable. Misu runs no pairing agent, so
  without `AlwaysPairable` each connect had to pair again.
- **ufw after a kernel upgrade:** the install's `-Syu` removes the running
  kernel's modules, so iptables cannot load. Then the script only sets
  `ENABLED=yes`, and `ufw.service` starts the firewall at the next boot.
- zram and the iwd backend apply from the next boot.
- **Wi-Fi country.** Misu sets none, on purpose: the Intel AX210 is
  self-managed (`iw reg get` shows `phy#0 (self-managed)`) and takes the
  country that nearby access points announce, so it follows the user between
  countries. The `country 00` line above it is only the fallback.
- **6 GHz** (Wi-Fi 6E) needs a WPA3 or OWE network; open and WPA2 networks
  stay on 2.4 and 5 GHz.
