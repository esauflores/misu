# Module: wm

## Purpose

The compositor and the session. The module:

- builds wm from `wm/`;
- installs the session entry;
- links the config of wm, fuzzel and the portal;
- links the `misu-*` commands and the agents' skills.

The compositor itself: `wm/README.md` (features, config, `wm msg`) and
`wm/AGENTS.md` (how to work on it).

## Packages

See `modules/wm/packages.txt`. Notable:

- `rtkit`: wm asks it for realtime priority.
- `xdg-desktop-portal-wlr-git`: extra's 0.8.4 build starts two ext-capture
  frames at once; upstream fixes it. The install removes the repo package.
- `mate-polkit`: the maintained fork of polkit-gnome. The install removes
  polkit-gnome.
- `wlr-randr`: `test/bar-check.py` sets its headless screen to 1366x768.
- `sqlite`: `misu-ai-editor` copies the user's trusted projects into the
  agent Zed's database.

## Installs

| Source | Target | How |
|---|---|---|
| `modules/wm/misu.desktop` (`@SESSION@` = `modules/wm/bin/misu-session`) | `/usr/share/wayland-sessions/misu.desktop` | filled copy |
| `wm/` (top level) built with cargo (`~/.cache/misu-wm-build`) | `/usr/local/bin/wm` | copy |
| `modules/wm/misu-keyboard-reset` | `/usr/local/bin/misu-keyboard-reset` | copy (root's) |
| `modules/wm/keyboard-reset.policy` | `/usr/share/polkit-1/actions/org.misu.keyboard-reset.policy` | copy |
| `modules/wm/config.json` | `~/.config/wm/config.json` | link |
| `modules/wm/fuzzel.ini` | `~/.config/fuzzel/fuzzel.ini` | link |
| `modules/wm/xdpw.conf` | `~/.config/xdg-desktop-portal-wlr/config` | link |
| `modules/wm/portals.conf` | `~/.config/xdg-desktop-portal/portals.conf` | link |
| each executable in `modules/wm/bin/`, `modules/wm/ai/` | `~/.local/bin/<name>` | link |
| each `modules/wm/skills/<name>/` | `~/.agents/skills/<name>` | link |
| `~/.agents/skills/<name>` | `~/.claude/skills/<name>` | link |

Before it links, the install removes links to commands and skills that the
checkout no longer has, and the old `~/.claude/agents`, `~/.codex/agents`
links.

## Services

None. The session starts from greetd (see [greeter.md](greeter.md)).

## Uninstall

Removes the session entry, `/usr/local/bin/wm`, the keyboard reset and its
policy, every link above, and the
state files `wm-config.json`, `wm-session.json`, `bar-mode`,
`notifications-mode`. With `--packages`, removes the packages.

## Notes

- **Session.** `misu-session` runs `wm --backend drm`. See
  [architecture.md](../architecture.md) for the start-up chain and the
  restart loop.
- **Realtime.** wm runs `SCHED_RR` through rtkit. Under agents' load, a
  normal thread missed 1% of frames; realtime, 0.4%.
- **Config.** `misu-wm-config` merges the tracked config with matugen's
  `wm-colors.json` and the capture mode into
  `~/.local/state/rice/wm-config.json`. Super+Ctrl+Shift+R makes it again
  and reloads wm.
- **Keyboard.** US, variant `altgr-intl`: AltGr+n is ñ, AltGr+' then a vowel
  is á, AltGr+? is ¿. The greeter's Cage uses the same layout
  (`XKB_DEFAULT_*`). Misu does not set the console keymap.
- **Restart.** Super+Ctrl+Shift+Q (`wm msg restart`, exit 75) starts wm
  again, a new build included, without the greeter. Apps close with wm;
  wm keeps the apps with windows in `wm-session.json` and opens them again
  in their places (`--restore`).
- **Windows.** Each column window is told it is tiled, so it fills its
  column exactly: Ctrl+= or Ctrl+- in foot changes the text size, not the
  window. A window that is still smaller is centered. The border is 2 px with
  squircle corners (12 px).
- **Portal.** xdg-foreign puts a portal's dialog over the window that asked
  for it. The share chooser is `misu-share-pick` (`xdpw.conf`).
- **Build.** cargo builds as the user, outside the checkout (the VM shares
  the checkout over 9p), with `--locked`.
- Key bindings: [keybindings.md](../keybindings.md). Commands:
  [commands.md](../commands.md). Agent tools: [seats.md](../seats.md).
