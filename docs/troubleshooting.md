# Troubleshooting

## Read the logs first

```sh
journalctl -b -t misu-session            # wm and every app the session started
journalctl -b -t misu-session -p warning # warnings and errors only
misu-ai-metrics log                      # the session's errors of the last 10 minutes, as JSON
misu-ai-metrics wm                       # frame pacing, screens, seats
wm msg tree                              # windows, workspaces, seats, screens, layers
```

`RUST_LOG=wm=trace` makes wm log each DRM frame (`DRM frame queued`).

## The session

| Symptom | Cause and fix |
|---|---|
| A config edit has no effect | Press Super+Ctrl+Shift+R. wm reads `~/.local/state/rice/wm-config.json`, not the tracked file. |
| A new wm build does not run | `sudo ./install.sh wm` installs it at `/usr/local/bin/wm`; then Super+Ctrl+Shift+Q. |
| Back at the greeter after crashes | wm crashed three times in a minute. Read the journal. |
| The bar is gone | `qs -c misu &` from a terminal in the session, or restart wm (startup brings it back). |
| The bar shows in screenshots, or not | Invisible mode: `misu-bar-mode status`; toggle with Super+Shift+H. |
| Colors did not follow the wallpaper | `misu-wall restore`. It runs matugen and reloads wm. The bar watches `misu-colors.json`. |
| Agent commands fail with a refusal | The killswitch is off. Only a click in the bar's agent card turns it on. |
| A command from SSH cannot reach wm | Import `WAYLAND_DISPLAY`, `WM_SOCK` and `DISPLAY` from `systemctl --user show-environment`. |

## The system

| Symptom | Cause and fix |
|---|---|
| A bad update | At boot, press a key, pick the snapshot from before it, then run `sudo limine-snapper-restore`. |
| `paru` stops with "the following AUR packages are newer than the minimum release age of 7 days" | The AUR cooldown (`base/paru/paru.conf`) held those packages back. The repositories of the same run are already upgraded; only the AUR part was refused, and paru exited 1. Wait until the packages are 7 days old, or run `paru -Syu --nominimumreleaseage` when you want them now. Devel (`-git`) packages are exempt. |
| The firewall is not active after install | A kernel upgrade in the same run. ufw starts at the next boot. |
| A Bluetooth device pairs on each connect | `AlwaysPairable = true` is missing in `/etc/bluetooth/main.conf`; run `sudo ./install.sh base`. |
| No hibernation | `/` is not btrfs, or the disk had less than the RAM size plus 20 GiB free. The boot module said so. |
| A USB network dongle has no firmware | `intel` removed `linux-firmware`. `pacman -S linux-firmware-<vendor>`. |
| A published Docker port is closed | That is ufw-docker. `ufw-docker allow <container> <port>`. |
| One key repeats for ever and no other key works; the pointer still does | The ThinkPad L14/L15 EC loses the key's release (Lenovo firmware; bugs.gentoo.org/873163). Click the brand mark, then "Reset keyboard"; else suspend. `atkbd.softrepeat=1` (boot module) makes it rarer. To report it, run `sudo evtest` on `AT Translated Set 2 keyboard` before the reset: endless `MSC_SCAN` lines prove it. |
| The Play Store refuses the device | Register it: `sudo waydroid-extras certified`. See [modules/android.md](modules/android.md). |

## The installer

| Symptom | Cause and fix |
|---|---|
| "Misu belongs at /opt/misu" | Move the checkout there. A symlink to it works. |
| "… is a directory, not Misu's link" | The user has a real folder at a link's place. Move it away and run again. |
| "… requires … Include the … module" | A partial install lacks a prerequisite. See [install.md](install.md). |
| `~/.claude/CLAUDE.md is the user's own` | Misu keeps the user's file and does not link its rules there. |

## Known problems

- The pinned smithay's libseat notifier unwraps dispatch errors, so losing
  seatd can panic wm. Stop wm before seatd.
- X11 apps started in the first moments can miss xwayland-satellite.
- wm draws on one GPU only.
- More in `wm/AGENTS.md` ("Not done", "Known and left for now").
