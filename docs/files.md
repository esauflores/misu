# Files

Where Misu's files are at run time, who writes each, and who reads it.
`grep` this file for a path or a file name.

## User config (links into the checkout)

Edits in the checkout apply at once. A real file or folder at a link's place
belongs to the user; the installer does not replace it.

| Path | Points to | Module |
|---|---|---|
| `~/.config/paru/paru.conf` | `modules/base/paru/paru.conf` | base |
| `~/.config/wm/config.json` | `modules/wm/config.json` | wm |
| `~/.config/fuzzel/fuzzel.ini` | `modules/wm/fuzzel.ini` | wm |
| `~/.config/xdg-desktop-portal-wlr/config` | `modules/wm/xdpw.conf` | wm |
| `~/.config/xdg-desktop-portal/portals.conf` | `modules/wm/portals.conf` | wm |
| `~/.local/bin/misu-*` | `modules/wm/bin/*`, `modules/wm/ai/*` | wm |
| `~/.agents/skills/<misu skill>` | `modules/wm/skills/<name>` | wm |
| `~/.config/quickshell/misu` | `modules/bar` | bar |
| `~/.config/matugen` | `modules/theme/matugen` | theme |
| `~/.config/gtk-3.0/settings.ini`, `gtk.css` | `modules/theme/gtk-3.0/` | theme |
| `~/.config/gtk-4.0/settings.ini` | `modules/theme/gtk-4.0/` | theme |
| `~/.config/qt6ct/qt6ct.conf` | `modules/theme/qt6ct/` | theme |
| `~/.zshrc` | `modules/shell/zshrc` | shell |
| `~/.config/foot/foot.ini` | `modules/shell/foot.ini` | shell |
| `~/.config/starship.toml` | `modules/shell/starship.toml` | shell |
| `~/.config/herdr/config.toml` | `modules/apps/herdr/config.toml` | apps |
| `~/.config/mimeapps.list` | `modules/apps/mimeapps.list` | apps |
| `~/.config/mpv/mpv.conf` | `modules/apps/mpv/mpv.conf` | apps |
| `~/.config/mise/config.toml` | `modules/apps/mise/config.toml` | apps |
| `~/.bunfig.toml` | `modules/apps/bun/bunfig.toml` | apps |
| `~/.config/misu/keys/<provider>` | the user's own; no Misu file | apps (read by pi) |
| `~/.config/brave-origin-flags.conf` | `modules/apps/brave/brave-origin-flags.conf` | apps |
| `~/.pi/agent/AGENTS.md` | `modules/apps/agents/AGENTS.md` | apps |

## State (`~/.local/state/rice/`)

Generated; never in the checkout. `XDG_STATE_HOME` moves it.

| File | Written by | Read by |
|---|---|---|
| `wallpaper` | `misu-wall` | `misu-wall restore`, `misu-lock` fallback |
| `wm-colors.json`, `misu-colors.json`, `foot-colors.ini`, `fuzzel-colors.ini`, `btop.theme`, `zed-theme.json` | matugen (through `misu-wall`) | see [modules/theme.md](modules/theme.md) |
| `wm-config.json` | `misu-wm-config` | wm (`--config`) |
| `wm-session.json` | wm (`--session`), at most once a second and on exit | wm (`--restore`) |
| `bar-mode` | `misu-bar-mode` | `misu-wm-config` |
| `record-area`, `record-audio` | `misu-record` | `misu-record`, the record card |

Other files in this folder (for example `scroll-colors.conf`,
`kitty-colors.conf`) are left from older versions. Misu does not use them.

## Runtime (`$XDG_RUNTIME_DIR`)

| Path | What |
|---|---|
| `wm.<wayland socket>.sock` | wm's control socket; `$WM_SOCK` |
| `misu-record` | the current recording's pid, file and start time |
| `misu-share.XXXXXX/` | one share request: `options`, `thumb-N.jpg`, `answer` FIFO |
| `misu-ai-seat/` | the agent seats' task locks |
| `misu-ai-seat.png` | `misu-ai-seat shot`'s default file |

