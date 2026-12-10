# Module: base

## Purpose

The system under the desktop:

- build tools and yay;
- network, Bluetooth, power, PipeWire audio;
- Quickshell, fonts, XDG user folders;
- zram swap, a firewall, a memory guard (earlyoom);
- firmware updates, the package-cache and mirror timers;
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

Turns earlyoom off and removes `/etc/default/earlyoom`. Everything else
stays, even with `--packages`, because the network and audio depend on it.
Remove the rest by hand if you mean it.

## Notes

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