## Caches

| Path | What |
|---|---|
| `~/.cache/misu-wm-build` | cargo's target folder for the installed wm |
| `~/.cache/misu-agent-zed-N` | the agent Zed of seat N |
| `~/.cache/rice-vm` | the test VM (`RICE_VM_DIR` moves it) |
| `~/.cache/misu-browser-eval`, `misu-zed-eval`, `misu-seat-eval` | eval runs and `history.jsonl` |
| `~/.local/share/misu/pi-claude-code` | Misu's fork of pi-claude-code: upstream's tag plus `apps/pi/pi-claude-code.patch` (`apps/pi/setup`; `--remove` deletes it) |

## Merged config (Misu sets only its keys)

| Path | Keys | Module |
|---|---|---|
| `~/.config/zed/settings.json` | `modules/apps/zed/settings.json` | apps |
| `~/.config/btop/btop.conf` | `color_theme`, `theme_background` | apps |
| `~/.npmrc` | `min-release-age=7` | apps |
| `~/.pi/agent/claude-bridge.json` | the bridge's `claude` path, `strictMcpConfig` | apps (`apps/pi/setup`) |
| `~/.pi/agent/auth.json` | key `claude-bridge`: blank `ANTHROPIC_*`, `CLAUDE_CODE_ENTRYPOINT=pi-claude-bridge` for bridge turns | apps (`apps/pi/setup`) |
| `~/.pi/agent/settings.json` | key `subagents`: children on `buffet/deepseek-v4.1-flash-1214`, the external-CLI agents off, cc-safety-net in every child ; key `fullscreenWheelScrollLines`: 3 | apps (`apps/pi/setup`) |
| `~/.pi/agent/extensions/subagent/config.json` | `disabledFeatures: ["session-sharing"]`, `timeoutMs: 1200000` | apps (`apps/pi/setup`) |

## System files

| Path | Module | Uninstall |
|---|---|---|
| `/usr/local/bin/wm` | wm | removed |
| `/usr/local/bin/misu-keyboard-reset`, `/usr/share/polkit-1/actions/org.misu.keyboard-reset.policy` | wm | removed |
| `/usr/share/wayland-sessions/misu.desktop` | wm | removed |
| `/etc/greetd/config.toml`, `/etc/greetd/misu/` | greeter | `.pre-misu` put back |
| `/etc/pam.d/greetd` (marked block) | greeter | block removed |
| `/etc/NetworkManager/conf.d/misu-iwd.conf` | base | kept |
| `/etc/bluetooth/main.conf` (`AlwaysPairable`) | base | kept |
| `/etc/systemd/zram-generator.conf` | base | kept |
| `/etc/default/earlyoom` | base | removed |
| `/etc/xdg/reflector/reflector.conf` | base | kept |
| `/etc/systemd/system/paccache.service.d/misu.conf` | base | kept |
| `/etc/udev/rules.d/80-misu-gpu-min-freq.rules` | intel | removed |
| `/etc/kernel/cmdline` | boot | Misu's words removed |
| `$ESP/limine.conf` | boot | `.pre-misu` put back |
| `/etc/snap-pac.ini` | boot | `.pre-misu` put back |
| `/etc/snapper/configs/root` | boot | kept |
| `/etc/mkinitcpio.conf.d/misu-resume.conf`, `/etc/systemd/{logind,sleep}.conf.d/misu-hibernate.conf` | boot | removed |
| `/swap/swapfile`, `@swap`, `/etc/fstab` lines | boot | removed |
| `/usr/share/icons/Bibata-Modern-Ice` | theme | removed |
| `/usr/share/backgrounds/rice/` | theme | removed |
| `/etc/brave/policies/managed/misu.json` | apps | removed |
| `/etc/sudoers.d/zz-misu-install` | installer | removed at the end of each run |

## Logs

The session's output, wm's and its apps' included:
`journalctl -b -t misu-session`.
